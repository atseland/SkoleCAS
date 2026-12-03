//! Summer og produkter over hele tall.
//!
//! Summer av polynomer og geometriske rekker får lukkede former (også med bokstaver som grenser;
//! da forutsettes hele tall med øvre grense minst én under nedre). Ellers regnes leddene ett for
//! ett: eksakt når det gir brøktall eller få ledd, ellers som desimaltall.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use skolecas_expr::{BindVar, Constant, EmptyEnv, Expr, RelOp, eval_f64};

use crate::calculus;
use crate::condition::{self, Assumptions};
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Cn, Node};
use crate::numeric;
use crate::simplify::{self, simplify};
use crate::solve::{self, Constraint};
use crate::upoly::UPoly;

/// Flest ledd som regnes eksakt når svaret ikke blir et brøktall.
const SYMBOLIC_TERMS: i64 = 100;
/// Flest ledd som regnes eksakt når alle er brøktall, og i et produkt.
const EXACT_TERMS: i64 = 1_000;
/// Flest ledd i en numerisk sum.
const NUMERIC_TERMS: i64 = 100_000;
/// Høyeste grad av polynomet i en sum med lukket form.
const MAX_DEGREE: usize = 30;
const DIGITS: u8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Sum,
    Product,
}

/// Summen av `term` når `index` går fra `from` til og med `to`.
pub fn sum(term: &Expr, index: &Expr, from: &Expr, to: &Expr) -> Result<Expr> {
    crate::budget::run(&[term, from, to], || run(Kind::Sum, term, index, from, to))
}

/// Produktet av `term` når `index` går fra `from` til og med `to`.
pub fn product(term: &Expr, index: &Expr, from: &Expr, to: &Expr) -> Result<Expr> {
    crate::budget::run(&[term, from, to], || run(Kind::Product, term, index, from, to))
}

fn replace(e: &Expr, wanted: &dyn Fn(&Expr) -> bool, with: &Expr) -> Expr {
    if wanted(e) {
        return with.clone();
    }
    let go = |x: &Expr| replace(x, wanted, with);
    let boxed = |x: &Expr| Box::new(go(x));
    match e {
        Expr::Unary { op, expr } => Expr::Unary { op: *op, expr: boxed(expr) },
        Expr::Binary { op, lhs, rhs } => Expr::Binary { op: *op, lhs: boxed(lhs), rhs: boxed(rhs) },
        Expr::Call { name, args } => Expr::call(name.clone(), args.iter().map(go).collect()),
        other => other.clone(),
    }
}

/// Løpevariabelen og leddet. `e` og `i` leses som konstanter av parseren, men er her navn.
fn index_of(term: &Expr, index: &Expr) -> Result<(String, Expr)> {
    match index {
        Expr::Symbol(s) => Ok((s.clone(), term.clone())),
        Expr::Constant(c @ (Constant::E | Constant::I)) => {
            let name = if *c == Constant::E { "e" } else { "i" };
            let symbol = Expr::symbol(name);
            let body = replace(term, &|x| matches!(x, Expr::Constant(k) if k == c), &symbol);
            Ok((name.to_owned(), body))
        }
        _ => invalid("Det andre argumentet må være løpevariabelen."),
    }
}

enum Bound {
    Whole(i64),
    Symbolic(Node),
    Infinite,
}

fn bound(e: &Expr, var: &str) -> Result<Bound> {
    let n = simplify(&convert::from_expr(e)?)?;
    if n.depends_on(var) {
        return invalid("Grensene kan ikke inneholde løpevariabelen.");
    }
    if n == node::inf() {
        return Ok(Bound::Infinite);
    }
    if n.has_symbols() {
        return Ok(Bound::Symbolic(n));
    }
    match n.as_num().filter(|r| r.is_integer()).and_then(|r| r.numer().to_i64()) {
        Some(k) if k.unsigned_abs() <= 1_000_000_000_000 => Ok(Bound::Whole(k)),
        _ if n.as_num().is_some_and(BigRational::is_integer) => {
            invalid("Grensene kan høyst være 10^12 i tallverdi.")
        }
        _ => invalid("Grensene må være hele tall."),
    }
}

