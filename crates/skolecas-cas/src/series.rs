//! Summer og produkter over hele tall.
//!
//! Summer av polynomer og geometriske rekker får lukkede former (også med bokstaver som grenser;
//! da forutsettes hele tall med øvre grense minst én under nedre). Ellers regnes leddene ett for
//! ett: eksakt når det gir brøktall eller få ledd, ellers som desimaltall.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive};
use skolecas_expr::{BindVar, Constant, EmptyEnv, Expr, RelOp, eval_f64, msg};

use crate::calculus;
use crate::condition::{self, Assumptions};
use crate::constraint;
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Cn, Node};
use crate::numeric;
use crate::sign;
use crate::simplify::{self, simplify};
use crate::solve;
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

/// Løpevariabelen og leddet. `e` og `i` leses som konstanter av parseren, men er her navn.
fn index_of(term: &Expr, index: &Expr) -> Result<(String, Expr)> {
    match index {
        Expr::Symbol(s) => Ok((s.clone(), term.clone())),
        Expr::Constant(c @ (Constant::E | Constant::I)) => {
            let name = if *c == Constant::E { "e" } else { "i" };
            let symbol = Expr::symbol(name);
            let body =
                convert::replace(term, &|x| matches!(x, Expr::Constant(k) if k == c), &symbol);
            Ok((name.to_owned(), body))
        }
        _ => invalid(msg!("cas.seriesVariable")),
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
        return invalid(msg!("cas.seriesBoundsVariable"));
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
            invalid(msg!("cas.seriesBoundsSize"))
        }
        _ => invalid(msg!("cas.seriesBoundsInteger")),
    }
}

fn run(kind: Kind, term: &Expr, index: &Expr, from: &Expr, to: &Expr) -> Result<Expr> {
    let (var, body) = index_of(term, index)?;
    if matches!(
        body,
        Expr::Equation { .. } | Expr::Relation { .. } | Expr::List(_) | Expr::Assign { .. }
    ) || solve::has_unreal_constant(&body)
    {
        return invalid(msg!("cas.seriesTerm"));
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
        return unsupported(msg!("cas.productIntegers"));
    }
    let (lower, a) = match from {
        Bound::Whole(a) => (node::n(a), Some(a)),
        Bound::Symbolic(n) => (n, None),
        Bound::Infinite => return unsupported(msg!("cas.lowerInfinite")),
    };
    let upper = match to {
        Bound::Whole(b) => node::n(b),
        Bound::Symbolic(n) => n,
        Bound::Infinite => node::inf(),
    };
    if let Some(v) = closed(&body, &var, &lower, &upper, a)? {
        return Ok(v);
    }
    if let Some(v) = known(&body, &var, &lower, &upper, a)? {
        return Ok(v);
    }
    unsupported(msg!("cas.noClosedForm"))
}

/// `b^(αk + β)` med heltallig `α`: kvotienten `b^α` og faktoren `b^β` foran. En ikke-heltallig
/// `β` krever positiv `b`.
fn exponential(b: &Node, x: &Node, var: &str) -> Option<(Node, Node)> {
    let slope = simplify(&calculus::differentiate(x, var).ok()?).ok()?;
    let alpha = slope.as_num().filter(|r| r.is_integer())?.clone();
    let beta = simplify(&x.subs(var, &node::n(0))).ok()?;
    let line = node::add(vec![node::mul(vec![slope.clone(), node::sym(var)]), beta.clone()]);
    if !simplify::is_zero(&node::sub(x.clone(), line)) {
        return None;
    }
    let integral = beta.as_num().is_some_and(BigRational::is_integer);
    if !integral && !sign::positive(b, &Assumptions::default()) {
        return None;
    }
    Some((node::pow(b.clone(), node::num(alpha)), node::pow(b.clone(), beta)))
}

