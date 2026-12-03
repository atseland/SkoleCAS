//! Derivasjon og grenseverdier.

use num_traits::Signed;

use crate::error::{CasError, Result};
use crate::mpoly;
use crate::node::{self, Cn, Node, func1};
use crate::numeric::{self, Fun};
use crate::simplify::{self, simplify};

fn describe(node: &Node) -> String {
    crate::convert::to_expr(node).map(|e| skolecas_expr::to_text(&e)).unwrap_or_default()
}

/// Den deriverte uten etterfølgende forenkling.
pub(crate) fn differentiate(f: &Node, x: &str) -> Result<Node> {
    if !f.depends_on(x) {
        return Ok(node::n(0));
    }
    Ok(match f {
        Node::Sym(_) => node::n(1),
        Node::Add(t) => node::add(t.iter().map(|t| differentiate(t, x)).collect::<Result<_>>()?),
        Node::Mul(factors) => {
            let mut terms = Vec::new();
            for (i, factor) in factors.iter().enumerate() {
                if !factor.depends_on(x) {
                    continue;
                }
                let mut product = factors.clone();
                product[i] = differentiate(factor, x)?;
                terms.push(node::mul(product));
            }
            node::add(terms)
        }
        Node::Pow(b, e) => {
            let (b, e) = (&**b, &**e);
            if !e.depends_on(x) {
                node::mul(vec![
                    e.clone(),
                    node::pow(b.clone(), node::sub(e.clone(), node::n(1))),
                    differentiate(b, x)?,
                ])
            } else if !b.depends_on(x) {
                node::mul(vec![f.clone(), node::ln(b.clone()), differentiate(e, x)?])
            } else {
                // (b^e)' = b^e · (e'·ln b + e·b'/b)
                let first = node::mul(vec![differentiate(e, x)?, node::ln(b.clone())]);
                let second = node::mul(vec![e.clone(), node::div(differentiate(b, x)?, b.clone())]);
                node::mul(vec![f.clone(), node::add(vec![first, second])])
            }
        }
        Node::Func(name, args) => {
            let outer = match (name.as_str(), args.as_slice()) {
                ("log", [b, u]) => {
                    if b.depends_on(x) {
                        return differentiate(
                            &node::div(node::ln(u.clone()), node::ln(b.clone())),
                            x,
                        );
                    }
                    let inverse =
                        node::pow(node::mul(vec![u.clone(), node::ln(b.clone())]), node::n(-1));
                    return Ok(node::mul(vec![inverse, differentiate(u, x)?]));
                }
                (_, [u]) => derivative_of(name, u)
                    .ok_or_else(|| CasError::CannotDifferentiate(describe(f)))?,
                _ => return Err(CasError::CannotDifferentiate(describe(f))),
            };
            node::mul(vec![outer, differentiate(&args[0], x)?])
        }
        _ => return Err(CasError::CannotDifferentiate(describe(f))),
    })
}

/// `g'(u)` for de elementære funksjonene.
fn derivative_of(name: &str, u: &Node) -> Option<Node> {
    let square = || node::pow(u.clone(), node::n(2));
    let inverse = |a: Node| node::pow(a, node::n(-1));
    let inverse_root = |a: Node| node::pow(a, node::ratio(-1, 2));
    let one_minus = || node::sub(node::n(1), square());
    Some(match name {
        "sin" => func1("cos", u.clone()),
        "cos" => node::neg(func1("sin", u.clone())),
        "tan" => node::pow(func1("cos", u.clone()), node::n(-2)),
        "cot" => node::neg(node::pow(func1("sin", u.clone()), node::n(-2))),
        "sec" => node::mul(vec![
            func1("sin", u.clone()),
            node::pow(func1("cos", u.clone()), node::n(-2)),
        ]),
        "csc" => node::mul(vec![
            node::n(-1),
            func1("cos", u.clone()),
            node::pow(func1("sin", u.clone()), node::n(-2)),
        ]),
        "asin" => inverse_root(one_minus()),
        "acos" => node::neg(inverse_root(one_minus())),
        "atan" => inverse(node::add(vec![square(), node::n(1)])),
        "acot" => node::neg(inverse(node::add(vec![square(), node::n(1)]))),
        "sinh" => func1("cosh", u.clone()),
        "cosh" => func1("sinh", u.clone()),
        "tanh" => node::pow(func1("cosh", u.clone()), node::n(-2)),
        "asinh" => inverse_root(node::add(vec![square(), node::n(1)])),
        "acosh" => inverse_root(node::sub(square(), node::n(1))),
        "atanh" => inverse(one_minus()),
        "ln" => inverse(u.clone()),
        "lg" => inverse(node::mul(vec![u.clone(), node::ln(node::n(10))])),
        "abs" => node::div(u.clone(), func1("abs", u.clone())),
        _ => return None,
    })
}