fn run(kind: Kind, term: &Expr, index: &Expr, from: &Expr, to: &Expr) -> Result<Expr> {
    let (var, body) = index_of(term, index)?;
    if matches!(
        body,
        Expr::Equation { .. } | Expr::Relation { .. } | Expr::List(_) | Expr::Assign { .. }
    ) || solve::has_unreal_constant(&body)
    {
        return invalid("Leddet må være et uttrykk.");
    }
    let (from, to) = (bound(from, &var)?, bound(to, &var)?);
    if let (Bound::Whole(a), Bound::Whole(b)) = (&from, &to) {
        let (a, b) = (*a, *b);
        if b < a {
            return Ok(Expr::int(if kind == Kind::Sum { 0 } else { 1 }));
        }
        let count = b - a + 1;
        if kind == Kind::Sum
            && let Some(closed) = closed(&body, &var, &node::n(a), &node::n(b), Some(a))?
        {
            // Få ledd skrevet ut gjelder for alle verdier, uten betingelsen `r ≠ 1`.
            let conditional = matches!(&closed, Expr::Call { name, .. } if name == condition::WHEN);
            if !conditional || count > SYMBOLIC_TERMS {
                return Ok(closed);
            }
        }
        return term_by_term(kind, &body, &var, a, count);
    }
    if kind == Kind::Product {
        return unsupported("Produkter kan bare regnes ut mellom hele tall.");
    }
    let (lower, a) = match from {
        Bound::Whole(a) => (node::n(a), Some(a)),
        Bound::Symbolic(n) => (n, None),
        Bound::Infinite => return unsupported("Nedre grense kan ikke være uendelig."),
    };
    let upper = match to {
        Bound::Whole(b) => node::n(b),
        Bound::Symbolic(n) => n,
        Bound::Infinite => node::inf(),
    };
    match closed(&body, &var, &lower, &upper, a)? {
        Some(v) => Ok(v),
        None => unsupported(
            "Fant ingen lukket form. Bare polynomer og geometriske rekker støttes med bokstaver \
             eller uendelig som grense.",
        ),
    }
}

/// Leddet `c·kᵈ` eller `c·rᵏ`.
enum Term {
    Power(Node, usize),
    Geometric(Node, Node),
}

fn classify(term: &Node, var: &str) -> Option<Term> {
    let factors = match term {
        Node::Mul(f) => f.clone(),
        other => vec![other.clone()],
    };
    let mut coefficient = Vec::new();
    let mut ratio = Vec::new();
    let mut degree = 0usize;
    for f in factors {
        if !f.depends_on(var) {
            coefficient.push(f);
            continue;
        }
        match &f {
            Node::Sym(_) => degree += 1,
            Node::Pow(b, x) if matches!(&**b, Node::Sym(s) if s == var) => {
                degree += x.as_num().filter(|r| r.is_integer())?.numer().to_usize()?;
            }
            Node::Pow(b, x) if !b.depends_on(var) => {
                // b^(αk + β) med heltallig α.
                let slope = simplify(&calculus::differentiate(x, var).ok()?).ok()?;
                let alpha = slope.as_num().filter(|r| r.is_integer())?.clone();
                let beta = simplify(&x.subs(var, &node::n(0))).ok()?;
                let line =
                    node::add(vec![node::mul(vec![slope.clone(), node::sym(var)]), beta.clone()]);
                if !simplify::is_zero(&node::sub((**x).clone(), line)) {
                    return None;
                }
                let integral = beta.as_num().is_some_and(BigRational::is_integer);
                if !integral && !condition::positive(b, &Assumptions::default()) {
                    return None;
                }
                ratio.push(node::pow((**b).clone(), node::num(alpha)));
                coefficient.push(node::pow((**b).clone(), beta));
            }
            _ => return None,
        }
    }
    let coefficient = node::mul(coefficient);
    if ratio.is_empty() {
        return (degree <= MAX_DEGREE).then_some(Term::Power(coefficient, degree));
    }
    (degree == 0).then(|| Term::Geometric(coefficient, node::mul(ratio)))
}

/// `F_d(n) = 1^d + … + n^d` for `d = 0..=degree`, som polynomer i `n`.
fn power_sums(degree: usize) -> Vec<UPoly> {
    let mut out: Vec<UPoly> = Vec::new();
    for d in 0..=degree {
        // (n + 1)^(d+1) - 1 = Σ_{j ≤ d} C(d+1, j) F_j(n)
        let step = UPoly::from_ints(&[1, 1]);
        let mut total = UPoly::from_ints(&[1]);
        for _ in 0..=d {
            total = total.mul(&step);
        }
        total = total.sub(&UPoly::from_ints(&[1]));
        let mut binomial = BigInt::one();
        for (j, lower) in out.iter().enumerate() {
            total = total.sub(&lower.scale(&BigRational::from_integer(binomial.clone())));
            binomial = binomial * BigInt::from(d + 1 - j) / BigInt::from(j + 1);
        }
        out.push(total.scale(&BigRational::new(BigInt::one(), BigInt::from(d + 1))));
    }
    out
}

