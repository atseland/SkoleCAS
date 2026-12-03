//! Derivasjon og grenseverdier.

use num_traits::{One, Signed, Zero};

use crate::condition;
use crate::error::{CasError, Result, unsupported};
use crate::growth;
use crate::mpoly;
use crate::node::{self, Cn, Node, func1};
use crate::numeric::{self, Fun};
use crate::simplify::{self, simplify};
use crate::solve::Constraint;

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
                ("floor" | "ceil" | "round" | "sign", None) => return None,
                (_, None) => node::func(name, vec![inner]),
            }
        }
        _ => return None,
    })
}

/// Resultatet av å følge funksjonen mot et punkt fra én side.
enum Approach {
    Value(f64),
    /// Udefinert i hele nabolaget på denne siden.
    Outside,
    Unknown,
}

/// To anslag som stemmer overens. Toleransen er relativ: en funksjon med små verdier er ikke
/// dermed konstant.
fn agree(a: f64, b: f64) -> bool {
    (a - b).abs() <= 2e-5 * a.abs().min(b.abs())
}

fn largest(group: &[f64]) -> f64 {
    group.iter().fold(0.0, |m, v| f64::max(m, v.abs()))
}

/// Minst halveres de største verdiene for hver tierpotens helt ut, og blir de mye mindre?
fn vanishes(groups: &[Vec<f64>]) -> bool {
    let Some(tail) = groups.get(3..).filter(|t| t.len() >= 3) else { return false };
    let sizes: Vec<f64> = tail.iter().map(|g| largest(g)).collect();
    sizes.iter().all(|v| v.is_finite())
        && sizes.windows(2).all(|w| w[1] <= 0.5 * w[0])
        && sizes[sizes.len() - 1] <= 1e-2 * sizes[0]
}

/// Følg funksjonen mot punktet og se om verdiene stabiliserer seg.
///
/// I hver størrelsesorden prøves flere punkter med ulike faktorer, slik at svingende funksjoner
/// (`sin(πx)` i heltallene) ikke ser konstante ut. Når verdiene først har stabilisert seg, må de
/// holde seg der; ellers er det enten ingen grense eller utslokning, og vi gir opp.
fn approach(fun: &Fun, at: f64, side: f64) -> Approach {
    // Irrasjonale faktorer: store multipler skal ikke bli heltall.
    const FACTORS: [f64; 6] = [
        1.0,
        std::f64::consts::SQRT_2,
        std::f64::consts::LOG2_E,
        std::f64::consts::LN_10,
        std::f64::consts::PI,
        4.236_067_977_499_79,
    ];
    let groups: Vec<Vec<f64>> = (1..=9)
        .map(|k| {
            let scale = 10f64.powi(k);
            FACTORS
                .iter()
                .map(|m| {
                    if at.is_infinite() {
                        fun.at(at.signum() * scale * m)
                    } else {
                        fun.at(at + side * m / scale)
                    }
                })
                .collect()
        })
        .collect();
    if groups[3..].iter().flatten().all(|v| v.is_nan()) && !at.is_infinite() {
        return Approach::Outside;
    }
    // Mot uendelig gir overløp ofte `∞ − ∞`; da brukes verdiene før det skjer.
    let usable = groups.iter().take_while(|g| g.iter().all(|v| !v.is_nan())).count();
    if usable < if at.is_infinite() { 2 } else { groups.len() } {
        return Approach::Unknown;
    }
    let groups = &groups[..usable];
    if vanishes(groups) {
        return Approach::Value(0.0);
    }
    let bounds = |g: &[f64]| {
        g.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)))
    };
    let first = if usable < 4 { 0 } else { 2 };
    for k in first..groups.len() - 1 {
        let (a, b) = bounds(&groups[k]);
        let (c, d) = bounds(&groups[k + 1]);
        let (low, high) = (a.min(c), b.max(d));
        if !(low.is_finite() && high.is_finite() && agree(low, high)) {
            continue;
        }
        let value = groups[k + 1][0];
        if !groups[k + 2..].iter().flatten().all(|v| agree(*v, value)) {
            return Approach::Unknown;
        }
        // Gruppen med minst spredning ligger nærmest grensen, før avrundingsstøyen tar over.
        let spread = |g: &&Vec<f64>| {
            let (a, b) = bounds(g);
            b - a
        };
        let best = groups[k + 1..].iter().min_by(|a, b| spread(a).total_cmp(&spread(b)));
        return Approach::Value(best.map_or(value, |g| g[0]));
    }
    if diverges(groups) {
        let positive = groups[groups.len() - 1][0] > 0.0;
        return Approach::Value(if positive { f64::INFINITY } else { f64::NEG_INFINITY });
    }
    Approach::Unknown
}

