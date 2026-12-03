//! Likninger og likningssystemer.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive};
use skolecas_expr::{BinaryOp, Constant, EmptyEnv, Expr, RelOp, UnaryOp, eval_f64};

use crate::arith;
use crate::calculus;
use crate::condition::{self, Assumptions, Sign};
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::factor;
use crate::mpoly::{self, Gens, MPoly};
use crate::node::{self, Cn, Node};
use crate::numeric::{self, Fun};
use crate::precise;
use crate::simplify::{self, sign, simplify};
use crate::verify;

const MAX_DEPTH: u32 = 12;
/// Gjeldende siffer i numeriske løsninger.
const DIGITS: u8 = 12;

/// Tallområdet løsningene søkes i.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Domain {
    #[default]
    Real,
    Complex,
}

/// Én del av en løsningsmengde. En tom liste betyr at det ikke finnes løsninger.
#[derive(Debug, Clone, PartialEq)]
pub enum Solution {
    /// Verdier for en eller flere variabler. `exact` er usann for numeriske tilnærminger.
    /// Variabler som mangler i listen kan velges fritt. `conditions` er ulikheter i parametrene
    /// (`a ≥ 0`, `g ≠ 0`) som må gjelde for at løsningen skal gjelde; vanligvis tom.
    Values { values: Vec<(String, Expr)>, exact: bool, conditions: Vec<Expr> },
    /// Et sammenhengende intervall ([`Expr::Interval`]) fra en ulikhet.
    Interval { var: String, interval: Expr },
    /// Alle reelle tall (der uttrykkene er definert).
    All { vars: Vec<String> },
}

impl Solution {
    /// Betingelsene løsningen gjelder under.
    pub fn conditions(&self) -> &[Expr] {
        match self {
            Solution::Values { conditions, .. } => conditions,
            _ => &[],
        }
    }

    /// Løsningen skrevet som likning, ulikhet eller liste av likninger. En betinget løsning
    /// skrives `Når(løsning, betingelse, …)`; se [`crate::display_text`].
    pub fn to_expr(&self) -> Expr {
        let plain = self.unconditional();
        if self.conditions().is_empty() {
            return plain;
        }
        let args = std::iter::once(plain).chain(self.conditions().iter().cloned()).collect();
        Expr::call(condition::WHEN, args)
    }

    fn unconditional(&self) -> Expr {
        match self {
            Solution::Values { values, .. } => {
                let mut list: Vec<Expr> = values
                    .iter()
                    .map(|(v, e)| Expr::equation(Expr::symbol(v.clone()), e.clone()))
                    .collect();
                if list.len() == 1 { list.remove(0) } else { Expr::List(list) }
            }
            Solution::Interval { var, interval } => interval_relation(var, interval),
            Solution::All { vars } => {
                let x = Expr::symbol(vars.first().cloned().unwrap_or_else(|| "x".into()));
                Expr::equation(x.clone(), x)
            }
        }
    }
}

fn is_infinite(e: &Expr) -> bool {
    match e {
        Expr::Constant(Constant::Infinity) => true,
        Expr::Unary { op: UnaryOp::Neg, expr } => is_infinite(expr),
        _ => false,
    }
}

fn interval_relation(var: &str, interval: &Expr) -> Expr {
    let Expr::Interval { start, end, start_closed, end_closed } = interval else {
        return interval.clone();
    };
    let x = Expr::symbol(var);
    let op = |closed: bool, less: bool| match (closed, less) {
        (true, true) => RelOp::Le,
        (false, true) => RelOp::Lt,
        (true, false) => RelOp::Ge,
        (false, false) => RelOp::Gt,
    };
    match (is_infinite(start), is_infinite(end)) {
        (true, true) => Expr::equation(x.clone(), x),
        (true, false) => Expr::relation(op(*end_closed, true), x, (**end).clone()),
        (false, true) => Expr::relation(op(*start_closed, false), x, (**start).clone()),
        (false, false) => Expr::binary(
            BinaryOp::And,
            Expr::relation(op(*start_closed, true), (**start).clone(), x.clone()),
            Expr::relation(op(*end_closed, true), x, (**end).clone()),
        ),
    }
}

