//! Adaptiv sampling av grafer og parameterkurver til polylinjer i verdenskoordinater.
//!
//! Kurven deles rekursivt til den er flat i skjermrommet. Når delingen ikke kan gå dypere og det
//! fortsatt er et synlig sprang mellom to nabopunkter, halveres intervallet videre mot spranget:
//! krymper spranget, er kurven sammenhengende (bare bratt); ellers er det en diskontinuitet, og
//! polylinjen brytes. Slik behandles `tan x`, `1/x` og `floor x` med samme kriterium.

use skolecas_expr::{Env, Expr};

use crate::Viewport;
use crate::func::eval_at;

/// En sammenhengende del av en kurve.
pub type Polyline = Vec<(f64, f64)>;

type Point = (f64, f64);

/// Største avvik fra rett linje (piksler) før et intervall deles.
const FLATNESS_PX: f64 = 0.25;
/// Lengste linjestykke (piksler) som godtas uten videre deling.
const MAX_SEGMENT_PX: f64 = 8.0;
/// Sprang (piksler) under denne grensen regnes alltid som sammenhengende.
const VISIBLE_JUMP_PX: f64 = 1.0;
const MAX_DEPTH: u32 = 10;
const BISECTIONS: u32 = 52;

#[derive(Debug, Clone, Copy)]
struct Rect {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

impl Rect {
    fn clamp(&self, p: Point) -> Point {
        (p.0.clamp(self.x0, self.x1), p.1.clamp(self.y0, self.y1))
    }

    /// Alle punktene ligger utenfor samme side.
    fn all_beyond_one_side(&self, ps: [Point; 3]) -> bool {
        ps.iter().all(|p| p.0 < self.x0)
            || ps.iter().all(|p| p.0 > self.x1)
            || ps.iter().all(|p| p.1 < self.y0)
            || ps.iter().all(|p| p.1 > self.y1)
    }
}

#[derive(Debug, Clone, Copy)]
struct Screen {
    /// Piksler per verdensenhet.
    kx: f64,
    ky: f64,
    /// Området kurven klippes til (utsnittet med margin).
    clip: Rect,
}

impl Screen {
    fn px(&self, p: Point) -> Point {
        let c = self.clip.clamp(p);
        (c.0 * self.kx, c.1 * self.ky)
    }

    fn jump(&self, a: Point, b: Point) -> f64 {
        dist(self.px(a), self.px(b))
    }
}

fn dist(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Avstanden fra `p` til linjestykket `a`–`b`.
fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let d = (b.0 - a.0, b.1 - a.1);
    let len2 = d.0 * d.0 + d.1 * d.1;
    if len2 == 0.0 {
        return dist(p, a);
    }
    let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / len2).clamp(0.0, 1.0);
    dist(p, (a.0 + t * d.0, a.1 + t * d.1))
}

fn is_finite(p: Point) -> bool {
    p.0.is_finite() && p.1.is_finite()
}

struct Tracer<'a> {
    curve: &'a dyn Fn(f64) -> Point,
    screen: Screen,
    done: Vec<Polyline>,
    current: Polyline,
    /// Gjenstående evalueringer til deling.
    budget: usize,
}

