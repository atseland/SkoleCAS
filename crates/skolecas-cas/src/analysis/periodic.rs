//! Punkter som kommer i en uendelig familie: `sin(x) = 0` har løsningene `k·π`. Likningen løses
//! én gang for hele tallinja; familien kan så settes inn for de heltallene som gir punkter i
//! et utsnitt, uten å løse likningen på nytt.

use super::{PointKind, kinks, sides};
use crate::calculus;
use crate::constraint::Constraint;
use crate::convert;
use crate::error::Result;
use crate::node::{self, Node};
use crate::numeric::Fun;
use crate::simplify::simplify;
use crate::solve::{self, Domain, KLimits, Root, Test};

/// Punkter `x(k)` for hvert heltall `k`, med verdien funksjonen har der.
pub(crate) struct Family {
    pub param: String,
    pub x: Node,
    /// Funksjonen satt inn i `x(k)`, ikke forenklet.
    pub value: Node,
    /// Topp eller bunn; `None` for nullpunkter.
    pub kind: Option<PointKind>,
    /// `x(0)` og avstanden mellom to etterfølgende punkter. `x` er lineær i `k`.
    pub origin: f64,
    pub step: f64,
    /// Heltallene `k` familien gjelder for, fra definisjonsmengden (`x ≥ 0` gir `k ≥ 0`).
    pub limits: KLimits,
}

/// De endelig mange punktene og familiene ved siden av dem.
pub(crate) struct Found {
    pub fixed: Vec<Root>,
    pub families: Vec<Family>,
}

/// `x(k)` som tall, når `x` er lineær i `k` (`π/6 + k·2π`).
pub(crate) fn linear_in(x: &Node, param: &str) -> Option<(f64, f64)> {
    let fun = Fun::new(x, param).ok()?;
    let at: Vec<f64> = (0..4).map(|k| fun.at(f64::from(k))).collect();
    let step = at[1] - at[0];
    let tolerance = 1e-9 * at.iter().fold(1.0, |m: f64, v| m.max(v.abs()));
    let straight = at.iter().all(|v| v.is_finite())
        && (at[2] - at[1] - step).abs() <= tolerance
        && (at[3] - at[2] - step).abs() <= tolerance;
    (straight && step.abs() > 1e-12).then_some((at[0], step))
}

fn family(x: &Node, param: &str, f: &Node, var: &str, kind: Option<PointKind>) -> Option<Family> {
    let (origin, step) = linear_in(x, param)?;
    Some(Family {
        param: param.to_owned(),
        x: x.clone(),
        value: f.subs(var, x),
        kind,
        origin,
        step,
        limits: KLimits::default(),
    })
}

/// Grensene definisjonsmengden `domain` setter på familien. Medlemmene prøves rundt stedet der
/// familien krysser en kant av definisjonsmengden.
fn limit(
    mut family: Family,
    f: &Node,
    var: &str,
    (domain, strict): (&[Constraint], bool),
) -> Option<Family> {
    if domain.is_empty() {
        return Some(family);
    }
    let center = solve::boundaries(domain, var)
        .first()
        .map_or(0, |b| ((b - family.origin) / family.step).round() as i64);
    let mut root = Root::exact(family.x.clone());
    root.param = Some(family.param.clone());
    let test = Test { conditions: domain, guards: &[], f, var };
    match solve::family_limits(&root, &test, center) {
        Some(limits) => family.limits = limits,
        // Definisjonsmengden gjentar seg (`tan`) eller kan ikke leses som grenser: medlemmer
        // utenfor er ikke definert, og punktene sjekkes ett for ett når de settes inn.
        None if strict => return None,
        None => {}
    }
    Some(family)
}

