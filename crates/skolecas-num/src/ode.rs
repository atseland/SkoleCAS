//! Numeriske differensiallikninger: `y' = f(x, y)` med Runge–Kutta (Dormand–Prince 5(4), med
//! tilpasset skrittlengde) og retningsfeltet til likningen.

use crate::{Polyline, Viewport};

/// Flest forsøkte skritt i én retning.
const MAX_STEPS: usize = 20_000;
/// Minste antall skritt over intervallet, så kurven blir jevn.
const SMOOTH_STEPS: f64 = 240.0;
/// Relativ toleranse per skritt.
const TOLERANCE: f64 = 1e-9;
/// Avstanden mellom strekene i retningsfeltet, i piksler.
const SPACING_PX: f64 = 30.0;
/// Flest streker bortover.
const MAX_COLUMNS: f64 = 80.0;

/// Ett akseptert Dormand–Prince-skritt: ny verdi, anslått feil og stigningen i det nye punktet
/// (siste trinn står der).
struct Stepped {
    next: f64,
    error: f64,
    slope_end: f64,
}

/// Ett Dormand–Prince-skritt. `None` når `f` ikke er definert i alle mellompunktene.
fn step(f: &dyn Fn(f64, f64) -> f64, x: f64, y: f64, h: f64) -> Option<Stepped> {
    let at = |dx: f64, dy: f64| Some(f(x + dx * h, y + h * dy)).filter(|v| v.is_finite());
    let k1 = at(0.0, 0.0)?;
    let k2 = at(0.2, 0.2 * k1)?;
    let k3 = at(0.3, 3.0 / 40.0 * k1 + 9.0 / 40.0 * k2)?;
    let k4 = at(0.8, 44.0 / 45.0 * k1 - 56.0 / 15.0 * k2 + 32.0 / 9.0 * k3)?;
    let k5 = at(
        8.0 / 9.0,
        19372.0 / 6561.0 * k1 - 25360.0 / 2187.0 * k2 + 64448.0 / 6561.0 * k3 - 212.0 / 729.0 * k4,
    )?;
    let k6 = at(
        1.0,
        9017.0 / 3168.0 * k1 - 355.0 / 33.0 * k2 + 46732.0 / 5247.0 * k3 + 49.0 / 176.0 * k4
            - 5103.0 / 18656.0 * k5,
    )?;
    let fifth = 35.0 / 384.0 * k1 + 500.0 / 1113.0 * k3 + 125.0 / 192.0 * k4 - 2187.0 / 6784.0 * k5
        + 11.0 / 84.0 * k6;
    let next = y + h * fifth;
    let k7 = at(1.0, fifth)?;
    let error = h
        * (71.0 / 57600.0 * k1 - 71.0 / 16695.0 * k3 + 71.0 / 1920.0 * k4
            - 17253.0 / 339200.0 * k5
            + 22.0 / 525.0 * k6
            - 1.0 / 40.0 * k7);
    (next.is_finite() && error.is_finite()).then_some(Stepped { next, error, slope_end: k7 })
}

/// Hvor nøye en løsning regnes ut.
struct Settings {
    /// Minste antall skritt over intervallet.
    smooth_steps: f64,
    /// Relativ toleranse per skritt.
    tolerance: f64,
    /// Flest forsøkte skritt i én retning.
    max_steps: usize,
}

const ON_SCREEN: Settings =
    Settings { smooth_steps: SMOOTH_STEPS, tolerance: TOLERANCE, max_steps: MAX_STEPS };

/// Et punkt på løsningen med stigningen i punktet.
#[derive(Clone, Copy)]
struct Node {
    x: f64,
    y: f64,
    slope: f64,
}

/// Skrittene fra `x0` mot `to`, med stigningen i hvert punkt. Stopper der løsningen ikke kan
/// følges, eller når den går ut av `(low, high)`.
#[expect(clippy::float_cmp, reason = "siste skritt er nøyaktig det som er igjen")]
fn integrate(
    f: &dyn Fn(f64, f64) -> f64,
    (x0, y0): (f64, f64),
    to: f64,
    (low, high): (f64, f64),
    settings: &Settings,
) -> Vec<Node> {
    let Some(slope0) = Some(f(x0, y0)).filter(|v| v.is_finite()) else {
        return vec![Node { x: x0, y: y0, slope: f64::NAN }];
    };
    let mut out = vec![Node { x: x0, y: y0, slope: slope0 }];
    let span = to - x0;
    let longest = span.abs() / settings.smooth_steps;
    let (mut x, mut y, mut h) = (x0, y0, span / settings.smooth_steps);
    for _ in 0..settings.max_steps {
        let left = to - x;
        if left * span <= 0.0 || left.abs() <= span.abs() * 1e-12 {
            // Rundt nok: kurven slutter nøyaktig på sluttverdien.
            if let Some(last) = out.last_mut().filter(|_| left != 0.0) {
                last.x = to;
            }
            break;
        }
        if h.abs() > left.abs() {
            h = left;
        }
        let shortest = 1e-12 * (1.0 + x.abs());
        let Some(Stepped { next, error, slope_end, .. }) = step(f, x, y, h) else {
            h /= 4.0;
            if h.abs() < shortest {
                break;
            }
            continue;
        };
        let allowed = settings.tolerance * (1.0 + y.abs().max(next.abs()));
        let ratio = error.abs() / allowed;
        if ratio <= 1.0 {
            // Siste skritt lander nøyaktig på sluttverdien.
            x = if h == left { to } else { x + h };
            y = next;
            out.push(Node { x, y, slope: slope_end });
            if y < low || y > high {
                break;
            }
        }
        let factor = if ratio == 0.0 { 4.0 } else { (0.9 * ratio.powf(-0.2)).clamp(0.2, 4.0) };
        h *= factor;
        if h.abs() > longest {
            h = longest.copysign(span);
        }
        if h.abs() < shortest {
            break;
        }
    }
    out
}

