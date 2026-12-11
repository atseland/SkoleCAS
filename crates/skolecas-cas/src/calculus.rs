//! Derivasjon og grenseverdier.

use num_traits::{One, Signed, Zero};
use skolecas_expr::msg;

use crate::constraint::{self, Constraint};
use crate::error::{CasError, Result, unsupported};
use crate::funcs;
use crate::growth;
use crate::mpoly;
use crate::node::{self, Cn, Node, func1};
use crate::numeric::{self, Fun};
use crate::simplify::{self, simplify};
use skolecas_num::limit::{Approach, approach, contradicted, far_points};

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

/// Er `f` bygget av potenser av `x` med konstante koeffisienter (minst én positiv potens)?
fn grows_like_power(f: &Node, x: &str) -> bool {
    let power = |g: &Node| match g {
        Node::Sym(s) => s == x,
        Node::Pow(b, e) => {
            matches!(&**b, Node::Sym(s) if s == x) && e.as_num().is_some_and(Signed::is_positive)
        }
        _ => false,
    };
    let term = |g: &Node| match g {
        Node::Mul(factors) => {
            factors.iter().any(power) && factors.iter().all(|h| power(h) || !h.depends_on(x))
        }
        other => power(other) || !other.depends_on(x),
    };
    match f {
        Node::Add(t) => t.iter().all(term) && t.iter().any(|g| g.depends_on(x)),
        other => other.depends_on(x) && term(other),
    }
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
                    && grows_like_power(e, x)
                    && at_infinity(e, x, positive).is_some_and(|l| direction(&l) == Some(-1)))
            };
            let tame = |g: &Node| {
                !g.depends_on(x)
                    || matches!(g, Node::Sym(_))
                    || matches!(g, Node::Func(n, a) if (n == "ln" || n == "lg")
                        && a.iter().all(|u| grows_like_power(u, x)))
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
                if **b == node::e() {
                    if s > 0 { node::inf() } else { node::n(0) }
                } else if b.as_num().is_some_and(|r| r.is_positive() && !r.is_one()) {
                    node::pow((**b).clone(), exp)
                } else {
                    return None;
                }
            } else if let Some(s) = direction(&base) {
                let k = exp.as_num()?;
                if k.is_zero() {
                    // ∞^0 er ubestemt.
                    return None;
                } else if k.is_negative() {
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
                (n, None) if funcs::has_jumps(n) => return None,
                (_, None) => node::func(name, vec![inner]),
            }
        }
        _ => return None,
    })
}

/// Har uttrykket ledd som endrer seg så sakte at de vanlige stikkprøvene kan lure oss:
/// logaritmer av noe som går mot `0` eller `∞`, eller potenser med svært liten eksponent?
fn creeps(f: &Node, x: &str, at: f64, side: f64) -> bool {
    f.any(&|n| match n {
        Node::Func(name, args) if matches!(name.as_str(), "ln" | "lg" | "log") => {
            let Some(u) = args.last().filter(|u| u.depends_on(x)) else { return false };
            let Ok(fun) = Fun::new(u, x) else { return true };
            far_points(at, side).any(|p| {
                let v = fun.at(p).abs();
                !(1e-6..=1e6).contains(&v)
            })
        }
        Node::Pow(b, e) => {
            b.depends_on(x)
                && e.as_num().is_some_and(|r| !r.is_zero() && r.abs() < crate::arith::frac(1, 10))
        }
        _ => false,
    })
}

fn numeric_limit(f: &Node, x: &str, at: f64) -> Result<Node> {
    numeric_limit_from(f, x, at, None)
}

