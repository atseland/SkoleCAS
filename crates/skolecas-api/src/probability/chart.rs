//! Det grafen og tabellen viser: stolper for diskrete fordelinger, tetthetskurve med skravert
//! område for kontinuerlige. Alt er i verdenskoordinater; grensesnittet bare tegner.

use serde::Serialize;
use skolecas_expr::format::{significant_text, tick_text};
use skolecas_num::{Continuous, Discrete, Normal, linspace};

use super::{Model, discrete_cdf, probability_text};

/// Flest stolper (og tabellrader). Bredere fordelinger viser hver k-te verdi.
const MAX_BARS: i64 = 600;
/// Antall punkter langs en kurve.
const SAMPLES: usize = 401;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    pub x: i64,
    /// P(X = x)
    pub p: f64,
    /// P(X ≤ x)
    pub c: f64,
    #[serde(rename = "pText")]
    pub p_text: String,
    #[serde(rename = "cText")]
    pub c_text: String,
    /// Innenfor intervallet.
    pub selected: bool,
}

/// `[x, tetthet, kumulativ]`.
pub type Sample = [f64; 3];

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    pub x_min: f64,
    pub x_max: f64,
    /// Øverste verdi på tetthetsaksen. Kumulative grafer går alltid til 1.
    pub y_max: f64,
    pub bars: Vec<Bar>,
    /// Avstanden mellom stolpene; større enn 1 når bare noen verdier vises.
    pub stride: i64,
    pub curve: Vec<Sample>,
    /// Delen av kurven innenfor intervallet.
    pub shade: Vec<Sample>,
    /// Normaltilnærmingen til en diskret fordeling.
    pub approximation: Vec<Sample>,
    /// Delestrekene på x-aksen, tetthetsaksen og den kumulative aksen.
    pub x_ticks: Vec<Tick>,
    pub y_ticks: Vec<Tick>,
    pub cumulative_ticks: Vec<Tick>,
    /// Teksten under pekeren for hvert punkt i `curve`.
    pub readouts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tick {
    pub value: f64,
    pub label: String,
}

/// Omtrent så mange delinger hver akse får.
const X_PARTS: f64 = 8.0;
const Y_PARTS: f64 = 5.0;
/// Øverste verdi på den kumulative aksen.
const CUMULATIVE_TOP: f64 = 1.05;
/// Gjeldende siffer i teksten under pekeren.
const READOUT_DIGITS: u8 = 4;

/// Pene delestreker fra `from` til `to`. `whole` gir bare heltall.
fn ticks(from: f64, to: f64, parts: f64, whole: bool) -> Vec<Tick> {
    let mut step = skolecas_space::tick_step(to - from, parts);
    if whole {
        step = step.round().max(1.0);
    }
    let first = (from / step - 1e-9).ceil();
    let count = ((to / step + 1e-9).floor() - first).clamp(-1.0, 100.0) as i64;
    (0..=count)
        .map(|i| {
            let value = (first + i as f64) * step;
            Tick { value, label: tick_text(value, step) }
        })
        .collect()
}

fn readout([x, density, total]: Sample) -> String {
    let short = |v| significant_text(v, READOUT_DIGITS);
    format!("x = {}:  f(x) = {}   P(X ≤ x) = {}", short(x), short(density), short(total))
}

impl Chart {
    fn with_marks(mut self, discrete: bool) -> Chart {
        self.x_ticks = ticks(self.x_min, self.x_max, X_PARTS, discrete);
        self.y_ticks = ticks(0.0, self.y_max, Y_PARTS, false);
        self.cumulative_ticks = ticks(0.0, CUMULATIVE_TOP, Y_PARTS, false);
        self.readouts = self.curve.iter().map(|s| readout(*s)).collect();
        self
    }
}

fn bars(d: &dyn Discrete, low: f64, high: f64, approximate: bool) -> Chart {
    let (min, max) = d.support();
    let top = max.unwrap_or(i64::MAX);
    let (mean, sd) = (d.mean(), d.variance().sqrt());
    let (mut first, mut last) = if max.is_some_and(|m| m - min <= 40) {
        (min, top)
    } else {
        let first = ((mean - 5.0 * sd - 1.0).floor() as i64).max(min);
        let last = ((mean + 5.0 * sd + 1.0).ceil() as i64).max(first + 10).min(top);
        (first, last)
    };
    // Ta med grensene når de ligger i nærheten.
    let reach = (last - first).max(10) as f64;
    for bound in [low, high] {
        if bound >= first as f64 - reach && bound <= last as f64 + reach {
            first = first.min(bound.floor() as i64).max(min);
            last = last.max(bound.ceil() as i64).min(top);
        }
    }
    let count = last - first + 1;
    let stride = (count + MAX_BARS - 1) / MAX_BARS;
    let mut total = discrete_cdf(d, (first - 1) as f64);
    let mut out = Vec::new();
    for x in first..=last {
        let p = d.pmf(x);
        total = (total + p).min(1.0);
        if (x - first) % stride != 0 {
            continue;
        }
        let inside = x as f64 >= low && x as f64 <= high;
        out.push(Bar {
            x,
            p,
            c: total,
            p_text: probability_text(p),
            c_text: probability_text(total),
            selected: inside,
        });
    }
    let (x_min, x_max) = (first as f64 - 0.5 * stride as f64, last as f64 + 0.5 * stride as f64);
    let approximation = match Normal::new(mean, sd).filter(|_| approximate) {
        Some(normal) => linspace(x_min, x_max, SAMPLES)
            .into_iter()
            // Den kumulative tilnærmingen har heltallskorreksjonen med.
            .map(|x| [x, normal.pdf(x), normal.cdf(x + 0.5)])
            .collect(),
        None => Vec::new(),
    };
    let highest =
        out.iter().map(|b| b.p).chain(approximation.iter().map(|s| s[1])).fold(0.0, f64::max);
    Chart {
        x_min,
        x_max,
        y_max: if highest > 0.0 { highest * 1.1 } else { 1.0 },
        bars: out,
        stride,
        approximation,
        ..Chart::default()
    }
}