/// Derivert av orden `order`, forenklet.
pub(crate) fn derivative(f: &Node, x: &str, order: u32) -> Result<Node> {
    if order > 20 {
        return Err(CasError::TooLarge);
    }
    let mut out = simplify(f)?;
    for _ in 0..order {
        out = simplify(&differentiate(&out, x)?)?;
        if out.size() > 3000 {
            return Err(CasError::TooLarge);
        }
    }
    Ok(out)
}

fn is_infinite(a: &Node) -> bool {
    node::split_coeff(a).1 == node::inf()
}

/// Ledende grad og koeffisient i et polynom i `x` med konstante koeffisienter.
fn leading(f: &mpoly::MPoly, gens: &mpoly::Gens, x: &str) -> Option<(u32, Node)> {
    let vars: Vec<usize> = f.vars().into_iter().filter(|i| gens.list[*i].depends_on(x)).collect();
    match vars.as_slice() {
        [] => Some((0, f.to_node(gens))),
        [v] if gens.list[*v] == node::sym(x) => {
            let top = f.coeffs(*v).pop()?;
            Some((f.degree(*v), top.to_node(gens)))
        }
        _ => None,
    }
}

fn rational_at_infinity(f: &Node, x: &str, positive: bool) -> Result<Option<Node>> {
    let (rat, gens) = mpoly::rational_form(f, false)?;
    let (Some((n, a)), Some((d, b))) = (leading(&rat.n, &gens, x), leading(&rat.d, &gens, x))
    else {
        return Ok(None);
    };
    if rat.n.is_zero() || n < d {
        return Ok(Some(node::n(0)));
    }
    let ratio = simplify(&node::div(a, b))?;
    if n == d {
        return Ok(Some(ratio));
    }
    let Some(s) = simplify::sign(&ratio) else { return Ok(None) };
    let flip = !positive && (n - d) % 2 == 1;
    let up = (s > 0) != flip;
    Ok(Some(if up { node::inf() } else { node::neg(node::inf()) }))
}

/// Grensen mot uendelig satt sammen av grensene til delene. `None` når formen er ubestemt.
fn at_infinity(f: &Node, x: &str, positive: bool) -> Option<Node> {
    let minus_infinity = || node::neg(node::inf());
    if !f.depends_on(x) {
        return Some(f.clone());
    }
    let go = |g: &Node| at_infinity(g, x, positive);
    let direction = |g: &Node| -> Option<i8> {
        if is_infinite(g) {
            Some(if node::split_coeff(g).0.is_positive() { 1 } else { -1 })
        } else {
            None
        }
    };
    Some(match f {
        Node::Sym(_) => {
            if positive {
                node::inf()
            } else {
                minus_infinity()
            }
        }
        Node::Add(t) => {
            let parts: Option<Vec<Node>> = t.iter().map(go).collect();
            let sum = node::add(parts?);
            if sum == Node::Undefined {
                return None;
            }
            sum
        }
        Node::Mul(factors) => {
            // Avtagende eksponentialfunksjoner slår potenser og logaritmer.
            let decaying = |g: &Node| {
                matches!(g, Node::Pow(b, e) if **b == node::e()
                    && at_infinity(e, x, positive).is_some_and(|l| direction(&l) == Some(-1)))
            };
            let tame = |g: &Node| {
                !g.depends_on(x)
                    || matches!(g, Node::Sym(_))
                    || matches!(g, Node::Func(n, _) if n == "ln" || n == "lg")
                    || matches!(g, Node::Pow(b, e) if matches!(**b, Node::Sym(_)) && !e.depends_on(x))
            };
            if factors.iter().any(decaying) && factors.iter().all(|g| decaying(g) || tame(g)) {
                return Some(node::n(0));
            }
            let parts: Vec<Node> = factors.iter().map(go).collect::<Option<_>>()?;
            if parts.iter().any(is_infinite) {
                let mut sign = 1;
                for p in &parts {
                    sign *= match direction(p) {
                        Some(s) => s,
                        None => simplify::sign(p).filter(|s| *s != 0)?,
                    };
                }
                if sign > 0 { node::inf() } else { minus_infinity() }
            } else {
                node::mul(parts)
            }
        }
        Node::Pow(b, e) => {
            let (base, exp) = (go(b)?, go(e)?);
            if let Some(s) = direction(&exp) {
                if **b != node::e() {
                    return None;
                }
                if s > 0 { node::inf() } else { node::n(0) }
            } else if let Some(s) = direction(&base) {
                let k = exp.as_num()?;
                if k.is_negative() {
                    node::n(0)
                } else if s > 0 {
                    node::inf()
                } else {
                    return None;
                }
            } else if base.is_zero() && !exp.as_num().is_some_and(Signed::is_positive) {
                return None;
            } else {
                node::pow(base, exp)
            }
        }
        Node::Func(name, args) => {
            let [u] = args.as_slice() else { return None };
            let inner = go(u)?;
            match (name.as_str(), direction(&inner)) {
                ("ln" | "lg", Some(1)) => node::inf(),
                ("atan", Some(s)) => node::mul(vec![node::ratio(i64::from(s), 2), node::pi()]),
                ("abs", Some(_)) => node::inf(),
                (_, Some(_)) => return None,
                ("ln" | "lg", None) if simplify::sign(&inner) != Some(1) => return None,
                ("floor" | "ceil" | "round" | "sign", None) => return None,
                (_, None) => node::func(name, vec![inner]),
            }
        }
        _ => return None,
    })
}

