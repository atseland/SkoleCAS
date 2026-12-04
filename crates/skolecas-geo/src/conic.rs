//! Kjeglesnitt: klassifisering av `A·x² + B·xy + C·y² + D·x + E·y + F = 0`, en kanonisk form med
//! egen akse, parametrisering og de geometriske størrelsene (brennpunkter, toppunkter, asymptoter,
//! styrelinjer, akser og eksentrisitet).

mod define;
mod expr;
mod sample;
mod solve;

use std::f64::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::geom::{Affine, Point2, Vec2};
use crate::value::Line;

pub use define::ConicDef;
pub(crate) use define::{
    analyze, assemble, evaluate, index_limit, parts, solution_count, tangent_count,
};
pub(crate) use expr::{coefficients, is_conic_equation};
pub use solve::polar;
pub(crate) use solve::tangent;
pub(crate) use solve::{five_points, intersect_all, isolate_roots, linear_conic, real_roots};

/// Relativ toleranse når en koeffisient regnes som null.
const ZERO: f64 = 1e-10;
/// To halvakser så like regnes som en sirkel.
const ROUND: f64 = 1e-9;

/// Undertypen et kjeglesnitt har akkurat nå; den følger verdiene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConicType {
    Circle,
    Ellipse,
    Hyperbola,
    Parabola,
    /// To linjer, én linje, ett punkt eller den tomme mengden.
    Degenerate,
}

/// Kanonisk form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConicShape {
    /// `center + a·cos t·axis + b·sin t·axis⊥`; `a` er halvaksen langs `axis`.
    Ellipse {
        center: Point2,
        axis: Vec2,
        a: f64,
        b: f64,
    },
    /// `center + (a / cos t)·axis + b·tan t·axis⊥`; `axis` er hovedaksen.
    Hyperbola {
        center: Point2,
        axis: Vec2,
        a: f64,
        b: f64,
    },
    /// `vertex + t·axis⊥ + t²/(4p)·axis`; `axis` peker inn i parabelen og `p > 0`.
    Parabola {
        vertex: Point2,
        axis: Vec2,
        p: f64,
    },
    /// Én eller to rette linjer.
    Lines(Vec<Line>),
    Point(Point2),
    Empty,
}

/// Et utregnet kjeglesnitt: koeffisientene `[A, B, C, D, E, F]` og den kanoniske formen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conic {
    pub q: [f64; 6],
    pub shape: ConicShape,
}

/// `Q(x, y)` for koeffisientene.
pub(crate) fn value_at(q: &[f64; 6], p: Point2) -> f64 {
    q[0] * p.x * p.x + q[1] * p.x * p.y + q[2] * p.y * p.y + q[3] * p.x + q[4] * p.y + q[5]
}

pub(crate) fn gradient(q: &[f64; 6], p: Point2) -> Vec2 {
    Vec2::new(2.0 * q[0] * p.x + q[1] * p.y + q[3], q[1] * p.x + 2.0 * q[2] * p.y + q[4])
}

/// Koeffisientene til `Q(origin + x·u + y·v)` som polynom i `(x, y)`.
pub(crate) fn in_frame(q: &[f64; 6], origin: Point2, u: Vec2, v: Vec2) -> [f64; 6] {
    let [a, b, c, ..] = *q;
    let form = |s: Vec2, t: Vec2| a * s.x * t.x + b / 2.0 * (s.x * t.y + s.y * t.x) + c * s.y * t.y;
    let g = gradient(q, origin);
    [form(u, u), 2.0 * form(u, v), form(v, v), g.dot(u), g.dot(v), value_at(q, origin)]
}

/// Koeffisientene til en kurve gitt ved `Q` i rammen `(origin, u, u⊥)`.
fn from_frame(local: [f64; 6], origin: Point2, u: Vec2) -> [f64; 6] {
    let v = u.perp();
    // Det globale punktet uttrykt i rammen: x' = u·(p − origin), y' = v·(p − origin).
    let back = Point2::new(-u.dot(origin), -v.dot(origin));
    in_frame(&local, back, Point2::new(u.x, v.x), Point2::new(u.y, v.y))
}

