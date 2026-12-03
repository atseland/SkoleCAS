//! Romfigurer: polyedre (prisme, pyramide, de regulære), sylinder og kjegle.

use std::collections::BTreeSet;
use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::geom::{area_vector, mean};
use crate::{EPS, Point3, Polygon3, SpaceError, Vec3};

/// Et lukket polyeder. Hver sideflate er en liste av hjørneindekser mot klokka sett utenfra.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polyhedron {
    pub vertices: Vec<Point3>,
    pub faces: Vec<Vec<usize>>,
}

/// De fem regulære polyedrene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Regular {
    Tetrahedron,
    Cube,
    Octahedron,
    Dodecahedron,
    Icosahedron,
}

impl Polyhedron {
    /// Prisme med grunnflaten `base` forskjøvet med `offset` (kan være skjevt).
    pub fn prism(base: &[Point3], offset: Vec3) -> Result<Self, SpaceError> {
        let base = oriented_base(base, offset)?;
        let n = base.len();
        let mut vertices = base.clone();
        vertices.extend(base.iter().map(|&v| v + offset));
        let mut faces = vec![(0..n).rev().collect(), (n..2 * n).collect()];
        faces.extend((0..n).map(|i| {
            let j = (i + 1) % n;
            vec![i, j, j + n, i + n]
        }));
        Ok(Polyhedron { vertices, faces })
    }

    /// Rett prisme med høyde `height`; negativ høyde går mot omløpsnormalen til grunnflaten.
    pub fn right_prism(base: &[Point3], height: f64) -> Result<Self, SpaceError> {
        let normal = base_normal(base)?;
        Polyhedron::prism(base, normal * height)
    }

    pub fn pyramid(base: &[Point3], apex: Point3) -> Result<Self, SpaceError> {
        let first = *base.first().ok_or(SpaceError::Degenerate("grunnflaten mangler hjørner"))?;
        let base = oriented_base(base, apex - first)?;
        let n = base.len();
        let mut vertices = base;
        vertices.push(apex);
        let mut faces = vec![(0..n).rev().collect()];
        faces.extend((0..n).map(|i| vec![i, (i + 1) % n, n]));
        Ok(Polyhedron { vertices, faces })
    }

    /// Pyramide med toppunktet rett over gjennomsnittet av hjørnene i grunnflaten.
    pub fn right_pyramid(base: &[Point3], height: f64) -> Result<Self, SpaceError> {
        let normal = base_normal(base)?;
        Polyhedron::pyramid(base, mean(base) + normal * height)
    }

    /// Regulært polyeder med sentrum i `center` og sidekant `edge`.
    pub fn regular(kind: Regular, center: Point3, edge: f64) -> Result<Self, SpaceError> {
        if !center.is_finite() || !edge.is_finite() || edge <= 0.0 {
            return Err(SpaceError::Degenerate("sidekanten må være positiv"));
        }
        let unit = regular_vertices(kind);
        let shortest =
            unit.iter().skip(1).map(|v| v.distance(unit[0])).fold(f64::INFINITY, f64::min);
        let faces = hull_faces(&unit);
        let vertices = unit.iter().map(|&v| center + v * (edge / shortest)).collect();
        Ok(Polyhedron { vertices, faces })
    }

    /// Regulært polyeder som står på en sideflate med sidekanten `a`–`b`. Sideflaten ligger i
    /// planet gjennom `a`, `b` og `toward`, på samme side av `ab` som `toward`, og figuren går
    /// ut i retningen `(b − a) × (toward − a)`. Hjørne 0 havner i `a` og hjørne 1 i `b`
    /// i den første sideflaten.
    pub fn regular_on_edge(
        kind: Regular,
        a: Point3,
        b: Point3,
        toward: Point3,
    ) -> Result<Self, SpaceError> {
        if crate::parallel(b - a, toward - a) {
            return Err(SpaceError::Degenerate("de tre punktene ligger på linje"));
        }
        let x = (b - a).normalized().unwrap_or(Vec3::X);
        let z = x.cross(toward - a).normalized().unwrap_or(Vec3::Z);
        let y = z.cross(x);
        let model = Polyhedron::regular(kind, Vec3::ZERO, a.distance(b))?;
        let face = &model.faces[0];
        // Kanten tas baklengs så sideflaten havner i +y når figuren går ut i +z.
        let (origin, next) = (model.vertices[face[1]], model.vertices[face[0]]);
        let mx = (next - origin).normalized().unwrap_or(Vec3::X);
        let mz = -model.face_normal(0);
        let my = mz.cross(mx);
        let vertices = model
            .vertices
            .iter()
            .map(|&v| {
                let r = v - origin;
                a + x * r.dot(mx) + y * r.dot(my) + z * r.dot(mz)
            })
            .collect();
        Ok(Polyhedron { vertices, faces: model.faces })
    }