/// Som [`numeric_limit`]; med `side` (`-1.0` eller `1.0`) følges bare den ene siden av et endelig punkt.
#[expect(clippy::float_cmp, reason = "nøyaktig likhet først, så toleranse")]
fn numeric_limit_from(f: &Node, x: &str, at: f64, side: Option<f64>) -> Result<Node> {
    if numeric::has_steps(f) && at.is_infinite() {
        return Err(CasError::NoLimit);
    }
    let fun = Fun::new(f, x)?;
    let value_at = |t: f64| fun.at(t);
    let follow = |side: f64| match approach(&value_at, at, side) {
        Approach::Value(v) if creeps(f, x, at, side) && contradicted(&value_at, at, side, v) => {
            Approach::Unknown
        }
        other => other,
    };
    let value = if at.is_infinite() {
        match follow(1.0) {
            Approach::Value(v) => v,
            _ => return Err(CasError::NoLimit),
        }
    } else if let Some(side) = side {
        match follow(side) {
            Approach::Value(v) => v,
            _ => return Err(CasError::NoLimit),
        }
    } else {
        match (follow(-1.0), follow(1.0)) {
            (Approach::Value(a), Approach::Value(b)) => {
                let close =
                    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-4 * a.abs().max(1.0);
                if a == b || close {
                    0.5 * a + 0.5 * b
                } else {
                    return Err(CasError::NoLimit);
                }
            }
            // Funksjonen finnes bare på den ene siden: grensen er den ensidige.
            (Approach::Outside, Approach::Value(v)) | (Approach::Value(v), Approach::Outside) => v,
            _ => return Err(CasError::NoLimit),
        }
    };
    if value.is_infinite() {
        return Ok(if value > 0.0 { node::inf() } else { node::neg(node::inf()) });
    }
    let rounded = numeric::round_significant(value, 6) + 0.0;
    let rational = num_rational::BigRational::from_float(rounded).ok_or(CasError::NoLimit)?;
    crate::budget::mark_approximated();
    Ok(node::num(rational))
}

/// Kan funksjonsverdien i punktet brukes som svar?
fn is_real(value: &Node) -> bool {
    value.has_symbols() || numeric::value(value).is_some()
}

/// Potenser på formen `0^0`, der innsetting ikke sier noe om grensen.
fn zero_to_zero(f: &Node, x: &str, a: &Node) -> bool {
    f.any(&|n| {
        matches!(n, Node::Pow(b, e) if b.depends_on(x) && e.depends_on(x)
            && simplify::is_zero(&b.subs(x, a)) && simplify::is_zero(&e.subs(x, a)))
    })
}

/// Fortegnet `g` til slutt får mot `±∞`.
fn sign_towards(g: &Node, x: &str, positive: bool) -> Option<i8> {
    if !g.depends_on(x) {
        return simplify::sign(g);
    }
    if let Some(s) = growth::eventual_sign(g, x, positive) {
        return Some(s);
    }
    let value = at_infinity(g, x, positive)?;
    if is_infinite(&value) {
        return Some(if node::split_coeff(&value).0.is_positive() { 1 } else { -1 });
    }
    simplify::sign(&value).filter(|s| *s != 0)
}

/// Er betingelsene oppfylt langt ute mot `±∞`? `Some(false)` når en av dem er brutt der, `None`
/// når det ikke kan avgjøres.
fn defined_towards(conditions: &[Constraint], x: &str, positive: bool) -> Option<bool> {
    let mut known = true;
    for c in conditions.iter().filter(|c| c.argument().depends_on(x)) {
        let sign = sign_towards(c.argument(), x, positive);
        match (c, sign) {
            // Nullpunkter lenger og lenger ute gir ingen grense, men det avgjøres ikke her.
            (Constraint::NonZero(_), _) => {}
            (_, Some(-1)) => return Some(false),
            (_, Some(_)) => {}
            (_, None) => known = false,
        }
    }
    known.then_some(true)
}

fn nowhere<T>() -> Result<T> {
    unsupported(msg!("cas.limitNoDomain"))
}

/// Feiler når uttrykket slik det er skrevet ikke er definert på veien mot `a = ±∞`.
pub(crate) fn require_defined_towards(conditions: &[Constraint], x: &str, a: &Node) -> Result<()> {
    if is_infinite(a)
        && defined_towards(conditions, x, node::split_coeff(a).0.is_positive()) == Some(false)
    {
        return nowhere();
    }
    Ok(())
}

/// Grensen ved et endelig punkt, bevist med vekstrangering etter `x = a ± 1/t`.
fn growth_at(f: &Node, x: &str, a: &Node) -> Option<Node> {
    let side = |direction: i64| -> Option<Option<Node>> {
        let step = node::mul(vec![node::n(direction), node::pow(node::sym(x), node::n(-1))]);
        let g = f.subs(x, &node::add(vec![a.clone(), step]));
        let mut conditions = Vec::new();
        constraint::domain(&g, &mut conditions).ok()?;
        match defined_towards(&conditions, x, true) {
            Some(true) => growth::limit(&g, x, true).map(Some),
            // Funksjonen finnes ikke på denne siden.
            Some(false) => Some(None),
            None => None,
        }
    };
    match (side(-1)?, side(1)?) {
        (Some(l), Some(r)) => (l == r).then_some(l),
        (Some(v), None) | (None, Some(v)) => Some(v),
        (None, None) => None,
    }
}