/// Utsnittet en kontinuerlig fordeling vises i.
fn window(family: &str, d: &dyn Continuous) -> (f64, f64) {
    let quantile = |p| d.inverse_cdf(p).filter(|v: &f64| v.is_finite());
    let (mean, sd) = (d.mean(), d.variance().sqrt());
    match family {
        "normal" => (mean - 4.0 * sd, mean + 4.0 * sd),
        "uniform" => {
            let (a, b) = (quantile(0.0).unwrap_or(0.0), quantile(1.0).unwrap_or(1.0));
            (a - 0.25 * (b - a), b + 0.25 * (b - a))
        }
        "studentT" => {
            let q = quantile(0.995).unwrap_or(4.0).clamp(4.0, 10.0);
            (-q, q)
        }
        _ => {
            let q = quantile(0.995).filter(|q| *q > 0.0).unwrap_or(10.0);
            (-0.02 * q, q)
        }
    }
}

fn curve(family: &str, d: &dyn Continuous, low: f64, high: f64) -> Chart {
    let (mut x_min, mut x_max) = window(family, d);
    let reach = x_max - x_min;
    for bound in [low, high] {
        if bound >= x_min - reach && bound <= x_max + reach {
            x_min = x_min.min(bound - 0.02 * reach);
            x_max = x_max.max(bound + 0.02 * reach);
        }
    }
    // Der tettheten gjør et hopp, må kurven ha et punkt på hver side.
    let jumps: Vec<f64> = match family {
        "uniform" => [0.0, 1.0].iter().filter_map(|p| d.inverse_cdf(*p)).collect(),
        "exponential" | "chiSquared" => vec![0.0],
        _ => Vec::new(),
    };
    let nudge = (x_max - x_min) * 1e-9;
    let points = |from: f64, to: f64| {
        let mut xs = linspace(from, to, SAMPLES);
        xs.extend(
            jumps.iter().flat_map(|j| [j - nudge, j + nudge]).filter(|x| *x > from && *x < to),
        );
        xs.sort_by(f64::total_cmp);
        xs
    };
    let xs = points(x_min, x_max);
    // Tettheter som går mot uendelig i 0 får ikke bestemme høyden.
    let margin = (x_max - x_min) * 0.03;
    let unbounded = d.pdf(0.0).is_infinite();
    let highest = xs
        .iter()
        .filter(|x| !unbounded || x.abs() > margin)
        .map(|x| d.pdf(*x))
        .filter(|y| y.is_finite())
        .fold(0.0, f64::max);
    let y_max = if highest > 0.0 { highest * 1.12 } else { 1.0 };
    let sample = |x: f64| [x, d.pdf(x).min(y_max * 20.0), d.cdf(x)];
    let (from, to) = (low.max(x_min), high.min(x_max));
    let shade = if from < to {
        let mut inside = points(from, to);
        // Endene ligger rett innenfor et eventuelt hopp.
        if let [start, .., end] = inside.as_mut_slice() {
            if jumps.iter().any(|j| (*start - j).abs() < nudge) {
                *start += 2.0 * nudge;
            }
            if jumps.iter().any(|j| (*end - j).abs() < nudge) {
                *end -= 2.0 * nudge;
            }
        }
        inside.into_iter().map(sample).collect()
    } else {
        Vec::new()
    };
    Chart {
        x_min,
        x_max,
        y_max,
        stride: 1,
        curve: xs.into_iter().map(sample).collect(),
        shade,
        ..Chart::default()
    }
}

pub(super) fn chart(model: &Model, low: f64, high: f64, approximate: bool) -> Chart {
    match model {
        Model::Discrete(d) => bars(d.as_ref(), low, high, approximate).with_marks(true),
        Model::Continuous { family, d } => curve(family, d.as_ref(), low, high).with_marks(false),
    }
}