fn at(p: &UPoly, x: &Node) -> Node {
    node::add(
        p.0.iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(i, c)| {
                node::mul(vec![node::num(c.clone()), node::pow(x.clone(), node::n(i as i64))])
            })
            .collect(),
    )
}

/// Lukket form av `Σ_{k=a}^{b} body`, når leddet er et polynom pluss geometriske ledd.
fn closed(body: &Expr, var: &str, a: &Node, b: &Node, lower: Option<i64>) -> Result<Option<Expr>> {
    let Ok(node) = convert::from_expr(body) else { return Ok(None) };
    // Hull i definisjonsmengden (`(k² - 1)/(k - 1)`) ville forsvunnet i forenklingen.
    let mut constraints = Vec::new();
    solve::constraints(body, var, &mut constraints);
    let none = Assumptions::default();
    let defined = constraints.iter().all(|c| match c {
        Constraint::NonZero(g) => condition::nonzero(g, &none),
        Constraint::Positive(g) => condition::positive(g, &none),
        Constraint::NonNegative(g) => condition::nonneg(g, &none),
    });
    if !defined {
        return Ok(None);
    }
    let spread = simplify::expand(&simplify(&node)?)?;
    let terms = match &spread {
        Node::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let mut powers = Vec::new();
    let mut geometric: Vec<(Node, Node)> = Vec::new();
    for t in &terms {
        if t.any(&|x| matches!(x, Node::Const(Cn::I | Cn::Inf))) {
            return Ok(None);
        }
        match classify(t, var) {
            Some(Term::Power(c, d)) => powers.push((c, d)),
            Some(Term::Geometric(c, r)) => {
                let r = simplify(&r)?;
                if simplify::is_zero(&node::sub(r.clone(), node::n(1))) {
                    powers.push((c, 0));
                } else if let Some(g) = geometric.iter_mut().find(|(_, q)| *q == r) {
                    g.0 = node::add(vec![g.0.clone(), c]);
                } else {
                    geometric.push((c, r));
                }
            }
            None => return Ok(None),
        }
    }
    let infinite = *b == node::inf();
    let mut total = Vec::new();
    let mut conditions = Vec::new();
    if !powers.is_empty() {
        if infinite {
            if powers.iter().all(|(c, _)| simplify::is_zero(c)) {
                return Ok(Some(Expr::int(0)));
            }
            return unsupported("Rekken konvergerer ikke, eller kan ikke summeres.");
        }
        let degree = powers.iter().map(|(_, d)| *d).max().unwrap_or(0);
        let sums = power_sums(degree);
        let before = node::sub(a.clone(), node::n(1));
        for (c, d) in &powers {
            // 0^0 = 1, så konstante ledd telles som ellers.
            let range = node::sub(at(&sums[*d], b), at(&sums[*d], &before));
            total.push(node::mul(vec![c.clone(), range]));
        }
    }
    for (c, r) in &geometric {
        let one_minus = node::sub(node::n(1), r.clone());
        if infinite {
            let small =
                !r.has_symbols() && numeric::value(r).is_some_and(|v| v.abs() < 1.0 - 1e-12);
            if r.has_symbols() {
                let size = node::func1("abs", r.clone());
                if condition::nonneg(&node::sub(size.clone(), node::n(1)), &none) {
                    return unsupported("Den geometriske rekken konvergerer ikke: |k| ≥ 1.");
                }
                conditions.push(Expr::relation(RelOp::Lt, convert::to_expr(&size)?, Expr::int(1)));
                // `r^k` med negativ k krever `r ≠ 0`.
                if lower.is_none_or(|k| k < 0) && !condition::nonzero(r, &none) {
                    conditions.push(Expr::relation(RelOp::Ne, convert::to_expr(r)?, Expr::int(0)));
                }
            } else if !small {
                return unsupported(
                    "En uendelig geometrisk rekke konvergerer bare når kvotienten er et tall \
                     mellom -1 og 1.",
                );
            }
            total.push(node::div(
                node::mul(vec![c.clone(), node::pow(r.clone(), a.clone())]),
                one_minus,
            ));
            continue;
        }
        if r.has_symbols() {
            conditions.push(Expr::relation(RelOp::Ne, convert::to_expr(r)?, Expr::int(1)));
            if lower.is_none_or(|k| k < 0) && !condition::nonzero(r, &none) {
                conditions.push(Expr::relation(RelOp::Ne, convert::to_expr(r)?, Expr::int(0)));
            }
        }
        let first = node::pow(r.clone(), a.clone());
        let past = node::pow(r.clone(), node::add(vec![b.clone(), node::n(1)]));
        let top = node::mul(vec![c.clone(), node::sub(first, past)]);
        total.push(node::div(top, one_minus));
    }
    let value = simplify(&node::add(total))?;
    if value == Node::Undefined {
        return Ok(None);
    }
    let shown = if geometric.is_empty() && value.has_symbols() {
        crate::factor::factor(&value).or_else(|_| convert::to_expr(&value))?
    } else {
        convert::to_expr(&value)?
    };
    if conditions.is_empty() {
        return Ok(Some(shown));
    }
    conditions.insert(0, shown);
    Ok(Some(Expr::call(condition::WHEN, conditions)))
}

fn term_by_term(kind: Kind, body: &Expr, var: &str, from: i64, count: i64) -> Result<Expr> {
    let symbolic = body.free_symbols().iter().any(|s| s != var);
    if count <= EXACT_TERMS
        && let Some(v) = exact(kind, body, var, from, count, symbolic)?
    {
        return Ok(v);
    }
    if symbolic {
        return unsupported("For mange ledd til å regne symbolsk. Sett inn tall for bokstavene.");
    }
    if count > NUMERIC_TERMS {
        return Err(CasError::TooLarge);
    }
    let (mut total, mut lost) = (if kind == Kind::Sum { 0.0 } else { 1.0 }, 0.0f64);
    let mut size = 0.0f64;
    for k in from..from + count {
        if crate::budget::charge(50) {
            return Err(CasError::TooLarge);
        }
        let env = BindVar { name: var, value: k as f64, parent: &EmptyEnv };
        let v = eval_f64(body, &env)?;
        if !v.is_finite() {
            return Err(CasError::Undefined);
        }
        match kind {
            Kind::Sum => {
                // Kahan-summering.
                let next = total + (v - lost);
                lost = (next - total) - (v - lost);
                total = next;
                size += v.abs();
            }
            Kind::Product => {
                total *= v;
                if !total.is_finite() || (total != 0.0 && total.abs() < f64::MIN_POSITIVE) {
                    return Err(CasError::TooLarge);
                }
                if total == 0.0 && v != 0.0 {
                    return Err(CasError::TooLarge);
                }
            }
        }
    }
    if kind == Kind::Sum && size * 1e-15 > 1e-10 * total.abs() {
        return unsupported("Leddene nuller nesten ut hverandre, så summen blir upålitelig.");
    }
    numeric::decimal_expr(total, DIGITS)
}

/// Eksakt svar, eller `None` når leddene ikke egner seg (da regnes det numerisk).
fn exact(
    kind: Kind,
    body: &Expr,
    var: &str,
    from: i64,
    count: i64,
    symbolic: bool,
) -> Result<Option<Expr>> {
    let mut constraints = Vec::new();
    solve::constraints(body, var, &mut constraints);
    let mut terms = Vec::new();
    for k in from..from + count {
        if crate::budget::charge(200) {
            return Err(CasError::TooLarge);
        }
        let number = convert::rational_expr(&BigRational::from_integer(k.into()));
        let term = replace(body, &|x| matches!(x, Expr::Symbol(s) if s == var), &number);
        if solve::has_unreal_constant(&term) {
            return Err(CasError::Undefined);
        }
        let at = solve::Root::exact(node::n(k));
        if !constraints.iter().all(|c| c.holds(var, &at)) {
            return Err(CasError::Undefined);
        }
        let value = simplify(&convert::from_expr(&term)?)?;
        if value == Node::Undefined || solve::is_unreal(&value) {
            return Err(CasError::Undefined);
        }
        if count > SYMBOLIC_TERMS && value.as_num().is_none() {
            return Ok(None);
        }
        terms.push(value);
    }
    let combined = match kind {
        Kind::Sum => node::add(terms),
        Kind::Product => node::mul(terms),
    };
    let value = simplify(&combined)?;
    // Brøker med enorme nevnere sier mindre enn et desimaltall.
    if !symbolic && value.as_num().is_some_and(|r| r.is_signed_huge()) {
        return Ok(None);
    }
    Ok(Some(convert::to_expr(&value)?))
}

trait Huge {
    fn is_signed_huge(&self) -> bool;
}

impl Huge for BigRational {
    fn is_signed_huge(&self) -> bool {
        !self.is_integer() && self.abs().denom().bits() > 200
    }
}
