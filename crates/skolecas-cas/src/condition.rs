//! Betingelser i løsninger («x = a² når a ≥ 0») og antakelser om fortegn.
//!
//! En betingelse fjernes bare når den er bevist sann ut fra formen på uttrykket og antakelsene,
//! aldri ut fra stikkprøver. Alle omskrivinger her er ekvivalenser; definisjonsbetingelsene til
//! delene samles inn for seg ([`domain`]).

use num_traits::{One, Signed};
use skolecas_expr::{BinaryOp, Expr, RelOp, to_latex, to_text};

use crate::angle;
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Cn, Node};
use crate::simplify::{self, simplify};
use crate::solve::Constraint;

/// Kallet som bærer en betinget løsning: `Når(x = a^2, a >= 0)`.
pub(crate) const WHEN: &str = "Når";

/// Hva som antas om fortegnet til et symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    Positive,
    NonNegative,
    Negative,
    NonPositive,
    NonZero,
}

/// Antakelser om symbolene, f.eks. fra `Løs(v = sqrt(2 g h), h, v > 0)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assumptions(Vec<(String, Sign)>);

impl Assumptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Alle navnene antas å være positive.
    pub fn positive<S: Into<String>>(names: impl IntoIterator<Item = S>) -> Self {
        Assumptions(names.into_iter().map(|n| (n.into(), Sign::Positive)).collect())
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

    fn has(&self, name: &str, wanted: &[Sign]) -> bool {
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
                return invalid(format!("Antakelsen gjelder «{name}», som ikke står i likningen."));
            }
            let up = self.has(name, &[Sign::Positive]);
            let down = self.has(name, &[Sign::Negative]);
            if (up && (down || self.has(name, &[Sign::NonPositive])))
                || (down && self.has(name, &[Sign::NonNegative]))
            {
                return invalid(format!("Antakelsene om «{name}» motsier hverandre."));
            }
        }
        Ok(())
    }
}

