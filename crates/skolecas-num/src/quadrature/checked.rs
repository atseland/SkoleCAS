//! Numerisk integrasjon for den symbolske motoren: dybde-først deling rundt kjente topper, og
//! svar bare når det kan stoles på. [`super::interval`] (grafen) deler etter størst feil og gir
//! alltid et tall med `converged`-flagg; de to gir ulike sifre og ulike avslag.

use super::rule::RULE_15;

/// Gauss–Kronrod 7/15 på ett delintervall: (verdi, feilanslag).
fn kronrod(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64) {
    let s = RULE_15.sample(f, a, b);
    (s.kronrod * s.half, ((s.kronrod - s.gauss) * s.half).abs())
}

/// Hvorfor integralet ikke fikk noen verdi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Integranden har ingen verdi et sted i intervallet.
    Undefined,
    /// Delingen gir ingen endelig verdi som feilkravet godtar.
    Divergent,
    /// Uten kjente topper er to oppdelinger uenige, eller integranden ser ut til å være null
    /// overalt: en smal topp kan være oversett.
    Unseen,
}

/// Flest punkter integranden kan ha strukturen sin samlet rundt.
const MAX_FEATURES: usize = 40;

/// Delepunkter rundt origo i tierpotenser og jevnt utover, ellers forsvinner en smal topp i et
/// bredt intervall.
fn base_cuts(low: f64, high: f64, parts: u32) -> Vec<f64> {
    let mut cuts = vec![low, high, 0.0];
    for k in 0..40 {
        let p = 10f64.powi(k);
        cuts.extend([p, -p, 3.0 * p, -3.0 * p]);
    }
    cuts.extend((1..parts).map(|i| low + (high - low) * f64::from(i) / f64::from(parts)));
    cuts
}

/// Et anslag for integralet over en oppdeling.
struct Estimate {
    total: f64,
    /// Omtrent `∫|f|`, målestokken feilen vurderes mot.
    mass: f64,
}

fn adaptive(
    f: &dyn Fn(f64) -> f64,
    mut cuts: Vec<f64>,
    low: f64,
    high: f64,
) -> Result<Estimate, Refusal> {
    cuts.retain(|c| (low..=high).contains(c));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut first = Vec::with_capacity(cuts.len());
    for w in cuts.windows(2) {
        first.push((w[0], w[1], 0u32, kronrod(f, w[0], w[1])));
    }
    let rough: f64 = first.iter().map(|p| p.3.0.abs()).filter(|v| v.is_finite()).sum();
    let floor = rough.min(1.0);
    let limit = 40_000 + first.len();
    let mut stack: Vec<_> = first.into_iter().rev().collect();
    let (mut total, mut mass, mut error, mut work) = (0.0, 0.0, 0.0, 0);
    while let Some((a, b, depth, (value, err))) = stack.pop() {
        work += 1;
        if value.is_nan() {
            return Err(Refusal::Undefined);
        }
        if !value.is_finite() {
            return Err(Refusal::Divergent);
        }
        if err <= 1e-11 * value.abs().max(floor) || err < 1e-300 || depth >= 40 || work > limit {
            total += value;
            mass += value.abs();
            error += err;
        } else {
            let m = 0.5 * (a + b);
            stack.push((m, b, depth + 1, kronrod(f, m, b)));
            stack.push((a, m, depth + 1, kronrod(f, a, m)));
        }
    }
    if error > 1e-8 * total.abs().max(mass.min(1.0)) || total.abs() > 1e15 {
        return Err(Refusal::Divergent);
    }
    Ok(Estimate { total, mass })
}

/// Adaptiv numerisk integrasjon.
///
/// `features` er alle punkter der integranden kan ha en topp eller et knekkpunkt, når de er
/// kjent; da deles det tett rundt dem og endepunktene. Uten dem må to ulike oppdelinger være
/// enige. `piecewise` sier at integranden kan være null på hele delintervaller (`floor`, `max`);
/// ellers avvises en integrand som uten kjente punkter ser ut til å være null overalt.
pub fn checked(
    f: &dyn Fn(f64) -> f64,
    a: f64,
    b: f64,
    features: Option<&[f64]>,
    piecewise: bool,
) -> Result<f64, Refusal> {
    let (low, high) = (a.min(b), a.max(b));
    let sign = if a <= b { 1.0 } else { -1.0 };
    let features = features.filter(|p| p.len() <= MAX_FEATURES);
    let mut cuts = base_cuts(low, high, 32);
    for c in features.unwrap_or_default().iter().chain([&low, &high]) {
        cuts.push(*c);
        for k in -12..=5 {
            for m in [1.0, 3.0] {
                let d = m * 10f64.powi(k);
                cuts.extend([c - d, c + d]);
            }
        }
    }
    let result = adaptive(f, cuts, low, high)?;
    if features.is_none() {
        let other = adaptive(f, base_cuts(low, high, 47), low, high)?;
        let scale = result.total.abs().max(result.mass.min(1.0));
        let unseen = !piecewise && result.mass < 1e-12;
        if unseen || (result.total - other.total).abs() > 1e-8 * scale {
            return Err(Refusal::Unseen);
        }
    }
    // Ledd som nuller hverandre ut, etterlater avrundingsstøy.
    let noise = result.total.abs() <= 1e-12 * result.mass;
    Ok(if noise { 0.0 } else { sign * result.total })
}
