//! Betingelser i løsninger («x = a² når a ≥ 0») og antakelser om fortegn. Bindeordene skrives på
//! språket `skolecas_expr::language_scope` har satt.
//!
//! En betingelse fjernes bare når den er bevist sann ut fra formen på uttrykket og antakelsene,
//! aldri ut fra stikkprøver. Alle omskrivinger her er ekvivalenser; definisjonsbetingelsene til
//! delene samles inn for seg ([`domain`]).

use num_traits::{One, Signed, Zero};
use skolecas_expr::{BinaryOp, Expr, RelOp, to_latex, to_text};
use skolecas_expr::{Message, msg};

use crate::angle;
use crate::constraint::Constraint;
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Node};
use crate::sign;
use crate::sign::{integer_exponent, negative, nonneg, nonpos, nonzero, positive};
use crate::simplify::simplify;

/// Kallet som bærer en betinget løsning: `Når(x = a^2, a >= 0)`.
pub(crate) const WHEN: &str = "Når";

/// Kallet som sier at alle verdier av flere ukjente er løsning: `Alle(x, y)`, vist `x, y ∈ ℝ`.
pub const ALL: &str = "Alle";

/// De ukjente i `Alle(x, y)`.
pub fn all_unknowns(e: &Expr) -> Option<&[Expr]> {
    match e {
        Expr::Call { name, args } if name == ALL => Some(args),
        _ => None,
    }
}

/// Hva som antas om fortegnet til et symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    Positive,
    NonNegative,
    Negative,
    NonPositive,
    NonZero,
}

/// Antakelser om symbolene, f.eks. fra `Løs(v = sqrt(2 g h), v > 0; h)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assumptions(Vec<(String, Sign)>);

impl Assumptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn assume(&mut self, name: impl Into<String>, sign: Sign) {
        self.0.push((name.into(), sign));
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, Sign)> {
        self.0.iter().map(|(n, s)| (n.as_str(), *s))
    }

    pub(crate) fn has(&self, name: &str, wanted: &[Sign]) -> bool {
        self.0.iter().any(|(n, s)| n == name && wanted.contains(s))
    }

    /// Les `v > 0`, `0 <= t`, `a != 0`, eller flere i en liste eller bundet med «og».
    pub fn add_expr(&mut self, e: &Expr) -> Result<()> {
        match e {
            Expr::List(items) => items.iter().try_for_each(|i| self.add_expr(i)),
            Expr::Binary { op: BinaryOp::And, lhs, rhs } => {
                self.add_expr(lhs)?;
                self.add_expr(rhs)
            }
            Expr::Relation { op, lhs, rhs } => {
                let zero = |e: &Expr| convert::from_expr(e).is_ok_and(|n| n.is_zero());
                let (name, op) = match (&**lhs, &**rhs) {
                    (Expr::Symbol(s), z) if zero(z) => (s, *op),
                    (z, Expr::Symbol(s)) if zero(z) => (s, mirrored(*op)),
                    _ => return unsupported_assumption(),
                };
                let sign = match op {
                    RelOp::Gt => Sign::Positive,
                    RelOp::Ge => Sign::NonNegative,
                    RelOp::Lt => Sign::Negative,
                    RelOp::Le => Sign::NonPositive,
                    RelOp::Ne => Sign::NonZero,
                };
                self.assume(name.clone(), sign);
                Ok(())
            }
            _ => unsupported_assumption(),
        }
    }

    /// Avviser antakelser som motsier hverandre eller gjelder navn som ikke finnes.
    pub(crate) fn check(&self, symbols: &std::collections::BTreeSet<String>) -> Result<()> {
        for (name, _) in &self.0 {
            if !symbols.contains(name) {
                return invalid(msg!("cas.assumptionOtherName", name = name));
            }
            let up = self.has(name, &[Sign::Positive]);
            let down = self.has(name, &[Sign::Negative]);
            if (up && (down || self.has(name, &[Sign::NonPositive])))
                || (down && self.has(name, &[Sign::NonNegative]))
            {
                return invalid(msg!("cas.assumptionContradiction", name = name));
            }
        }
        Ok(())
    }
}