/// De kjente potensrekkene `Σ c·zⁿ/n` (fra `n ≥ 1`) og `Σ c·zⁿ/n!` (fra `n ≥ 0`), og delsummer
/// av logaritmer som teleskoperer. `lower` er `Some` bare når nedre grense er et helt tall.
fn known(
    body: &Expr,
    var: &str,
    lower: &Node,
    upper: &Node,
    from: Option<i64>,
) -> Result<Option<Expr>> {
    let Ok(node) = convert::from_expr(body) else { return Ok(None) };
    let node = simplify(&node)?;
    if *upper != node::inf() {
        return telescoping_ln(&node, var, lower, upper, from);
    }
    let Some(from) = from.filter(|a| (0..=SYMBOLIC_TERMS).contains(a)) else { return Ok(None) };
    let factors = match &node {
        Node::Mul(f) => f.clone(),
        other => vec![other.clone()],
    };
    let (mut coefficient, mut ratio) = (Vec::new(), Vec::new());
    let (mut inverse, mut factorial) = (false, false);
    for f in factors {
        if !f.depends_on(var) {
            coefficient.push(f);
            continue;
        }
        let is_var = |n: &Node| matches!(n, Node::Sym(s) if s == var);
        let minus_one = |x: &Node| x.as_num().is_some_and(|r| *r == -BigRational::one());
        match &f {
            Node::Pow(b, x) if is_var(b) && minus_one(x) => inverse = true,
            Node::Pow(b, x)
                if minus_one(x)
                    && matches!(&**b, Node::Func(name, a) if name == "factorial" && a.len() == 1 && is_var(&a[0])) =>
            {
                factorial = true;
            }
            Node::Pow(b, x) if !b.depends_on(var) => {
                let Some((q, c)) = exponential(b, x, var) else { return Ok(None) };
                ratio.push(q);
                coefficient.push(c);
            }
            _ => return Ok(None),
        }
    }
    if inverse == factorial {
        return Ok(None);
    }
    let c = node::mul(coefficient);
    let z = simplify(&node::mul(ratio))?;
    let none = Assumptions::default();
    let mut conditions = Vec::new();
    let head =
        |term: &dyn Fn(i64) -> Node, stop: i64| node::add((0..stop).map(term).collect::<Vec<_>>());
    let value = if factorial {
        // Σ zⁿ/n! = e^z for alle z.
        let missing = head(
            &|n| node::div(node::pow(z.clone(), node::n(n)), node::n((1..=n).product::<i64>())),
            from,
        );
        node::sub(node::pow(node::e(), z.clone()), missing)
    } else {
        if from < 1 {
            return Ok(None);
        }
        let diverges = if z.has_symbols() {
            sign::nonneg(&node::sub(node::func1("abs", z.clone()), node::n(1)), &none)
        } else {
            numeric::value(&z).is_none_or(|v| v >= 1.0 - 1e-12 || v < -1.0 - 1e-12)
        };
        if diverges {
            return unsupported(msg!("cas.seriesDiverges"));
        }
        if z.has_symbols() {
            let size = node::func1("abs", z.clone());
            conditions.push(Expr::relation(RelOp::Lt, convert::to_expr(&size)?, Expr::int(1)));
        }
        let missing = head(
            &|n| {
                if n == 0 {
                    node::n(0)
                } else {
                    node::div(node::pow(z.clone(), node::n(n)), node::n(n))
                }
            },
            from,
        );
        // Σ_{n≥1} zⁿ/n = −ln(1 − z).
        let whole = if z.has_symbols() {
            node::neg(node::ln(node::sub(node::n(1), z.clone())))
        } else {
            node::ln(node::pow(node::sub(node::n(1), z.clone()), node::n(-1)))
        };
        node::sub(whole, missing)
    };
    let value = simplify(&node::mul(vec![c, value]))?;
    if value == Node::Undefined {
        return Ok(None);
    }
    let shown = convert::to_expr(&value)?;
    if conditions.is_empty() {
        return Ok(Some(shown));
    }
    conditions.insert(0, shown);
    Ok(Some(Expr::call(condition::WHEN, conditions)))
}

