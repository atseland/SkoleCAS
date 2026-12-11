//! Utsnittet av rommet og klipping mot det.

use serde::{Deserialize, Serialize};

use crate::{Line3, Plane, Point3, Segment3, SpaceError, Vec3};

/// Akseparallell boks som flater, kurver, linjer og plan klippes mot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewBox {
    pub min: Point3,
    pub max: Point3,
}

impl Default for ViewBox {
    fn default() -> Self {
        ViewBox::cube(5.0)
    }
}

impl ViewBox {
    pub fn new(min: Point3, max: Point3) -> Result<Self, SpaceError> {
        let view = ViewBox { min, max };
        view.validate()?;
        Ok(view)
    }

    /// Boksen `[-half, half]³`.
    pub fn cube(half: f64) -> Self {
        ViewBox { min: Vec3::new(-half, -half, -half), max: Vec3::new(half, half, half) }
    }

    pub fn validate(&self) -> Result<(), SpaceError> {
        let ok = self.min.is_finite()
            && self.max.is_finite()
            && (0..3).all(|a| {
                let size = self.max.get(a) - self.min.get(a);
                size > 0.0 && size.is_finite()
            });
        if ok { Ok(()) } else { Err(SpaceError::InvalidView) }
    }

    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }

    pub fn center(&self) -> Point3 {
        self.min.midpoint(self.max)
    }

    pub fn diagonal(&self) -> f64 {
        self.size().length()
    }

    pub fn contains(&self, p: Point3) -> bool {
        let tol = self.slack();
        (0..3).all(|a| p.get(a) >= self.min.get(a) - tol && p.get(a) <= self.max.get(a) + tol)
    }

    pub(crate) fn slack(&self) -> f64 {
        1e-9 * self.diagonal()
    }

    /// Bitmaske over hvilke av de seks sidene punktet ligger utenfor.
    pub(crate) fn outcode(&self, p: Point3) -> u8 {
        let tol = self.slack();
        let mut code = 0;
        for a in 0..3 {
            if p.get(a) < self.min.get(a) - tol {
                code |= 1 << (2 * a);
            }
            if p.get(a) > self.max.get(a) + tol {
                code |= 2 << (2 * a);
            }
        }
        code
    }

    pub fn corners(&self) -> [Point3; 8] {
        std::array::from_fn(|i| {
            let pick = |bit: usize, a: usize| {
                if i & bit == 0 { self.min.get(a) } else { self.max.get(a) }
            };
            Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2))
        })
    }

    /// De 12 kantene i boksen.
    pub fn edges(&self) -> Vec<Segment3> {
        let c = self.corners();
        let mut edges = Vec::with_capacity(12);
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    edges.push(Segment3 { a: c[i], b: c[i | bit] });
                }
            }
        }
        edges
    }

    /// Den delen av `a + t(b − a)`, `t ∈ [t0, t1]`, som ligger i boksen.
    fn clip_parameters(
        &self,
        a: Point3,
        dir: Vec3,
        mut t0: f64,
        mut t1: f64,
    ) -> Option<(f64, f64)> {
        let tol = self.slack();
        for axis in 0..3 {
            let (p, d) = (a.get(axis), dir.get(axis));
            let (lo, hi) = (self.min.get(axis) - tol, self.max.get(axis) + tol);
            if d == 0.0 {
                if p < lo || p > hi {
                    return None;
                }
                continue;
            }
            let (mut near, mut far) = ((lo - p) / d, (hi - p) / d);
            if near > far {
                std::mem::swap(&mut near, &mut far);
            }
            t0 = t0.max(near);
            t1 = t1.min(far);
        }
        (t0 <= t1).then_some((t0, t1))
    }

    fn snap(&self, mut p: Point3) -> Point3 {
        for a in 0..3 {
            p.set(a, p.get(a).clamp(self.min.get(a), self.max.get(a)));
        }
        p
    }

    #[expect(clippy::float_cmp, reason = "t1 = 1 betyr at segmentet ikke klippes")]
    pub fn clip_segment(&self, s: &Segment3) -> Option<Segment3> {
        if !s.a.is_finite() || !s.b.is_finite() {
            return None;
        }
        let dir = s.b - s.a;
        let (t0, t1) = self.clip_parameters(s.a, dir, 0.0, 1.0)?;
        let a = if t0 == 0.0 { s.a } else { s.a + dir * t0 };
        let b = if t1 == 1.0 { s.b } else { s.a + dir * t1 };
        Some(Segment3 { a: self.snap(a), b: self.snap(b) })
    }

    /// Den synlige delen av en linje.
    pub fn clip_line(&self, line: &Line3) -> Option<Segment3> {
        let (t0, t1) =
            self.clip_parameters(line.point, line.dir, f64::NEG_INFINITY, f64::INFINITY)?;
        (t0.is_finite() && t1 > t0)
            .then(|| Segment3 { a: self.snap(line.at(t0)), b: self.snap(line.at(t1)) })
    }

    /// Den synlige delen av et plan som en konveks mangekant, mot klokka sett mot normalen.
    /// Tom hvis planet ikke går gjennom boksen.
    pub fn clip_plane(&self, plane: &Plane) -> Vec<Point3> {
        let tol = self.slack();
        let mut points: Vec<Point3> = Vec::new();
        let mut add = |p: Point3| {
            let p = self.snap(p);
            if points.iter().all(|q| q.distance(p) > 10.0 * tol) {
                points.push(p);
            }
        };
        for edge in self.edges() {
            let (sa, sb) = (plane.signed_distance(edge.a), plane.signed_distance(edge.b));
            if sa.abs() <= tol {
                add(edge.a);
            }
            if sb.abs() <= tol {
                add(edge.b);
            }
            if (sa > tol && sb < -tol) || (sa < -tol && sb > tol) {
                add(edge.a.lerp(edge.b, sa / (sa - sb)));
            }
        }
        if points.len() < 3 {
            return Vec::new();
        }
        let n = plane.unit_normal();
        let (u, v) = n.orthonormal_basis().unwrap_or((Vec3::X, Vec3::Y));
        let c = crate::geom::mean(&points);
        let angle = |p: &Point3| (*p - c).dot(v).atan2((*p - c).dot(u));
        points.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
        points
    }
}