fn unsupported_assumption<T>() -> Result<T> {
    unsupported(msg!("cas.assumptionForm"))
}

fn mirrored(op: RelOp) -> RelOp {
    match op {
        RelOp::Lt => RelOp::Gt,
        RelOp::Le => RelOp::Ge,
        RelOp::Gt => RelOp::Lt,
        RelOp::Ge => RelOp::Le,
        RelOp::Ne => RelOp::Ne,
    }
}

// Forenkling av betingelser.

/// Skriv betingelsen som en samling enklere, ekvivalente betingelser. `Ok(false)` når den er
/// bevist usann; en bevist sann betingelse legger ikke noe til.
pub(crate) fn reduce(c: &Constraint, a: &Assumptions, out: &mut Vec<Constraint>) -> Result<bool> {
    if crate::budget::charge(50) {
        return Err(CasError::TooLarge);
    }
    let g = simplify(c.argument())?;
    if g == Node::Undefined {
        return Ok(false);
    }
    Ok(match c {
        Constraint::NonZero(_) => reduce_nonzero(&g, a, out),
        Constraint::Positive(_) => reduce_sign(&g, true, a, out),
        Constraint::NonNegative(_) => reduce_sign(&g, false, a, out),
    })
}

fn reduce_nonzero(g: &Node, a: &Assumptions, out: &mut Vec<Constraint>) -> bool {
    if nonzero(g, a) {
        return true;
    }
    if g.is_zero() || (!g.has_symbols() && sign::constant_sign(g) == Some(0)) {
        return false;
    }
    match g {
        Node::Mul(f) => f.iter().all(|x| reduce_nonzero(x, a, out)),
        Node::Pow(b, x) if x.as_num().is_some() => reduce_nonzero(b, a, out),
        Node::Func(name, args) if name == "abs" && args.len() == 1 => {
            reduce_nonzero(&args[0], a, out)
        }
        Node::Func(name, args) if matches!(name.as_str(), "ln" | "lg") && args.len() == 1 => {
            reduce_nonzero(&node::sub(args[0].clone(), node::n(1)), a, out)
        }
        _ => {
            out.push(Constraint::NonZero(g.clone()));
            true
        }
    }
}

/// `g > 0` (`strict`) eller `g ≥ 0`.
fn reduce_sign(g: &Node, strict: bool, a: &Assumptions, out: &mut Vec<Constraint>) -> bool {
    let make = |n: Node| if strict { Constraint::Positive(n) } else { Constraint::NonNegative(n) };
    if if strict { positive(g, a) } else { nonneg(g, a) } {
        return true;
    }
    if if strict { nonpos(g, a) } else { negative(g, a) } {
        return false;
    }
    match g {
        Node::Mul(factors) => {
            // Positive faktorer og fortegnet til tallet kan tas bort.
            let mut flipped = false;
            let mut rest = Vec::new();
            for f in factors {
                if positive(f, a) {
                } else if f.as_num().is_some_and(Signed::is_negative) {
                    flipped = !flipped;
                } else {
                    rest.push(f.clone());
                }
            }
            if rest.len() == factors.len() {
                out.push(make(g.clone()));
                return true;
            }
            let mut inner = node::mul(rest);
            if flipped {
                inner = node::neg(inner);
            } else {
                return reduce_sign(&inner, strict, a, out);
            }
            if if strict { nonpos(&inner, a) } else { negative(&inner, a) } {
                return false;
            }
            if !(if strict { positive(&inner, a) } else { nonneg(&inner, a) }) {
                out.push(make(inner));
            }
            true
        }
        // En partallspotens er positiv akkurat når grunntallet ikke er null.
        Node::Pow(b, x) if strict && integer_exponent(x) == Some(true) => reduce_nonzero(b, a, out),
        Node::Pow(b, x) => match x.as_num() {
            // 1/b har samme fortegn som b, og b ≠ 0 følger av definisjonsmengden.
            Some(r) if (-r).is_one() => reduce_sign(b, true, a, out),
            Some(r) if r.numer().is_one() && !r.denom().is_one() => reduce_sign(b, strict, a, out),
            _ => {
                out.push(make(g.clone()));
                true
            }
        },
        Node::Func(name, args) if name == "abs" && args.len() == 1 && strict => {
            reduce_nonzero(&args[0], a, out)
        }
        _ => {
            out.push(make(g.clone()));
            true
        }
    }
}

