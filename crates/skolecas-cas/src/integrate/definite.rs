//! Bestemte integraler.

use super::*;

/// Ligger det en ikke-integrerbar singularitet inne i `(a, b)`?
fn singular_inside(f: &Node, expr_conditions: &[Constraint], x: &str, a: f64, b: f64) -> bool {
    let mut suspects: Vec<f64> = Vec::new();
    let mut targets: Vec<Node> = expr_conditions.iter().map(|c| c.argument().clone()).collect();
    if let Ok(d) = crate::factor::denominator(f) {
        targets.push(d);
    }
    for g in targets {
        if !g.depends_on(x) {
            continue;
        }
        let exact = solve::zeros(&g, x, Domain::Real, 0)
            .ok()
            .filter(|r| r.list.iter().all(|r| r.param.is_none()));
        match exact {
            Some(r) => suspects.extend(r.list.iter().filter_map(|r| numeric::value(&r.value))),
            None => {
                if let Ok(fun) = Fun::new(&g, x) {
                    suspects.extend(numeric::roots_in(&|t| fun.at(t), a, b));
                }
            }
        }
    }
    let Ok(fun) = Fun::new(f, x) else { return false };
    suspects.into_iter().filter(|s| *s >= a - 1e-12 && *s <= b + 1e-12).any(|s| {
        // |f| vokser minst som 1/|x − s| når singulariteten ikke er integrerbar.
        let side = |direction: f64| {
            let near = (fun.at(s + direction * 1e-6) * 1e-6).abs();
            let nearer = (fun.at(s + direction * 1e-9) * 1e-9).abs();
            let inside = s + direction * 1e-6 >= a && s + direction * 1e-6 <= b;
            inside && nearer.is_finite() && nearer > 1e-12 && nearer > 0.5 * near
        };
        side(1.0) || side(-1.0)
    })
}