/// Ensidig grense av `f` når `x → a` ovenfra (`above`) eller nedenfra. Mot `±∞` finnes bare én side,
/// så der er svaret den vanlige grensen.
pub(crate) fn limit_from(f: &Node, x: &str, a: &Node, above: bool) -> Result<(Node, bool)> {
    let f = simplify(f)?;
    if !f.depends_on(x) || is_infinite(a) {
        return limit(&f, x, a);
    }
    let direction = if above { 1 } else { -1 };
    let step = node::mul(vec![node::n(direction), node::pow(node::sym(x), node::n(-1))]);
    let g = f.subs(x, &node::add(vec![a.clone(), step]));
    let mut conditions = Vec::new();
    if constraint::domain(&g, &mut conditions).is_ok()
        && defined_towards(&conditions, x, true) == Some(false)
    {
        return nowhere();
    }
    // Som den tosidige grensen: der uttrykket er definert og glatt, er grensen verdien. Det gir
    // også svar med parametre (`a x² + 3x − 4` mot −2 gir `4a − 10`).
    let jumps = numeric::has_steps(&f) || f.any(&|n| matches!(n, Node::Func(m, _) if m == "acot"));
    if !jumps && !zero_to_zero(&f, x, a) {
        let direct = f.subs(x, a);
        if direct != Node::Undefined && !direct.any(&|n| *n == Node::Const(Cn::Inf)) {
            let direct = simplify(&direct)?;
            if is_real(&direct) {
                return Ok((direct, true));
            }
        }
    }
    if !numeric::has_steps(&f)
        && let Some(v) = growth::limit(&g, x, true)
    {
        return Ok((simplify(&v)?, true));
    }
    let at = numeric::value(a).ok_or(CasError::NoLimit)?;
    numeric_limit_from(&f, x, at, Some(f64::from(direction as i32))).map(|v| (v, false))
}

/// Grenseverdien av `f` når `x → a`. Det andre resultatet er usant for numeriske anslag.
pub(crate) fn limit(f: &Node, x: &str, a: &Node) -> Result<(Node, bool)> {
    let f = simplify(f)?;
    if !f.depends_on(x) {
        return Ok((f, true));
    }
    if is_infinite(a) {
        let positive = node::split_coeff(a).0.is_positive();
        let mut conditions = Vec::new();
        // Funksjoner uten uttrykkbar definisjonsmengde får ingen betingelser her.
        let _ = constraint::domain(&f, &mut conditions);
        match defined_towards(&conditions, x, positive) {
            Some(false) => return nowhere(),
            Some(true) => {
                if let Some(v) = rational_at_infinity(&f, x, positive)? {
                    return Ok((v, true));
                }
                if let Some(v) = at_infinity(&f, x, positive) {
                    return Ok((simplify(&v)?, true));
                }
                if let Some(v) = growth::limit(&f, x, positive) {
                    return Ok((simplify(&v)?, true));
                }
            }
            // Uavklart definisjonsmengde: bare stikkprøvene får svare.
            None => {}
        }
        let at = if positive { f64::INFINITY } else { f64::NEG_INFINITY };
        return numeric_limit(&f, x, at).map(|v| (v, false));
    }
    let at = numeric::value(a);
    // Funksjoner med sprang kan ikke bare settes inn i.
    let jumps = numeric::has_steps(&f) || f.any(&|n| matches!(n, Node::Func(m, _) if m == "acot"));
    if jumps || zero_to_zero(&f, x, a) {
        return numeric_limit(&f, x, at.ok_or(CasError::NoLimit)?).map(|v| (v, false));
    }
    let direct = f.subs(x, a);
    if direct != Node::Undefined && !direct.any(&|n| *n == Node::Const(Cn::Inf)) {
        let direct = simplify(&direct)?;
        if is_real(&direct) {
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
        if !simplify::is_zero(&q) {
            let value = simplify(&node::div(p, q))?;
            if is_real(&value) {
                return Ok((value, true));
            }
            break;
        }
        if !simplify::is_zero(&p) {
            break;
        }
        top = simplify(&differentiate(&top, x)?)?;
        bottom = simplify(&differentiate(&bottom, x)?)?;
    }
    let Some(at) = at else {
        return Err(CasError::NoLimit);
    };
    if !numeric::has_steps(&f)
        && let Some(v) = growth_at(&f, x, a)
    {
        return Ok((simplify(&v)?, true));
    }
    numeric_limit(&f, x, at).map(|v| (v, false))
}