/// Avstander (fra punktet, eller ut fra origo) for stikkprøver langt forbi de vanlige.
const FAR: [i32; 5] = [12, 20, 40, 90, 200];

fn far_points(at: f64, side: f64) -> impl Iterator<Item = f64> {
    FAR.into_iter().filter_map(move |k| {
        if at.is_infinite() {
            return Some(at.signum() * 10f64.powi(k));
        }
        let x = at + side * 10f64.powi(-k);
        (x != at).then_some(x)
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

/// Motsier stikkprøver langt ute anslaget? Bare brukt for funksjoner som [`creeps`]; for andre
/// er verdiene der ute oftest ødelagt av utslokning.
fn contradicted(fun: &Fun, at: f64, side: f64, value: f64) -> bool {
    let mut size = 0.0;
    far_points(at, side).map(|p| fun.at(p)).filter(|w| !w.is_nan()).any(|w| {
        if value.is_infinite() {
            let wrong = (w > 0.0) != (value > 0.0) || w.abs() < size;
            size = w.abs();
            wrong
        } else if value == 0.0 {
            w.abs() > 1e-6
        } else {
            !agree(w, value)
        }
    })
}

/// Vokser tallverdiene over alle grenser, med samme fortegn?
fn diverges(groups: &[Vec<f64>]) -> bool {
    let Some(last) = groups.last() else { return false };
    let positive = last[0] > 0.0;
    let tail = &groups[1..];
    if !tail.iter().flatten().all(|v| *v != 0.0 && (*v > 0.0) == positive) {
        return false;
    }
    let all: Vec<(f64, f64)> = groups
        .iter()
        .map(|g| {
            g.iter().fold((f64::INFINITY, 0.0), |(a, b), v| (a.min(v.abs()), f64::max(b, v.abs())))
        })
        .collect();
    let ranges = &all[1..];
    let growing = ranges
        .windows(2)
        .all(|w| (w[0].0.is_infinite() && w[1].0.is_infinite()) || w[1].0 > w[0].1);
    if !growing {
        return false;
    }
    // Potens- eller eksponentialvekst. Et overløp alene sier ingenting: verdiene før må ha
    // vokst kraftig.
    let strong = all.windows(2).any(|w| w[1].1.is_finite() && w[1].0 > 3.0 * w[0].1);
    if strong && ranges[ranges.len() - 1].0 > 1e6 {
        return true;
    }
    // Logaritmisk vekst: like store tillegg for hver tierpotens.
    let steps: Vec<f64> = tail.windows(2).map(|w| w[1][0].abs() - w[0][0].abs()).collect();
    steps.iter().all(|s| s.is_finite() && *s > 0.1)
        && steps.windows(2).skip(1).all(|w| w[1] > 0.98 * w[0])
}

fn numeric_limit(f: &Node, x: &str, at: f64) -> Result<Node> {
    if numeric::has_steps(f) && at.is_infinite() {
        return Err(CasError::NoLimit);
    }
    let fun = Fun::new(f, x)?;
    let follow = |side: f64| match approach(&fun, at, side) {
        Approach::Value(v) if creeps(f, x, at, side) && contradicted(&fun, at, side, v) => {
            Approach::Unknown
        }
        other => other,
    };
    let value = if at.is_infinite() {
        match follow(1.0) {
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
    num_rational::BigRational::from_float(rounded).map(node::num).ok_or(CasError::NoLimit)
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
    unsupported("Grensen finnes ikke: funksjonen er ikke definert når variabelen går den veien.")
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
        condition::domain(&g, &mut conditions).ok()?;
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
        let _ = condition::domain(&f, &mut conditions);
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