impl Tracer<'_> {
    fn eval(&mut self, t: f64) -> Point {
        self.budget = self.budget.saturating_sub(1);
        (self.curve)(t)
    }

    fn push(&mut self, p: Point) {
        if self.current.last() != Some(&p) {
            self.current.push(p);
        }
    }

    fn cut(&mut self) {
        if self.current.len() >= 2 {
            self.done.push(std::mem::take(&mut self.current));
        } else {
            self.current.clear();
        }
    }

    /// Behandler `(t0, t1]`. Hvis `p0` er endelig, er det allerede siste punkt i `current`.
    fn refine(&mut self, t0: f64, p0: Point, t1: f64, p1: Point, depth: u32) {
        let tm = 0.5 * (t0 + t1);
        let pm = self.eval(tm);
        let finite = [is_finite(p0), is_finite(pm), is_finite(p1)];
        if finite == [false; 3] {
            self.cut();
            return;
        }
        if finite == [true; 3] {
            if self.screen.clip.all_beyond_one_side([p0, pm, p1]) {
                self.push(pm);
                self.push(p1);
                return;
            }
            let (s0, sm, s1) = (self.screen.px(p0), self.screen.px(pm), self.screen.px(p1));
            if segment_distance(sm, s0, s1) <= FLATNESS_PX
                && dist(s0, sm) + dist(sm, s1) <= MAX_SEGMENT_PX
            {
                self.push(pm);
                self.push(p1);
                return;
            }
        }
        if depth < MAX_DEPTH && self.budget > 0 {
            self.refine(t0, p0, tm, pm, depth + 1);
            self.refine(tm, pm, t1, p1, depth + 1);
        } else {
            self.join(t0, p0, tm, pm);
            self.join(tm, pm, t1, p1);
        }
    }

    /// Avslutter et intervall som ikke deles mer.
    fn join(&mut self, ta: f64, a: Point, tb: f64, b: Point) {
        match (is_finite(a), is_finite(b)) {
            (true, true) => {
                if self.screen.jump(a, b) > VISIBLE_JUMP_PX && !self.is_continuous(ta, a, tb, b) {
                    self.cut();
                }
                self.push(b);
            }
            (true, false) => {
                let edge = self.domain_edge(ta, a, tb);
                self.push(edge);
                self.cut();
            }
            (false, true) => {
                let edge = self.domain_edge(tb, b, ta);
                self.cut();
                self.push(edge);
                self.push(b);
            }
            (false, false) => self.cut(),
        }
    }

    fn is_continuous(&self, mut ta: f64, mut a: Point, mut tb: f64, mut b: Point) -> bool {
        for _ in 0..BISECTIONS {
            let tm = 0.5 * (ta + tb);
            if tm <= ta || tm >= tb {
                break;
            }
            let m = (self.curve)(tm);
            if !is_finite(m) {
                return false;
            }
            let (left, right) = (self.screen.jump(a, m), self.screen.jump(m, b));
            if left >= right {
                (tb, b) = (tm, m);
            } else {
                (ta, a) = (tm, m);
            }
            if left.max(right) <= 0.5 * VISIBLE_JUMP_PX {
                return true;
            }
        }
        false
    }

    /// Siste endelige punkt på vei fra `good` mot `bad`.
    fn domain_edge(&self, mut good: f64, mut point: Point, mut bad: f64) -> Point {
        for _ in 0..BISECTIONS {
            let tm = 0.5 * (good + bad);
            if tm == good || tm == bad {
                break;
            }
            let m = (self.curve)(tm);
            if is_finite(m) {
                (good, point) = (tm, m);
            } else {
                bad = tm;
            }
        }
        point
    }
}

fn trace(
    curve: &dyn Fn(f64) -> Point,
    (t0, t1): (f64, f64),
    samples: usize,
    screen: Screen,
) -> Vec<Polyline> {
    let mut tracer = Tracer { curve, screen, done: Vec::new(), current: Vec::new(), budget: 0 };
    let mut remaining = 40 * samples.max(500);
    let mut ta = t0;
    let mut a = curve(t0);
    if is_finite(a) {
        tracer.push(a);
    }
    for i in 1..=samples {
        let tb = if i == samples { t1 } else { t0 + (t1 - t0) * (i as f64 / samples as f64) };
        let b = curve(tb);
        // Ubrukt kvote går videre til neste intervall, så ett vanskelig område ikke tar alt.
        let share = (remaining / (samples - i + 1)).max(48);
        tracer.budget = share;
        tracer.refine(ta, a, tb, b, 0);
        remaining = remaining.saturating_sub(share - tracer.budget);
        (ta, a) = (tb, b);
    }
    tracer.cut();
    clip(tracer.done, screen.clip)
}