/// Fjern gjentakelser og betingelser som følger av andre.
pub(crate) fn tidy(list: Vec<Constraint>) -> Vec<Constraint> {
    let mut out: Vec<Constraint> = Vec::new();
    for c in list {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    // `g ≥ 0` og `g ≠ 0` er `g > 0`.
    let strengthen: Vec<Node> = out
        .iter()
        .filter_map(|c| match c {
            Constraint::NonNegative(g) if out.contains(&Constraint::NonZero(g.clone())) => {
                Some(g.clone())
            }
            _ => None,
        })
        .collect();
    for g in strengthen {
        for c in &mut out {
            if matches!(c, Constraint::NonNegative(x) if *x == g) {
                *c = Constraint::Positive(g.clone());
            }
        }
    }
    let positive: Vec<Node> = out
        .iter()
        .filter_map(|c| match c {
            Constraint::Positive(g) => Some(g.clone()),
            _ => None,
        })
        .collect();
    out.retain(|c| match c {
        Constraint::NonZero(g) | Constraint::NonNegative(g) => !positive.contains(g),
        Constraint::Positive(_) => true,
    });
    // `b^a > 0` følger av `b > 0`: betingelser på enkeltsymboler brukes til å bevise de andre.
    let mut facts = Assumptions::new();
    for c in &out {
        if let Constraint::Positive(Node::Sym(s)) = c {
            facts.assume(s.clone(), Sign::Positive);
        }
    }
    let mut unique: Vec<Constraint> = Vec::new();
    for c in out {
        let implied = match &c {
            Constraint::Positive(Node::Sym(_)) => false,
            // En potens av et positivt grunntall er positiv.
            Constraint::Positive(Node::Pow(b, _)) if positive.contains(b) => true,
            Constraint::Positive(g) => self::positive(g, &facts),
            Constraint::NonNegative(g) => nonneg(g, &facts),
            Constraint::NonZero(g) => nonzero(g, &facts),
        };
        if !implied && !unique.contains(&c) {
            unique.push(c);
        }
    }
    // Betingelser om symboler eleven skrev først kommer først; resten beholder rekkefølgen.
    unique.sort_by_cached_key(|c| {
        c.argument().symbols().iter().map(|s| crate::order::rank(s)).min().unwrap_or(usize::MAX)
    });
    unique
}

// Presentasjon.

/// Betingelsen som en lesbar ulikhet: `a ≠ f`, `r > -100`, `a ≤ 0`.
pub(crate) fn relation(c: &Constraint) -> Result<Expr> {
    let op = match c {
        Constraint::NonZero(_) => RelOp::Ne,
        Constraint::Positive(_) => RelOp::Gt,
        Constraint::NonNegative(_) => RelOp::Ge,
    };
    let g = c.argument();
    let (lhs, op, rhs) = sides(g, op)?;
    Ok(Expr::relation(op, convert::to_expr(&lhs)?, convert::to_expr(&rhs)?))
}

fn sides(g: &Node, op: RelOp) -> Result<(Node, RelOp, Node)> {
    let flip = |op: RelOp| mirrored(op);
    // Lineær i ett symbol: løs for symbolet.
    let symbols = g.symbols();
    if let [s] = symbols.iter().collect::<Vec<_>>().as_slice()
        && let Ok(d) = crate::calculus::differentiate(g, s)
        && let Ok(d) = simplify(&d)
        && let Some(k) = d.as_num().filter(|k| !num_traits::Zero::is_zero(*k))
    {
        let rest = simplify(&g.subs(s, &node::n(0)))?;
        if !rest.has_symbols() && rest != Node::Undefined {
            let bound = simplify(&node::div(node::neg(rest), node::num(k.clone())))?;
            let op = if k.is_negative() { flip(op) } else { op };
            return Ok((node::sym(s), op, bound));
        }
    }
    if let Node::Add(terms) = g
        && let [a, b] = terms.as_slice()
        && a.has_symbols()
        && b.has_symbols()
    {
        let negative = |t: &Node| node::split_coeff(t).0.is_negative();
        match (negative(a), negative(b)) {
            (false, true) => return Ok((a.clone(), op, node::neg(b.clone()))),
            (true, false) => return Ok((b.clone(), op, node::neg(a.clone()))),
            _ => {}
        }
    }
    let (k, rest) = node::split_coeff(g);
    if rest.has_symbols() && !k.is_one() && matches!(g, Node::Mul(_)) {
        let op = if k.is_negative() && op != RelOp::Ne { flip(op) } else { op };
        return Ok((rest, op, node::n(0)));
    }
    Ok((g.clone(), op, node::n(0)))
}

fn parts(e: &Expr) -> Option<(&Expr, &[Expr])> {
    match e {
        Expr::Call { name, args } if name == WHEN => args.split_first(),
        _ => None,
    }
}

fn conditional(e: &Expr) -> bool {
    parts(e).is_some() || all_unknowns(e).is_some() || e.children().iter().any(|c| conditional(c))
}

pub(crate) fn symbol_for(op: RelOp) -> (&'static str, &'static str) {
    match op {
        RelOp::Lt => ("<", "<"),
        RelOp::Le => ("≤", r"\leq"),
        RelOp::Gt => (">", ">"),
        RelOp::Ge => ("≥", r"\geq"),
        RelOp::Ne => ("≠", r"\neq"),
    }
}

fn side(e: &Expr, latex: bool) -> String {
    match e {
        _ if latex => to_latex(e),
        Expr::Call { name, args } if name == "abs" && args.len() == 1 => {
            format!("|{}|", to_text(&args[0]))
        }
        other => to_text(other),
    }
}

fn condition_text(c: &Expr, latex: bool) -> String {
    match c {
        Expr::Relation { op, lhs, rhs } => {
            let (text, tex) = symbol_for(*op);
            let symbol = if latex { tex } else { text };
            format!("{} {symbol} {}", side(lhs, latex), side(rhs, latex))
        }
        // Likhet som betingelse (`a = 2`): enkelt likhetstegn også i teksten.
        Expr::Equation { lhs, rhs } => format!("{} = {}", side(lhs, latex), side(rhs, latex)),
        other => side(other, latex),
    }
}

/// En betinget eller merket løsning: teksten, heltallsparameteren som skal nevnes etter svaret,
/// og grensene på den (`k ≥ 0`, `k ≠ 0`), som skrives i samme parentes: «(k ∈ ℤ, k ≥ 0)».
struct Shown<'a> {
    text: String,
    integer: Option<&'a str>,
    limits: Vec<String>,
}