/// Retningen med entydig fortegn: mot høyre, og oppover for loddrette.
fn upright(d: Vec2) -> Vec2 {
    if d.x < -1e-12 || (d.x.abs() <= 1e-12 && d.y < 0.0) { -d } else { d }
}

/// Linjen `a·x + b·y + c = 0`.
pub(crate) fn line_from(a: f64, b: f64, c: f64) -> Option<Line> {
    let n = a.hypot(b);
    if !(n.is_finite() && n > f64::MIN_POSITIVE && c.is_finite()) {
        return None;
    }
    let (a, b, c) = (a / n, b / n, c / n);
    let origin = Point2::new(-a * c, -b * c);
    Line::new(origin, upright(Point2::new(b, -a)))
}

fn square_root(v: f64) -> Option<f64> {
    (v > 0.0 && v.is_finite()).then(|| v.sqrt())
}

impl Conic {
    /// Kjeglesnittet med disse koeffisientene. `None` når alle er null (hele planet) eller noen
    /// ikke er endelige.
    pub fn from_coefficients(q: [f64; 6]) -> Option<Conic> {
        let largest = q.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        if !q.iter().all(|v| v.is_finite()) || largest == 0.0 {
            return None;
        }
        Some(Conic { q, shape: classify(q, largest)? })
    }

    /// Kjeglesnittet med en gitt kanonisk form (ikke utartet).
    pub fn from_shape(shape: ConicShape) -> Option<Conic> {
        let q = match &shape {
            ConicShape::Ellipse { center, axis, a, b } => {
                (*a > 0.0 && *b > 0.0).then_some(())?;
                from_frame([1.0 / (a * a), 0.0, 1.0 / (b * b), 0.0, 0.0, -1.0], *center, *axis)
            }
            ConicShape::Hyperbola { center, axis, a, b } => {
                (*a > 0.0 && *b > 0.0).then_some(())?;
                from_frame([1.0 / (a * a), 0.0, -1.0 / (b * b), 0.0, 0.0, -1.0], *center, *axis)
            }
            ConicShape::Parabola { vertex, axis, p } => {
                (*p > 0.0).then_some(())?;
                from_frame([0.0, 0.0, 1.0, -4.0 * p, 0.0, 0.0], *vertex, *axis)
            }
            ConicShape::Lines(lines) => match lines.as_slice() {
                [l] => [0.0, 0.0, 0.0, l.a, l.b, l.c],
                [l, m] => [
                    l.a * m.a,
                    l.a * m.b + l.b * m.a,
                    l.b * m.b,
                    l.a * m.c + l.c * m.a,
                    l.b * m.c + l.c * m.b,
                    l.c * m.c,
                ],
                _ => return None,
            },
            ConicShape::Point(p) => [1.0, 0.0, 1.0, -2.0 * p.x, -2.0 * p.y, p.dot(*p)],
            ConicShape::Empty => [1.0, 0.0, 1.0, 0.0, 0.0, 1.0],
        };
        q.iter().all(|v| v.is_finite()).then_some(Conic { q, shape })
    }

    /// Sirkelen med sentrum og radius.
    pub fn circle(center: Point2, radius: f64) -> Option<Conic> {
        Conic::from_shape(ConicShape::Ellipse {
            center,
            axis: Point2::new(1.0, 0.0),
            a: radius,
            b: radius,
        })
    }

    /// Ellipsen med brennpunktene og den store halvaksen `a`. `None` når `a` ikke er større enn
    /// halve brennpunktavstanden.
    pub fn ellipse(f1: Point2, f2: Point2, a: f64) -> Option<Conic> {
        let c = f1.distance(f2) / 2.0;
        let b = square_root((a - c) * (a + c))?;
        (a > 0.0).then_some(())?;
        let axis = (f2 - f1).unit().unwrap_or(Point2::new(1.0, 0.0));
        Conic::from_shape(ConicShape::Ellipse { center: f1.midpoint(f2), axis, a, b })
    }

    /// Hyperbelen med brennpunktene og den halve hovedaksen `a`.
    pub fn hyperbola(f1: Point2, f2: Point2, a: f64) -> Option<Conic> {
        let c = f1.distance(f2) / 2.0;
        let b = square_root((c - a) * (c + a))?;
        (a > 0.0).then_some(())?;
        let axis = (f2 - f1).unit()?;
        Conic::from_shape(ConicShape::Hyperbola { center: f1.midpoint(f2), axis, a, b })
    }