/// Klipper polylinjene til rektangelet. Linjer som går ut og inn igjen blir flere polylinjer.
fn clip(lines: Vec<Polyline>, rect: Rect) -> Vec<Polyline> {
    let mut out: Vec<Polyline> = Vec::new();
    for line in lines {
        let mut current: Polyline = Vec::new();
        for pair in line.windows(2) {
            let Some((a, b)) = clip_segment(pair[0], pair[1], rect) else {
                continue;
            };
            if current.last() != Some(&a) {
                if current.len() >= 2 {
                    out.push(std::mem::take(&mut current));
                }
                current.clear();
                current.push(a);
            }
            current.push(b);
        }
        if current.len() >= 2 {
            out.push(current);
        }
    }
    out
}

/// Liang–Barsky.
fn clip_segment(a: Point, b: Point, r: Rect) -> Option<(Point, Point)> {
    let d = (b.0 - a.0, b.1 - a.1);
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-d.0, a.0 - r.x0), (d.0, r.x1 - a.0), (-d.1, a.1 - r.y0), (d.1, r.y1 - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            lo = lo.max(q / p);
        } else {
            hi = hi.min(q / p);
        }
    }
    if lo > hi {
        return None;
    }
    let at = |t: f64| r.clamp((a.0 + t * d.0, a.1 + t * d.1));
    let start = if lo > 0.0 { at(lo) } else { a };
    let end = if hi < 1.0 { at(hi) } else { b };
    Some((start, end))
}

/// Sampler grafen `y = expr(var)` på `[xmin, xmax]`.
///
/// `y_range` er det synlige y-intervallet. Skjermhøyden antas å være 3/4 av `px_width`.
/// Punkter klippes til `y_range` utvidet med én høyde over og under. Udefinerte områder og
/// diskontinuiteter gir brudd mellom polylinjene. Ugyldige grenser gir en tom liste.
pub fn sample_function(
    expr: &Expr,
    var: &str,
    env: &dyn Env,
    xmin: f64,
    xmax: f64,
    px_width: f64,
    y_range: (f64, f64),
) -> Vec<Polyline> {
    let view = Viewport {
        xmin,
        xmax,
        ymin: y_range.0,
        ymax: y_range.1,
        px_width,
        px_height: 0.75 * px_width,
    };
    if !view.is_valid() {
        return Vec::new();
    }
    let margin = view.ymax - view.ymin;
    let screen = Screen {
        kx: view.px_width / (view.xmax - view.xmin),
        ky: view.px_height / margin,
        clip: Rect {
            x0: f64::NEG_INFINITY,
            x1: f64::INFINITY,
            y0: view.ymin - margin,
            y1: view.ymax + margin,
        },
    };
    let samples = ((px_width / 2.0) as usize).clamp(32, 4000);
    trace(&|x| (x, eval_at(expr, var, env, x)), (xmin, xmax), samples, screen)
}

fn viewport_screen(view: &Viewport) -> Screen {
    let (w, h) = (view.xmax - view.xmin, view.ymax - view.ymin);
    Screen {
        kx: view.px_width / w,
        ky: view.px_height / h,
        clip: Rect { x0: view.xmin - w, x1: view.xmax + w, y0: view.ymin - h, y1: view.ymax + h },
    }
}

fn sample_curve(
    curve: &dyn Fn(f64) -> Point,
    (tmin, tmax): (f64, f64),
    view: &Viewport,
) -> Vec<Polyline> {
    if !view.is_valid() || !(tmax > tmin && (tmax - tmin).is_finite()) {
        return Vec::new();
    }
    let samples = (view.px_width as usize).clamp(600, 4000);
    trace(curve, (tmin, tmax), samples, viewport_screen(view))
}