/// Løsningen av `y' = f(x, y)` med `y(x0) = y0`, fra `x0` mot `to` (som kan ligge til venstre).
///
/// Kurven stopper der løsningen ikke kan følges: der `f` er udefinert, der skrittlengden må bli
/// forsvinnende liten (en singularitet), eller når den har gått langt utenfor `bounds`.
pub fn solve_ivp(
    f: &dyn Fn(f64, f64) -> f64,
    (x0, y0): (f64, f64),
    to: f64,
    bounds: (f64, f64),
) -> Polyline {
    if !(x0.is_finite() && y0.is_finite() && to.is_finite()) {
        return Vec::new();
    }
    let height = (bounds.1 - bounds.0).abs().max(1.0);
    let range = (bounds.0.min(y0) - 20.0 * height, bounds.1.max(y0) + 20.0 * height);
    integrate(f, (x0, y0), to, range, &ON_SCREEN).into_iter().map(|n| (n.x, n.y)).collect()
}

/// Hvor nøye en løsning som sted regnes ut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    /// Under en bevegelse: løs toleranse og få punkter.
    Coarse,
    /// Ellers: full toleranse og tette punkter.
    Fine,
}

impl Effort {
    fn settings(self) -> Settings {
        match self {
            Effort::Coarse => Settings { smooth_steps: 60.0, tolerance: 1e-5, max_steps: 400 },
            Effort::Fine => {
                Settings { smooth_steps: SMOOTH_STEPS, tolerance: TOLERANCE, max_steps: 4000 }
            }
        }
    }

    /// Flest punkter i kurven.
    pub fn max_points(self) -> usize {
        match self {
            Effort::Coarse => 400,
            Effort::Fine => 4000,
        }
    }

    /// Største avvik fra korden, som andel av kurvens høyde.
    fn flatness(self) -> f64 {
        match self {
            Effort::Coarse => 1e-3,
            Effort::Fine => 2e-5,
        }
    }
}

/// Løsningen av `y' = f(x, y)` som et sted: punktene ligger tettest der kurven krummer, og kurven
/// avhenger ikke av noe utsnitt.
///
/// Løseren tar skritt med tilpasset lengde. Mellom to skritt legges punkter inn fra den kubiske
/// Hermite-interpolasjonen gjennom skrittets endepunkter og stigninger (skrittet er mye mindre
/// enn kurvens krumning, så feilen i interpolasjonen er langt under tegnenøyaktigheten). Antall
/// punkter i et skritt er det som skal til for at ingen korde avviker mer enn `flatness` av
/// kurvens høyde, og hele kurven får høyst `max_points` punkter.
///
/// Kurven stopper der løsningen ikke kan følges (udefinert `f`, singularitet) eller når den
/// vokser over alle grenser.
pub fn solve_path(
    f: &dyn Fn(f64, f64) -> f64,
    (x0, y0): (f64, f64),
    to: f64,
    effort: Effort,
) -> Polyline {
    if !(x0.is_finite() && y0.is_finite() && to.is_finite()) {
        return Vec::new();
    }
    let reach = 1e8 * 1.0f64.max(y0.abs()).max((to - x0).abs());
    let nodes = integrate(f, (x0, y0), to, (-reach, reach), &effort.settings());
    densify(&nodes, effort)
}