fn appended(shown: String, relations: &[String], latex: bool) -> String {
    if relations.is_empty() {
        return shown;
    }
    let word = |word: Message| {
        let word = word.localized();
        if latex { format!(r" \text{{ {word} }} ") } else { format!(" {word} ") }
    };
    let (when, and) = (word(msg!("word.when")), word(msg!("word.and")));
    format!("{shown}{when}{}", relations.join(&and))
}

fn solution<'a>(base: &'a Expr, conditions: &'a [Expr], latex: bool) -> Shown<'a> {
    let integer = angle::parameter(conditions);
    let (limits, relations): (Vec<&Expr>, Vec<&Expr>) = conditions
        .iter()
        .filter(|c| !angle::is_marker(c))
        .partition(|c| integer.is_some_and(|k| c.free_symbols().iter().all(|s| s == k)));
    let relations: Vec<String> = relations.into_iter().map(|c| condition_text(c, latex)).collect();
    let limits: Vec<String> = limits.into_iter().map(|c| condition_text(c, latex)).collect();
    let text = if conditions.iter().any(angle::is_marker) {
        angle::marked(base, conditions, latex).0
    } else {
        match base {
            // Alene ville likningen blitt skrevet `h == …`.
            Expr::Equation { lhs, rhs } if !latex => {
                format!("{} = {}", to_text(lhs), to_text(rhs))
            }
            other => display(other, latex),
        }
    };
    Shown { text: appended(text, &relations, latex), integer, limits }
}

fn is_marked(e: &Expr) -> bool {
    parts(e).is_some_and(|(_, c)| c.iter().any(angle::is_marker))
}