/// Sampler parameterkurven `(x(t), y(t))` for `t` i `t_range`.
pub fn sample_parametric(
    x_expr: &Expr,
    y_expr: &Expr,
    t: &str,
    env: &dyn Env,
    t_range: (f64, f64),
    view: &Viewport,
) -> Vec<Polyline> {
    sample_curve(&|v| (eval_at(x_expr, t, env, v), eval_at(y_expr, t, env, v)), t_range, view)
}

/// Sampler polarkurven `r(θ)` for θ (radianer) i `theta_range`. Negativ `r` speiles gjennom origo.
pub fn sample_polar(
    r_expr: &Expr,
    theta: &str,
    env: &dyn Env,
    theta_range: (f64, f64),
    view: &Viewport,
) -> Vec<Polyline> {
    let curve = |v: f64| {
        let r = eval_at(r_expr, theta, env, v);
        (r * v.cos(), r * v.sin())
    };
    sample_curve(&curve, theta_range, view)
}

#[cfg(test)]
mod tests {
    use skolecas_expr::{EmptyEnv, parse};

    use super::*;

    fn plot(s: &str, xmin: f64, xmax: f64) -> Vec<Polyline> {
        sample_function(&parse(s).unwrap(), "x", &EmptyEnv, xmin, xmax, 1000.0, (-5.0, 5.0))
    }

    fn assert_clipped(lines: &[Polyline]) {
        for p in lines.iter().flatten() {
            assert!(p.0.is_finite() && p.1.is_finite() && p.1.abs() <= 15.0 + 1e-9, "{p:?}");
        }
    }