    pub fn face_points(&self, face: usize) -> Vec<Point3> {
        self.faces[face].iter().map(|&i| self.vertices[i]).collect()
    }

    /// Utadrettet enhetsnormal.
    pub fn face_normal(&self, face: usize) -> Vec3 {
        area_vector(&self.face_points(face)).normalized().unwrap_or(Vec3::Z)
    }

    pub fn face_area(&self, face: usize) -> f64 {
        area_vector(&self.face_points(face)).length()
    }

    pub fn surface_area(&self) -> f64 {
        (0..self.faces.len()).map(|f| self.face_area(f)).sum()
    }

    pub fn volume(&self) -> f64 {
        let c = mean(&self.vertices);
        let mut sum = 0.0;
        for face in &self.faces {
            for w in face.windows(2).skip(1) {
                let [p, q, r] = [face[0], w[0], w[1]].map(|i| self.vertices[i] - c);
                sum += p.dot(q.cross(r));
            }
        }
        (sum / 6.0).abs()
    }

    /// Alle sidekantene, hver av dem én gang.
    pub fn edges(&self) -> Vec<(usize, usize)> {
        let mut edges = BTreeSet::new();
        for face in &self.faces {
            for (i, &a) in face.iter().enumerate() {
                let b = face[(i + 1) % face.len()];
                edges.insert((a.min(b), a.max(b)));
            }
        }
        edges.into_iter().collect()
    }
}

fn base_normal(base: &[Point3]) -> Result<Vec3, SpaceError> {
    let polygon = Polygon3::new(base.to_vec())?;
    Ok(polygon.plane()?.unit_normal())
}

/// Grunnflaten med omløp mot klokka sett fra siden `toward` peker mot.
fn oriented_base(base: &[Point3], toward: Vec3) -> Result<Vec<Point3>, SpaceError> {
    let normal = base_normal(base)?;
    let height = normal.dot(toward);
    if !toward.is_finite() || height.abs() <= EPS * (1.0 + toward.length()) {
        return Err(SpaceError::Degenerate("figuren har ingen høyde over grunnflaten"));
    }
    let mut out = base.to_vec();
    if height < 0.0 {
        out.reverse();
    }
    Ok(out)
}

fn regular_vertices(kind: Regular) -> Vec<Vec3> {
    let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let signs = [-1.0, 1.0];
    let mut v = Vec::new();
    match kind {
        Regular::Tetrahedron => {
            v = [[1.0, 1.0, 1.0], [1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0]]
                .map(Vec3::from)
                .to_vec();
        }
        Regular::Cube | Regular::Dodecahedron => {
            for x in signs {
                for y in signs {
                    for z in signs {
                        v.push(Vec3::new(x, y, z));
                    }
                }
            }
            if kind == Regular::Dodecahedron {
                for a in signs {
                    for b in signs {
                        let (s, l) = (a / phi, b * phi);
                        v.extend([
                            Vec3::new(0.0, s, l),
                            Vec3::new(s, l, 0.0),
                            Vec3::new(l, 0.0, s),
                        ]);
                    }
                }
            }
        }
        Regular::Octahedron => {
            for s in signs {
                v.extend([Vec3::X * s, Vec3::Y * s, Vec3::Z * s]);
            }
        }
        Regular::Icosahedron => {
            for a in signs {
                for b in signs {
                    let l = b * phi;
                    v.extend([Vec3::new(0.0, a, l), Vec3::new(a, l, 0.0), Vec3::new(l, 0.0, a)]);
                }
            }
        }
    }
    v
}