/// Følg funksjonen mot punktet og se om verdiene stabiliserer seg.
fn approach(fun: &Fun, at: f64, side: f64) -> Option<f64> {
    let values: Vec<f64> = (2..=9)
        .map(|k| {
            let h = 10f64.powi(-k);
            if at.is_infinite() { fun.at(at.signum() / h) } else { fun.at(at + side * h) }
        })
        .collect();
    let finite: Vec<f64> = values.iter().copied().take_while(|v| v.is_finite()).collect();
    if finite.len() < 3 {
        return (values.last() == Some(&f64::INFINITY)).then_some(f64::INFINITY);
    }
    let mut best: Option<(f64, f64)> = None;
    for w in finite.windows(2) {
        let change = (w[1] - w[0]).abs();
        if best.is_none_or(|(c, _)| change < c) {
            best = Some((change, w[1]));
        }
    }
    let (change, value) = best?;
    if change <= 1e-5 * value.abs().max(1.0) {
        return Some(value);
    }
    let last = finite[finite.len() - 1];
    let growing = finite.windows(2).all(|w| w[1].abs() > w[0].abs());
    (growing && last.abs() > 1e6).then(|| f64::INFINITY.copysign(last))
}

fn numeric_limit(f: &Node, x: &str, at: f64) -> Result<Node> {
    let fun = Fun::new(f, x)?;
    let right = (!(at == f64::INFINITY)).then(|| approach(&fun, at, 1.0));
    let left = (!(at == f64::NEG_INFINITY)).then(|| approach(&fun, at, -1.0));
    let value = match (left, right) {
        (Some(Some(a)), Some(Some(b))) if at.is_finite() => {
            if a == b || (a - b).abs() <= 1e-4 * a.abs().max(1.0) {
                0.5 * a + 0.5 * b
            } else {
                return Err(CasError::NoLimit);
            }
        }
        (None, Some(Some(v))) | (Some(Some(v)), None) => v,
        _ => return Err(CasError::NoLimit),
    };
    if value.is_infinite() {
        return Ok(if value > 0.0 { node::inf() } else { node::neg(node::inf()) });
    }
    let rounded = numeric::round_significant(value, 6) + 0.0;
    let rounded = if rounded.abs() < 1e-6 { 0.0 } else { rounded };
    num_rational::BigRational::from_float(rounded).map(node::num).ok_or(CasError::NoLimit)
}

/// Grenseverdien av `f` når `x → a`. Det andre resultatet er usant for numeriske anslag.
pub(crate) fn limit(f: &Node, x: &str, a: &Node) -> Result<(Node, bool)> {
    let f = simplify(f)?;
    if !f.depends_on(x) {
        return Ok((f, true));
    }
    if is_infinite(a) {
        let positive = node::split_coeff(a).0.is_positive();
        if let Some(v) = rational_at_infinity(&f, x, positive)? {
            return Ok((v, true));
        }
        if let Some(v) = at_infinity(&f, x, positive) {
            return Ok((simplify(&v)?, true));
        }
        let at = if positive { f64::INFINITY } else { f64::NEG_INFINITY };
        return numeric_limit(&f, x, at).map(|v| (v, false));
    }
    let at = numeric::value(a);
    // Funksjoner med sprang kan ikke bare settes inn i.
    let jumps = f.any(&|n| {
        matches!(n, Node::Func(name, _)
            if matches!(name.as_str(), "floor" | "ceil" | "round" | "sign" | "mod" | "If"))
    });
    if jumps {
        return numeric_limit(&f, x, at.ok_or(CasError::NoLimit)?).map(|v| (v, false));
    }
    let direct = f.subs(x, a);
    if direct != Node::Undefined && !direct.any(&|n| *n == Node::Const(Cn::Inf)) {
        let direct = simplify(&direct)?;
        if direct.has_symbols() || numeric::value(&direct).is_some() {
            return Ok((direct, true));
        }
    }
    // L'Hôpital på brøker av formen 0/0.
    let (rat, gens) = mpoly::rational_form(&f, false)?;
    let mut top = rat.n.to_node(&gens);
    let mut bottom = rat.d.to_node(&gens);
    for _ in 0..5 {
        let p = simplify(&top.subs(x, a));
        let q = simplify(&bottom.subs(x, a));
        let (Ok(p), Ok(q)) = (p, q) else { break };
        if !q.is_zero() {
            return Ok((simplify(&node::div(p, q))?, true));
        }
        if !p.is_zero() {
            break;
        }
        top = simplify(&differentiate(&top, x)?)?;
        bottom = simplify(&differentiate(&bottom, x)?)?;
    }
    let Some(at) = at else {
        return Err(CasError::NoLimit);
    };
    numeric_limit(&f, x, at).map(|v| (v, false))
}