    #[test]
    fn smooth_function_is_one_accurate_line() {
        let lines = plot("sin(x)", -10.0, 10.0);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line[0].0, -10.0);
        assert_eq!(line[line.len() - 1].0, 10.0);
        for w in line.windows(2) {
            assert!(w[1].0 > w[0].0);
            let mid = 0.5 * (w[0].0 + w[1].0);
            assert!((0.5 * (w[0].1 + w[1].1) - mid.sin()).abs() < 0.01);
        }
    }

    #[test]
    fn tan_has_no_vertical_asymptote_lines() {
        let lines = plot("tan(x)", -5.0, 5.0);
        assert_eq!(lines.len(), 5);
        assert_clipped(&lines);
        for line in &lines {
            // tan vokser på hver gren: et fall ville vært en strek over asymptoten.
            assert!(line.windows(2).all(|w| w[1].1 >= w[0].1));
        }
        // Grenene går helt ut av utsnittet.
        assert!(lines[1].first().unwrap().1 < -5.0);
        assert!(lines[1].last().unwrap().1 > 5.0);
    }

    #[test]
    fn reciprocal_splits_at_zero() {
        // Både med og uten et prøvepunkt nøyaktig i polen.
        for (a, b) in [(-5.0, 5.0), (-5.0, 5.1234)] {
            let lines = plot("1/x", a, b);
            assert_eq!(lines.len(), 2);
            assert_clipped(&lines);
            assert!(lines[0].iter().all(|p| p.0 < 0.0 && p.1 < 0.0));
            assert!(lines[1].iter().all(|p| p.0 > 0.0 && p.1 > 0.0));
        }
    }

    #[test]
    fn even_pole_is_not_bridged() {
        let lines = plot("1/(x-0.0123)^2", -5.0, 5.0);
        assert_eq!(lines.len(), 2);
        assert_clipped(&lines);
    }

    #[test]
    fn floor_breaks_at_jumps() {
        let lines = plot("floor(x)", -2.5, 2.5);
        assert_eq!(lines.len(), 6);
        for line in &lines {
            assert!(line.iter().all(|p| p.1 == line[0].1), "{line:?}");
        }
    }

    #[test]
    fn sign_has_no_connecting_line() {
        let lines = plot("sign(x)", -5.0, 5.0);
        assert_eq!(lines.len(), 2);
        for line in &lines {
            assert!(line.iter().all(|p| p.1 == line[0].1));
        }
    }

    #[test]
    fn square_root_reaches_domain_edge() {
        let lines = plot("sqrt(x - 0.01234)", -5.0, 5.0);
        assert_eq!(lines.len(), 1);
        let first = lines[0][0];
        assert!((first.0 - 0.01234).abs() < 1e-9 && first.1 < 1e-4, "{first:?}");
    }

    #[test]
    fn logarithm_runs_out_of_view() {
        let lines = plot("ln(x)", -5.0, 5.0);
        assert_eq!(lines.len(), 1);
        assert!(lines[0][0].1 <= -14.9);
        assert_clipped(&lines);
    }

    #[test]
    fn gaps_in_domain() {
        let lines = plot("sqrt(x^2 - 4)", -5.0, 5.0);
        assert_eq!(lines.len(), 2);
        assert!((lines[0].last().unwrap().0 + 2.0).abs() < 1e-9);
        assert!((lines[1][0].0 - 2.0).abs() < 1e-9);
    }

    #[test]
    fn steep_but_continuous_stays_connected() {
        for s in ["1000000x", "cbrt(x - 0.001234) * 3", "atan(100000(x-0.01234))"] {
            assert_eq!(plot(s, -5.0, 5.0).len(), 1, "{s}");
        }
    }

    #[test]
    fn wild_oscillation_terminates() {
        let lines = plot("sin(1/x)", -1.0, 1.0);
        assert!(!lines.is_empty());
        assert!(lines.iter().map(Vec::len).sum::<usize>() < 100_000);
    }

    #[test]
    fn nothing_to_draw() {
        assert!(plot("sqrt(-1 - x^2)", -5.0, 5.0).is_empty());
        assert!(plot("unknownname", -5.0, 5.0).is_empty());
        assert!(plot("x", 5.0, -5.0).is_empty());
        assert!(plot("x + 1000", -5.0, 5.0).is_empty());
    }

    const VIEW: Viewport = Viewport {
        xmin: -5.0,
        xmax: 5.0,
        ymin: -5.0,
        ymax: 5.0,
        px_width: 800.0,
        px_height: 800.0,
    };

    #[test]
    fn parametric_circle() {
        let (x, y) = (parse("3cos(t)").unwrap(), parse("3sin(t)").unwrap());
        let lines = sample_parametric(&x, &y, "t", &EmptyEnv, (0.0, std::f64::consts::TAU), &VIEW);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].iter().all(|p| (p.0.hypot(p.1) - 3.0).abs() < 1e-9));
        assert!(dist(lines[0][0], *lines[0].last().unwrap()) < 1e-9);
    }

    #[test]
    fn polar_cardioid_and_pole() {
        let r = parse("1 + cos(t)").unwrap();
        let lines = sample_polar(&r, "t", &EmptyEnv, (0.0, std::f64::consts::TAU), &VIEW);
        assert_eq!(lines.len(), 1);
        // 1/cos(θ) er den loddrette linja x = 1, brutt der r går mot uendelig.
        let r = parse("1/cos(t)").unwrap();
        let lines = sample_polar(&r, "t", &EmptyEnv, (0.0, std::f64::consts::PI), &VIEW);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().flatten().all(|p| (p.0 - 1.0).abs() < 1e-6));
    }

    #[test]
    #[ignore = "tidsmåling: cargo test --release -p skolecas-num timing -- --ignored --nocapture"]
    fn timing() {
        for s in ["x^2", "sin(x)", "tan(x)", "1/x", "floor(x)", "x^3 - 3x + sqrt(x)", "sin(1/x)"] {
            let e = parse(s).unwrap();
            let start = std::time::Instant::now();
            let mut points = 0;
            for _ in 0..50 {
                let lines = sample_function(&e, "x", &EmptyEnv, -10.0, 10.0, 1000.0, (-7.0, 7.0));
                points = lines.iter().map(Vec::len).sum::<usize>();
            }
            println!("{s}: {:?} per plott, {points} punkter", start.elapsed() / 50);
        }
    }
}