/// Legger Hermite-punkter mellom nodene; se [`solve_path`].
fn densify(nodes: &[Node], effort: Effort) -> Polyline {
    let raw: Polyline = nodes.iter().map(|n| (n.x, n.y)).collect();
    if nodes.len() < 2 || nodes.iter().any(|n| !n.slope.is_finite()) {
        return raw;
    }
    let height = typical_height(&raw);
    // Avviket fra korden i et skritt er h |f0 - f1| / 8, og det avtar med kvadratet av antall deler.
    let sag: Vec<f64> = nodes
        .windows(2)
        .map(|w| (w[1].x - w[0].x).abs() * (w[1].slope - w[0].slope).abs() / 8.0)
        .collect();
    let max = effort.max_points().max(nodes.len());
    let mut tolerance = effort.flatness() * height;
    let parts = |tolerance: f64| -> Vec<usize> {
        sag.iter().map(|s| (s / tolerance).sqrt().ceil().clamp(1.0, 256.0) as usize).collect()
    };
    let mut parts_per_step = parts(tolerance);
    while 1 + parts_per_step.iter().sum::<usize>() > max && tolerance.is_finite() {
        tolerance *= 1.25;
        parts_per_step = parts(tolerance);
    }
    let mut out = Vec::with_capacity(1 + parts_per_step.iter().sum::<usize>());
    out.push(raw[0]);
    for (w, n) in nodes.windows(2).zip(parts_per_step) {
        let (a, b) = (w[0], w[1]);
        let h = b.x - a.x;
        for i in 1..n {
            let t = i as f64 / n as f64;
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * a.y
                + (t3 - 2.0 * t2 + t) * h * a.slope
                + (-2.0 * t3 + 3.0 * t2) * b.y
                + (t3 - t2) * h * b.slope;
            out.push((a.x + t * h, y));
        }
        out.push((b.x, b.y));
    }
    out
}

/// Høyden kurven har uten de ekstremt store verdiene (en kurve mot en singularitet skal ikke gjøre
/// resten for grov).
fn typical_height(points: &Polyline) -> f64 {
    let mut magnitudes: Vec<f64> = points.iter().map(|p| p.1.abs()).collect();
    magnitudes.sort_by(f64::total_cmp);
    let limit = 1e3 * (1.0 + magnitudes[magnitudes.len() / 2]);
    let (low, high) = points
        .iter()
        .map(|p| p.1)
        .filter(|y| y.abs() <= limit)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), y| (l.min(y), h.max(y)));
    (high - low).max(1e-9)
}