    /// Parabelen med brennpunkt og styrelinje.
    pub fn parabola(focus: Point2, directrix: &Line) -> Option<Conic> {
        let d = directrix.dir.unit()?;
        let foot = directrix.origin + d * (focus - directrix.origin).dot(d);
        let away = focus - foot;
        let axis = away.unit()?;
        let p = away.norm() / 2.0;
        (p > 1e-12 * (1.0 + focus.norm())).then_some(())?;
        Conic::from_shape(ConicShape::Parabola { vertex: foot.midpoint(focus), axis, p })
    }

    pub fn kind(&self) -> ConicType {
        match &self.shape {
            ConicShape::Ellipse { a, b, .. } if (a - b).abs() <= ROUND * a.max(*b) => {
                ConicType::Circle
            }
            ConicShape::Ellipse { .. } => ConicType::Ellipse,
            ConicShape::Hyperbola { .. } => ConicType::Hyperbola,
            ConicShape::Parabola { .. } => ConicType::Parabola,
            _ => ConicType::Degenerate,
        }
    }

    /// Punktet med parameteren `t`.
    pub fn point_at(&self, t: f64) -> Option<Point2> {
        let at = |o: Point2, u: Vec2, x: f64, y: f64| o + u * x + u.perp() * y;
        let p = match &self.shape {
            ConicShape::Ellipse { center, axis, a, b } => {
                at(*center, *axis, a * t.cos(), b * t.sin())
            }
            ConicShape::Hyperbola { center, axis, a, b } => {
                (t.cos().abs() > 1e-12).then_some(())?;
                at(*center, *axis, a / t.cos(), b * t.tan())
            }
            ConicShape::Parabola { vertex, axis, p } => at(*vertex, *axis, t * t / (4.0 * p), t),
            // Parameteren velger linjen med fortegnet til cos t og stedet på den med tan t.
            ConicShape::Lines(lines) => {
                (t.cos().abs() > 1e-12).then_some(())?;
                let l = lines.get(usize::from(t.cos() < 0.0 && lines.len() > 1))?;
                l.origin + l.dir.unit()? * t.tan()
            }
            ConicShape::Point(p) => *p,
            ConicShape::Empty => return None,
        };
        p.is_finite().then_some(p)
    }

    /// Parameteren til punktet på kurven nærmest `p`.
    pub fn project(&self, p: Point2) -> Option<f64> {
        let local = |o: Point2, u: Vec2| Point2::new((p - o).dot(u), (p - o).dot(u.perp()));
        match &self.shape {
            ConicShape::Ellipse { center, axis, a, b } => {
                let q = local(*center, *axis);
                let d = |t: f64| (a * t.cos() - q.x).hypot(b * t.sin() - q.y);
                Some(minimize(&d, 0.0, TAU, 180).rem_euclid(TAU))
            }
            ConicShape::Hyperbola { center, axis, a, b } => {
                let q = local(*center, *axis);
                let reach = (q.norm() + a) / b + 1.0;
                let (from, to) = ((-reach).asinh(), reach.asinh());
                let nearest = |side: f64| {
                    let d = |u: f64| (side * a * u.cosh() - q.x).hypot(b * u.sinh() - q.y);
                    let u = minimize(&d, from, to, 200);
                    (d(u), u)
                };
                let (right, left) = (nearest(1.0), nearest(-1.0));
                Some(if right.0 <= left.0 {
                    right.1.sinh().atan().rem_euclid(TAU)
                } else {
                    // På venstre gren er `tan t` den samme, men `cos t` er negativ.
                    (left.1.sinh().atan() + PI).rem_euclid(TAU)
                })
            }
            ConicShape::Parabola { vertex, axis, p: focal } => {
                let q = local(*vertex, *axis);
                // Den deriverte av avstanden i andre: t³/(8p²) + t·(1 − x/(2p)) − y.
                let cubic =
                    [-q.y, 1.0 - q.x / (2.0 * focal), 0.0, 1.0 / (8.0 * focal * focal), 0.0];
                real_roots(&cubic).into_iter().min_by(|s, t| {
                    let d = |t: f64| (t * t / (4.0 * focal) - q.x).hypot(t - q.y);
                    d(*s).total_cmp(&d(*t))
                })
            }
            ConicShape::Lines(lines) => {
                let (index, line) = lines.iter().enumerate().min_by(|(_, l), (_, m)| {
                    l.linear().distance(p).total_cmp(&m.linear().distance(p))
                })?;
                let along = (p - line.origin).dot(line.dir.unit()?);
                let t = along.atan() + if index == 1 { PI } else { 0.0 };
                Some(t.rem_euclid(TAU))
            }
            ConicShape::Point(_) => Some(0.0),
            ConicShape::Empty => None,
        }
    }