/// En liste av merkede løsninger skrives «a ∨ b (k ∈ ℤ)».
fn alternatives(items: &[Expr], latex: bool) -> Option<String> {
    if !items.iter().any(is_marked) {
        return None;
    }
    let shown: Vec<Option<Shown>> =
        items.iter().map(|i| parts(i).map(|(base, c)| solution(base, c, latex))).collect();
    let integer = shown.iter().flatten().find_map(|s| s.integer);
    // Like grenser på alle løsningene står en gang i parentesen; ellers hører de til hver sin.
    let first = shown.iter().flatten().next().map(|s| s.limits.clone()).unwrap_or_default();
    let common = shown.iter().flatten().all(|s| s.limits == first);
    let text: Vec<String> = items
        .iter()
        .zip(shown)
        .map(|(i, s)| match s {
            Some(s) if common => s.text,
            Some(s) => appended(s.text, &s.limits, latex),
            None => display(i, latex),
        })
        .collect();
    let mut out = text.join(if latex { r" \lor " } else { " ∨ " });
    if let Some(k) = integer {
        out.push_str(&angle::integer_note(k, if common { &first } else { &[] }, latex));
    }
    Some(out)
}

/// En likning `x = verdi` med en ukjent alene til venstre: en løsning.
fn is_binding(e: &Expr) -> bool {
    // En tuppel til høyre er et navngitt punkt (`Toppunkt = (1, 2)`), ikke en løsning.
    matches!(e, Expr::Equation { lhs, rhs }
        if matches!(**lhs, Expr::Symbol(_)) && !matches!(**rhs, Expr::Tuple(_)))
}

/// Løsningene i et svar som er en liste av likninger `x = verdi`, eller av lister av slike
/// (likningssett). Hver gruppe er én løsning: én likning, eller en verdi per ukjent. `None` for
/// alt annet, også den tomme listen: bare tallmengder og tomme svar står som mengder.
pub fn solution_groups(e: &Expr) -> Option<Vec<Vec<&Expr>>> {
    let Expr::List(items) = e else { return None };
    if items.is_empty() {
        return None;
    }
    let groups: Vec<Vec<&Expr>> = items
        .iter()
        .map(|item| match item {
            Expr::List(inner) if !inner.is_empty() && inner.iter().all(is_binding) => {
                Some(inner.iter().collect())
            }
            single if is_binding(single) => Some(vec![single]),
            _ => None,
        })
        .collect::<Option<_>>()?;
    // Enkle likninger er alternativer bare for samme ukjente: `{x = 1, y = 2}` er en liste med to
    // likninger, ikke «x = 1 ∨ y = 2» (Codex-review 2026-12-08).
    let unknown = |eq: &Expr| match eq {
        Expr::Equation { lhs, .. } => Some((**lhs).clone()),
        _ => None,
    };
    let singles: Vec<&Expr> = groups.iter().filter(|g| g.len() == 1).map(|g| g[0]).collect();
    let same = singles.windows(2).all(|w| unknown(w[0]) == unknown(w[1]));
    same.then_some(groups)
}

/// Løsningene skrevet etter hverandre: «x = -√2 ∨ x = √2». En løsning med flere ukjente står med
/// komma («x = 1, y = 2») og får parentes når det er flere løsninger. `groups` er de ferdig skrevne
/// likningene, en gruppe per løsning. Lettlest-visningen bytter ∨ mot «eller» i grensesnittet;
/// skjermlesere leser alltid «eller».
pub fn join_solutions(groups: &[Vec<String>], latex: bool) -> String {
    let many = groups.len() > 1;
    let parts: Vec<String> = groups
        .iter()
        .map(|g| {
            let inner = g.join(", ");
            if many && g.len() > 1 { format!("({inner})") } else { inner }
        })
        .collect();
    parts.join(if latex { r" \lor " } else { " ∨ " })
}

/// Er svaret skrevet med betingelser («når a ≥ 0», «k ∈ ℤ»)? Løsninger skrevet med ∨ regnes ikke.
pub fn has_conditions(e: &Expr) -> bool {
    conditional(e)
}

fn plain(e: &Expr, latex: bool) -> String {
    if latex { to_latex(e) } else { to_text(e) }
}