/// `Σ_{k=a}^{b} c·ln R(k)` når `R(k) = u(k+1)/u(k)` for et produkt `u` av potenser av `k + s`
/// med heltallig `s`: summen er `c·(ln u(b+1) − ln u(a))`.
fn telescoping_ln(
    term: &Node,
    var: &str,
    lower: &Node,
    upper: &Node,
    from: Option<i64>,
) -> Result<Option<Expr>> {
    let Some(from) = from else { return Ok(None) };
    let (c, arg) = match term {
        Node::Func(name, a) if name == "ln" && a.len() == 1 => (node::n(1), a[0].clone()),
        Node::Mul(f) => {
            let logs: Vec<&Node> = f
                .iter()
                .filter(|x| matches!(x, Node::Func(name, a) if name == "ln" && a.len() == 1))
                .collect();
            let [Node::Func(_, a)] = logs.as_slice() else { return Ok(None) };
            let rest: Vec<Node> =
                f.iter().filter(|x| !matches!(x, Node::Func(n, _) if n == "ln")).cloned().collect();
            (node::mul(rest), a[0].clone())
        }
        _ => return Ok(None),
    };
    if c.depends_on(var) || arg.any(&|x| matches!(x, Node::Func(n, _) if n == "ln")) {
        return Ok(None);
    }
    let x = node::sym(var);
    let Some((top, bottom)) = UPoly::fraction_of(&arg, &x)? else { return Ok(None) };
    // Eksponent per heltallig forskyvning `s` i faktoren `k + s`.
    let mut exponents = std::collections::BTreeMap::<i64, i64>::new();
    let mut constant = BigRational::one();
    for (poly, sign) in [(&top, 1i64), (&bottom, -1)] {
        let (k, factors) = poly.factor();
        constant *= if sign > 0 { k } else { k.recip() };
        for (f, m) in factors {
            if f.degree() != 1 {
                return Ok(None);
            }
            let (alpha, beta) = (f.coeff(1), f.coeff(0));
            let shift = beta / &alpha;
            let Some(s) = shift.is_integer().then(|| shift.numer().to_i64()).flatten() else {
                return Ok(None);
            };
            if s.abs() > 50 {
                return Ok(None);
            }
            let power = i64::from(m) * sign;
            for _ in 0..m {
                constant *= if sign > 0 { alpha.clone() } else { alpha.recip() };
            }
            *exponents.entry(s).or_insert(0) += power;
        }
    }
    exponents.retain(|_, e| *e != 0);
    if !constant.is_one() || exponents.is_empty() || exponents.values().sum::<i64>() != 0 {
        return Ok(None);
    }
    // Alle faktorene må være positive for k ≥ a, så ln av produktet er summen av ln.
    let (min, max) =
        (*exponents.keys().next().unwrap_or(&0), *exponents.keys().last().unwrap_or(&0));
    if from + min < 1 {
        return Ok(None);
    }
    // u(k) = Π (k + s)^f_s med f_s = −Σ_{t ≤ s} e_t.
    let mut running = 0i64;
    let mut at_top = Vec::new();
    let mut at_low = Vec::new();
    for s in min..=max {
        running -= exponents.get(&s).copied().unwrap_or(0);
        if running == 0 {
            continue;
        }
        let f = node::n(running);
        let top_arg = node::add(vec![upper.clone(), node::n(1 + s)]);
        at_top.push(node::mul(vec![f.clone(), node::ln(top_arg)]));
        at_low.push(node::mul(vec![f, node::ln(node::n(from + s))]));
    }
    let _ = lower;
    let total = node::mul(vec![c, node::sub(node::add(at_top), node::add(at_low))]);
    let value = simplify(&total)?;
    if value == Node::Undefined {
        return Ok(None);
    }
    Ok(Some(convert::to_expr(&value)?))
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
                let (q, c) = exponential(b, x, var)?;
                ratio.push(q);
                coefficient.push(c);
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

/// Lukket form av `Σ_{k=a}^{b} body`, når leddet er et polynom pluss geometriske ledd.
fn closed(body: &Expr, var: &str, a: &Node, b: &Node, lower: Option<i64>) -> Result<Option<Expr>> {
    let Ok(node) = convert::from_expr(body) else { return Ok(None) };
    // Hull i definisjonsmengden (`(k² - 1)/(k - 1)`) ville forsvunnet i forenklingen.
    let mut constraints = Vec::new();
    constraint::as_written(body, var, &mut constraints);
    let none = Assumptions::default();
    let defined = constraints.iter().all(|c| c.proven(&none));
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
            return unsupported(msg!("cas.seriesDiverges"));
        }
        let degree = powers.iter().map(|(_, d)| *d).max().unwrap_or(0);
        let sums = power_sums(degree);
        let before = node::sub(a.clone(), node::n(1));
        for (c, d) in &powers {
            // 0^0 = 1, så konstante ledd telles som ellers.
            let range = node::sub(sums[*d].to_node(b), sums[*d].to_node(&before));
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
                if sign::nonneg(&node::sub(size.clone(), node::n(1)), &none) {
                    return unsupported(msg!("cas.geometricDiverges"));
                }
                conditions.push(Expr::relation(RelOp::Lt, convert::to_expr(&size)?, Expr::int(1)));
                // `r^k` med negativ k krever `r ≠ 0`.
                if lower.is_none_or(|k| k < 0) && !sign::nonzero(r, &none) {
                    conditions.push(Expr::relation(RelOp::Ne, convert::to_expr(r)?, Expr::int(0)));
                }
            } else if !small {
                return unsupported(msg!("cas.geometricQuotient"));
            }
            total.push(node::div(
                node::mul(vec![c.clone(), node::pow(r.clone(), a.clone())]),
                one_minus,
            ));
            continue;
        }
        if r.has_symbols() {
            conditions.push(Expr::relation(RelOp::Ne, convert::to_expr(r)?, Expr::int(1)));
            if lower.is_none_or(|k| k < 0) && !sign::nonzero(r, &none) {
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
        return unsupported(msg!("cas.tooManyTerms"));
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
        return unsupported(msg!("cas.unreliableSum"));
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
    constraint::as_written(body, var, &mut constraints);
    let mut terms = Vec::new();
    for k in from..from + count {
        if crate::budget::charge(200) {
            return Err(CasError::TooLarge);
        }
        let number = convert::rational_expr(&BigRational::from_integer(k.into()));
        let term = convert::rename(body, var, &number);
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