    /// Avstanden fra `p` til kurven.
    pub fn distance(&self, p: Point2) -> Option<f64> {
        Some(self.point_at(self.project(p)?)?.distance(p))
    }

    /// Sentrum; for to kryssende linjer skjæringen mellom dem.
    pub fn center(&self) -> Option<Point2> {
        match &self.shape {
            ConicShape::Ellipse { center, .. } | ConicShape::Hyperbola { center, .. } => {
                Some(*center)
            }
            ConicShape::Point(p) => Some(*p),
            ConicShape::Lines(lines) => match lines.as_slice() {
                [l, m] => crate::geom::linear_linear(l.linear(), m.linear()),
                _ => None,
            },
            ConicShape::Parabola { .. } | ConicShape::Empty => None,
        }
    }

    /// Ellipsens store akse og de to halvaksene, store først.
    fn major(axis: Vec2, a: f64, b: f64) -> (Vec2, f64, f64) {
        if a >= b { (axis, a, b) } else { (upright(axis.perp()), b, a) }
    }

    /// Brennpunktene.
    pub fn foci(&self) -> Vec<Point2> {
        let pair = |o: Point2, u: Vec2, c: f64| vec![o - u * c, o + u * c];
        match &self.shape {
            ConicShape::Ellipse { center, axis, a, b } => {
                if self.kind() == ConicType::Circle {
                    return vec![*center];
                }
                let (u, long, short) = Conic::major(*axis, *a, *b);
                pair(*center, u, ((long - short) * (long + short)).sqrt())
            }
            ConicShape::Hyperbola { center, axis, a, b } => pair(*center, *axis, a.hypot(*b)),
            ConicShape::Parabola { vertex, axis, p } => vec![*vertex + *axis * *p],
            _ => Vec::new(),
        }
    }

    /// Toppunktene: for ellipser endene av storaksen og så av lilleaksen. En sirkel har ingen.
    pub fn vertices(&self) -> Vec<Point2> {
        match &self.shape {
            ConicShape::Ellipse { center, axis, a, b } if self.kind() != ConicType::Circle => {
                let (u, long, short) = Conic::major(*axis, *a, *b);
                let v = u.perp();
                vec![
                    *center - u * long,
                    *center + u * long,
                    *center - v * short,
                    *center + v * short,
                ]
            }
            ConicShape::Hyperbola { center, axis, a, .. } => {
                vec![*center - *axis * *a, *center + *axis * *a]
            }
            ConicShape::Parabola { vertex, .. } => vec![*vertex],
            _ => Vec::new(),
        }
    }

    /// Symmetriaksene, hovedaksen først.
    pub fn axes(&self) -> Vec<Line> {
        let lines = |o: Point2, directions: &[Vec2]| {
            directions.iter().filter_map(|d| Line::new(o, upright(*d))).collect()
        };
        match &self.shape {
            ConicShape::Ellipse { center, axis, a, b } => {
                let (u, ..) = Conic::major(*axis, *a, *b);
                lines(*center, &[u, u.perp()])
            }
            ConicShape::Hyperbola { center, axis, .. } => lines(*center, &[*axis, axis.perp()]),
            ConicShape::Parabola { vertex, axis, .. } => lines(*vertex, &[*axis]),
            _ => Vec::new(),
        }
    }

    /// Asymptotene til en hyperbel.
    pub fn asymptotes(&self) -> Vec<Line> {
        let ConicShape::Hyperbola { center, axis, a, b } = &self.shape else { return Vec::new() };
        [-*b, *b]
            .iter()
            .filter_map(|b| Line::new(*center, upright((*axis * *a + axis.perp() * *b).unit()?)))
            .collect()
    }

