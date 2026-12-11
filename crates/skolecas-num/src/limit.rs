//! Stikkprøver mot en grenseverdi: følger en `f64`-funksjon mot et punkt eller mot `±∞` og gir
//! et anslag bare når verdiene oppfører seg tydelig. Anslagene er ikke bevis.

/// Resultatet av å følge funksjonen mot et punkt fra én side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Approach {
    /// Anslaget, også `±∞`.
    Value(f64),
    /// Udefinert i hele nabolaget på denne siden.
    Outside,
    Unknown,
}

/// Færre tierpotenser enn dette før verdiene går ut av flyttallenes område sier ingenting om hva
/// som skjer videre (`(1 + 1/x)^(x²)/e^x` ser ut til å vokse, men går mot `e^(−1/2)`).
const MIN_DECADES: usize = 3;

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
pub fn approach(f: &dyn Fn(f64) -> f64, at: f64, side: f64) -> Approach {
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
                        f(at.signum() * scale * m)
                    } else {
                        f(at + side * m / scale)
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
    if usable < if at.is_infinite() { MIN_DECADES } else { groups.len() } {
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

#[expect(clippy::float_cmp, reason = "punktet er for nær til å skille seg fra `at` i flyttall")]
pub fn far_points(at: f64, side: f64) -> impl Iterator<Item = f64> {
    FAR.into_iter().filter_map(move |k| {
        if at.is_infinite() {
            return Some(at.signum() * 10f64.powi(k));
        }
        let x = at + side * 10f64.powi(-k);
        (x != at).then_some(x)
    })
}

/// Motsier stikkprøver langt ute anslaget? Bare brukt for funksjoner som [`creeps`]; for andre
/// er verdiene der ute oftest ødelagt av utslokning.
pub fn contradicted(f: &dyn Fn(f64) -> f64, at: f64, side: f64, value: f64) -> bool {
    let mut size = 0.0;
    far_points(at, side).map(f).filter(|w| !w.is_nan()).any(|w| {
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
    steps.len() >= MIN_DECADES
        && steps.iter().all(|s| s.is_finite() && *s > 0.1)
        && steps.windows(2).skip(1).all(|w| w[1] > 0.98 * w[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: f64 = f64::INFINITY;

    #[test]
    fn clear_behaviour_is_estimated() {
        assert_eq!(approach(&|x| x.ln(), UP, 1.0), Approach::Value(UP));
        assert_eq!(approach(&|x| 1.0 / x, UP, 1.0), Approach::Value(0.0));
        assert_eq!(approach(&|x| x.ln(), 0.0, 1.0), Approach::Value(-UP));
        assert_eq!(approach(&|x| x.sqrt(), 0.0, -1.0), Approach::Outside);
        assert_eq!(approach(&|x| x.sin(), UP, 1.0), Approach::Unknown);
    }

    #[test]
    fn two_decades_before_overflow_say_nothing() {
        // Går mot e^(−1/2), men blir ∞·0 fra x ≈ 710.
        let f = |x: f64| (1.0 + 1.0 / x).powf(x * x) * (-x).exp();
        assert_eq!(approach(&f, UP, 1.0), Approach::Unknown);
        // Verdier som bare finnes i to tierpotenser, kan heller ikke se konstante ut.
        let g = |x: f64| if x < 500.0 { 1.0 } else { f64::NAN };
        assert_eq!(approach(&g, UP, 1.0), Approach::Unknown);
    }
}