/// Sideflatene i det konvekse hylsteret til en liten punktmengde sentrert om origo.
fn hull_faces(v: &[Vec3]) -> Vec<Vec<usize>> {
    const TOL: f64 = 1e-9;
    let mut seen = BTreeSet::new();
    let mut faces = Vec::new();
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            for k in j + 1..v.len() {
                let Some(mut n) = (v[j] - v[i]).cross(v[k] - v[i]).normalized() else {
                    continue;
                };
                if n.dot(v[i]) < 0.0 {
                    n = -n;
                }
                let d = n.dot(v[i]);
                if v.iter().any(|p| n.dot(*p) > d + TOL) {
                    continue;
                }
                let mut on: Vec<usize> =
                    (0..v.len()).filter(|&m| (n.dot(v[m]) - d).abs() <= TOL).collect();
                if !seen.insert(on.clone()) {
                    continue;
                }
                let c = on.iter().fold(Vec3::ZERO, |acc, &m| acc + v[m]) / on.len() as f64;
                let u = (v[on[0]] - c).normalized().unwrap_or(Vec3::X);
                let w = n.cross(u);
                let angle = |m: usize| (v[m] - c).dot(w).atan2((v[m] - c).dot(u));
                on.sort_by(|&a, &b| angle(a).total_cmp(&angle(b)));
                faces.push(on);
            }
        }
    }
    faces
}

/// Rett sirkulær sylinder: `base` er sentrum i bunnen, `axis` går til sentrum i toppen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cylinder {
    pub base: Point3,
    pub axis: Vec3,
    pub radius: f64,
}

impl Cylinder {
    pub fn new(base: Point3, axis: Vec3, radius: f64) -> Result<Self, SpaceError> {
        check_round(base, axis, radius)?;
        Ok(Cylinder { base, axis, radius })
    }

    pub fn height(&self) -> f64 {
        self.axis.length()
    }

    pub fn volume(&self) -> f64 {
        PI * self.radius * self.radius * self.height()
    }

    /// Arealet av den krumme flaten.
    pub fn lateral_area(&self) -> f64 {
        2.0 * PI * self.radius * self.height()
    }

    /// Hele overflaten, med bunn og topp.
    pub fn surface_area(&self) -> f64 {
        self.lateral_area() + 2.0 * PI * self.radius * self.radius
    }
}

/// Rett sirkulær kjegle: `base` er sentrum i grunnflaten, `base + axis` er toppunktet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cone {
    pub base: Point3,
    pub axis: Vec3,
    pub radius: f64,
}

impl Cone {
    pub fn new(base: Point3, axis: Vec3, radius: f64) -> Result<Self, SpaceError> {
        check_round(base, axis, radius)?;
        Ok(Cone { base, axis, radius })
    }

    pub fn apex(&self) -> Point3 {
        self.base + self.axis
    }

    pub fn height(&self) -> f64 {
        self.axis.length()
    }

    pub fn slant_height(&self) -> f64 {
        self.height().hypot(self.radius)
    }

    pub fn volume(&self) -> f64 {
        PI * self.radius * self.radius * self.height() / 3.0
    }

    pub fn lateral_area(&self) -> f64 {
        PI * self.radius * self.slant_height()
    }

    pub fn surface_area(&self) -> f64 {
        self.lateral_area() + PI * self.radius * self.radius
    }
}

fn check_round(base: Point3, axis: Vec3, radius: f64) -> Result<(), SpaceError> {
    if !base.is_finite() || axis.normalized().is_none() {
        return Err(SpaceError::Degenerate("figuren må ha en høyde større enn null"));
    }
    if !radius.is_finite() || radius <= 0.0 {
        return Err(SpaceError::Degenerate("radien må være positiv"));
    }
    Ok(())
}