/// Verdien i et endepunkt der ledd av typen `x·ln x` går mot null.
fn logarithmic_endpoint(primitive: &Node, x: &str, end: &Node) -> Option<Node> {
    let terms = match primitive {
        Node::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let is_log = |g: &Node| {
        let base = match g {
            Node::Pow(b, e) if e.as_num().is_some_and(Signed::is_positive) => &**b,
            other => other,
        };
        matches!(base, Node::Func(n, a) if (n == "ln" || n == "lg")
            && !a.iter().any(|a| a.any(&|y| matches!(y, Node::Pow(_, e) if e.has_symbols()))))
    };
    let mut values = Vec::new();
    for term in terms {
        let direct = term.subs(x, end);
        if direct != Node::Undefined {
            values.push(direct);
            continue;
        }
        let Node::Mul(factors) = &term else { return None };
        let (logs, others): (Vec<Node>, Vec<Node>) =
            factors.iter().cloned().partition(|g| is_log(g));
        let rest = node::mul(others).subs(x, end);
        if logs.is_empty() || rest == Node::Undefined || !simplify::is_zero(&rest) {
            return None;
        }
    }
    Some(node::add(values))
}

/// `√a·√b` som `√(a·b)` når begge rotuttrykkene er ikke-negative i hele intervallet (målt i
/// prøvepunkter). `None` når ingenting kan slås sammen.
fn merged_roots(f: &Node, x: &str, low: f64, high: f64) -> Option<Node> {
    fn radicand(g: &Node) -> Option<&Node> {
        match g {
            Node::Pow(b, e) if **e == node::ratio(1, 2) => Some(&**b),
            _ => None,
        }
    }
    let mut changed = false;
    let merged = f.map(&mut |c| merged_roots(c, x, low, high).unwrap_or_else(|| c.clone()));
    let out = match &merged {
        Node::Mul(factors) => {
            let (roots, rest): (Vec<Node>, Vec<Node>) =
                factors.iter().cloned().partition(|g| radicand(g).is_some());
            let sampled = |b: &Node| {
                Fun::new(b, x).is_ok_and(|fun| {
                    (1..8).all(|i| fun.at(low + (high - low) * f64::from(i) / 8.0) >= -1e-12)
                })
            };
            let bases: Vec<Node> = roots.iter().filter_map(|g| radicand(g).cloned()).collect();
            if bases.len() >= 2 && bases.iter().all(sampled) {
                let product = simplify(&simplify::expand(&node::mul(bases)).ok()?).ok()?;
                changed = true;
                let mut parts = rest;
                parts.push(node::sqrt(product));
                node::mul(parts)
            } else {
                merged.clone()
            }
        }
        _ => merged.clone(),
    };
    (changed || out != *f).then(|| simplify(&out).unwrap_or(out))
}

/// Bestemt integral. Det andre resultatet er usant når svaret er numerisk.
pub(crate) fn definite(
    f: &Node,
    conditions: &[Constraint],
    x: &str,
    a: &Node,
    b: &Node,
) -> Result<(Node, bool)> {
    if a == b {
        return Ok((node::n(0), true));
    }
    let f = simplify(f)?;
    let infinite = |n: &Node| node::split_coeff(n).1 == node::inf();
    let bound = |n: &Node| -> Option<f64> {
        if infinite(n) {
            return Some(f64::INFINITY.copysign(node::split_coeff(n).0.to_f64()?));
        }
        numeric::value(n)
    };
    let (low, high) = (bound(a), bound(b));
    if let (Some(low), Some(high)) = (low, high)
        && singular_inside(&f, conditions, x, low.min(high), low.max(high))
    {
        return Err(CasError::DivergentIntegral);
    }
    if let (Some(low), Some(high)) = (low, high)
        && constraint::broken_between(conditions, x, low.min(high), low.max(high))
    {
        // Integranden er udefinert i en del av intervallet. Da finnes ikke integralet, selv om
        // en antiderivert kan regnes ut i endepunktene.
        return Err(CasError::Undefined);
    }
    if let Some(value) = abs::split(&f, conditions, x, a, b) {
        return Ok((value, true));
    }
    let found = OnceCell::new();
    let hinted = OnceCell::new();
    let numeric_value = |low: f64, high: f64| -> Result<f64> {
        if !low.is_finite() || !high.is_finite() {
            return unsupported(msg!("cas.improperUnknown"));
        }
        // En integrand med meningsløse flyttallsverdier gir et meningsløst tall.
        if numeric::lost_period(&f) {
            return unsupported(msg!("cas.trigTooLarge"));
        }
        let fun = Fun::new(&f, x)?;
        let features = found.get_or_init(|| features(&f, x));
        let range = (low.min(high), low.max(high));
        let hints: &[f64] = match features {
            Some(_) => &[],
            None => hinted.get_or_init(|| peak_hints(&f, x, range)),
        };
        let known = quadrature::Known { features: features.as_deref(), hints };
        numeric::quadrature(&|t| fun.at(t), low, high, known, piecewise(&f))
    };
    // En antiderivert uten endelig grense viser at integralet divergerer.
    let diverges = Cell::new(false);
    let evaluate = |primitive: Node| -> Option<Node> {
        let at = |end: &Node| -> Option<Node> {
            if infinite(end) {
                let (v, exact) = calculus::limit(&primitive, x, end).ok()?;
                if exact && infinite(&v) {
                    diverges.set(true);
                }
                return (exact && !infinite(&v)).then_some(v);
            }
            let direct = primitive.subs(x, end);
            if direct != Node::Undefined {
                return Some(direct);
            }
            logarithmic_endpoint(&primitive, x, end).or_else(|| {
                calculus::limit(&primitive, x, end).ok().filter(|(_, e)| *e).map(|(v, _)| v)
            })
        };
        let value = simplify(&node::sub(at(b)?, at(a)?)).ok()?;
        // En konstant integrand har en antiderivert uten sprang, så det eksakte svaret står seg
        // selv om det ikke kan etterprøves i flyttall.
        if value.has_symbols() || (!f.depends_on(x) && numeric::lost_period(&value)) {
            return Some(value);
        }
        let v = numeric::value(&value)?;
        // Kontroller mot numerisk integrasjon: antideriverte kan ha sprang.
        if let (Some(low), Some(high)) = (low, high)
            && let Ok(check) = numeric_value(low, high)
            && (check - v).abs() > 1e-4 * v.abs().max(1.0)
        {
            return None;
        }
        Some(value)
    };
    let exact = antiderivative(&f, x).ok().and_then(&evaluate).or_else(|| {
        let merged = merged_roots(&f, x, low?, high?)?;
        antiderivative(&merged, x).ok().and_then(&evaluate)
    });
    if let Some(v) = exact {
        return Ok((v, true));
    }
    if diverges.get() {
        return Err(CasError::DivergentIntegral);
    }
    // Før tilnærming: `sqrt(g²)` er `abs(g)`, og `abs` faller bort der fortegnet er fast.
    if let Some(rewritten) = radical::square_roots(&f, x)
        && let Ok((value, true)) = definite(&rewritten, conditions, x, a, b)
    {
        return Ok((value, true));
    }
    let (Some(low), Some(high)) = (low, high) else { return Err(CasError::CannotIntegrate) };
    let v = numeric_value(low, high)?;
    let v = numeric::round_significant(v, 12);
    let rational = BigRational::from_float(v).ok_or(CasError::DivergentIntegral)?;
    crate::budget::mark_approximated();
    Ok((node::num(rational), false))
}
