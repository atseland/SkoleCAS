//! Analytisk geometri i planet: vektorregning, parametriserte kurver, skjæringer og avbildninger.

use std::f64::consts::TAU;
use std::ops::{Add, Mul, Neg, Sub};

use serde::{Deserialize, Serialize};

/// Relativ toleranse for «sammenfallende», «parallell» og «på kanten».
pub const EPS: f64 = 1e-9;

/// Et punkt (eller en vektor) i planet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

/// Samme representasjon som [`Point2`], brukt der verdien er en retning eller forflytning.
pub(crate) type Vec2 = Point2;

impl Point2 {
    pub fn new(x: f64, y: f64) -> Self {
        Point2 { x, y }
    }

    pub fn distance(self, other: Point2) -> f64 {
        (self - other).norm()
    }

    pub fn norm(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub fn dot(self, other: Vec2) -> f64 {
        self.x * other.x + self.y * other.y
    }

    /// z-komponenten av kryssproduktet.
    pub fn cross(self, other: Vec2) -> f64 {
        self.x * other.y - self.y * other.x
    }

    /// Dreid 90° mot klokka.
    pub fn perp(self) -> Vec2 {
        Vec2::new(-self.y, self.x)
    }

    /// Enhetsvektor, eller `None` for (tilnærmet) nullvektoren.
    pub fn unit(self) -> Option<Vec2> {
        let n = self.norm();
        (n.is_finite() && n > f64::MIN_POSITIVE).then(|| self * (1.0 / n))
    }

    /// Retningsvinkelen i `[0, 2π)`.
    pub fn angle(self) -> f64 {
        normalize_angle(self.y.atan2(self.x))
    }

    pub fn polar(angle: f64) -> Vec2 {
        Vec2::new(angle.cos(), angle.sin())
    }

    pub fn midpoint(self, other: Point2) -> Point2 {
        (self + other) * 0.5
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// Sammenfallende innenfor relativ toleranse.
    pub fn coincides(self, other: Point2) -> bool {
        let scale = 1.0 + self.norm().max(other.norm());
        self.distance(other) <= EPS * 1e-3 * scale
    }
}

impl Add for Point2 {
    type Output = Point2;
    fn add(self, o: Point2) -> Point2 {
        Point2::new(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Point2 {
    type Output = Point2;
    fn sub(self, o: Point2) -> Point2 {
        Point2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f64> for Point2 {
    type Output = Point2;
    fn mul(self, k: f64) -> Point2 {
        Point2::new(self.x * k, self.y * k)
    }
}

impl Neg for Point2 {
    type Output = Point2;
    fn neg(self) -> Point2 {
        Point2::new(-self.x, -self.y)
    }
}

pub fn normalize_angle(a: f64) -> f64 {
    let a = a.rem_euclid(TAU);
    if TAU - a < 1e-12 { 0.0 } else { a }
}

/// Vinkelen mot klokka fra `from` til `to`, i `[0, 2π)`.
pub fn ccw_angle(from: Vec2, to: Vec2) -> f64 {
    normalize_angle(from.cross(to).atan2(from.dot(to)))
}

/// En rett kurve `origin + t·dir` med `t` i `[min, max]` (linje, stråle eller linjestykke).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Linear {
    pub origin: Point2,
    pub dir: Vec2,
    pub min: f64,
    pub max: f64,
}

impl Linear {
    pub fn at(self, t: f64) -> Point2 {
        self.origin + self.dir * t
    }

    /// Parameteren til nærmeste punkt på den uendelige linjen.
    pub fn project_unbounded(self, p: Point2) -> f64 {
        let len2 = self.dir.dot(self.dir);
        if len2 > 0.0 { (p - self.origin).dot(self.dir) / len2 } else { 0.0 }
    }

    /// Parameteren til nærmeste punkt på selve kurven.
    pub fn project(self, p: Point2) -> f64 {
        self.project_unbounded(p).clamp(self.min, self.max)
    }

    pub fn contains_param(self, t: f64) -> bool {
        t >= self.min - EPS && t <= self.max + EPS
    }

    pub fn distance(self, p: Point2) -> f64 {
        p.distance(self.at(self.project(p)))
    }
}

/// Skjæring mellom to rette kurver. `None` hvis de er parallelle eller ikke møtes.
pub fn linear_linear(a: Linear, b: Linear) -> Option<Point2> {
    let (u, v) = (a.dir.unit()?, b.dir.unit()?);
    if u.cross(v).abs() <= EPS * 1e-3 {
        return None;
    }
    let denom = a.dir.cross(b.dir);
    let w = b.origin - a.origin;
    let t = w.cross(b.dir) / denom;
    let s = w.cross(a.dir) / denom;
    (a.contains_param(t) && b.contains_param(s)).then(|| a.at(t))
}

/// Skjæring mellom rett kurve og sirkel. Indeks 0 er løsningen med minst parameter langs kurven,
/// indeks 1 den andre; ved tangering faller de sammen. Rekkefølgen er dermed stabil under drag.
pub fn linear_circle(l: Linear, center: Point2, radius: f64) -> [Option<Point2>; 2] {
    if l.dir.unit().is_none() {
        return [None, None];
    }
    let t0 = l.project_unbounded(center);
    let d = center.distance(l.at(t0));
    if d > radius + EPS * (1.0 + radius) {
        return [None, None];
    }
    // `(r - d)(r + d)` bevarer presisjonen nær tangering.
    let h = ((radius - d) * (radius + d)).max(0.0).sqrt() / l.dir.norm();
    [t0 - h, t0 + h].map(|t| l.contains_param(t).then(|| l.at(t)))
}

/// Skjæring mellom to sirkler. Indeks 0 ligger til venstre for retningen fra første til andre
/// sentrum, indeks 1 til høyre.
pub fn circle_circle(c1: Point2, r1: f64, c2: Point2, r2: f64) -> [Option<Point2>; 2] {
    let delta = c2 - c1;
    let d = delta.norm();
    let tol = EPS * (1.0 + r1.max(r2));
    if c1.coincides(c2) || d > r1 + r2 + tol || d < (r1 - r2).abs() - tol {
        return [None, None];
    }
    let u = delta * (1.0 / d);
    let along = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
    let h = ((r1 - along) * (r1 + along)).max(0.0).sqrt();
    let base = c1 + u * along;
    [Some(base + u.perp() * h), Some(base - u.perp() * h)]
}

/// Berøringspunktet og tangentretningen for tangent nr. `index` (0 eller 1) fra `p` til sirkelen.
/// `None` når punktet ligger inni sirkelen.
pub fn tangent(p: Point2, center: Point2, radius: f64, index: usize) -> Option<(Point2, Vec2)> {
    let radial = p - center;
    let d = radial.norm();
    let tol = EPS * (1.0 + radius);
    if index > 1 || radius <= 0.0 || d < radius - tol {
        return None;
    }
    let sign = if index == 0 { 1.0 } else { -1.0 };
    if d <= radius + tol {
        return Some((p, radial.unit()?.perp() * sign));
    }
    let touch = center + Point2::polar(radial.angle() + sign * (radius / d).acos()) * radius;
    Some((touch, touch - p))
}

/// Omsentrum og omradius, eller `None` når punktene ligger på linje.
pub fn circumcircle(a: Point2, b: Point2, c: Point2) -> Option<(Point2, f64)> {
    let (u, v) = (b - a, c - a);
    if u.unit()?.cross(v.unit()?).abs() <= EPS * 1e-3 {
        return None;
    }
    let d = 2.0 * u.cross(v);
    let (uu, vv) = (u.dot(u), v.dot(v));
    let offset = Point2::new((v.y * uu - u.y * vv) / d, (u.x * vv - v.x * uu) / d);
    Some((a + offset, offset.norm()))
}

/// Areal med fortegn (positivt mot klokka).
pub fn signed_area(points: &[Point2]) -> f64 {
    let Some(&first) = points.first() else { return 0.0 };
    edges(points).map(|(a, b)| (a - first).cross(b - first)).sum::<f64>() / 2.0
}

/// Kantene i en lukket mangekant.
pub fn edges(points: &[Point2]) -> impl Iterator<Item = (Point2, Point2)> + '_ {
    points.iter().zip(points.iter().cycle().skip(1)).map(|(a, b)| (*a, *b))
}

pub fn perimeter(points: &[Point2]) -> f64 {
    edges(points).map(|(a, b)| a.distance(b)).sum()
}

pub fn segment(a: Point2, b: Point2) -> Linear {
    Linear { origin: a, dir: b - a, min: 0.0, max: 1.0 }
}

/// Punktet en andel `f` (modulo 1) rundt omkretsen, målt fra første hjørne.
pub fn polygon_at(points: &[Point2], f: f64) -> Option<Point2> {
    let total = perimeter(points);
    let mut left = f.rem_euclid(1.0) * total;
    for (a, b) in edges(points) {
        let len = a.distance(b);
        if left <= len && len > 0.0 {
            return Some(segment(a, b).at(left / len));
        }
        left -= len;
    }
    points.first().copied()
}

/// Andelen av omkretsen fram til punktet på randen nærmest `p`.
pub fn polygon_project(points: &[Point2], p: Point2) -> f64 {
    let total = perimeter(points);
    if total <= 0.0 {
        return 0.0;
    }
    let mut walked = 0.0;
    let mut best = (f64::INFINITY, 0.0);
    for (a, b) in edges(points) {
        let side = segment(a, b);
        let t = side.project(p);
        let dist = p.distance(side.at(t));
        let len = a.distance(b);
        if dist < best.0 {
            best = (dist, (walked + t * len) / total);
        }
        walked += len;
    }
    best.1.rem_euclid(1.0)
}

/// Ligger `p` strengt inne i mangekanten (like-odde-regelen)?
pub fn polygon_contains(points: &[Point2], p: Point2) -> bool {
    edges(points)
        .filter(|(a, b)| (a.y > p.y) != (b.y > p.y))
        .filter(|(a, b)| p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x))
        .count()
        % 2
        == 1
}

/// Affin avbildning `p ↦ M·p + t`. Alle som lages her er formlike avbildninger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    m: [[f64; 2]; 2],
    t: Vec2,
}

impl Affine {
    fn about(m: [[f64; 2]; 2], fixed: Point2) -> Affine {
        let linear = Affine { m, t: Point2::new(0.0, 0.0) };
        Affine { m, t: fixed - linear.vector(fixed) }
    }

    pub fn translation(v: Vec2) -> Affine {
        Affine { m: [[1.0, 0.0], [0.0, 1.0]], t: v }
    }

    pub fn rotation(center: Point2, angle: f64) -> Affine {
        let (s, c) = angle.sin_cos();
        Self::about([[c, -s], [s, c]], center)
    }

    pub fn dilation(center: Point2, k: f64) -> Affine {
        Self::about([[k, 0.0], [0.0, k]], center)
    }

    pub fn reflect_point(center: Point2) -> Affine {
        Self::dilation(center, -1.0)
    }

    pub fn reflect_line(origin: Point2, dir: Vec2) -> Option<Affine> {
        let u = dir.unit()?;
        let (a, b) = (u.x * u.x - u.y * u.y, 2.0 * u.x * u.y);
        Some(Self::about([[a, b], [b, -a]], origin))
    }

    pub fn point(&self, p: Point2) -> Point2 {
        self.vector(p) + self.t
    }

    pub fn vector(&self, v: Vec2) -> Vec2 {
        Point2::new(
            self.m[0][0] * v.x + self.m[0][1] * v.y,
            self.m[1][0] * v.x + self.m[1][1] * v.y,
        )
    }

    /// Lengdeforholdet.
    pub fn scale(&self) -> f64 {
        Point2::new(self.m[0][0], self.m[1][0]).norm()
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_PI_2, PI};

    use super::*;

    fn p(x: f64, y: f64) -> Point2 {
        Point2::new(x, y)
    }

    fn near(a: Point2, b: Point2) -> bool {
        a.distance(b) < 1e-9
    }

    #[test]
    fn distance() {
        assert_eq!(p(0.0, 0.0).distance(p(3.0, 4.0)), 5.0);
    }

    #[test]
    fn angles() {
        assert!((ccw_angle(p(1.0, 0.0), p(0.0, 1.0)) - FRAC_PI_2).abs() < 1e-12);
        assert!((ccw_angle(p(0.0, 1.0), p(1.0, 0.0)) - 3.0 * FRAC_PI_2).abs() < 1e-12);
        assert_eq!(ccw_angle(p(1.0, 0.0), p(2.0, 0.0)), 0.0);
    }

    #[test]
    fn circle_intersections_are_ordered() {
        let [left, right] = circle_circle(p(0.0, 0.0), 5.0, p(8.0, 0.0), 5.0);
        assert!(near(left.unwrap(), p(4.0, 3.0)));
        assert!(near(right.unwrap(), p(4.0, -3.0)));
        assert_eq!(circle_circle(p(0.0, 0.0), 1.0, p(5.0, 0.0), 1.0), [None, None]);
        assert_eq!(circle_circle(p(0.0, 0.0), 2.0, p(0.0, 0.0), 2.0), [None, None]);
        assert_eq!(circle_circle(p(0.0, 0.0), 5.0, p(1.0, 0.0), 1.0), [None, None]);
    }

    #[test]
    fn line_circle_and_ranges() {
        let line = Linear {
            origin: p(-10.0, 0.0),
            dir: p(1.0, 0.0),
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
        };
        let [a, b] = linear_circle(line, p(0.0, 0.0), 2.0);
        assert!(near(a.unwrap(), p(-2.0, 0.0)) && near(b.unwrap(), p(2.0, 0.0)));
        let half = segment(p(0.0, 0.0), p(10.0, 0.0));
        let [a, b] = linear_circle(half, p(0.0, 0.0), 2.0);
        assert!(a.is_none() && near(b.unwrap(), p(2.0, 0.0)));
        let [a, b] = linear_circle(line, p(0.0, 2.0), 2.0);
        assert!(near(a.unwrap(), b.unwrap()));
    }

    #[test]
    fn tangents() {
        let (t, _) = tangent(p(2.0, 0.0), p(0.0, 0.0), 1.0, 0).unwrap();
        assert!(near(t, p(0.5, 3f64.sqrt() / 2.0)));
        let (t, d) = tangent(p(1.0, 0.0), p(0.0, 0.0), 1.0, 0).unwrap();
        assert!(near(t, p(1.0, 0.0)) && near(d, p(0.0, 1.0)));
        assert!(tangent(p(0.5, 0.0), p(0.0, 0.0), 1.0, 0).is_none());
    }

    #[test]
    fn polygons() {
        let square = [p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0)];
        assert_eq!(signed_area(&square), 4.0);
        assert_eq!(perimeter(&square), 8.0);
        assert_eq!(polygon_at(&square, 0.375), Some(p(2.0, 1.0)));
        assert_eq!(polygon_project(&square, p(3.0, 1.0)), 0.375);
        assert!(polygon_contains(&square, p(1.0, 1.0)));
        assert!(!polygon_contains(&square, p(3.0, 1.0)));
    }

    #[test]
    fn affine_maps() {
        assert!(near(Affine::rotation(p(1.0, 0.0), PI).point(p(2.0, 0.0)), p(0.0, 0.0)));
        let m = Affine::reflect_line(p(0.0, 0.0), p(1.0, 1.0)).unwrap();
        assert!(near(m.point(p(3.0, 1.0)), p(1.0, 3.0)));
        assert_eq!(Affine::dilation(p(0.0, 0.0), -3.0).scale(), 3.0);
    }
}