/// `x, y ∈ ℝ`: alle verdier av de ukjente er løsning.
fn everything(unknowns: &[Expr], latex: bool) -> String {
    let names: Vec<String> = unknowns.iter().map(|u| plain(u, latex)).collect();
    let (member, set) = if latex { (r"\in", r"\mathbb{R}") } else { ("∈", "ℝ") };
    format!("{} {member} {set}", names.join(", "))
}

/// Har løsningene ulike betingelser (tilfeller)? Flere løsninger under de samme betingelsene
/// (`x = -√a, x = √a når a ≥ 0`) er ikke tilfeller.
fn distinct_cases(items: &[Expr]) -> bool {
    let conditions = |i: &Expr| parts(i).map(|(_, c)| c.to_vec());
    items.iter().all(|i| parts(i).is_some())
        && items.iter().any(|i| conditions(i) != conditions(&items[0]))
}

/// Er `c` en av betingelsene som sier at `e` er `≥ 0` (eller `> 0` når `strict`)?
fn stated(conditions: &[Expr], e: &Expr, strict: bool) -> bool {
    conditions.iter().any(|c| match c {
        Expr::Relation { op, lhs, rhs } => {
            matches!(**rhs, Expr::Number(ref z) if z.to_rational().is_some_and(|r| r.is_zero()))
                && **lhs == *e
                && (*op == RelOp::Gt || (*op == RelOp::Ge && !strict))
        }
        _ => false,
    })
}

/// Faktorene i et produkt/en kvotient: fortegn, teller og nevner (rekkefølgen bevart).
fn flatten(e: &Expr, inverted: bool, neg: &mut bool, num: &mut Vec<Expr>, den: &mut Vec<Expr>) {
    match e {
        Expr::Unary { op: skolecas_expr::UnaryOp::Neg, expr } => {
            *neg = !*neg;
            flatten(expr, inverted, neg, num, den);
        }
        Expr::Binary { op: BinaryOp::Mul, lhs, rhs } => {
            flatten(lhs, inverted, neg, num, den);
            flatten(rhs, inverted, neg, num, den);
        }
        Expr::Binary { op: BinaryOp::Div, lhs, rhs } => {
            flatten(lhs, inverted, neg, num, den);
            flatten(rhs, !inverted, neg, num, den);
        }
        other => (if inverted { den } else { num }).push(other.clone()),
    }
}

fn product(factors: Vec<Expr>) -> Option<Expr> {
    factors.into_iter().reduce(|a, b| Expr::binary(BinaryOp::Mul, a, b))
}

