//! Polylinjene som tegner et kjeglesnitt i et utsnitt: parametriseringen deles opp til strekene
//! avviker mindre enn en brøkdel av en piksel der de synes.

use std::f64::consts::TAU;

use skolecas_num::Viewport;

use super::{Conic, ConicShape};
use crate::geom::{Point2, Vec2};
use crate::value::Line;

/// Største avvik mellom streken og kurven, i piksler.
const TOLERANCE_PX: f64 = 0.25;
/// Biter kurven deles i før den forfines.
const START: u32 = 96;
const MAX_DEPTH: u32 = 18;
/// Tak på antall punkter i én gren.
const MAX_POINTS: usize = 20_000;

struct Frame {
    low: Point2,
    high: Point2,
    /// Piksler per enhet, vannrett og loddrett.
    scale: Point2,
}

impl Frame {
    fn new(view: &Viewport) -> Option<Frame> {
        let (w, h) = (view.xmax - view.xmin, view.ymax - view.ymin);
        (w > 0.0 && h > 0.0 && view.px_width > 0.0 && view.px_height > 0.0).then(|| Frame {
            low: Point2::new(view.xmin - 0.05 * w, view.ymin - 0.05 * h),
            high: Point2::new(view.xmax + 0.05 * w, view.ymax + 0.05 * h),
            scale: Point2::new(view.px_width / w, view.px_height / h),
        })
    }

    fn pixels(&self, d: Vec2) -> Vec2 {
        Point2::new(d.x * self.scale.x, d.y * self.scale.y)
    }

    /// Kan biten gjennom disse punktene synes?
    fn near(&self, points: [Point2; 3]) -> bool {
        let fold = |f: fn(f64, f64) -> f64, pick: fn(Point2) -> f64| {
            points.iter().map(|p| pick(*p)).reduce(f).unwrap_or(0.0)
        };
        let (x0, x1) = (fold(f64::min, |p| p.x), fold(f64::max, |p| p.x));
        let (y0, y1) = (fold(f64::min, |p| p.y), fold(f64::max, |p| p.y));
        // Kurven kan bule litt utenfor punktene.
        let (mx, my) = (x1 - x0, y1 - y0);
        x1 + mx >= self.low.x
            && x0 - mx <= self.high.x
            && y1 + my >= self.low.y
            && y0 - my <= self.high.y
    }

    fn flat(&self, a: Point2, middle: Point2, b: Point2) -> bool {
        let (chord, to) = (self.pixels(b - a), self.pixels(middle - a));
        let off = match chord.unit() {
            Some(u) => u.cross(to).abs(),
            None => to.norm(),
        };
        off <= TOLERANCE_PX
    }

    /// Avstanden fra `p` til hjørnet lengst unna.
    fn reach(&self, p: Point2) -> f64 {
        [self.low.x, self.high.x]
            .iter()
            .flat_map(|x| [self.low.y, self.high.y].map(|y| p.distance(Point2::new(*x, y))))
            .fold(0.0, f64::max)
    }
}

fn refine(
    frame: &Frame,
    f: &dyn Fn(f64) -> Point2,
    (s, a): (f64, Point2),
    (t, b): (f64, Point2),
    depth: u32,
    out: &mut Vec<(f64, f64)>,
) {
    let mid = 0.5 * (s + t);
    let m = f(mid);
    if depth < MAX_DEPTH
        && out.len() < MAX_POINTS
        && frame.near([a, m, b])
        && !frame.flat(a, m, b)
    {
        refine(frame, f, (s, a), (mid, m), depth + 1, out);
        refine(frame, f, (mid, m), (t, b), depth + 1, out);
    } else {
        out.push((m.x, m.y));
        out.push((b.x, b.y));
    }
}

fn trace(frame: &Frame, f: &dyn Fn(f64) -> Point2, from: f64, to: f64) -> Vec<(f64, f64)> {
    let mut last = (from, f(from));
    let mut out = vec![(last.1.x, last.1.y)];
    for i in 1..=START {
        let t = from + (to - from) * f64::from(i) / f64::from(START);
        let next = (t, f(t));
        refine(frame, f, last, next, 0, &mut out);
        last = next;
    }
    out
}

/// Delen av en linje som ligger i utsnittet.
fn clipped(frame: &Frame, line: &Line) -> Option<Vec<(f64, f64)>> {
    let d = line.dir.unit()?;
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for (p, d, low, high) in [
        (line.origin.x, d.x, frame.low.x, frame.high.x),
        (line.origin.y, d.y, frame.low.y, frame.high.y),
    ] {
        if d == 0.0 {
            if p < low || p > high {
                return None;
            }
        } else {
            let (a, b) = ((low - p) / d, (high - p) / d);
            lo = lo.max(a.min(b));
            hi = hi.min(a.max(b));
        }
    }
    (lo < hi).then(|| {
        [lo, hi].iter().map(|t| line.origin + d * *t).map(|p| (p.x, p.y)).collect::<Vec<_>>()
    })
}

impl Conic {
    /// Polylinjene som tegner kurven i utsnittet. En ellipse er én lukket polylinje, en hyperbel
    /// én per gren. Et enkelt punkt gir ingen linjer.
    pub fn polylines(&self, view: &Viewport) -> Vec<Vec<(f64, f64)>> {
        let Some(frame) = Frame::new(view) else { return Vec::new() };
        let at = |o: Point2, u: Vec2, x: f64, y: f64| o + u * x + u.perp() * y;
        match &self.shape {
            ConicShape::Ellipse { center, axis, a, b } => {
                let f = |t: f64| at(*center, *axis, a * t.cos(), b * t.sin());
                let mut line = trace(&frame, &f, 0.0, TAU);
                if let (Some(first), Some(last)) = (line.first().copied(), line.last_mut()) {
                    *last = first;
                }
                vec![line]
            }
            ConicShape::Hyperbola { center, axis, a, b } => {
                let reach = frame.reach(*center);
                let end = (reach / b).asinh().max((reach / a).max(1.0).acosh()) + 0.1;
                [-1.0, 1.0]
                    .iter()
                    .map(|side| {
                        let f = |u: f64| at(*center, *axis, side * a * u.cosh(), b * u.sinh());
                        trace(&frame, &f, -end, end)
                    })
                    .collect()
            }
            ConicShape::Parabola { vertex, axis, p } => {
                let reach = frame.reach(*vertex);
                let end = reach.min((4.0 * p * reach).sqrt()) * 1.1 + 1e-9;
                let f = |t: f64| at(*vertex, *axis, t * t / (4.0 * p), t);
                vec![trace(&frame, &f, -end, end)]
            }
            ConicShape::Lines(lines) => lines.iter().filter_map(|l| clipped(&frame, l)).collect(),
            ConicShape::Point(_) | ConicShape::Empty => Vec::new(),
        }
    }
}