/// Retningsfeltet til `y' = f(x, y)`: korte linjestykker med stigningen `f` i et rutenett.
/// `columns` er omtrent hvor mange det skal være bortover.
pub fn slope_field(
    f: &dyn Fn(f64, f64) -> f64,
    view: &Viewport,
    columns: Option<f64>,
) -> Vec<Polyline> {
    if !view.is_valid() {
        return Vec::new();
    }
    let ux = (view.xmax - view.xmin) / view.px_width;
    let uy = (view.ymax - view.ymin) / view.px_height;
    let spacing = columns
        .filter(|n| n.is_finite() && *n >= 1.0)
        .map_or(SPACING_PX, |n| view.px_width / n.min(MAX_COLUMNS))
        .max(view.px_width / MAX_COLUMNS);
    let (dx, dy) = (spacing * ux, spacing * uy);
    // Punktene ligger i multipler av avstanden, så de står stille når utsnittet flyttes.
    let range = |low: f64, high: f64, d: f64| {
        let first = (low / d).ceil();
        let count = ((high / d).floor() - first).clamp(-1.0, 4.0 * MAX_COLUMNS) as i64;
        (0..=count).map(move |i| (first + i as f64) * d)
    };
    let half = 0.35 * spacing;
    let mut out = Vec::new();
    for x in range(view.xmin, view.xmax, dx) {
        for y in range(view.ymin, view.ymax, dy) {
            let slope = f(x, y);
            if slope.is_nan() {
                continue;
            }
            // Retningen i piksler, så strekene blir like lange.
            let (px, py) = if slope.is_infinite() { (0.0, 1.0) } else { (1.0 / ux, slope / uy) };
            let length = px.hypot(py);
            if !length.is_finite() || length == 0.0 {
                continue;
            }
            let (ex, ey) = (half * px / length * ux, half * py / length * uy);
            out.push(vec![(x - ex, y - ey), (x + ex, y + ey)]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: (f64, f64) = (-10.0, 10.0);

    type Slope = fn(f64, f64) -> f64;
    type Exact = fn(f64) -> f64;

    #[test]
    fn follows_known_solutions_both_ways() {
        let cases: [(Slope, (f64, f64), f64, Exact); 7] = [
            (|_, y| y, (0.0, 1.0), 3.0, f64::exp),
            (|_, y| y, (0.0, 1.0), -4.0, f64::exp),
            (|x, y| x - y, (0.0, 1.0), 6.0, |x| x - 1.0 + 2.0 * (-x).exp()),
            (|x, _| x.cos(), (0.0, 0.0), 20.0, f64::sin),
            (
                |_, y| 0.5 * y * (1.0 - y / 8.0),
                (0.0, 1.0),
                20.0,
                |x| 8.0 / (1.0 + 7.0 * (-0.5 * x).exp()),
            ),
            (|x, y| -2.0 * x * y, (-1.0, (-1.0f64).exp()), 3.0, |x| (-x * x).exp()),
            (|_, y| -50.0 * y, (0.0, 4.0), 1.0, |x| 4.0 * (-50.0 * x).exp()),
        ];
        for (f, start, to, exact) in cases {
            let line = solve_ivp(&f, start, to, BOUNDS);
            let end = line.last().copied().unwrap();
            assert!((end.0 - to).abs() < 1e-9, "stoppet i {end:?}, ikke {to}");
            for (x, y) in line {
                assert!((y - exact(x)).abs() < 1e-6 * (1.0 + exact(x).abs()), "x = {x}: {y}");
            }
        }
    }

    #[test]
    fn stops_at_singularities() {
        // y = 1/(1 − x) går mot uendelig i x = 1.
        let blow = solve_ivp(&|_, y| y * y, (0.0, 1.0), 5.0, BOUNDS);
        let last = blow.last().unwrap();
        assert!(last.0 < 1.0 && last.1 > 100.0, "{last:?}");
        // Halvsirkelen y = sqrt(4 − x²) slutter i x = 2.
        let arc = solve_ivp(&|x, y| -x / y, (0.0, 2.0), 5.0, BOUNDS);
        let last = arc.last().unwrap();
        assert!(last.0 < 2.001 && last.0 > 1.999, "{last:?}");
        // Et pol i høyresiden hoppes ikke over.
        let pole = solve_ivp(&|x, _| 1.0 / (x - 1.0), (0.0, 0.0), 2.0, BOUNDS);
        assert!(pole.last().unwrap().0 <= 1.0 + 1e-9, "{:?}", pole.last());
        // Udefinert fra starten gir bare startpunktet.
        assert_eq!(solve_ivp(&|x, _| x.ln(), (-1.0, 0.0), 1.0, BOUNDS).len(), 1);
    }

    #[test]
    fn paths_are_smooth_and_follow_the_solution() {
        let exact = |x: f64| x - 1.0 + 2.0 * (-x).exp();
        for effort in [Effort::Coarse, Effort::Fine] {
            let line = solve_path(&|x, y| x - y, (0.0, 1.0), 6.0, effort);
            assert!(line.len() <= effort.max_points(), "{}", line.len());
            assert!((line.last().unwrap().0 - 6.0).abs() < 1e-9);
            let tolerance = if effort == Effort::Fine { 1e-7 } else { 1e-3 };
            assert!(line.iter().all(|&(x, y)| (y - exact(x)).abs() < tolerance), "{effort:?}");
            // Ingen korde avviker synlig fra kurven: midtpunktet ligger nær korden.
            let height = 5.0;
            let sag = line
                .windows(2)
                .map(|w| {
                    (exact(f64::midpoint(w[0].0, w[1].0)) - f64::midpoint(w[0].1, w[1].1)).abs()
                })
                .fold(0.0, f64::max);
            let limit = if effort == Effort::Fine { 3e-5 } else { 2e-3 } * height;
            assert!(sag < limit, "{effort:?}: {sag}");
        }
        let fine = solve_path(&|x, y| x - y, (0.0, 1.0), 6.0, Effort::Fine);
        assert!(fine.len() > 240, "{}", fine.len());
        // Mot en singularitet blir kurven kortere, men aldri over taket.
        let blow = solve_path(&|_, y| y * y, (0.0, 1.0), 5.0, Effort::Fine);
        assert!(blow.len() <= Effort::Fine.max_points());
        assert!(blow.last().unwrap().0 < 1.0);
        // Uavhengig av alt annet enn innholdet.
        assert_eq!(fine, solve_path(&|x, y| x - y, (0.0, 1.0), 6.0, Effort::Fine));
    }

    #[test]
    fn the_field_has_the_slope_in_every_point() {
        let view = Viewport {
            xmin: -5.0,
            xmax: 5.0,
            ymin: -2.0,
            ymax: 2.0,
            px_width: 600.0,
            px_height: 600.0,
        };
        let f = |x: f64, y: f64| x - y;
        let field = slope_field(&f, &view, None);
        assert!(field.len() > 300, "{}", field.len());
        for line in &field {
            let [a, b] = line.as_slice() else { panic!("{line:?}") };
            let (mx, my) = (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1));
            assert!(((b.1 - a.1) / (b.0 - a.0) - f(mx, my)).abs() < 1e-6);
            let pixels = ((b.0 - a.0) * 60.0).hypot((b.1 - a.1) * 150.0);
            assert!((pixels - 21.0).abs() < 1e-6, "{pixels}");
        }
        assert!(slope_field(&f, &view, Some(10.0)).len() < field.len() / 3);
    }
}