/// Løsningene av `f = 0` når noen av dem har en heltallsparameter. `None` når likningen ikke lar
/// seg løse, ikke har slike løsninger, eller en familie ikke er lineær i parameteren.
pub(crate) fn zeros(
    f: &Node,
    var: &str,
    domain: &[Constraint],
    strict: bool,
) -> Result<Option<Found>> {
    let Ok(roots) = solve::equation(&convert::to_expr(f)?, var, Domain::Real) else {
        return Ok(None);
    };
    if roots.all {
        return Ok(None);
    }
    let mut found = Found { fixed: Vec::new(), families: Vec::new() };
    for root in roots.list {
        match root.param.clone() {
            Some(param) => {
                let made = family(&root.value, &param, f, var, None)
                    .and_then(|fam| limit(fam, f, var, (domain, strict)));
                match made {
                    Some(family) => found.families.push(family),
                    None => return Ok(None),
                }
            }
            None if domain.iter().all(|c| c.holds(var, &root)) => found.fixed.push(root),
            None => {}
        }
    }
    Ok((!found.families.is_empty()).then_some(found))
}

/// Typen på punktet `at` der `d = f'` er null: topp, bunn eller terrasse.
fn kind_at(d: &Node, var: &str, at: f64, others: &[f64]) -> Result<Option<PointKind>> {
    Ok(match sides(d, var, at, others)? {
        (Some(true), Some(false)) => Some(PointKind::Maximum),
        (Some(false), Some(true)) => Some(PointKind::Minimum),
        (Some(a), Some(b)) if a == b => Some(PointKind::Terrace),
        _ => None,
    })
}

/// Topp- og bunnpunktene til `f` når alle nullpunktene til `f'` er familier. Typen skifter
/// gjerne mellom annenhvert punkt (`cos(x) = 0` gir `π/2 + k·π`), så en familie deles i to når
/// det trengs. `None` når `f'` har andre nullpunkter, en knekk, eller typene ikke gjentar seg.
pub(crate) fn extrema(
    f: &Node,
    var: &str,
    (domain, strict): (&[Constraint], bool),
) -> Result<Option<Vec<Family>>> {
    let f = simplify(f)?;
    let d = calculus::derivative(&f, var, 1)?;
    if d.is_zero() || !kinks(&f, &d, var, None).is_ok_and(|k| k.is_empty()) {
        return Ok(None);
    }
    let Ok(roots) = solve::equation(&convert::to_expr(&d)?, var, Domain::Real) else {
        return Ok(None);
    };
    if roots.all || roots.list.is_empty() || roots.list.iter().any(|r| r.param.is_none()) {
        return Ok(None);
    }
    let mut out = Vec::new();
    for root in &roots.list {
        let Some(param) = root.param.clone() else { return Ok(None) };
        let member = |k: i64| root.value.subs(&param, &node::n(k));
        let xs: Vec<Node> = (-1..=6).map(member).collect();
        let values: Vec<f64> = xs.iter().filter_map(crate::numeric::value).collect();
        if values.len() != xs.len() {
            return Ok(None);
        }
        let mut kinds = Vec::new();
        for at in values.iter().skip(1) {
            match kind_at(&d, var, *at, &values)? {
                Some(kind) => kinds.push(kind),
                None => return Ok(None),
            }
        }
        // Kjenner igjen et mønster med periode 1 eller 2, også for de siste punktene.
        if kinds.len() < 4 || (0..kinds.len() - 2).any(|i| kinds[i] != kinds[i + 2]) {
            return Ok(None);
        }
        let split = |r: i64, kind: PointKind| -> Option<Family> {
            // `x(2j + r)` i parameteren `j`.
            let value = node::add(vec![node::mul(vec![node::n(2), node::sym(&param)]), node::n(r)]);
            family(&root.value.subs(&param, &value), &param, &f, var, Some(kind))
        };
        if kinds[0] == kinds[1] {
            out.extend(family(&root.value, &param, &f, var, Some(kinds[0])));
        } else {
            out.extend(split(0, kinds[0]));
            out.extend(split(1, kinds[1]));
        }
    }
    out.retain(|family| matches!(family.kind, Some(PointKind::Maximum | PointKind::Minimum)));
    let mut limited = Vec::new();
    for family in out {
        match limit(family, &f, var, (domain, strict)) {
            Some(family) => limited.push(family),
            None => return Ok(None),
        }
    }
    Ok(Some(limited))
}