/// Produkter og kvotienter av røtter samles under én rot: `sqrt(2)*sqrt(E/m)` skrives
/// `sqrt(2 E/m)` og `sqrt(p)/sqrt(q)` `sqrt(p/q)`. Det gjøres bare når det er en ekvivalens:
/// hvert radikand i telleren er en positiv konstant eller oppgitt `≥ 0` i betingelsene, og hvert
/// i nevneren en positiv konstant eller oppgitt `> 0`. Faktorer som ikke er røtter (`2`, `1/3`)
/// blir stående utenfor. Når gyldigheten ikke kan avgjøres, står uttrykket som det er. Bare
/// visning: forenklingen (`Node`) deler rota igjen, så omskrivingen hører ikke hjemme der.
fn joined_roots(e: &Expr, conditions: &[Expr]) -> Expr {
    let root = |e: &Expr| match e {
        Expr::Call { name, args } if name == "sqrt" && args.len() == 1 => Some(args[0].clone()),
        _ => None,
    };
    let (mut negated, mut num, mut den) = (false, Vec::new(), Vec::new());
    flatten(e, false, &mut negated, &mut num, &mut den);
    let up: Vec<Option<Expr>> = num.iter().map(root).collect();
    let down: Vec<Option<Expr>> = den.iter().map(root).collect();
    let count = up.iter().chain(&down).flatten().count();
    let Some(first) = up.iter().position(Option::is_some) else { return e.clone() };
    if count < 2 {
        return e.clone();
    }
    let constant =
        |q: &Expr| convert::from_expr(q).is_ok_and(|n| !n.has_symbols() && sign::is_positive(&n));
    let valid = up.iter().flatten().all(|p| constant(p) || stated(conditions, p, false))
        && down.iter().flatten().all(|q| constant(q) || stated(conditions, q, true));
    if !valid {
        return e.clone();
    }
    let nodes = |list: Vec<Expr>| -> Option<Node> {
        let nodes: Result<Vec<Node>> = list.iter().map(convert::from_expr).collect();
        nodes.ok().map(node::mul)
    };
    let top: Vec<Expr> = up.iter().flatten().cloned().collect();
    let bottom: Vec<Expr> = down.iter().flatten().cloned().collect();
    let (Some(t), Some(b)) = (nodes(top), nodes(bottom)) else { return e.clone() };
    let Ok(radicand) = convert::to_expr(&node::div(t, b)) else { return e.clone() };
    let joined = Expr::call("sqrt", vec![radicand]);
    let mut numerator: Vec<Expr> = Vec::new();
    for (i, (f, r)) in num.into_iter().zip(&up).enumerate() {
        match r {
            None => numerator.push(f),
            Some(_) if i == first => numerator.push(joined.clone()),
            Some(_) => {}
        }
    }
    let rest: Vec<Expr> =
        den.into_iter().zip(&down).filter(|(_, r)| r.is_none()).map(|(f, _)| f).collect();
    // Fortegnet står på telleren: `-sqrt(6 a)/3`, ikke `-(sqrt(6 a)/3)`.
    let mut out = product(numerator).unwrap_or(joined);
    if negated {
        out = Expr::unary(skolecas_expr::UnaryOp::Neg, out);
    }
    match product(rest) {
        Some(d) => Expr::binary(BinaryOp::Div, out, d),
        None => out,
    }
}

/// En betinget løsning `Når(x = r, …)` med rotene i `r` samlet. Hver løsning for seg.
fn with_joined_roots(e: &Expr) -> Expr {
    match parts(e) {
        Some((Expr::Equation { lhs, rhs }, c)) if !c.iter().any(angle::is_marker) => {
            let base = Expr::Equation { lhs: lhs.clone(), rhs: Box::new(joined_roots(rhs, c)) };
            let mut call = vec![base];
            call.extend(c.iter().cloned());
            Expr::call(WHEN, call)
        }
        _ => e.clone(),
    }
}

/// Én rad i klammen for flere tilfeller: løsningen og betingelsene den gjelder under.
fn case_row(e: &Expr) -> String {
    match parts(e) {
        Some((base, conditions)) if !conditions.iter().any(angle::is_marker) => {
            let relations: Vec<String> =
                conditions.iter().map(|c| condition_text(c, true)).collect();
            let (when, and) = (msg!("word.when").localized(), msg!("word.and").localized());
            let joiner = format!(r" \text{{ {and} }} ");
            format!(r"{} & \text{{{when} }} {}", display(base, true), relations.join(&joiner))
        }
        _ => display(e, true),
    }
}

/// Svaret slik raden viser det: løsninger skrives med ∨, resten som [`display`].
fn top(e: &Expr, latex: bool) -> String {
    if !conditional(e)
        && let Some(groups) = solution_groups(e)
    {
        let shown: Vec<Vec<String>> =
            groups.iter().map(|g| g.iter().map(|eq| binding(eq, latex)).collect()).collect();
        return join_solutions(&shown, latex);
    }
    display(e, latex)
}

/// En løsning `x = verdi`; alene ville likningen blitt skrevet `x == verdi`.
fn binding(e: &Expr, latex: bool) -> String {
    match e {
        Expr::Equation { lhs, rhs } if !latex => format!("{} = {}", to_text(lhs), to_text(rhs)),
        other => plain(other, latex),
    }
}

