//! Adaptiv integrasjon med dybde-først deling rundt kjente topper, og svar bare når det kan
//! stoles på.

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
    /// Integranden vokser minst som `1/|x − c|` mot et punkt delingen ikke fikk bukt med.
    Divergent,
    /// Delingen gir ingen verdi som feilkravet godtar, uten at noe viser at integralet
    /// divergerer: avrundingsstøy, en integrerbar singularitet eller verdier utenfor
    /// flyttallene.
    Imprecise,
    /// Uten kjente topper er to oppdelinger uenige, eller integranden ser ut til å være null
    /// overalt: en smal topp kan være oversett.
    Unseen,
}

/// Punktet i `[a, b]` der `|f|` er størst, funnet ved å snevre inn rundt den største prøven. En
/// verdi som ikke er endelig, er størst.
fn largest(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let size = |x: f64| {
        let v = f(x).abs();
        if v.is_nan() { f64::INFINITY } else { v }
    };
    let mut best = (f64::midpoint(a, b), size(f64::midpoint(a, b)));
    for _ in 0..60 {
        let step = (b - a) / 8.0;
        for i in 0..=8 {
            let x = a + step * f64::from(i);
            let v = size(x);
            if v > best.1 {
                best = (x, v);
            }
        }
        (a, b) = ((best.0 - step).max(a), (best.0 + step).min(b));
        if a >= b {
            break;
        }
    }
    best.0
}

/// Vokser `|f|` minst som `1/d` når avstanden `d` til det verste punktet i `panel` går mot null?
/// Da er singulariteten ikke integrerbar. Må holde over to skritt: en smal, men endelig topp
/// faller av så snart `d` er mindre enn bredden.
fn grows_without_bound(f: &dyn Fn(f64) -> f64, panel: (f64, f64), (low, high): (f64, f64)) -> bool {
    let c = largest(f, panel.0, panel.1);
    let scale = c.abs().max(1.0);
    [-1.0, 1.0].iter().any(|side| {
        let weighted = |d: f64| {
            let x = c + side * d * scale;
            if (low..=high).contains(&x) { (f(x) * d * scale).abs() } else { f64::NAN }
        };
        let [far, middle, near] = [1e-6, 1e-9, 1e-12].map(weighted);
        far.is_finite()
            && near.is_finite()
            && near > 1e-12
            && middle > 0.5 * far
            && near > 0.5 * middle
    })
}

/// Avslaget for et delintervall delingen ga opp.
fn refusal(f: &dyn Fn(f64) -> f64, panel: (f64, f64), range: (f64, f64)) -> Refusal {
    if grows_without_bound(f, panel, range) { Refusal::Divergent } else { Refusal::Imprecise }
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
    // Delintervallet med størst feil blant dem som ble godtatt.
    let mut worst = (0.0, (low, high));
    while let Some((a, b, depth, (value, err))) = stack.pop() {
        work += 1;
        if value.is_nan() {
            return Err(Refusal::Undefined);
        }
        if !value.is_finite() {
            return Err(refusal(f, (a, b), (low, high)));
        }
        if err <= 1e-11 * value.abs().max(floor) || err < 1e-300 || depth >= 40 || work > limit {
            total += value;
            mass += value.abs();
            error += err;
            if err > worst.0 {
                worst = (err, (a, b));
            }
        } else {
            let m = f64::midpoint(a, b);
            stack.push((m, b, depth + 1, kronrod(f, m, b)));
            stack.push((a, m, depth + 1, kronrod(f, a, m)));
        }
    }
    if error > 1e-8 * total.abs().max(mass.min(1.0)) || total.abs() > 1e15 {
        return Err(refusal(f, worst.1, (low, high)));
    }
    Ok(Estimate { total, mass })
}

/// Det den som kaller vet om hvor integranden har strukturen sin.
#[derive(Debug, Clone, Copy, Default)]
pub struct Known<'a> {
    /// Alle punkter der integranden kan ha en topp eller et knekkpunkt, når de er kjent.
    pub features: Option<&'a [f64]>,
    /// Punkter der den kan ha det, uten at listen er fullstendig.
    pub hints: &'a [f64],
}

/// Adaptiv numerisk integrasjon.
///
/// Det deles tett rundt endepunktene og punktene i `known`. Uten fullstendige `features` må to
/// ulike oppdelinger være enige. `piecewise` sier at integranden kan være null på hele delintervaller (`floor`, `max`);
/// ellers avvises en integrand som uten kjente punkter ser ut til å være null overalt.
pub fn checked(
    f: &dyn Fn(f64) -> f64,
    a: f64,
    b: f64,
    known: Known,
    piecewise: bool,
) -> Result<f64, Refusal> {
    let (low, high) = (a.min(b), a.max(b));
    let sign = if a <= b { 1.0 } else { -1.0 };
    let features = known.features.filter(|p| p.len() <= MAX_FEATURES);
    let dense = |parts: u32, points: &mut dyn Iterator<Item = &f64>| {
        let mut cuts = base_cuts(low, high, parts);
        for c in points {
            cuts.push(*c);
            for k in -12..=5 {
                for m in [1.0, 3.0] {
                    let d = m * 10f64.powi(k);
                    cuts.extend([c - d, c + d]);
                }
            }
        }
        cuts
    };
    let ends = [low, high];
    let mut first = features.unwrap_or_default().iter().chain(&ends).chain(known.hints);
    let result = adaptive(f, dense(32, &mut first), low, high)?;
    if features.is_none() {
        // Den andre oppdelingen deler på andre steder, men kjenner de samme hintene.
        let other = adaptive(f, dense(47, &mut known.hints.iter()), low, high)?;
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