/// `a + b·i` med desimaltall.
fn decimal_complex(value: &Node) -> Result<Expr> {
    let terms = match value {
        Node::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let (mut re, mut im) = (0.0, 0.0);
    for t in terms {
        let (c, rest) = node::split_coeff(&t);
        let c = c.to_f64().ok_or(CasError::CannotSolve)?;
        match rest {
            Node::Const(Cn::I) => im += c,
            r if r.is_one() => re += c,
            _ => return convert::to_expr(value),
        }
    }
    let imaginary = Expr::binary(
        BinaryOp::Mul,
        numeric::decimal_expr(im.abs(), DIGITS)?,
        Expr::Constant(Constant::I),
    );
    let real = numeric::decimal_expr(re, DIGITS)?;
    let op = if im < 0.0 { BinaryOp::Sub } else { BinaryOp::Add };
    Ok(if re == 0.0 {
        if im < 0.0 { Expr::negate(imaginary) } else { imaginary }
    } else {
        Expr::binary(op, real, imaginary)
    })
}

/// En kandidat til løsning.
#[derive(Debug, Clone)]
pub(crate) struct Root {
    pub value: Node,
    pub exact: bool,
    /// Må kontrolleres i den opprinnelige likningen (kvadrering o.l.).
    check: bool,
    /// Navnet på heltallsparameteren i periodiske løsninger.
    pub param: Option<String>,
    /// Betingelser på parametrene fra omforminger som bare gjelder for noen verdier.
    conditions: Vec<Constraint>,
    /// Mellomregninger med parametre; definisjonsmengden deres må også gjelde.
    inputs: Vec<Node>,
}

impl Root {
    pub(crate) fn exact(value: Node) -> Self {
        Root::new(value, true)
    }

    fn new(value: Node, exact: bool) -> Self {
        Root { value, exact, check: false, param: None, conditions: Vec::new(), inputs: Vec::new() }
    }

    pub(crate) fn approximate(v: f64) -> Option<Self> {
        Some(Root::new(node::num(BigRational::from_float(v)?), false))
    }

    /// Verdien med eventuell parameter satt til null.
    fn sample(&self) -> Node {
        match &self.param {
            Some(p) => self.value.subs(p, &node::n(0)),
            None => self.value.clone(),
        }
    }

    /// Medlemmene `-reach..=reach` av en periodisk familie; bare verdien selv uten parameter.
    fn samples(&self, reach: i64) -> Vec<Root> {
        let Some(p) = &self.param else { return vec![self.clone()] };
        (-reach..=reach)
            .map(|k| Root { value: self.value.subs(p, &node::n(k)), param: None, ..self.clone() })
            .collect()
    }

    /// Kommer roten fra en omforming som kan gi falske løsninger?
    pub(crate) fn needs_check(&self) -> bool {
        self.check
    }

    pub(crate) fn to_expr(&self) -> Result<Expr> {
        if !self.exact && self.value.any(&|x| *x == Node::Const(Cn::I)) {
            return decimal_complex(&self.value);
        }
        let e = convert::to_expr(&self.value)?;
        if self.exact { Ok(e) } else { numeric::approximate(&e, DIGITS) }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Roots {
    pub list: Vec<Root>,
    pub all: bool,
}

impl Roots {
    fn of(list: Vec<Root>) -> Self {
        Roots { list, all: false }
    }
}

/// Betingelser for at et uttrykk skal være definert.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Constraint {
    NonZero(Node),
    Positive(Node),
    NonNegative(Node),
}

impl Constraint {
    pub(crate) fn argument(&self) -> &Node {
        match self {
            Constraint::NonZero(n) | Constraint::Positive(n) | Constraint::NonNegative(n) => n,
        }
    }

    pub(crate) fn subs(&self, var: &str, value: &Node) -> Constraint {
        match self {
            Constraint::NonZero(n) => Constraint::NonZero(n.subs(var, value)),
            Constraint::Positive(n) => Constraint::Positive(n.subs(var, value)),
            Constraint::NonNegative(n) => Constraint::NonNegative(n.subs(var, value)),
        }
    }

    pub(crate) fn holds(&self, var: &str, root: &Root) -> bool {
        self.satisfied(&self.argument().subs(var, &root.sample()), root.exact) == Some(true)
    }

    /// Holder betingelsen når argumentet har fått verdien `g`? `exact` sier om verdiene som er
    /// satt inn er eksakte. `None` når verdien ikke kan regnes ut.
    pub(crate) fn satisfied(&self, g: &Node, exact: bool) -> Option<bool> {
        if *g == Node::Undefined {
            return Some(false);
        }
        if g.has_symbols() {
            return Some(
                !(matches!(self, Constraint::NonZero(_) | Constraint::Positive(_))
                    && simplify::is_zero(g)),
            );
        }
        if g.any(&|x| *x == Node::Const(Cn::I)) {
            // Numeriske komplekse røtter kan ikke kontrolleres eksakt.
            return Some(
                !(matches!(self, Constraint::NonZero(_)) && exact && simplify::is_zero(g)),
            );
        }
        let v = numeric::value(g)?;
        // En liten eksakt verdi er bare null når det kan bevises.
        let zero = v.abs() < 1e-9 && (!exact || simplify::is_zero(g));
        Some(match self {
            Constraint::NonZero(_) => !zero,
            Constraint::Positive(_) => v > 0.0 && !zero,
            Constraint::NonNegative(_) => v >= 0.0 || zero,
        })
    }
}

/// Finn definisjonsbetingelsene slik uttrykket er skrevet.
pub(crate) fn constraints(expr: &Expr, var: &str, out: &mut Vec<Constraint>) {
    let add = |out: &mut Vec<Constraint>, e: &Expr, make: fn(Node) -> Constraint| {
        if e.free_symbols().contains(var)
            && let Ok(n) = convert::from_expr(e)
        {
            out.push(make(n));
        }
    };
    match expr {
        Expr::Binary { op: BinaryOp::Div, rhs, .. } => add(out, rhs, Constraint::NonZero),
        Expr::Binary { op: BinaryOp::Pow, lhs, rhs } => {
            if let Ok(x) = convert::from_expr(rhs)
                && let Some(r) = x.as_num()
            {
                if r.denom().is_even() {
                    add(out, lhs, Constraint::NonNegative);
                }
                if r.is_negative() {
                    add(out, lhs, Constraint::NonZero);
                }
            } else if lhs.free_symbols().contains(var) {
                if rhs.free_symbols().contains(var) {
                    // u^v med variabel i begge er bare definert (sammenhengende) for u > 0.
                    add(out, lhs, Constraint::Positive);
                } else if rhs.free_symbols().is_empty() {
                    // Irrasjonal eksponent: x^π krever x ≥ 0.
                    add(out, lhs, Constraint::NonNegative);
                }
            }
        }
        Expr::Call { name, args } if args.iter().any(|a| a.free_symbols().contains(var)) => {
            let nodes: Result<Vec<Node>> = args.iter().map(convert::from_expr).collect();
            if let Some(found) = nodes.ok().and_then(|n| condition::function_conditions(name, &n)) {
                out.extend(found.into_iter().filter(|c| c.argument().depends_on(var)));
            }
        }
        _ => {}
    }
    for c in expr.children() {
        constraints(c, var, out);
    }
}

/// Stemmer kandidaten i likningen `f = 0`?
pub(crate) fn satisfies(f: &Node, var: &str, root: &Root) -> bool {
    let g = f.subs(var, &root.sample());
    if g == Node::Undefined {
        return false;
    }
    if g.has_symbols() || g.any(&|x| *x == Node::Const(Cn::I)) {
        return true;
    }
    vanishes(&g)
}

/// Er det konstante uttrykket null, målt mot størrelsen på leddene?
fn vanishes(g: &Node) -> bool {
    if g.is_zero() {
        return true;
    }
    let terms: Vec<&Node> = match g {
        Node::Add(t) => t.iter().collect(),
        other => vec![other],
    };
    let mut total = 0.0;
    let mut scale: f64 = 1.0;
    for t in terms {
        let Some(v) = numeric::value(t) else { return false };
        total += v;
        scale = scale.max(v.abs());
    }
    total.abs() <= 1e-6 * scale
}

/// Skriv om eksponentialuttrykk slik at like grunntall slås sammen: `4^(x+1) = 4·2^(2x)`.
pub(crate) fn prepare(f: &Node, var: &str) -> Node {
    let f = f.map(&mut |c| prepare(c, var));
    let Node::Pow(b, x) = &f else { return f };
    let Some(base) = b.as_num() else {
        return f;
    };
    if !x.depends_on(var) || !base.is_positive() {
        return f;
    }
    let (root, k) = match arith::perfect_power(base) {
        Some(p) => p,
        None if base.numer().is_one() && !base.denom().is_one() => (base.recip(), -1),
        None => (base.clone(), 1),
    };
    let (root, k) = if root.numer().is_one() && !root.denom().is_one() {
        (root.recip(), -k)
    } else {
        (root, k)
    };
    let exponent = simplify::expand(&node::mul(vec![node::n(k), (**x).clone()]))
        .unwrap_or_else(|_| (**x).clone());
    let terms = match &exponent {
        Node::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let (whole, rest): (Vec<Node>, Vec<Node>) =
        terms.into_iter().partition(|t| t.as_num().is_some_and(BigRational::is_integer));
    let base = node::num(root);
    node::mul(vec![node::pow(base.clone(), node::add(whole)), node::pow(base, node::add(rest))])
}

/// Alle løsninger av `f = 0`, uten kontroll av definisjonsmengden.
pub(crate) fn zeros(f: &Node, var: &str, domain: Domain, depth: u32) -> Result<Roots> {
    if depth > MAX_DEPTH {
        return Err(CasError::CannotSolve);
    }
    if !f.depends_on(var) {
        return Ok(Roots { list: Vec::new(), all: simplify::is_zero(f) });
    }
    let (factors, all) = factor::numerator_factors(f)?;
    if all {
        return Ok(Roots { list: Vec::new(), all: true });
    }
    let mut list = Vec::new();
    // `a(x - b) = 0` har bare løsningen `b` når `a ≠ 0`.
    let mut outside = Vec::new();
    for p in factors {
        if p.depends_on(var) {
            let r = solve_factor(&p, var, domain, depth)?;
            if r.all {
                return Ok(r);
            }
            list.extend(r.list);
        } else if p.has_symbols() {
            outside.push(Constraint::NonZero(p));
        }
    }
    for root in &mut list {
        root.conditions.extend(outside.iter().cloned());
    }
    Ok(Roots::of(list))
}

fn solve_factor(p: &Node, var: &str, domain: Domain, depth: u32) -> Result<Roots> {
    let (rat, gens) = mpoly::rational_form(p, true)?;
    let poly = rat.n;
    let active: Vec<usize> =
        poly.vars().into_iter().filter(|i| gens.list[*i].depends_on(var)).collect();
    if active.is_empty() {
        return Ok(Roots::default());
    }
    if let [v] = active.as_slice() {
        let coeffs: Vec<Node> = poly.coeffs(*v).iter().map(|c| c.to_node(&gens)).collect();
        let g = gens.list[*v].clone();
        if g == node::sym(var) {
            return Ok(Roots::of(polynomial(&coeffs, domain)?));
        }
        let mut list = Vec::new();
        for u in polynomial(&coeffs, Domain::Real)? {
            let mut r = invert(&g, &u.value, var, domain, depth + 1)?;
            for root in &mut r.list {
                if !u.exact && root.exact {
                    *root = match numeric::value(&root.sample()).and_then(Root::approximate) {
                        Some(a) => a,
                        None => continue,
                    };
                }
            }
            if r.all {
                return Ok(r);
            }
            list.extend(r.list);
        }
        return Ok(Roots::of(list));
    }
    if let Some(r) = radical(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = absolute(p, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = logarithms(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = sine_cosine(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = pythagorean(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = exponentials(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    Err(CasError::CannotSolve)
}

fn marked(mut r: Roots) -> Roots {
    for root in &mut r.list {
        root.check = true;
    }
    r
}

/// Krev `g ≥ 0` i hver rot, der `g` kan inneholde den ukjente.
fn require_at_roots(r: &mut Roots, g: &Node, var: &str) {
    for root in &mut r.list {
        root.conditions.push(Constraint::NonNegative(g.subs(var, &root.value)));
    }
}

/// Isoler en rot og opphøy begge sider.
fn radical(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    for &v in active {
        let Node::Pow(w, x) = &gens.list[v] else { continue };
        let Some(q) = x.as_num().filter(|r| r.numer().is_one()).and_then(|r| r.denom().to_u32())
        else {
            continue;
        };
        if q < 2 {
            continue;
        }
        let c = poly.coeffs(v);
        // Roten er ikke negativ, så den andre siden kan heller ikke være det (partallsrøtter).
        let mut side = None;
        let equation = if q == 2 {
            // p = A·√w + B  ⇒  A²·w = B²
            let mut a = Vec::new();
            let mut b = Vec::new();
            for (k, coefficient) in c.iter().enumerate() {
                let term = node::mul(vec![
                    coefficient.to_node(gens),
                    node::pow((**w).clone(), node::n((k / 2) as i64)),
                ]);
                if k % 2 == 0 { b.push(term) } else { a.push(term) }
            }
            let (a_sum, b_sum) = (node::add(a.clone()), node::add(b.clone()));
            side = Some(node::neg(node::mul(vec![a_sum, b_sum])));
            node::sub(
                node::mul(vec![node::pow(node::add(a), node::n(2)), (**w).clone()]),
                node::pow(node::add(b), node::n(2)),
            )
        } else if c.len() == 2 {
            if q % 2 == 0 {
                side = Some(node::neg(node::mul(vec![c[0].to_node(gens), c[1].to_node(gens)])));
            }
            let k = node::n(i64::from(q));
            node::sub(
                node::mul(vec![node::pow(c[1].to_node(gens), k.clone()), (**w).clone()]),
                node::pow(node::neg(c[0].to_node(gens)), k),
            )
        } else {
            continue;
        };
        let equation = simplify::expand(&equation)?;
        let mut roots = marked(zeros(&equation, var, domain, depth + 1)?);
        if let Some(side) = side {
            require_at_roots(&mut roots, &side, var);
        }
        return Ok(Some(roots));
    }
    Ok(None)
}

fn absolute(
    p: &Node,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    for &v in active {
        let g = &gens.list[v];
        let Node::Func(name, args) = g else { continue };
        if name != "abs" || args.len() != 1 {
            continue;
        }
        let mut list = Vec::new();
        for w in [args[0].clone(), node::neg(args[0].clone())] {
            let replaced = p.replace(g, &w);
            let r = zeros(&replaced, var, domain, depth + 1)?;
            if r.all {
                return unsupported("Likningen har uendelig mange løsninger.").map(Some);
            }
            let mut r = marked(r);
            // |u| = w gjelder bare der w ≥ 0.
            require_at_roots(&mut r, &w, var);
            list.extend(r.list);
        }
        return Ok(Some(Roots::of(list)));
    }
    Ok(None)
}

/// `Σ kᵢ·ln(uᵢ) + c = 0` blir `Π uᵢ^kᵢ = e^(-c)`.
fn logarithms(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    let mut base: Option<Node> = None;
    for &v in active {
        let found = match &gens.list[v] {
            Node::Func(n, a) if n == "ln" && a.len() == 1 => node::e(),
            Node::Func(n, a) if n == "lg" && a.len() == 1 => node::n(10),
            _ => return Ok(None),
        };
        if base.as_ref().is_some_and(|b| *b != found) {
            return Ok(None);
        }
        base = Some(found);
    }
    let Some(base) = base else { return Ok(None) };
    let mut coefficients = Vec::new();
    let mut constant = poly.clone();
    for &v in active {
        let c = poly.coeffs(v);
        let Some(k) = (c.len() == 2).then(|| c[1].as_constant()).flatten() else {
            return Ok(None);
        };
        constant = constant.sub(&c[1].mul(&MPoly::var(v, 1))?);
        coefficients.push((v, k));
    }
    let scale = coefficients.iter().fold(BigInt::one(), |l, (_, k)| l.lcm(k.denom()));
    let scale = BigRational::from_integer(scale);
    let mut left = Vec::new();
    for (v, k) in &coefficients {
        let Node::Func(_, args) = &gens.list[*v] else { return Ok(None) };
        left.push(node::pow(args[0].clone(), node::num(k * &scale)));
    }
    let right = node::pow(base, node::mul(vec![node::num(-scale), constant.to_node(gens)]));
    let equation = node::sub(node::mul(left), right);
    Ok(Some(marked(zeros(&equation, var, domain, depth + 1)?)))
}

/// `a·sin u + b·cos u = c` blir `tan u = -b/a` når `c = 0`, ellers `sin(u + φ) = c/√(a² + b²)`.
fn sine_cosine(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    let [i, j] = active else { return Ok(None) };
    let find = |name: &str| {
        [*i, *j].into_iter().find_map(|v| match &gens.list[v] {
            Node::Func(n, a) if n == name && a.len() == 1 => Some((v, a[0].clone())),
            _ => None,
        })
    };
    let (Some((s, u)), Some((c, w))) = (find("sin"), find("cos")) else { return Ok(None) };
    if u != w || poly.degree(s) != 1 || poly.degree(c) != 1 {
        return Ok(None);
    }
    let split = poly.coeffs(s);
    if split[1].degree(c) != 0 {
        return Ok(None);
    }
    let rest = split[0].coeffs(c);
    let a = split[1].to_node(gens);
    let b = rest[1].to_node(gens);
    let d = rest[0].to_node(gens);
    if [&a, &b, &d].iter().any(|k| k.depends_on(var)) {
        return Ok(None);
    }
    if simplify::is_zero(&d) {
        let ratio = simplify(&node::neg(node::div(b, a)))?;
        let tan = Node::Func("tan".into(), vec![u]);
        return Ok(Some(invert(&tan, &ratio, var, domain, depth + 1)?));
    }
    let Some(direction) = sign(&a).filter(|s| *s != 0) else { return Ok(None) };
    if b.has_symbols() || d.has_symbols() {
        return Ok(None);
    }
    let turn = node::n(i64::from(direction));
    let a = simplify(&node::mul(vec![turn.clone(), a]))?;
    let b = simplify(&node::mul(vec![turn.clone(), b]))?;
    let d = node::mul(vec![turn, d]);
    let radius = node::sqrt(simplify(&simplify::expand(&node::add(vec![
        node::pow(a.clone(), node::n(2)),
        node::pow(b.clone(), node::n(2)),
    ]))?)?);
    let target = simplify(&node::neg(node::div(d, radius)))?;
    let phase = node::func1("atan", simplify(&node::div(b, a))?);
    let sine = Node::Func("sin".into(), vec![node::add(vec![u, phase])]);
    Ok(Some(invert(&sine, &target, var, domain, depth + 1)?))
}

/// Når `sin u` bare forekommer i partallspotenser, kan `sin² u` byttes med `1 − cos² u`
/// (og omvendt), så likningen blir et polynom i én funksjon.
fn pythagorean(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    let [i, j] = active else { return Ok(None) };
    for (even, other) in [(*i, *j), (*j, *i)] {
        let (Node::Func(a, u), Node::Func(b, w)) = (&gens.list[even], &gens.list[other]) else {
            return Ok(None);
        };
        let pair = matches!((a.as_str(), b.as_str()), ("sin", "cos") | ("cos", "sin"));
        if !pair || u != w {
            return Ok(None);
        }
        let coefficients = poly.coeffs(even);
        if coefficients.iter().skip(1).step_by(2).any(|c| !c.is_zero()) {
            continue;
        }
        let square = node::sub(node::n(1), node::pow(gens.list[other].clone(), node::n(2)));
        let terms = coefficients
            .iter()
            .step_by(2)
            .enumerate()
            .map(|(k, c)| {
                node::mul(vec![c.to_node(gens), node::pow(square.clone(), node::n(k as i64))])
            })
            .collect();
        let rewritten = simplify::expand(&node::add(terms))?;
        return Ok(Some(zeros(&rewritten, var, domain, depth + 1)?));
    }
    Ok(None)
}

/// Skriv `sin 2u` og `cos 2u` med enkle vinkler når `u` også forekommer.
fn double_angles(f: &Node) -> Node {
    fn angles(f: &Node, out: &mut Vec<(String, Node)>) {
        if let Node::Func(name, args) = f
            && matches!(name.as_str(), "sin" | "cos")
            && args.len() == 1
        {
            out.push((name.clone(), args[0].clone()));
        }
        for c in f.children() {
            angles(c, out);
        }
    }
    let mut list = Vec::new();
    angles(f, &mut list);
    let mut out = f.clone();
    for (name, v) in &list {
        let half = list.iter().find(|(_, w)| {
            let twice = node::mul(vec![node::n(2), w.clone()]);
            v.has_symbols() && simplify::is_zero(&node::sub(v.clone(), twice))
        });
        let Some((_, w)) = half else { continue };
        let has = |n: &str| list.iter().any(|(m, a)| m == n && a == w);
        let sine = || node::func1("sin", w.clone());
        let cosine = || node::func1("cos", w.clone());
        let square = |g: Node, k: i64| node::mul(vec![node::n(k), node::pow(g, node::n(2))]);
        let value = if name == "sin" {
            node::mul(vec![node::n(2), sine(), cosine()])
        } else if has("cos") {
            node::add(vec![square(cosine(), 2), node::n(-1)])
        } else {
            node::add(vec![node::n(1), square(sine(), -2)])
        };
        out = out.replace(&Node::Func(name.clone(), vec![v.clone()]), &value);
    }
    out
}

/// To ledd med eksponentialfunksjoner: ta logaritmen av begge sider.
fn exponentials(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    let exponential = |v: usize| {
        matches!(&gens.list[v], Node::Pow(b, _)
            if !b.depends_on(var) && sign(b).is_none_or(|s| s > 0))
    };
    if poly.0.len() != 2 || !active.iter().all(|v| exponential(*v)) {
        return Ok(None);
    }
    let mut sides = Vec::new();
    for (m, c) in &poly.0 {
        let mut coefficient = vec![node::num(c.clone())];
        let mut log = Vec::new();
        for (i, k) in m.iter().enumerate().filter(|(_, k)| **k > 0) {
            let k = node::n(i64::from(*k));
            match &gens.list[i] {
                Node::Pow(b, x) if active.contains(&i) => {
                    log.push(node::mul(vec![k, (**x).clone(), node::ln((**b).clone())]));
                }
                g => coefficient.push(node::pow(g.clone(), k)),
            }
        }
        sides.push((node::mul(coefficient), node::add(log)));
    }
    let ratio = node::neg(node::div(sides[1].0.clone(), sides[0].0.clone()));
    let ratio = simplify(&ratio)?;
    match sign(&ratio) {
        Some(1) => {}
        Some(_) => return Ok(Some(Roots::default())),
        None => return Ok(None),
    }
    let equation = node::add(vec![
        sides[0].1.clone(),
        node::neg(sides[1].1.clone()),
        node::neg(node::ln(ratio)),
    ]);
    Ok(Some(zeros(&simplify::expand(&equation)?, var, domain, depth + 1)?))
}

/// `log_b(c)` når `c` er et produkt av brøktall og røtter med rasjonal logaritme.
fn exact_log(base: &BigRational, c: &Node) -> Option<BigRational> {
    match c {
        Node::Num(r) => arith::exact_log(base, r),
        Node::Pow(b, x) => Some(arith::exact_log(base, b.as_num()?)? * x.as_num()?),
        Node::Mul(f) => f.iter().try_fold(BigRational::from_integer(0.into()), |sum, g| {
            Some(sum + exact_log(base, g)?)
        }),
        _ => None,
    }
}

/// Løs `g(x) = c`.
fn invert(g: &Node, c: &Node, var: &str, domain: Domain, depth: u32) -> Result<Roots> {
    if c.any(&|x| *x == Node::Const(Cn::I)) {
        return Err(CasError::CannotSolve);
    }
    let s = sign(c);
    let solve = |u: &Node, target: Node| -> Result<Roots> {
        let equation = node::sub(u.clone(), target);
        if equation == Node::Undefined {
            return Ok(Roots::default());
        }
        zeros(&equation, var, domain, depth + 1)
    };
    // Når fortegnet til en parameter avgjør om det finnes løsninger, må svaret etterprøves.
    let unknown_sign = s.is_none() && !node::is_nonneg(c);
    let mut required = Vec::new();
    let mut roots = match g {
        Node::Pow(b, x) if !b.depends_on(var) => {
            // a^x med a ≤ 0 er ikke en reell eksponentialfunksjon.
            if sign(b).is_some_and(|s| s <= 0) {
                return Err(CasError::CannotSolve);
            }
            if s.is_some_and(|s| s <= 0) && node::is_positive(b) {
                return Ok(Roots::default());
            }
            if s.is_none() && !node::is_positive(c) {
                required.push(Constraint::Positive(c.clone()));
            }
            let target = if **b == node::e() {
                node::ln(c.clone())
            } else {
                match b.as_num().and_then(|b| exact_log(b, c)) {
                    Some(r) => node::num(r),
                    None => node::div(node::ln(c.clone()), node::ln((**b).clone())),
                }
            };
            solve(x, target)
        }
        // `w^n = c` med bokstaver i eksponenten forutsetter positivt grunntall: `w = c^(1/n)`.
        Node::Pow(w, x) if x.as_num().is_none() && !x.depends_on(var) => {
            // For `c ≤ 0` finnes det ingen positiv løsning, men for noen eksponenter en negativ
            // (eller null). Et tomt svar ville vært galt for dem.
            if s.is_some_and(|s| s <= 0) {
                return unsupported(NO_POSITIVE_BASE);
            }
            if s.is_none() && !node::is_positive(c) {
                required.push(Constraint::Positive(c.clone()));
            }
            if !condition::nonzero(x, &Assumptions::default()) {
                required.push(Constraint::NonZero((**x).clone()));
            }
            let power = node::pow(c.clone(), node::pow((**x).clone(), node::n(-1)));
            Ok(marked(solve(w, simplify(&power)?)?))
        }
        Node::Pow(w, x) => {
            let Some(r) = x.as_num().filter(|r| r.numer().is_one()) else {
                return Err(CasError::CannotSolve);
            };
            if r.denom().is_even() && s == Some(-1) {
                return Ok(Roots::default());
            }
            let even = r.denom().is_even();
            let power = node::pow(c.clone(), node::num(r.recip()));
            let roots = solve(w, simplify::expand(&power)?)?;
            if even && unknown_sign {
                required.push(Constraint::NonNegative(c.clone()));
                Ok(marked(roots))
            } else {
                Ok(roots)
            }
        }
        Node::Func(name, args) => match (name.as_str(), args.as_slice()) {
            ("ln", [w]) => solve(w, node::pow(node::e(), c.clone())),
            ("lg", [w]) => solve(w, node::pow(node::n(10), c.clone())),
            ("log", [b, w]) if !b.depends_on(var) => solve(w, node::pow(b.clone(), c.clone())),
            ("log", [b, w]) if !w.depends_on(var) && s != Some(0) => {
                solve(b, node::pow(w.clone(), node::pow(c.clone(), node::n(-1))))
            }
            ("abs", [w]) => {
                if s == Some(-1) {
                    return Ok(Roots::default());
                }
                let mut r = solve(w, c.clone())?;
                if s != Some(0) {
                    r.list.extend(solve(w, node::neg(c.clone()))?.list);
                }
                if unknown_sign {
                    required.push(Constraint::NonNegative(c.clone()));
                    Ok(marked(r))
                } else {
                    Ok(r)
                }
            }
            ("cot", [w]) if s == Some(0) => solve(&node::func1("cos", w.clone()), node::n(0)),
            ("cot", [w]) if s.is_some() => {
                solve(&node::func1("tan", w.clone()), node::pow(c.clone(), node::n(-1)))
            }
            ("sin" | "cos" | "tan", [w]) => {
                if name != "tan"
                    && !c.has_symbols()
                    && numeric::value(c).is_some_and(|v| v.abs() > 1.0 + 1e-12)
                {
                    return Ok(Roots::default());
                }
                periodic(name, w, c, var, domain, depth)
            }
            ("asin" | "acos" | "atan", [w]) => {
                let inverse = match name.as_str() {
                    "asin" => "sin",
                    "acos" => "cos",
                    _ => "tan",
                };
                if c.has_symbols() {
                    required.extend(angle_range(name, c));
                }
                Ok(marked(solve(w, node::func1(inverse, c.clone()))?))
            }
            _ => Err(CasError::CannotSolve),
        },
        _ => Err(CasError::CannotSolve),
    }?;
    for root in &mut roots.list {
        root.conditions.extend(required.iter().cloned());
        if c.has_symbols() {
            root.inputs.push(c.clone());
        }
    }
    Ok(roots)
}

/// Verdimengden til `asin`, `acos` og `atan`.
fn angle_range(name: &str, c: &Node) -> [Constraint; 2] {
    let half = node::mul(vec![node::ratio(1, 2), node::pi()]);
    let above = |low: Node| node::sub(c.clone(), low);
    let below = |high: Node| node::sub(high, c.clone());
    match name {
        "asin" => [
            Constraint::NonNegative(above(node::neg(half.clone()))),
            Constraint::NonNegative(below(half)),
        ],
        "acos" => [Constraint::NonNegative(c.clone()), Constraint::NonNegative(below(node::pi()))],
        _ => [
            Constraint::Positive(above(node::neg(half.clone()))),
            Constraint::Positive(below(half)),
        ],
    }
}

/// Internt navn på heltallsparameteren mens likningen løses.
const PARAMETER: &str = "\u{4}n";

/// Navnene heltallsparameteren kan få, i prioritert rekkefølge.
pub(crate) const PARAMETER_NAMES: [&str; 8] = ["n", "k", "m", "j", "h", "p", "q", "r"];

/// Gi heltallsparameteren et navn som ikke står i likningen.
fn name_parameter(roots: &mut Roots, taken: &BTreeSet<String>) {
    let free = PARAMETER_NAMES.iter().map(|n| (*n).to_owned());
    let numbered = (1..).map(|i| format!("n_{i}"));
    let Some(name) = free.chain(numbered).find(|n| !taken.contains(n)) else { return };
    for root in &mut roots.list {
        if root.param.as_deref() == Some(PARAMETER) {
            let to = node::sym(&name);
            root.value = root.value.subs(PARAMETER, &to);
            for c in &mut root.conditions {
                *c = c.subs(PARAMETER, &to);
            }
            for input in &mut root.inputs {
                *input = input.subs(PARAMETER, &to);
            }
            root.param = Some(name.clone());
        }
    }
}

/// Generell løsning av en trigonometrisk grunnlikning, med en heltallsparameter.
fn periodic(
    name: &str,
    w: &Node,
    c: &Node,
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Roots> {
    // Et internt navn her; [`name_parameter`] velger et ledig navn når hele likningen er kjent.
    let param = PARAMETER;
    let n = node::sym(param);
    let turn = node::mul(vec![node::n(2), node::pi(), n.clone()]);
    let half = node::mul(vec![node::pi(), n]);
    let special = c.as_num().filter(|r| r.is_integer()).and_then(|r| r.numer().to_i64());
    let angles: Vec<Node> = match (name, special) {
        ("tan", _) => vec![node::add(vec![node::func1("atan", c.clone()), half])],
        ("sin", Some(0)) => vec![half],
        ("cos", Some(0)) => {
            vec![node::add(vec![node::mul(vec![node::ratio(1, 2), node::pi()]), half])]
        }
        ("sin", Some(1 | -1)) => vec![node::add(vec![node::func1("asin", c.clone()), turn])],
        ("cos", Some(1 | -1)) => vec![node::add(vec![node::func1("acos", c.clone()), turn])],
        ("sin", _) => {
            let a = node::func1("asin", c.clone());
            vec![
                node::add(vec![a.clone(), turn.clone()]),
                node::add(vec![node::pi(), node::neg(a), turn]),
            ]
        }
        _ => {
            let a = node::func1("acos", c.clone());
            vec![node::add(vec![a.clone(), turn.clone()]), node::add(vec![node::neg(a), turn])]
        }
    };
    let mut list = Vec::new();
    for angle in angles {
        let r = zeros(&node::sub(w.clone(), angle), var, domain, depth + 1)?;
        for mut root in r.list {
            if root.param.is_some() {
                return Err(CasError::CannotSolve);
            }
            if root.value.depends_on(param) {
                root.param = Some(param.to_owned());
            }
            list.push(root);
        }
    }
    Ok(Roots::of(list))
}

fn tidy(value: Node) -> Result<Node> {
    simplify(&value)
}

/// Røttene til et polynom med koeffisienter (fra grad 0) som ikke inneholder den ukjente.
fn polynomial(coeffs: &[Node], domain: Domain) -> Result<Vec<Root>> {
    let mut c = coeffs.to_vec();
    while c.last().is_some_and(simplify::is_zero) {
        c.pop();
    }
    if c.len() < 2 {
        return Ok(Vec::new());
    }
    if c[0].is_zero() {
        let mut out = vec![Root::exact(node::n(0))];
        out.extend(polynomial(&c[1..], domain)?);
        return Ok(out);
    }
    let degree = c.len() - 1;
    if degree == 1 {
        return Ok(vec![Root::exact(tidy(node::neg(node::div(c[0].clone(), c[1].clone())))?)]);
    }
    if degree == 2 && !(domain == Domain::Real && c[1].is_zero() && c.iter().any(Node::has_symbols))
    {
        return quadratic(&c[2], &c[1], &c[0], domain);
    }
    let step = c.iter().enumerate().filter(|(_, k)| !k.is_zero()).fold(0, |g, (i, _)| g.gcd(&i));
    if step == degree && domain == Domain::Real {
        let value = tidy(node::neg(node::div(c[0].clone(), c[degree].clone())))?;
        let root = node::pow(value.clone(), node::ratio(1, degree as i64));
        if degree % 2 == 1 {
            return Ok(vec![Root::exact(root)]);
        }
        match sign(&value) {
            Some(-1) => return Ok(Vec::new()),
            _ => return Ok(vec![Root::exact(node::neg(root.clone())), Root::exact(root)]),
        }
    }
    if step > 1 && step < degree && domain == Domain::Real {
        let reduced: Vec<Node> = c.iter().step_by(step).cloned().collect();
        let mut out = Vec::new();
        for u in polynomial(&reduced, domain)? {
            if !u.exact {
                return numeric_polynomial(&c, domain);
            }
            let root = node::pow(u.value.clone(), node::ratio(1, step as i64));
            if step % 2 == 1 {
                out.push(Root::exact(root));
            } else if sign(&u.value) != Some(-1) {
                out.push(Root::exact(node::neg(root.clone())));
                out.push(Root::exact(root));
            }
        }
        return Ok(out);
    }
    numeric_polynomial(&c, domain)
}

fn numeric_polynomial(c: &[Node], domain: Domain) -> Result<Vec<Root>> {
    if c.iter().any(Node::has_symbols) {
        return Err(CasError::CannotSolve);
    }
    // Eksakte koeffisienter, for irrasjonale tall med svært høy presisjon.
    let exact: Option<Vec<BigRational>> = c.iter().map(precise::evaluate).collect();
    let values: Option<Vec<f64>> = c.iter().map(numeric::value).collect();
    let (Some(exact), Some(values)) = (exact, values) else { return Err(CasError::CannotSolve) };
    if domain == Domain::Real {
        let roots = verify::real_roots(&exact, &values).ok_or(CasError::CannotSolve)?;
        return Ok(roots.into_iter().filter_map(Root::approximate).collect());
    }
    let found = numeric::complex_roots(&values);
    if !verify::complex_roots_hold(&exact, &found) {
        return Err(CasError::CannotSolve);
    }
    let clean = |v: f64| if v.abs() < 1e-10 { 0.0 } else { numeric::round_significant(v, DIGITS) };
    Ok(found
        .into_iter()
        .filter_map(|(re, im)| {
            let re = BigRational::from_float(clean(re))?;
            let im = BigRational::from_float(clean(im))?;
            let value =
                node::add(vec![node::num(re), node::mul(vec![node::num(im), Node::Const(Cn::I)])]);
            Some(Root::new(value, false))
        })
        .collect())
}

fn quadratic(a: &Node, b: &Node, c: &Node, domain: Domain) -> Result<Vec<Root>> {
    let disc = node::sub(
        node::pow(b.clone(), node::n(2)),
        node::mul(vec![node::n(4), a.clone(), c.clone()]),
    );
    let disc = simplify(&simplify::expand(&disc)?)?;
    let denominator = node::mul(vec![node::n(2), a.clone()]);
    let s = sign(&disc);
    if s == Some(0) {
        return Ok(vec![Root::exact(tidy(node::div(node::neg(b.clone()), denominator))?)]);
    }
    if s == Some(-1) && domain == Domain::Real {
        return Ok(Vec::new());
    }
    let root = if s == Some(-1) && disc.as_num().is_none() {
        node::mul(vec![Node::Const(Cn::I), node::sqrt(node::neg(disc))])
    } else {
        node::sqrt(disc)
    };
    [node::neg(root.clone()), root]
        .into_iter()
        .map(|r| {
            let value = node::div(node::add(vec![node::neg(b.clone()), r]), denominator.clone());
            Ok(Root::exact(tidy(value)?))
        })
        .collect()
}

fn sort_roots(list: &mut Vec<Root>) {
    let key = |r: &Root| numeric::value(&r.sample()).unwrap_or(f64::INFINITY);
    let plain = |r: &Root| r.param.is_none().then_some(&r.value).cloned();
    list.sort_by(|a, b| compare_values((plain(a).as_ref(), key(a)), (plain(b).as_ref(), key(b))));
    let mut out: Vec<Root> = Vec::new();
    for r in list.drain(..) {
        let k = key(&r);
        let same = |o: &Root| {
            o.value == r.value
                || (o.param.is_none()
                    && r.param.is_none()
                    && k.is_finite()
                    && same_value((&o.value, key(o), o.exact), (&r.value, k, r.exact)))
        };
        let within = |a: &Root, b: &Root| a.conditions.iter().all(|c| b.conditions.contains(c));
        // Av to like verdier beholdes den med færrest betingelser; ulike betingelser beholdes.
        if out.iter().any(|o| same(o) && within(o, &r)) {
            continue;
        }
        match out.iter().position(|o| same(o) && within(&r, o)) {
            Some(i) => out[i] = r,
            None => out.push(r),
        }
    }
    *list = out;
}

/// Rekkefølgen på tallinja. Flyttall skiller ikke alltid to eksakte tall som ligger tett, så da
/// avgjør fortegnet til differansen.
pub(crate) fn compare_values(a: (Option<&Node>, f64), b: (Option<&Node>, f64)) -> Ordering {
    let rough = a.1.total_cmp(&b.1);
    let (Some(p), Some(q)) = (a.0, b.0) else { return rough };
    if p == q || (a.1 - b.1).abs() > 1e-10 * a.1.abs().max(1.0) {
        return rough;
    }
    match sign(&node::sub(p.clone(), q.clone())) {
        Some(s) => s.cmp(&0),
        None => rough,
    }
}

/// Er to endelige verdier samme tall? To eksakte verdier slås bare sammen når forenklingen eller
/// utregning med høy presisjon viser at de er like; toleransen gjelder tilnærminger.
pub(crate) fn same_value(a: (&Node, f64, bool), b: (&Node, f64, bool)) -> bool {
    let ((p, x, p_exact), (q, y, q_exact)) = (a, b);
    if p == q {
        return true;
    }
    if (x - y).abs() > 1e-10 * x.abs().max(1.0) {
        return false;
    }
    if !(p_exact && q_exact) {
        return true;
    }
    let difference = node::sub(p.clone(), q.clone());
    if simplify::is_zero(&difference) {
        return true;
    }
    if simplify::simplify(&difference).is_ok_and(|d| d.as_num().is_some()) {
        return false;
    }
    match (precise::evaluate(p), precise::evaluate(q)) {
        (Some(a), Some(b)) => {
            let scale = a.abs().max(BigRational::one());
            (a - b).abs() <= scale / BigRational::from_integer(BigInt::one() << 300)
        }
        // Logaritmer og vinkler: bare verdier flyttall ikke kan skille, regnes som samme tall.
        _ => (x - y).abs() <= 4.0 * f64::EPSILON * x.abs(),
    }
}

/// Poler og kanter av definisjonsmengden: nullpunktene til betingelsene.
pub(crate) fn boundaries(conditions: &[Constraint], var: &str) -> Vec<f64> {
    let mut out = Vec::new();
    for c in conditions {
        if crate::budget::exhausted() {
            break;
        }
        if let Ok(fun) = Fun::new(c.argument(), var) {
            out.extend(numeric::roots_global(&|x| fun.at(x)));
        }
    }
    out
}

/// Røtter akkurat på kanten av definisjonsmengden (`√x − x` i 0) gir ikke fortegnsskifte og
/// treffes bare tilfeldig av prøvepunktene.
pub(crate) fn add_edge_roots(
    found: &mut Vec<f64>,
    f: &dyn Fn(f64) -> f64,
    conditions: &[Constraint],
    var: &str,
    (low, high): (f64, f64),
) {
    for x in boundaries(conditions, var) {
        let near = |r: &f64| (r - x).abs() <= 1e-6 * x.abs().max(1.0);
        if x >= low && x <= high && f(x).abs() <= 1e-12 && !found.iter().any(near) {
            found.push(x);
        }
    }
    found.sort_by(f64::total_cmp);
}

/// Søk etter løsninger numerisk når de symbolske metodene ikke strekker til.
///
/// Søket gir bare svar det kan stå for: finner det ingenting, flere røtter enn grensen, eller
/// tegn til røtter utenfor søkeområdet, meldes likningen som uløst.
fn search(f: &Node, var: &str, conditions: &[Constraint]) -> Result<Roots> {
    // Trappefunksjoner har hele intervaller av løsninger, som et søk ikke finner.
    if numeric::has_steps(f) || wild_oscillation(f, var) || f.symbols().iter().any(|s| s != var) {
        return Err(CasError::CannotSolve);
    }
    let fun = Fun::new(f, var).map_err(|_| CasError::CannotSolve)?;
    let at = |x: f64| fun.at(x);
    let (found, truncated) = numeric::roots_global_around(&at, &boundaries(conditions, var));
    if truncated {
        return unsupported(
            "Likningen har svært mange (kanskje uendelig mange) løsninger. \
             Bruk NLøs med et intervall.",
        );
    }
    let (Some(first), Some(last)) = (found.first(), found.last()) else {
        return Err(CasError::CannotSolve);
    };
    // Med trigonometriske ledd og røtter langt ute fortsetter det som regel i det uendelige,
    // og der er prøvepunktene for spredte.
    if numeric::has_trig(f, var) && first.abs().max(last.abs()) > 40.0 {
        return Err(CasError::CannotSolve);
    }
    if numeric::changes_far_out(&at, *first, -1.0) || numeric::changes_far_out(&at, *last, 1.0) {
        return Err(CasError::CannotSolve);
    }
    Ok(Roots::of(found.into_iter().filter_map(Root::approximate).collect()))
}

/// Er alle forekomster av `var` inne i trigonometriske funksjoner med lineært argument?
fn periodic_in(f: &Node, var: &str) -> bool {
    match f {
        Node::Sym(s) => s != var,
        Node::Func(name, args)
            if matches!(name.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc")
                && args.len() == 1 =>
        {
            calculus::differentiate(&args[0], var)
                .and_then(|d| simplify(&d))
                .is_ok_and(|d| !d.depends_on(var))
        }
        _ => f.children().iter().all(|c| periodic_in(c, var)),
    }
}

/// Trigonometriske funksjoner med ikke-lineært argument kan svinge vilkårlig tett.
fn wild_oscillation(f: &Node, var: &str) -> bool {
    f.any(&|x| {
        matches!(x, Node::Func(name, _)
            if matches!(name.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc"))
            && x.depends_on(var)
            && !periodic_in(x, var)
    })
}

/// Alt som skal til for å etterprøve en kandidat.
struct Test<'a> {
    conditions: &'a [Constraint],
    /// Betingelser som bare gjelder parametrene, f.eks. `a > 0` fra `ln(a)`.
    guards: &'a [Constraint],
    f: &'a Node,
    var: &'a str,
}

const PARAMETER_VALUES: [f64; 14] =
    [-11.3, -3.7, -1.9, -0.8, -0.3, -0.05, 0.07, 0.4, 0.9, 1.6, 2.8, 5.5, 13.0, 40.0];

impl Test<'_> {
    fn passes(&self, root: &Root) -> bool {
        self.conditions.iter().all(|c| c.holds(self.var, root))
            && (!root.check || satisfies(self.f, self.var, root))
    }

    /// `None` når svaret avhenger av verdien til en parameter.
    fn verdict(&self, root: &Root) -> Option<bool> {
        let mut parameters = self.f.symbols();
        parameters.extend(root.sample().symbols());
        parameters.remove(self.var);
        if parameters.is_empty() || (self.conditions.is_empty() && !root.check) {
            return Some(self.passes(root));
        }
        if !self.passes(root) {
            return Some(false);
        }
        let (mut yes, mut no) = (false, false);
        for round in 0..PARAMETER_VALUES.len() * 2 {
            let mut f = self.f.clone();
            let mut value = root.sample();
            let mut conditions = self.conditions.to_vec();
            let mut guards = self.guards.to_vec();
            for (k, p) in parameters.iter().enumerate() {
                let i = (round * (2 * k + 1) + 5 * k + round / PARAMETER_VALUES.len())
                    % PARAMETER_VALUES.len();
                let v = node::num(BigRational::from_float(PARAMETER_VALUES[i])?);
                f = f.subs(p, &v);
                value = value.subs(p, &v);
                for c in conditions.iter_mut().chain(guards.iter_mut()) {
                    *c = c.subs(p, &v);
                }
            }
            let sampled = Root { value, param: None, ..root.clone() };
            if numeric::value(&sampled.value).is_none()
                || !guards.iter().all(|c| c.holds(self.var, &sampled))
            {
                continue;
            }
            let test = Test { conditions: &conditions, guards: &[], f: &f, var: self.var };
            if test.passes(&sampled) { yes = true } else { no = true }
        }
        match (yes, no) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }
}

/// Behold kandidatene som ligger i definisjonsmengden og oppfyller likningen. Gir `None` når
/// det ikke kan avgjøres, f.eks. når bare noen medlemmer av en periodisk familie gjør det.
fn admissible(list: Vec<Root>, test: &Test<'_>) -> Option<Vec<Root>> {
    let mut out = Vec::new();
    for root in list {
        if root.value == Node::Undefined {
            continue;
        }
        if root.param.is_some() {
            let must_check: Vec<&Node> = test
                .conditions
                .iter()
                .map(Constraint::argument)
                .chain(root.check.then_some(test.f))
                .collect();
            // Et endelig utvalg av familien sier bare noe når betingelsene er periodiske.
            if !must_check.iter().all(|g| periodic_in(g, test.var)) {
                return None;
            }
        }
        let wide = root.param.is_some() && (root.check || !test.conditions.is_empty());
        let results: Vec<bool> = root
            .samples(if wide { 60 } else { 2 })
            .iter()
            .map(|r| test.verdict(r))
            .collect::<Option<_>>()?;
        if results.iter().all(|ok| *ok) {
            out.push(root);
        } else if results.iter().any(|ok| *ok) {
            return None;
        }
    }
    Some(out)
}

/// Har inndata konstante deler uten reell verdi, som `√(ln ½)`? Forenklingen kan ellers
/// regne seg tilbake til reelle tall og skjule det.
pub(crate) fn has_unreal_constant(expr: &Expr) -> bool {
    let constant = !matches!(expr, Expr::Equation { .. } | Expr::Relation { .. } | Expr::List(_))
        && expr.free_symbols().is_empty();
    if constant && eval_f64(expr, &EmptyEnv).is_ok_and(f64::is_nan) {
        return true;
    }
    expr.children().iter().any(|c| has_unreal_constant(c))
}

/// Er `var` bare brukt i summer, produkter og heltallspotenser?
fn rational_in(f: &Node, var: &str) -> bool {
    match f {
        _ if !f.depends_on(var) => true,
        Node::Sym(_) => true,
        Node::Add(a) | Node::Mul(a) => a.iter().all(|c| rational_in(c, var)),
        Node::Pow(b, e) => e.as_num().is_some_and(BigRational::is_integer) && rational_in(b, var),
        _ => false,
    }
}

/// Har uttrykket en verdi som ikke er et reelt tall?
pub(crate) fn is_unreal(value: &Node) -> bool {
    if value.any(&|x| *x == Node::Const(Cn::I)) {
        return true;
    }
    !value.has_symbols() && numeric::raw_value(value).is_some_and(f64::is_nan)
}

fn complex_input<T>() -> Result<T> {
    unsupported("Uttrykket inneholder tall som ikke er reelle. Bruk KLøs.")
}

/// En potens med bokstaver i eksponenten forutsetter positivt grunntall, også når den ukjente
/// står der: `x^n = a` gir bare den positive løsningen.
fn positive_bases(f: &Node, var: &str, out: &mut Vec<Constraint>) {
    if let Node::Pow(b, e) = f
        && b.depends_on(var)
        && !e.depends_on(var)
        && e.has_symbols()
    {
        out.push(Constraint::Positive((**b).clone()));
    }
    for c in f.children() {
        positive_bases(c, var, out);
    }
}

/// Alt om en likning før kandidatene er kontrollert.
struct Prepared {
    f: Node,
    /// Navnene som står i likningen, og den ukjente.
    taken: BTreeSet<String>,
    conditions: Vec<Constraint>,
    guards: Vec<Constraint>,
}

impl Prepared {
    fn new(expr: &Expr, var: &str, domain: Domain) -> Result<Self> {
        let f = convert::difference(expr)?;
        if domain == Domain::Real
            && (f.any(&|x| *x == Node::Const(Cn::I)) || has_unreal_constant(expr))
        {
            return complex_input();
        }
        if domain == Domain::Complex && !rational_in(&f, var) {
            return unsupported("KLøs støtter bare polynomlikninger og rasjonale likninger.");
        }
        let mut conditions = Vec::new();
        constraints(expr, var, &mut conditions);
        if domain == Domain::Real {
            positive_bases(&f, var, &mut conditions);
        }
        let mut guards = Vec::new();
        for p in expr.free_symbols().iter().filter(|p| *p != var) {
            constraints(expr, p, &mut guards);
        }
        guards.retain(|c| !c.argument().depends_on(var));
        let mut taken = expr.free_symbols();
        taken.insert(var.to_owned());
        Ok(Prepared { f, taken, conditions, guards })
    }

    fn test<'a>(&'a self, var: &'a str) -> Test<'a> {
        Test { conditions: &self.conditions, guards: &self.guards, f: &self.f, var }
    }

    /// Identiteter som `sin² x + cos² x = 1` gjelder overalt hvor de er definert.
    fn is_identity(&self, var: &str) -> bool {
        self.f.depends_on(var) && simplify::is_zero(&self.f)
    }

    /// Mulige løsninger, og om de måtte søkes numerisk.
    fn candidates(&self, var: &str, domain: Domain) -> Result<(Roots, bool)> {
        let prepared = double_angles(&prepare(&self.f, var));
        match zeros(&prepared, var, domain, 0) {
            Ok(mut r) => {
                name_parameter(&mut r, &self.taken);
                Ok((r, false))
            }
            // Et numerisk søk finner bare reelle røtter.
            Err(CasError::CannotSolve | CasError::TooLarge)
                if domain == Domain::Real && !crate::budget::exhausted() =>
            {
                Ok((search(&self.f, var, &self.conditions)?, true))
            }
            Err(other) => Err(other),
        }
    }
}

/// Løs likningen `expr` (eller `expr = 0`) med hensyn på `var`. Med parametre gis bare svar som
/// gjelder uansett verdiene (bortsett fra enkeltverdier); se [`conditional`] for resten.
pub(crate) fn equation(expr: &Expr, var: &str, domain: Domain) -> Result<Roots> {
    let p = Prepared::new(expr, var, domain)?;
    if p.is_identity(var) {
        return Ok(Roots { list: Vec::new(), all: true });
    }
    let (mut roots, searched) = p.candidates(var, domain)?;
    let test = p.test(var);
    let parameters = p.f.symbols().iter().any(|s| s != var);
    let failed = || if parameters { undecided() } else { CasError::CannotSolve };
    roots.list = match admissible(roots.list, &test) {
        Some(list) => list,
        None if !searched && !parameters => {
            admissible(search(&p.f, var, &p.conditions)?.list, &test).ok_or_else(failed)?
        }
        None => return Err(failed()),
    };
    for root in &mut roots.list {
        root.conditions.clear();
    }
    finish(roots, domain)
}

fn finish(mut roots: Roots, domain: Domain) -> Result<Roots> {
    if domain == Domain::Real && roots.list.iter().any(|r| is_unreal(&r.sample())) {
        return Err(CasError::CannotSolve);
    }
    sort_roots(&mut roots.list);
    Ok(roots)
}

/// Betingelsene roten gjelder under, forenklet. `None` når den aldri gjelder.
fn root_conditions(
    root: &Root,
    p: &Prepared,
    var: &str,
    assumptions: &Assumptions,
) -> Result<Option<Vec<Constraint>>> {
    let mut raw = root.conditions.clone();
    raw.extend(p.conditions.iter().map(|c| c.subs(var, &root.value)));
    raw.extend(p.guards.iter().cloned());
    for (name, sign) in assumptions.iter() {
        if name == var {
            raw.push(assumption_constraint(sign, root.value.clone()));
        }
    }
    let mut sources = vec![&root.value];
    sources.extend(&root.inputs);
    for source in sources {
        condition::domain(source, &mut raw)?;
    }
    let mut reduced = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        if raw.len() > 60 {
            return Err(CasError::TooLarge);
        }
        if *raw[i].argument() == Node::Undefined {
            return Ok(None);
        }
        // Betingelsens egne ledd må også være definert.
        let mut inner = Vec::new();
        condition::domain(raw[i].argument(), &mut inner)?;
        for c in inner {
            if !raw.contains(&c) {
                raw.push(c);
            }
        }
        if !condition::reduce(&raw[i], assumptions, &mut reduced)? {
            return Ok(None);
        }
        i += 1;
    }
    let reduced = condition::tidy(reduced);
    // En betingelse som inneholder den ukjente eller heltallsparameteren, kan ikke vises.
    let loose = reduced.iter().any(|c| {
        c.argument().depends_on(var)
            || root.param.as_ref().is_some_and(|n| c.argument().depends_on(n))
    });
    if loose {
        return Err(CasError::CannotSolve);
    }
    Ok(Some(reduced))
}

fn assumption_constraint(sign: Sign, value: Node) -> Constraint {
    match sign {
        Sign::Positive => Constraint::Positive(value),
        Sign::NonNegative => Constraint::NonNegative(value),
        Sign::Negative => Constraint::Positive(node::neg(value)),
        Sign::NonPositive => Constraint::NonNegative(node::neg(value)),
        Sign::NonZero => Constraint::NonZero(value),
    }
}

/// Antall stikkprøver av parametrene når betingelsene kontrolleres.
const SAMPLES: u64 = 160;

/// Parameterverdiene i stikkprøve `round`, i samsvar med antakelsene.
fn sample_values(
    parameters: &[String],
    assumptions: &Assumptions,
    round: u64,
) -> Option<Vec<(String, Node)>> {
    parameters
        .iter()
        .enumerate()
        .map(|(k, name)| {
            let mut z = (round * 31 + k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let mut v = PARAMETER_VALUES[((z >> 32) % PARAMETER_VALUES.len() as u64) as usize];
            for (other, sign) in assumptions.iter() {
                if other == name {
                    v = match sign {
                        Sign::Positive | Sign::NonNegative => v.abs(),
                        Sign::Negative | Sign::NonPositive => -v.abs(),
                        Sign::NonZero => v,
                    };
                }
            }
            Some((name.clone(), node::ratio((v * 100.0).round() as i64, 100)))
        })
        .collect()
}

/// En eksponent nær null i `w^n = c` gir `c^(1/n)` så store eller små at flyttall ikke kan
/// etterprøve dem; slike stikkprøver flyttes ut fra null (fortegnet beholdes).
fn tame_exponent(f: &Node, var: &str, name: &str, v: &mut Node) {
    let exponent = f.any(&|x| {
        matches!(x, Node::Pow(b, e) if b.depends_on(var) && e.depends_on(name) && !e.depends_on(var))
    });
    if exponent
        && let Some(r) = v.as_num()
        && r.abs() < BigRational::from_integer(1.into())
    {
        let step = BigRational::new(7.into(), 5.into());
        *v = node::num(if r.is_negative() { r - step } else { r + step });
    }
}

/// Stemmer betingelsene med det som skjer når parametrene får tallverdier? I hver stikkprøve må
/// betingelsene holde nøyaktig når roten faktisk løser likningen.
fn confirmed(
    root: &Root,
    claimed: Option<&[Constraint]>,
    p: &Prepared,
    var: &str,
    parameters: &[String],
    assumptions: &Assumptions,
) -> bool {
    for round in 0..SAMPLES {
        if crate::budget::charge(2_000) {
            return false;
        }
        let Some(mut values) = sample_values(parameters, assumptions, round) else { return false };
        for (name, v) in &mut values {
            tame_exponent(&p.f, var, name, v);
        }
        let distinct =
            (1..values.len()).all(|i| values[..i].iter().all(|(_, v)| *v != values[i].1));
        let at = |n: &Node| values.iter().fold(n.clone(), |acc, (s, v)| acc.subs(s, v));
        let all = |list: &[Constraint]| -> Vec<Constraint> {
            list.iter()
                .map(|c| values.iter().fold(c.clone(), |acc, (s, v)| acc.subs(s, v)))
                .collect()
        };
        let f = at(&p.f);
        let conditions = all(&p.conditions);
        let guards = all(&p.guards);
        let claims = claimed.map(all);
        let test = Test { conditions: &conditions, guards: &[], f: &f, var };
        let sampled = Root { value: at(&root.value), check: true, ..root.clone() };
        for member in sampled.samples(2) {
            let real = member.value != Node::Undefined
                && !is_unreal(&member.value)
                && numeric::value(&member.value).is_some();
            let holds = real
                && guards.iter().all(|c| c.holds(var, &member))
                && test.passes(&member)
                && assumptions.iter().filter(|(n, _)| *n == var).all(|(_, sign)| {
                    assumption_constraint(sign, node::sym(var)).holds(var, &member)
                });
            let said = claims.as_ref().is_some_and(|list| {
                list.iter().all(|c| *c.argument() != Node::Undefined && c.holds(var, &member))
            });
            // En påstand må alltid holde. At roten også kan gjelde utenfor betingelsene, godtas
            // bare i enkeltpunkter der to parametre er like (`a^1 = b` for negativ `a = b`).
            if said && !holds || holds && !said && distinct {
                return false;
            }
        }
    }
    true
}

enum Conditional {
    Solved(Roots),
    /// Definisjonsmengden kan ikke skrives som ulikheter (ukjente funksjoner o.l.).
    Unexpressible,
    /// Betingelsene besto ikke kontrollen, eller kunne ikke vises.
    Doubtful,
}

/// Løsningene av en likning med parametre, hver med betingelsene den gjelder under.
fn conditional(
    expr: &Expr,
    p: &Prepared,
    var: &str,
    assumptions: &Assumptions,
) -> Result<Conditional> {
    let everything = |roots: Roots| {
        if assumptions.is_empty() { Conditional::Solved(roots) } else { Conditional::Unexpressible }
    };
    if p.is_identity(var) {
        return Ok(everything(Roots { list: Vec::new(), all: true }));
    }
    let (roots, searched) = p.candidates(var, Domain::Real)?;
    if searched {
        return Ok(Conditional::Doubtful);
    }
    if roots.all {
        return Ok(everything(roots));
    }
    let parameters = parameters_of(expr, var);
    let mut out = Vec::new();
    for mut root in roots.list {
        if root.value == Node::Undefined {
            continue;
        }
        if is_unreal(&root.sample()) {
            return Ok(Conditional::Doubtful);
        }
        let claimed = match root_conditions(&root, p, var, assumptions) {
            Ok(c) => c,
            Err(CasError::TooLarge) => return Err(CasError::TooLarge),
            Err(CasError::Unsupported(_)) => return Ok(Conditional::Unexpressible),
            Err(_) => return Ok(Conditional::Doubtful),
        };
        if !confirmed(&root, claimed.as_deref(), p, var, &parameters, assumptions) {
            return Ok(Conditional::Doubtful);
        }
        if let Some(conditions) = claimed {
            root.conditions = conditions;
            out.push(root);
        }
    }
    Ok(Conditional::Solved(finish(Roots::of(out), Domain::Real)?))
}

fn parameters_of(expr: &Expr, var: &str) -> Vec<String> {
    let mut all = expr.free_symbols();
    all.remove(var);
    all.into_iter().collect()
}

/// Løs en likning med parametre. Når betingelsene ikke kan stilles opp, gis bare svar uten
/// betingelser, og var det tvil, må de holde i alle stikkprøvene.
fn with_parameters(expr: &Expr, var: &str, assumptions: &Assumptions) -> Result<Roots> {
    let p = Prepared::new(expr, var, Domain::Real)?;
    let doubtful = match conditional(expr, &p, var, assumptions)? {
        Conditional::Solved(roots) => return Ok(roots),
        Conditional::Unexpressible => false,
        Conditional::Doubtful => true,
    };
    let roots = equation(expr, var, Domain::Real)?;
    let parameters = parameters_of(expr, var);
    let on_unknown = assumptions.iter().any(|(name, _)| name == var);
    if on_unknown
        || (doubtful
            && !roots
                .list
                .iter()
                .all(|r| confirmed(r, Some(&[]), &p, var, &parameters, assumptions)))
    {
        return Err(undecided());
    }
    Ok(roots)
}

fn undecided() -> CasError {
    CasError::Unsupported(
        "Svaret avhenger av verdien til en parameter (for eksempel fortegnet). \
         Sett inn tall for parameterne."
            .into(),
    )
}

/// Behold løsningene uten parametre som oppfyller antakelsene om den ukjente.
fn assumed(mut roots: Roots, var: &str, assumptions: &Assumptions) -> Result<Roots> {
    for (name, sign) in assumptions.iter() {
        if name != var {
            continue;
        }
        if roots.all || roots.list.iter().any(|r| r.param.is_some()) {
            return unsupported(
                "Antakelsen kan ikke brukes på en uendelig løsningsmengde. \
                 Løs ulikheten sammen med likningen: Løs({likning, x > 0}).",
            );
        }
        let wanted = assumption_constraint(sign, node::sym(var));
        roots.list.retain(|r| wanted.holds(var, r));
    }
    Ok(roots)
}

pub(crate) fn single(
    expr: &Expr,
    var: &str,
    domain: Domain,
    assumptions: &Assumptions,
) -> Result<Vec<Solution>> {
    if !assumptions.is_empty() {
        if domain == Domain::Complex {
            return unsupported("KLøs støtter ikke antakelser.");
        }
        let mut symbols = expr.free_symbols();
        symbols.insert(var.to_owned());
        assumptions.check(&symbols)?;
        // Med bokstaver i eksponenten forutsettes positivt grunntall; en negativ ukjent kunne da
        // gitt «ingen løsning» for en likning som har en.
        if assumptions
            .iter()
            .any(|(n, s)| n == var && matches!(s, Sign::Negative | Sign::NonPositive))
            && symbolic_power(expr, var)
        {
            return unsupported(
                "Antakelsen kan ikke brukes når den ukjente står i en potens med bokstaver i \
                 eksponenten.",
            );
        }
    }
    let parameters = expr.free_symbols().iter().any(|s| s != var);
    let roots = if parameters && domain == Domain::Real {
        with_parameters(expr, var, assumptions)?
    } else {
        assumed(equation(expr, var, domain)?, var, assumptions)?
    };
    if roots.all {
        return Ok(vec![Solution::All { vars: vec![var.to_owned()] }]);
    }
    if roots.list.is_empty() && symbolic_power(expr, var) {
        return unsupported(NO_POSITIVE_BASE);
    }
    roots
        .list
        .iter()
        .map(|r| {
            Ok(Solution::Values {
                values: vec![(var.to_owned(), r.to_expr()?)],
                exact: r.exact,
                conditions: r.conditions.iter().map(condition::relation).collect::<Result<_>>()?,
            })
        })
        .collect()
}

const NO_POSITIVE_BASE: &str = "Med bokstaver i eksponenten forutsettes positivt grunntall, og da \
                                finnes det ingen løsning å gi. For noen eksponenter kan det finnes \
                                en negativ løsning eller 0. Sett inn et tall for eksponenten.";

/// Står den ukjente i grunntallet til en potens med bokstaver i eksponenten?
fn symbolic_power(e: &Expr, var: &str) -> bool {
    matches!(e, Expr::Binary { op: BinaryOp::Pow, lhs, rhs }
        if lhs.free_symbols().contains(var)
            && !rhs.free_symbols().is_empty()
            && !rhs.free_symbols().contains(var))
        || e.children().into_iter().any(|c| symbolic_power(c, var))
}

/// Velg ukjent når den ikke er oppgitt.
pub(crate) fn default_variable(symbols: &BTreeSet<String>) -> Result<String> {
    if symbols.len() == 1 {
        return Ok(symbols.iter().next().cloned().unwrap_or_default());
    }
    if symbols.is_empty() || symbols.contains("x") {
        return Ok("x".into());
    }
    Err(CasError::AmbiguousVariable)
}

fn system_variables(equations: &[Expr]) -> Vec<String> {
    let all: BTreeSet<String> = equations.iter().flat_map(Expr::free_symbols).collect();
    if all.len() > equations.len() {
        let usual: Vec<String> =
            ["x", "y", "z"].iter().filter(|v| all.contains(**v)).map(|v| (*v).to_owned()).collect();
        if !usual.is_empty() && usual.len() <= equations.len() {
            return usual;
        }
    }
    all.into_iter().collect()
}

/// Koeffisientene når telleren er lineær i alle variablene: `Σ aᵢ·vᵢ + b`.
fn linear_row(f: &Node, vars: &[String]) -> Result<Option<Vec<Node>>> {
    let mut row = Vec::with_capacity(vars.len() + 1);
    let mut constant = f.clone();
    for v in vars {
        let Ok(d) = calculus::differentiate(f, v) else { return Ok(None) };
        let d = simplify(&d)?;
        if vars.iter().any(|w| d.depends_on(w)) {
            return Ok(None);
        }
        row.push(d);
    }
    for v in vars {
        constant = constant.subs(v, &node::n(0));
    }
    if constant == Node::Undefined {
        return Ok(None);
    }
    row.push(simplify(&constant)?);
    Ok(Some(row))
}

fn gauss(mut rows: Vec<Vec<Node>>, vars: &[String]) -> Result<Option<Vec<(String, Node)>>> {
    let columns = vars.len();
    let mut pivots = Vec::new();
    let mut r = 0;
    for col in 0..columns {
        let candidates: Vec<usize> = (r..rows.len()).filter(|i| !rows[*i][col].is_zero()).collect();
        let Some(p) = candidates
            .iter()
            .copied()
            .find(|i| rows[*i][col].as_num().is_some())
            .or_else(|| candidates.first().copied())
        else {
            continue;
        };
        rows.swap(r, p);
        let inverse = node::pow(rows[r][col].clone(), node::n(-1));
        for value in &mut rows[r] {
            *value = simplify(&node::mul(vec![value.clone(), inverse.clone()]))?;
        }
        for i in 0..rows.len() {
            if i == r || rows[i][col].is_zero() {
                continue;
            }
            let factor = rows[i][col].clone();
            for k in 0..=columns {
                let value = node::sub(
                    rows[i][k].clone(),
                    node::mul(vec![factor.clone(), rows[r][k].clone()]),
                );
                rows[i][k] = simplify(&value)?;
            }
        }
        pivots.push((r, col));
        r += 1;
        if r == rows.len() {
            break;
        }
    }
    if rows.iter().skip(r).any(|row| !simplify::is_zero(&row[columns])) {
        return Ok(None);
    }
    let mut out = Vec::new();
    for (row, col) in pivots {
        let mut terms = vec![node::neg(rows[row][columns].clone())];
        for k in col + 1..columns {
            if !rows[row][k].is_zero() {
                terms.push(node::neg(node::mul(vec![rows[row][k].clone(), node::sym(&vars[k])])));
            }
        }
        out.push((vars[col].clone(), simplify(&node::add(terms))?));
    }
    Ok(Some(out))
}

fn numerator(f: &Node) -> Result<Node> {
    let (rat, gens) = mpoly::rational_form(f, true)?;
    Ok(rat.n.to_node(&gens))
}

type Assignment = Vec<(String, Node)>;

fn near_zero(f: &Node, exact: bool) -> bool {
    if exact {
        return simplify::is_zero(f);
    }
    !f.has_symbols() && numeric::value(f).is_some_and(|v| v.abs() < 1e-6)
}

/// Innsettingsmetoden. Hver løsning er en tilordning og om den er eksakt.
fn substitution(
    equations: Vec<Node>,
    vars: &[String],
    exact: bool,
    depth: u32,
) -> Result<Vec<(Assignment, bool)>> {
    if depth > MAX_DEPTH {
        return Err(CasError::CannotSolve);
    }
    let mut remaining = Vec::new();
    for f in equations {
        if f == Node::Undefined {
            return Ok(Vec::new());
        }
        if vars.iter().any(|v| f.depends_on(v)) {
            remaining.push(f);
        } else if !near_zero(&f, exact) {
            return Ok(Vec::new());
        }
    }
    if remaining.is_empty() {
        return Ok(vec![(Vec::new(), exact)]);
    }
    // Et produkt er null når en av faktorene er det: grenene løses hver for seg.
    for i in 0..remaining.len() {
        let (mut factors, _) = factor::numerator_factors(&remaining[i])?;
        factors.retain(|g| vars.iter().any(|v| g.depends_on(v)));
        if factors.len() < 2 {
            // Multiplisiteten spiller ingen rolle for løsningene.
            if let Some(g) = factors.pop() {
                remaining[i] = g;
            }
            continue;
        }
        let mut out: Vec<(Assignment, bool)> = Vec::new();
        for g in factors {
            let mut branch = remaining.clone();
            branch[i] = g;
            for solution in substitution(branch, vars, exact, depth + 1)? {
                if !out.contains(&solution) {
                    out.push(solution);
                }
            }
        }
        return Ok(out);
    }
    let count = |f: &Node| vars.iter().filter(|v| f.depends_on(v)).count();
    remaining.sort_by_key(|f| (count(f), f.size()));
    let others = |skip: usize, name: &str, value: &Node| -> Result<Vec<Node>> {
        remaining
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != skip)
            .map(|(_, f)| {
                let g = f.subs(name, value);
                if g == Node::Undefined { Ok(g) } else { numerator(&g) }
            })
            .collect()
    };
    let without =
        |name: &str| -> Vec<String> { vars.iter().filter(|v| *v != name).cloned().collect() };
    // Først likninger med lineær variabel med tallkoeffisient, deretter én-variabel-likninger.
    let mut linear: Option<(usize, String, Node, Node, Node)> = None;
    'search: for numeric_only in [true, false] {
        if !numeric_only && let Some(i) = remaining.iter().position(|f| count(f) == 1) {
            let f = &remaining[i];
            let name = vars.iter().find(|v| f.depends_on(v)).cloned().unwrap_or_default();
            let roots = zeros(&prepare(f, &name), &name, Domain::Real, 0)?;
            if roots.all {
                return substitution(others(i, &name, &node::n(0))?, vars, exact, depth + 1);
            }
            let mut out = Vec::new();
            for root in roots.list {
                if root.param.is_some() {
                    return Err(CasError::CannotSolve);
                }
                let rest = without(&name);
                let next = others(i, &name, &root.value)?;
                for (mut a, e) in substitution(next, &rest, exact && root.exact, depth + 1)? {
                    a.push((name.clone(), root.value.clone()));
                    out.push((a, e));
                }
            }
            return Ok(out);
        }
        for (i, f) in remaining.iter().enumerate() {
            for v in vars.iter().filter(|v| f.depends_on(v)) {
                let Ok(d) = calculus::differentiate(f, v) else { continue };
                let d = simplify(&d)?;
                if d.depends_on(v) || d.is_zero() || (numeric_only && d.has_symbols()) {
                    continue;
                }
                let rest = f.subs(v, &node::n(0));
                if rest == Node::Undefined {
                    continue;
                }
                let value = simplify(&node::neg(node::div(rest.clone(), d.clone())))?;
                linear = Some((i, v.clone(), value, d, rest));
                break 'search;
            }
        }
    }
    let Some((i, name, value, divisor, remainder)) = linear else {
        return Err(CasError::CannotSolve);
    };
    let rest = without(&name);
    let mut out = Vec::new();
    // Deler vi på et uttrykk med ukjente, må tilfellet der det er null løses for seg.
    if vars.iter().any(|v| divisor.depends_on(v)) {
        let mut branch = remaining.clone();
        branch[i] = divisor;
        branch.push(remainder);
        out = substitution(branch, vars, exact, depth + 1)?;
    }
    for (mut a, e) in substitution(others(i, &name, &value)?, &rest, exact, depth + 1)? {
        let mut v = value.clone();
        for (w, x) in &a {
            v = v.subs(w, x);
        }
        if v == Node::Undefined {
            continue;
        }
        a.push((name.clone(), simplify(&v)?));
        if !out.contains(&(a.clone(), e)) {
            out.push((a, e));
        }
    }
    Ok(out)
}

/// Oppfyller tilordningen alle likningene? `None` når det avhenger av frie variabler.
fn fits(differences: &[Node], assignment: &Assignment) -> Option<bool> {
    let mut all = true;
    for d in differences {
        let g = assignment.iter().fold(d.clone(), |acc, (v, x)| acc.subs(v, x));
        if g == Node::Undefined {
            return Some(false);
        }
        let symbols = g.symbols();
        if symbols.is_empty() {
            all &= vanishes(&g);
            continue;
        }
        if simplify::is_zero(&g) {
            continue;
        }
        let (mut yes, mut no) = (false, false);
        for round in 0..PARAMETER_VALUES.len() {
            let mut h = g.clone();
            for (k, p) in symbols.iter().enumerate() {
                let i = (round * (2 * k + 1) + 5 * k) % PARAMETER_VALUES.len();
                h = h.subs(p, &node::num(BigRational::from_float(PARAMETER_VALUES[i])?));
            }
            if numeric::value(&h).is_some() {
                if vanishes(&h) { yes = true } else { no = true }
            }
        }
        match (yes, no) {
            (true, false) => {}
            (false, true) => all = false,
            _ => return None,
        }
    }
    Some(all)
}

/// Løs et likningssystem.
pub(crate) fn system(equations: &[Expr], vars: &[String]) -> Result<Vec<Solution>> {
    if equations.is_empty() {
        return invalid("Likningssystemet er tomt.");
    }
    if equations.iter().any(|e| matches!(e, Expr::Relation { .. })) {
        return unsupported("Systemer av ulikheter i flere variabler støttes ikke.");
    }
    let vars = if vars.is_empty() { system_variables(equations) } else { vars.to_vec() };
    let differences = equations.iter().map(convert::difference).collect::<Result<Vec<_>>>()?;
    if differences.iter().any(|d| d.any(&|x| *x == Node::Const(Cn::I)))
        || equations.iter().any(has_unreal_constant)
    {
        return complex_input();
    }
    let numerators = differences.iter().map(numerator).collect::<Result<Vec<_>>>()?;
    let mut conditions = Vec::new();
    for e in equations {
        for v in &vars {
            constraints(e, v, &mut conditions);
        }
    }
    let mut rows = Vec::new();
    for f in &numerators {
        match linear_row(f, &vars)? {
            Some(row) => rows.push(row),
            None => break,
        }
    }
    let solutions: Vec<(Assignment, bool)> = if rows.len() == numerators.len() {
        gauss(rows, &vars)?.map(|a| (a, true)).into_iter().collect()
    } else {
        substitution(numerators, &vars, true, 0)?
    };
    let mut solutions = solutions;
    // Sorter løsningene etter verdiene i variabelrekkefølge.
    let key = |a: &Assignment| -> Vec<f64> {
        vars.iter()
            .map(|v| {
                a.iter()
                    .find(|(w, _)| w == v)
                    .and_then(|(_, x)| numeric::value(x))
                    .unwrap_or(f64::INFINITY)
            })
            .collect()
    };
    solutions
        .sort_by(|a, b| key(&a.0).partial_cmp(&key(&b.0)).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = Vec::new();
    for (assignment, exact) in solutions {
        let apply = |f: &Node| assignment.iter().fold(f.clone(), |acc, (v, x)| acc.subs(v, x));
        let defined =
            conditions.iter().all(|c| c.satisfied(&apply(c.argument()), exact) != Some(false));
        if !defined {
            continue;
        }
        if assignment.iter().any(|(_, x)| is_unreal(x)) {
            return Err(CasError::CannotSolve);
        }
        // Kvadrering og lignende kan gi falske løsninger: sett inn i de opprinnelige likningene.
        if !fits(&differences, &assignment).ok_or(CasError::CannotSolve)? {
            continue;
        }
        if assignment.is_empty() {
            out.push(Solution::All { vars: vars.clone() });
            continue;
        }
        let mut values = Vec::new();
        for v in &vars {
            if let Some((_, x)) = assignment.iter().find(|(w, _)| w == v) {
                let root = Root::new(x.clone(), exact);
                values.push((v.clone(), root.to_expr()?));
            }
        }
        let solution = Solution::Values { values, exact, conditions: Vec::new() };
        if !out.contains(&solution) {
            out.push(solution);
        }
    }
    Ok(out)
}

fn numeric_solution(var: &str, v: f64) -> Result<Solution> {
    Ok(Solution::Values {
        values: vec![(var.to_owned(), numeric::decimal_expr(v, DIGITS)?)],
        exact: false,
        conditions: Vec::new(),
    })
}

fn function_of(expr: &Expr, var: &str) -> Result<Fun> {
    Fun::new(&convert::difference(expr)?, var)
}

/// Området det numeriske søket uten intervall dekker.
pub(crate) const SEARCHED: (f64, f64) = (-1e6, 1e6);

/// Et søk uten treff er ikke et bevis, og vises derfor ikke som en tom løsningsmengde.
pub(crate) fn nothing_found(a: f64, b: f64) -> CasError {
    CasError::Unsupported(format!(
        "Fant ingen løsning i intervallet [{a}, {b}] \
         (numerisk søk – beviser ikke at det ikke finnes løsninger)."
    ))
}

/// Finner heller ikke det numeriske søket på hele tallinja noe nullpunkt?
pub(crate) fn search_is_empty(expr: &Expr, var: &str) -> bool {
    if expr.free_symbols().iter().any(|s| s != var) {
        return false;
    }
    let Ok(fun) = function_of(expr, var) else { return false };
    !crate::budget::exhausted() && numeric::roots_global(&|x| fun.at(x)).is_empty()
}

/// Viser de symbolske metodene at det ikke finnes løsninger i `[a, b]`?
pub(crate) fn proves_no_roots(expr: &Expr, var: &str, (a, b): (f64, f64)) -> bool {
    let Ok(p) = Prepared::new(expr, var, Domain::Real) else { return false };
    if p.f.symbols().iter().any(|s| s != var) || p.is_identity(var) {
        return false;
    }
    let Ok(roots) = zeros(&double_angles(&prepare(&p.f, var)), var, Domain::Real, 0) else {
        return false;
    };
    let margin = 1e-6 * a.abs().max(b.abs()).max(1.0);
    !roots.all
        && roots.list.iter().all(|r| {
            r.param.is_none()
                && (is_unreal(&r.value)
                    || numeric::value(&r.value).is_some_and(|v| v < a - margin || v > b + margin))
        })
}

/// Numeriske løsninger av én likning i `[a, b]`, eller på hele tallinja.
pub(crate) fn numeric_roots(
    expr: &Expr,
    var: &str,
    range: Option<(f64, f64)>,
) -> Result<Vec<Solution>> {
    let fun = function_of(expr, var)?;
    let f = |x: f64| fun.at(x);
    let mut conditions = Vec::new();
    constraints(expr, var, &mut conditions);
    let found = match range {
        Some((a, b)) if a.is_finite() && b.is_finite() && a < b => {
            let mut found = numeric::all_roots_in(&f, a, b)?;
            add_edge_roots(&mut found, &f, &conditions, var, (a, b));
            if found.is_empty() && !proves_no_roots(expr, var, (a, b)) {
                return Err(nothing_found(a, b));
            }
            found
        }
        Some(_) => return invalid("Ugyldig intervall."),
        None => {
            let (mut found, truncated) = numeric::roots_global_counted(&f);
            add_edge_roots(&mut found, &f, &conditions, var, (f64::NEG_INFINITY, f64::INFINITY));
            if truncated {
                return unsupported(
                    "Det finnes svært mange løsninger. Oppgi et intervall: NLøs(likning, x, a, b).",
                );
            }
            if found.is_empty() {
                let (a, b) = SEARCHED;
                return unsupported(format!(
                    "{} Prøv et intervall: NLøs(likning, x, a, b).",
                    nothing_found(a, b)
                ));
            }
            found
        }
    };
    found.into_iter().map(|v| numeric_solution(var, v)).collect()
}

/// Newtons metode fra en startverdi.
pub(crate) fn numeric_near(expr: &Expr, var: &str, start: f64) -> Result<Vec<Solution>> {
    let fun = function_of(expr, var)?;
    let f = |x: f64| fun.at(x);
    let found = numeric::newton(&f, start).or_else(|| {
        numeric::roots_global(&f)
            .into_iter()
            .min_by(|a, b| (a - start).abs().total_cmp(&(b - start).abs()))
    });
    if found.is_none() {
        let (a, b) = SEARCHED;
        return Err(nothing_found(a, b));
    }
    found.into_iter().map(|v| numeric_solution(var, v)).collect()
}

/// Newtons metode for et kvadratisk system fra flere startpunkter.
pub(crate) fn numeric_system(equations: &[Expr], vars: &[String]) -> Result<Vec<Solution>> {
    use skolecas_expr::Env;
    let vars = if vars.is_empty() { system_variables(equations) } else { vars.to_vec() };
    let n = vars.len();
    if n != equations.len() || n > 3 {
        return unsupported(
            "Numerisk løsning krever like mange likninger som ukjente (høyst tre).",
        );
    }
    let functions = equations
        .iter()
        .map(|e| convert::to_expr(&convert::difference(e)?))
        .collect::<Result<Vec<_>>>()?;
    struct Point<'a>(&'a [String], &'a [f64]);
    impl Env for Point<'_> {
        fn var(&self, name: &str) -> Option<f64> {
            self.0.iter().position(|v| v == name).map(|i| self.1[i])
        }
    }
    let eval = |p: &[f64]| -> Result<Vec<f64>> {
        functions.iter().map(|f| Ok(eval_f64(f, &Point(&vars, p))?)).collect()
    };
    let seeds = [0.5, -0.7, 2.1, -3.3, 7.9, -11.0];
    let mut found: Vec<Vec<f64>> = Vec::new();
    for index in 0..seeds.len().pow(n as u32) {
        let mut p: Vec<f64> =
            (0..n).map(|i| seeds[index / seeds.len().pow(i as u32) % seeds.len()]).collect();
        for _ in 0..60 {
            let value = eval(&p)?;
            let mut jacobian = vec![vec![0.0; n + 1]; n];
            for k in 0..n {
                let h = 1e-7 * p[k].abs().max(1.0);
                let mut q = p.clone();
                q[k] += h;
                let moved = eval(&q)?;
                for i in 0..n {
                    jacobian[i][k] = (moved[i] - value[i]) / h;
                }
            }
            for i in 0..n {
                jacobian[i][n] = value[i];
            }
            let Some(step) = solve_dense(jacobian) else { break };
            for k in 0..n {
                p[k] -= step[k];
            }
            if !p.iter().all(|v| v.is_finite()) || step.iter().all(|s| s.abs() < 1e-13) {
                break;
            }
        }
        let converged = p.iter().all(|v| v.is_finite()) && eval(&p)?.iter().all(|v| v.abs() < 1e-8);
        let new = !found
            .iter()
            .any(|q| q.iter().zip(&p).all(|(a, b)| (a - b).abs() < 1e-6 * a.abs().max(1.0)));
        if converged && new && found.len() < 20 {
            found.push(p);
        }
    }
    if found.is_empty() {
        return unsupported(
            "Fant ingen løsning (numerisk søk – beviser ikke at det ikke finnes løsninger).",
        );
    }
    found.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    found
        .into_iter()
        .map(|p| {
            let values = vars
                .iter()
                .zip(p)
                .map(|(v, x)| {
                    let x = if x.abs() < 1e-11 { 0.0 } else { x };
                    Ok((v.clone(), numeric::decimal_expr(x, DIGITS)?))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Solution::Values { values, exact: false, conditions: Vec::new() })
        })
        .collect()
}

fn solve_dense(mut a: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let n = a.len();
    for col in 0..n {
        let p = (col..n).max_by(|i, j| a[*i][col].abs().total_cmp(&a[*j][col].abs()))?;
        if a[p][col].abs() < 1e-14 || !a[p][col].is_finite() {
            return None;
        }
        a.swap(col, p);
        for i in 0..n {
            if i != col {
                let f = a[i][col] / a[col][col];
                for k in col..=n {
                    a[i][k] -= f * a[col][k];
                }
            }
        }
    }
    Some((0..n).map(|i| a[i][n] / a[i][i]).collect())
}