fn display(e: &Expr, latex: bool) -> String {
    if let Some(unknowns) = all_unknowns(e) {
        return everything(unknowns, latex);
    }
    if !conditional(e) {
        return plain(e, latex);
    }
    let joined = with_joined_roots(e);
    if let Some((base, conditions)) = parts(&joined) {
        let mut shown = solution(base, conditions, latex);
        if let Some(k) = shown.integer {
            shown.text.push_str(&angle::integer_note(k, &shown.limits, latex));
        }
        return shown.text;
    }
    match e {
        Expr::List(items) => alternatives(items, latex).unwrap_or_else(|| {
            let joined: Vec<Expr> = items.iter().map(with_joined_roots).collect();
            let items = joined.as_slice();
            // Flere tilfeller i LaTeX: en klamme med én rad per tilfelle, som delt forskrift.
            if latex && items.len() > 1 && distinct_cases(items) {
                let rows: Vec<String> = items.iter().map(case_row).collect();
                return skolecas_expr::cases_block(&rows);
            }
            let items: Vec<String> = items.iter().map(|i| display(i, latex)).collect();
            if latex {
                skolecas_expr::fenced(r"\{", r"\}", &items.join(", "))
            } else {
                format!("{{{}}}", items.join(", "))
            }
        }),
        Expr::Assign { name, params: None, pieces } => {
            let value = &pieces[0].value;
            let head = plain(&Expr::symbol(name.clone()), latex);
            let marked = matches!(value, Expr::List(v) if v.iter().any(is_marked));
            let between = match (marked, latex) {
                (false, _) => " = ",
                (true, false) => ": ",
                (true, true) => r"\colon\ ",
            };
            format!("{head}{between}{}", display(value, latex))
        }
        other => plain(other, latex),
    }
}

/// Uttrykket som tekst, med betingede løsninger skrevet «x = a^2 når a ≥ 0» og periodiske
/// «x = π/6 + k·2π (k ∈ ℤ)».
pub fn display_text(e: &Expr) -> String {
    top(e, false)
}

/// Som [`display_text`], i LaTeX: `x = a^{2} \text{ når } a \geq 0`.
pub fn display_latex(e: &Expr) -> String {
    top(e, true)
}

/// Svaret uten betingelser og betingelsene som gjelder alle løsningene, hver for seg.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitAnswer {
    pub text: String,
    pub latex: String,
    /// Betingelsene som tekst, med innledende «når»: «når a ≥ 0 og a ≠ 1».
    pub condition_text: String,
    /// Betingelsene som LaTeX, uten innledende ord (grensesnittet setter «gjelder når» foran).
    pub condition_latex: String,
}

/// Når alle løsningene i svaret har de samme betingelsene (også én løsning), skrives svaret uten
/// dem, og betingelsene for seg. `None` når løsningene har ulike betingelser, noen mangler
/// betingelse, svaret er periodisk («k ∈ ℤ») eller ikke har noen betingelser. Bare visning:
/// verdien beholder betingelsen på hver løsning.
pub fn split_condition(e: &Expr) -> Option<SplitAnswer> {
    let (items, list) = match e {
        Expr::List(items) if !items.is_empty() => (items.as_slice(), true),
        other => (std::slice::from_ref(other), false),
    };
    let joined: Vec<Expr> = items.iter().map(with_joined_roots).collect();
    let (_, conditions) = parts(&joined[0])?;
    if conditions.is_empty() || conditions.iter().any(angle::is_marker) {
        return None;
    }
    let mut bases = Vec::with_capacity(joined.len());
    for item in &joined {
        let (base, c) = parts(item)?;
        if c != conditions || conditional(base) {
            return None;
        }
        bases.push(base);
    }
    let shown = |latex: bool| {
        let one = |b: &Expr| match b {
            Expr::Equation { lhs, rhs } if !latex => {
                format!("{} = {}", to_text(lhs), to_text(rhs))
            }
            other => display(other, latex),
        };
        if !list {
            return one(bases[0]);
        }
        let items: Vec<String> = bases.iter().map(|b| one(b)).collect();
        if latex {
            skolecas_expr::fenced(r"\{", r"\}", &items.join(", "))
        } else {
            format!("{{{}}}", items.join(", "))
        }
    };
    let (when, and) = (msg!("word.when").localized(), msg!("word.and").localized());
    let relations = |latex: bool| -> Vec<String> {
        conditions.iter().map(|c| condition_text(c, latex)).collect()
    };
    Some(SplitAnswer {
        text: shown(false),
        latex: shown(true),
        condition_text: format!("{when} {}", relations(false).join(&format!(" {and} "))),
        condition_latex: relations(true).join(&format!(r" \text{{ {and} }} ")),
    })
}
