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

/// Ett Dormand–Prince-skritt: ny verdi og anslått feil. `None` når `f` ikke er definert i alle
/// mellompunktene.
fn step(f: &dyn Fn(f64, f64) -> f64, x: f64, y: f64, h: f64) -> Option<(f64, f64)> {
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
    (next.is_finite() && error.is_finite()).then_some((next, error))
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
    let mut out = vec![(x0, y0)];
    let span = to - x0;
    let height = (bounds.1 - bounds.0).abs().max(1.0);
    let (low, high) = (bounds.0.min(y0) - 20.0 * height, bounds.1.max(y0) + 20.0 * height);
    let longest = span.abs() / SMOOTH_STEPS;
    let (mut x, mut y, mut h) = (x0, y0, span / SMOOTH_STEPS);
    for _ in 0..MAX_STEPS {
        let left = to - x;
        if left * span <= 0.0 || left.abs() <= span.abs() * 1e-12 {
            break;
        }
        if h.abs() > left.abs() {
            h = left;
        }
        let shortest = 1e-12 * (1.0 + x.abs());
        let Some((next, error)) = step(f, x, y, h) else {
            h /= 4.0;
            if h.abs() < shortest {
                break;
            }
            continue;
        };
        let allowed = TOLERANCE * (1.0 + y.abs().max(next.abs()));
        let ratio = error.abs() / allowed;
        if ratio <= 1.0 {
            x += h;
            y = next;
            out.push((x, y));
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
            let (mx, my) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            assert!(((b.1 - a.1) / (b.0 - a.0) - f(mx, my)).abs() < 1e-6);
            let pixels = ((b.0 - a.0) * 60.0).hypot((b.1 - a.1) * 150.0);
            assert!((pixels - 21.0).abs() < 1e-6, "{pixels}");
        }
        assert!(slope_field(&f, &view, Some(10.0)).len() < field.len() / 3);
    }
}