fn unsupported_assumption<T>() -> Result<T> {
    unsupported("Antakelser må være på formen v > 0, v >= 0, v < 0, v <= 0 eller v != 0.")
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

// ---- Fortegn bevist ut fra formen ------------------------------------------------------------

fn constant_sign(n: &Node) -> Option<i8> {
    if n.has_symbols() || n.any(&|x| matches!(x, Node::Const(Cn::I | Cn::Inf))) {
        return None;
    }
    simplify::sign(n)
}

fn integer_exponent(x: &Node) -> Option<bool> {
    let r = x.as_num().filter(|r| r.is_integer())?;
    Some(num_integer::Integer::is_even(r.numer()))
}

/// Fortegnet til et produkt der hver faktor har kjent fortegn: antall negative faktorer.
fn negatives(
    factors: &[Node],
    a: &Assumptions,
    up: fn(&Node, &Assumptions) -> bool,
    down: fn(&Node, &Assumptions) -> bool,
) -> Option<usize> {
    let mut count = 0;
    for f in factors {
        if down(f, a) {
            count += 1;
        } else if !up(f, a) {
            return None;
        }
    }
    Some(count)
}

pub(crate) fn positive(n: &Node, a: &Assumptions) -> bool {
    match n {
        Node::Num(r) => r.is_positive(),
        Node::Const(c) => matches!(c, Cn::Pi | Cn::E),
        Node::Sym(s) => a.has(s, &[Sign::Positive]),
        Node::Mul(f) => negatives(f, a, positive, negative).is_some_and(|k| k % 2 == 0),
        Node::Add(t) => {
            t.iter().all(|x| nonneg(x, a)) && t.iter().any(|x| positive(x, a))
                || constant_sign(n) == Some(1)
        }
        Node::Pow(b, x) => {
            let real = !x.any(&|v| *v == Node::Const(Cn::I));
            (real && positive(b, a))
                || (integer_exponent(x) == Some(true) && nonzero(b, a))
                || constant_sign(n) == Some(1)
        }
        Node::Func(name, args) => {
            (name == "abs" && args.len() == 1 && nonzero(&args[0], a))
                || constant_sign(n) == Some(1)
        }
        Node::Undefined => false,
    }
}

pub(crate) fn negative(n: &Node, a: &Assumptions) -> bool {
    match n {
        Node::Num(r) => r.is_negative(),
        Node::Sym(s) => a.has(s, &[Sign::Negative]),
        Node::Mul(f) => negatives(f, a, positive, negative).is_some_and(|k| k % 2 == 1),
        Node::Add(t) => {
            t.iter().all(|x| nonpos(x, a)) && t.iter().any(|x| negative(x, a))
                || constant_sign(n) == Some(-1)
        }
        Node::Pow(b, x) => {
            (integer_exponent(x) == Some(false) && negative(b, a)) || constant_sign(n) == Some(-1)
        }
        Node::Func(..) => constant_sign(n) == Some(-1),
        Node::Const(_) | Node::Undefined => false,
    }
}

pub(crate) fn nonneg(n: &Node, a: &Assumptions) -> bool {
    if positive(n, a) || n.is_zero() {
        return true;
    }
    match n {
        Node::Sym(s) => a.has(s, &[Sign::NonNegative]),
        Node::Mul(f) => negatives(f, a, nonneg, nonpos).is_some_and(|k| k % 2 == 0),
        Node::Add(t) => t.iter().all(|x| nonneg(x, a)),
        Node::Pow(b, x) => {
            integer_exponent(x) == Some(true)
                || x.as_num().is_some_and(|r| num_integer::Integer::is_even(r.denom()))
                || (nonneg(b, a) && x.as_num().is_some_and(Signed::is_positive))
        }
        Node::Func(name, _) => name == "abs",
        _ => false,
    }
}

pub(crate) fn nonpos(n: &Node, a: &Assumptions) -> bool {
    if negative(n, a) || n.is_zero() {
        return true;
    }
    match n {
        Node::Sym(s) => a.has(s, &[Sign::NonPositive]),
        Node::Mul(f) => negatives(f, a, nonneg, nonpos).is_some_and(|k| k % 2 == 1),
        Node::Add(t) => t.iter().all(|x| nonpos(x, a)),
        _ => false,
    }
}

pub(crate) fn nonzero(n: &Node, a: &Assumptions) -> bool {
    if positive(n, a) || negative(n, a) {
        return true;
    }
    match n {
        Node::Sym(s) => a.has(s, &[Sign::NonZero]),
        Node::Mul(f) => f.iter().all(|x| nonzero(x, a)),
        Node::Pow(b, x) => x.as_num().is_some() && nonzero(b, a),
        _ => false,
    }
}

// ---- Definisjonsbetingelser ------------------------------------------------------------------

/// Betingelsene for at `b^x` er et reelt tall.
fn power_conditions(b: &Node, x: &Node, out: &mut Vec<Constraint>) {
    match x.as_num() {
        Some(r) => {
            let even = num_integer::Integer::is_even(r.denom());
            if even && r.is_positive() {
                out.push(Constraint::NonNegative(b.clone()));
            } else if even {
                out.push(Constraint::Positive(b.clone()));
            } else if r.is_negative() {
                out.push(Constraint::NonZero(b.clone()));
            }
        }
        None => {
            if !positive(b, &Assumptions::default()) {
                out.push(Constraint::Positive(b.clone()));
            }
        }
    }
}

/// Betingelsene funksjonen `name` stiller til argumentene. Dette er den eneste tabellen: den
/// brukes både på uttrykk slik de er skrevet ([`crate::solve::constraints`]) og på kanonisk form
/// ([`domain`]). `None` når definisjonsmengden ikke kan skrives som ulikheter.
pub(crate) fn function_conditions(name: &str, args: &[Node]) -> Option<Vec<Constraint>> {
    let one_minus_square = |u: &Node| node::sub(node::n(1), node::pow(u.clone(), node::n(2)));
    let mut out = Vec::new();
    match (name, args) {
        (
            "sin" | "cos" | "sinh" | "cosh" | "tanh" | "asinh" | "atan" | "acot" | "abs" | "floor"
            | "ceil" | "round" | "sign" | "min" | "max" | "exp" | "cbrt",
            _,
        ) => {}
        ("ln" | "lg" | "log" | "log10" | "log2", [u]) => out.push(Constraint::Positive(u.clone())),
        ("log", [b, u]) => {
            out.push(Constraint::Positive(b.clone()));
            out.push(Constraint::Positive(u.clone()));
            out.push(Constraint::NonZero(node::sub(b.clone(), node::n(1))));
        }
        ("sqrt", [u]) => out.push(Constraint::NonNegative(u.clone())),
        ("root", [u, k]) => {
            // `root(u, k)` er `u^(1/k)`; den nullte roten finnes ikke.
            if k.as_num().is_none() || k.is_zero() {
                out.push(Constraint::NonZero(k.clone()));
            }
            if !k.is_zero() {
                power_conditions(u, &node::pow(k.clone(), node::n(-1)), &mut out);
            }
        }
        ("asin" | "acos", [u]) => out.push(Constraint::NonNegative(one_minus_square(u))),
        ("atanh", [u]) => out.push(Constraint::Positive(one_minus_square(u))),
        ("acosh", [u]) => out.push(Constraint::NonNegative(node::sub(u.clone(), node::n(1)))),
        ("tan" | "sec", [u]) => out.push(Constraint::NonZero(node::func1("cos", u.clone()))),
        ("cot" | "csc", [u]) => out.push(Constraint::NonZero(node::func1("sin", u.clone()))),
        ("mod", [_, m]) => out.push(Constraint::NonZero(m.clone())),
        _ => return None,
    }
    Some(out)
}

/// Betingelsene for at uttrykket i kanonisk form er et reelt tall. Feil når de ikke kan skrives
/// som ulikheter.
pub(crate) fn domain(n: &Node, out: &mut Vec<Constraint>) -> Result<()> {
    match n {
        Node::Undefined | Node::Const(Cn::I | Cn::Inf) => return Err(CasError::CannotSolve),
        Node::Num(_) | Node::Sym(_) | Node::Const(_) => {}
        Node::Add(_) | Node::Mul(_) => {}
        Node::Pow(b, x) => power_conditions(b, x, out),
        Node::Func(name, args) => match function_conditions(name, args) {
            Some(found) => out.extend(found),
            None => return unsupported("Definisjonsmengden til svaret kan ikke uttrykkes."),
        },
    }
    for c in n.children() {
        domain(c, out)?;
    }
    Ok(())
}

// ---- Forenkling av betingelser ---------------------------------------------------------------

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
    if g.is_zero() || (!g.has_symbols() && constant_sign(g) == Some(0)) {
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
    unique
}

// ---- Presentasjon ----------------------------------------------------------------------------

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
    parts(e).is_some() || e.children().iter().any(|c| conditional(c))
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
        other => side(other, latex),
    }
}