    /// Styrelinjene, i samme rekkefølge som brennpunktene.
    pub fn directrices(&self) -> Vec<Line> {
        let across = |at: Point2, u: Vec2| Line::new(at, upright(u.perp()));
        let pair = |o: Point2, u: Vec2, d: f64| {
            [o - u * d, o + u * d].iter().filter_map(|p| across(*p, u)).collect()
        };
        match &self.shape {
            ConicShape::Ellipse { center, axis, a, b } if self.kind() != ConicType::Circle => {
                let (u, long, short) = Conic::major(*axis, *a, *b);
                pair(*center, u, long * long / ((long - short) * (long + short)).sqrt())
            }
            ConicShape::Hyperbola { center, axis, a, b } => {
                pair(*center, *axis, a * a / a.hypot(*b))
            }
            ConicShape::Parabola { vertex, axis, p } => {
                across(*vertex - *axis * *p, *axis).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    pub fn eccentricity(&self) -> Option<f64> {
        match &self.shape {
            ConicShape::Ellipse { a, b, .. } => {
                if self.kind() == ConicType::Circle {
                    return Some(0.0);
                }
                let (long, short) = (a.max(*b), a.min(*b));
                Some(((long - short) * (long + short)).sqrt() / long)
            }
            ConicShape::Hyperbola { a, b, .. } => Some(a.hypot(*b) / a),
            ConicShape::Parabola { .. } => Some(1.0),
            _ => None,
        }
    }

    /// Arealet innenfor en ellipse.
    pub fn area(&self) -> Option<f64> {
        match &self.shape {
            ConicShape::Ellipse { a, b, .. } => Some(PI * a * b),
            _ => None,
        }
    }

    /// Radien når kjeglesnittet er en sirkel.
    pub fn radius(&self) -> Option<f64> {
        match &self.shape {
            ConicShape::Ellipse { a, .. } if self.kind() == ConicType::Circle => Some(*a),
            _ => None,
        }
    }

    /// Bildet under en likedannhetsavbildning.
    pub(crate) fn transformed(&self, map: &Affine) -> Option<Conic> {
        let direction = |d: Vec2| map.vector(d).unit();
        let k = map.scale();
        let line = |l: &Line| Line::new(map.point(l.origin), direction(l.dir)?);
        let shape = match &self.shape {
            ConicShape::Ellipse { center, axis, a, b } => ConicShape::Ellipse {
                center: map.point(*center),
                axis: direction(*axis)?,
                a: a * k,
                b: b * k,
            },
            ConicShape::Hyperbola { center, axis, a, b } => ConicShape::Hyperbola {
                center: map.point(*center),
                axis: direction(*axis)?,
                a: a * k,
                b: b * k,
            },
            ConicShape::Parabola { vertex, axis, p } => ConicShape::Parabola {
                vertex: map.point(*vertex),
                axis: direction(*axis)?,
                p: p * k,
            },
            ConicShape::Lines(lines) => {
                ConicShape::Lines(lines.iter().map(line).collect::<Option<_>>()?)
            }
            ConicShape::Point(p) => ConicShape::Point(map.point(*p)),
            ConicShape::Empty => ConicShape::Empty,
        };
        Conic::from_shape(shape)
    }

    pub(crate) fn is_finite(&self) -> bool {
        self.q.iter().all(|v| v.is_finite())
    }
}

/// Parameteren i `[from, to]` der `f` er minst: grovt søk fulgt av gyllent snitt.
fn minimize(f: &dyn Fn(f64) -> f64, from: f64, to: f64, samples: u32) -> f64 {
    let step = (to - from) / f64::from(samples);
    let best = (0..=samples)
        .map(|i| from + step * f64::from(i))
        .min_by(|s, t| f(*s).total_cmp(&f(*t)))
        .unwrap_or(from);
    const GOLD: f64 = 0.618_033_988_749_894_8;
    let (mut lo, mut hi) = (best - step, best + step);
    for _ in 0..80 {
        let (s, t) = (hi - GOLD * (hi - lo), lo + GOLD * (hi - lo));
        if f(s) < f(t) {
            hi = t;
        } else {
            lo = s;
        }
    }
    (lo + hi) / 2.0
}

fn classify(q: [f64; 6], largest: f64) -> Option<ConicShape> {
    let q = q.map(|v| v / largest);
    let [a, b, c, d, e, f] = q;
    let quadratic = a.abs().max(b.abs()).max(c.abs());
    if quadratic <= ZERO * ZERO {
        // Ingen andregradsledd: en linje eller ingenting.
        return Some(match line_from(d, e, f) {
            Some(l) if d.abs().max(e.abs()) > ZERO * ZERO => ConicShape::Lines(vec![l]),
            _ => ConicShape::Empty,
        });
    }
    // Drei så blandingsleddet forsvinner. Uten blandingsledd beholdes x-aksen.
    let theta = if b.abs() <= ZERO * quadratic { 0.0 } else { 0.5 * b.atan2(a - c) };
    let u = if theta == 0.0 { Point2::new(1.0, 0.0) } else { upright(Point2::polar(theta)) };
    let v = u.perp();
    let [mut l1, _, mut l2, d1, e1, _] = in_frame(&q, Point2::new(0.0, 0.0), u, v);
    if l1.abs() <= ZERO * quadratic {
        l1 = 0.0;
    }
    if l2.abs() <= ZERO * quadratic {
        l2 = 0.0;
    }
    if l1 != 0.0 && l2 != 0.0 {
        let (x0, y0) = (-d1 / (2.0 * l1), -e1 / (2.0 * l2));
        let center = u * x0 + v * y0;
        // `l1·X² + l2·Y² = k` rundt sentrum.
        let parts = [f, d1 * d1 / (4.0 * l1), e1 * e1 / (4.0 * l2)];
        let mut k = -parts[0] + parts[1] + parts[2];
        if k.abs() <= ZERO * parts.iter().fold(0.0f64, |m, p| m.max(p.abs())) {
            k = 0.0;
        }
        return Some(if l1 * l2 > 0.0 {
            match (square_root(k / l1), square_root(k / l2)) {
                (Some(a), Some(b)) => ConicShape::Ellipse { center, axis: u, a, b },
                _ if k == 0.0 => ConicShape::Point(center),
                _ => ConicShape::Empty,
            }
        } else if k == 0.0 {
            let slope = (-l1 / l2).sqrt();
            let lines = [-slope, slope]
                .iter()
                .filter_map(|s| Line::new(center, upright((u + v * *s).unit()?)))
                .collect();
            ConicShape::Lines(lines)
        } else if let Some(a) = square_root(k / l1) {
            ConicShape::Hyperbola { center, axis: u, a, b: square_root(-k / l2)? }
        } else {
            ConicShape::Hyperbola {
                center,
                axis: upright(v),
                a: square_root(k / l2)?,
                b: square_root(-k / l1)?,
            }
        });
    }
    // Ett andregradsledd: `l·s² + ds·s + dt·t + f = 0`, der `s` går langs `along`.
    let (l, along, across, ds, dt) =
        if l1 != 0.0 { (l1, u, v, d1, e1) } else { (l2, v, -u, e1, -d1) };
    let s0 = -ds / (2.0 * l);
    let rest = ds * ds / (4.0 * l) - f;
    let size = d1.abs().max(e1.abs()).max(quadratic);
    if dt.abs() > ZERO * size {
        // (s − s0)² = −(dt/l)·(t − t0)
        let t0 = rest / dt;
        let four_p = -dt / l;
        let vertex = along * s0 + across * t0;
        let axis = if four_p > 0.0 { across } else { -across };
        return Some(ConicShape::Parabola { vertex, axis, p: four_p.abs() / 4.0 });
    }
    // Linjer på tvers av `along`: (s − s0)² = rest/l.
    let mut gap = rest / l;
    if (rest.abs()) <= ZERO * (ds * ds / (4.0 * l)).abs().max(f.abs()) {
        gap = 0.0;
    }
    let line = |s: f64| Line::new(along * s, upright(across));
    Some(if gap < 0.0 {
        ConicShape::Empty
    } else if gap == 0.0 {
        ConicShape::Lines(line(s0).into_iter().collect())
    } else {
        let h = gap.sqrt();
        ConicShape::Lines([s0 - h, s0 + h].iter().filter_map(|s| line(*s)).collect())
    })
}

#[cfg(test)]
mod tests;