/// En betinget eller merket løsning, med heltallsparameteren som skal nevnes etter svaret.
fn solution<'a>(base: &'a Expr, conditions: &'a [Expr], latex: bool) -> (String, Option<&'a str>) {
    let relations: Vec<String> = conditions
        .iter()
        .filter(|c| !angle::is_marker(c))
        .map(|c| condition_text(c, latex))
        .collect();
    let (shown, integer) = if conditions.iter().any(angle::is_marker) {
        angle::marked(base, conditions, latex)
    } else {
        let shown = match base {
            // Alene ville likningen blitt skrevet `h == …`.
            Expr::Equation { lhs, rhs } if !latex => {
                format!("{} = {}", to_text(lhs), to_text(rhs))
            }
            other => display(other, latex),
        };
        (shown, None)
    };
    if relations.is_empty() {
        return (shown, integer);
    }
    let (when, and) =
        if latex { (r" \text{ når } ", r" \text{ og } ") } else { (" når ", " og ") };
    (format!("{shown}{when}{}", relations.join(and)), integer)
}

fn is_marked(e: &Expr) -> bool {
    parts(e).is_some_and(|(_, c)| c.iter().any(angle::is_marker))
}

/// En liste av merkede løsninger skrives «a ∨ b (k ∈ ℤ)».
fn alternatives(items: &[Expr], latex: bool) -> Option<String> {
    if !items.iter().any(is_marked) {
        return None;
    }
    let mut integer = None;
    let shown: Vec<String> = items
        .iter()
        .map(|i| match parts(i) {
            Some((base, conditions)) => {
                let (shown, k) = solution(base, conditions, latex);
                integer = integer.or(k);
                shown
            }
            None => display(i, latex),
        })
        .collect();
    let mut out = shown.join(if latex { r" \lor " } else { " ∨ " });
    if let Some(k) = integer {
        out.push_str(&angle::integer_note(k, latex));
    }
    Some(out)
}

fn plain(e: &Expr, latex: bool) -> String {
    if latex { to_latex(e) } else { to_text(e) }
}

fn display(e: &Expr, latex: bool) -> String {
    if !conditional(e) {
        return plain(e, latex);
    }
    if let Some((base, conditions)) = parts(e) {
        let (mut shown, k) = solution(base, conditions, latex);
        if let Some(k) = k {
            shown.push_str(&angle::integer_note(k, latex));
        }
        return shown;
    }
    match e {
        Expr::List(items) => alternatives(items, latex).unwrap_or_else(|| {
            let items: Vec<String> = items.iter().map(|i| display(i, latex)).collect();
            if latex {
                format!(r"\left\{{{}\right\}}", items.join(", "))
            } else {
                format!("{{{}}}", items.join(", "))
            }
        }),
        Expr::Assign { name, params: None, value } => {
            let head = plain(&Expr::symbol(name.clone()), latex);
            let marked = matches!(&**value, Expr::List(v) if v.iter().any(is_marked));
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
    display(e, false)
}

/// Som [`display_text`], i LaTeX: `x = a^{2} \text{ når } a \geq 0`.
pub fn display_latex(e: &Expr) -> String {
    display(e, true)
}
