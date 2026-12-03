//! Trekantnett klare for WebGL, og nett for de faste figurene.

use std::f64::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::{Cone, Cylinder, Plane, Point3, Polygon3, Polyhedron, Sphere, Vec3, ViewBox};

/// Trekantnett. Trekantene går mot klokka sett fra siden normalene peker mot; lukkede figurer har
/// utadrettede normaler. Åpne flater bør tegnes tosidig.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mesh3 {
    pub positions: Vec<[f32; 3]>,
    /// Én enhetsnormal per hjørne.
    pub normals: Vec<[f32; 3]>,
    /// Tre indekser per trekant.
    pub indices: Vec<u32>,
    /// To indekser per strek: sidekanter, omriss eller rutelinjer (til `LineSegments`).
    pub edges: Vec<u32>,
}

impl Mesh3 {
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn triangle(&self, i: usize) -> [Point3; 3] {
        std::array::from_fn(|k| Vec3::from_f32(self.positions[self.indices[3 * i + k] as usize]))
    }

    pub fn area(&self) -> f64 {
        (0..self.triangle_count())
            .map(|i| {
                let [a, b, c] = self.triangle(i);
                (b - a).cross(c - a).length() / 2.0
            })
            .sum()
    }

    /// Volumet innenfor et lukket nett, positivt når trekantene vender utover.
    pub fn signed_volume(&self) -> f64 {
        (0..self.triangle_count())
            .map(|i| {
                let [a, b, c] = self.triangle(i);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    pub(crate) fn push_vertex(&mut self, position: Point3, normal: Vec3) -> u32 {
        let index = self.positions.len() as u32;
        self.positions.push(position.to_f32());
        self.normals.push(normal.normalized().unwrap_or(Vec3::Z).to_f32());
        index
    }

    pub(crate) fn push_triangle(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
    }

    pub(crate) fn push_edge(&mut self, a: u32, b: u32) {
        self.edges.extend([a, b]);
    }

    /// Alle trekantkantene, hver av dem én gang, som streker.
    pub(crate) fn edges_from_triangles(&mut self) {
        let (triangles, _) = self.indices.as_chunks::<3>();
        let mut edges: Vec<(u32, u32)> = triangles
            .iter()
            .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
            .map(|(a, b)| (a.min(b), a.max(b)))
            .collect();
        edges.sort_unstable();
        edges.dedup();
        self.edges = edges.into_iter().flat_map(|(a, b)| [a, b]).collect();
    }
}

/// Kule med jevne normaler. Nettet er lukket: ett hjørne i hver pol og sydd søm.
pub fn sphere_mesh(sphere: &Sphere, slices: usize, stacks: usize) -> Mesh3 {
    let (slices, stacks) = (slices.clamp(3, 512), stacks.clamp(2, 256));
    let mut mesh = Mesh3::default();
    let add = |mesh: &mut Mesh3, n: Vec3| mesh.push_vertex(sphere.center + n * sphere.radius, n);
    let north = add(&mut mesh, Vec3::Z);
    for k in 1..stacks {
        let theta = PI * k as f64 / stacks as f64;
        for s in 0..slices {
            let phi = TAU * s as f64 / slices as f64;
            let n = Vec3::new(theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos());
            add(&mut mesh, n);
        }
    }
    let south = add(&mut mesh, -Vec3::Z);
    let ring = |k: usize, s: usize| (1 + (k - 1) * slices + s % slices) as u32;
    for s in 0..slices {
        mesh.push_triangle(north, ring(1, s), ring(1, s + 1));
        for k in 1..stacks - 1 {
            let (a, b, c, d) = (ring(k, s), ring(k + 1, s), ring(k + 1, s + 1), ring(k, s + 1));
            mesh.push_triangle(a, b, c);
            mesh.push_triangle(a, c, d);
            mesh.push_edge(a, d);
            mesh.push_edge(a, b);
        }
        let (a, b) = (ring(stacks - 1, s), ring(stacks - 1, s + 1));
        mesh.push_triangle(south, b, a);
        mesh.push_edge(a, b);
    }
    mesh
}

/// Enhetsvektorer jevnt rundt aksen, mot klokka sett langs den.
fn radials(axis: Vec3, slices: usize) -> impl Fn(f64) -> Vec3 {
    let (u, v) = axis.orthonormal_basis().unwrap_or((Vec3::X, Vec3::Y));
    move |s| {
        let a = TAU * s / slices as f64;
        u * a.cos() + v * a.sin()
    }
}

/// Plan sirkelskive med omriss.
fn disc(mesh: &mut Mesh3, center: Point3, normal: Vec3, rim: &[Point3], reverse: bool) {
    let c = mesh.push_vertex(center, normal);
    let first = mesh.vertex_count() as u32;
    for &p in rim {
        mesh.push_vertex(p, normal);
    }
    let n = rim.len() as u32;
    for s in 0..n {
        let (a, b) = (first + s, first + (s + 1) % n);
        if reverse {
            mesh.push_triangle(c, b, a);
        } else {
            mesh.push_triangle(c, a, b);
        }
        mesh.push_edge(a, b);
    }
}

pub fn cylinder_mesh(cylinder: &Cylinder, slices: usize) -> Mesh3 {
    let slices = slices.clamp(3, 512);
    let radial = radials(cylinder.axis, slices);
    let up = cylinder.axis.normalized().unwrap_or(Vec3::Z);
    let bottom: Vec<Point3> =
        (0..slices).map(|s| cylinder.base + radial(s as f64) * cylinder.radius).collect();
    let top: Vec<Point3> = bottom.iter().map(|&p| p + cylinder.axis).collect();
    let mut mesh = Mesh3::default();
    for s in 0..slices {
        mesh.push_vertex(bottom[s], radial(s as f64));
        mesh.push_vertex(top[s], radial(s as f64));
    }
    for s in 0..slices as u32 {
        let next = (s + 1) % slices as u32;
        let (a, b, c, d) = (2 * s, 2 * next, 2 * next + 1, 2 * s + 1);
        mesh.push_triangle(a, b, c);
        mesh.push_triangle(a, c, d);
    }
    disc(&mut mesh, cylinder.base, -up, &bottom, true);
    disc(&mut mesh, cylinder.base + cylinder.axis, up, &top, false);
    mesh
}

pub fn cone_mesh(cone: &Cone, slices: usize) -> Mesh3 {
    let slices = slices.clamp(3, 512);
    let radial = radials(cone.axis, slices);
    let up = cone.axis.normalized().unwrap_or(Vec3::Z);
    let normal = |s: f64| radial(s) * cone.height() + up * cone.radius;
    let rim: Vec<Point3> =
        (0..slices).map(|s| cone.base + radial(s as f64) * cone.radius).collect();
    let mut mesh = Mesh3::default();
    for (s, &p) in rim.iter().enumerate() {
        mesh.push_vertex(p, normal(s as f64));
        // Toppunktet gjentas per sektor så normalen kan følge flaten.
        mesh.push_vertex(cone.apex(), normal(s as f64 + 0.5));
    }
    for s in 0..slices as u32 {
        let next = (s + 1) % slices as u32;
        mesh.push_triangle(2 * s, 2 * next, 2 * s + 1);
    }
    disc(&mut mesh, cone.base, -up, &rim, true);
    mesh
}

/// Polyeder med flate normaler; `edges` er de egentlige sidekantene.
pub fn polyhedron_mesh(solid: &Polyhedron) -> Mesh3 {
    let mut mesh = Mesh3::default();
    // Hvor hver kant først havnet i nettet.
    let mut drawn = std::collections::BTreeSet::new();
    for (f, face) in solid.faces.iter().enumerate() {
        let points = solid.face_points(f);
        let first = add_flat(&mut mesh, &points, solid.face_normal(f));
        for i in 0..face.len() {
            let j = (i + 1) % face.len();
            if drawn.insert((face[i].min(face[j]), face[i].max(face[j]))) {
                mesh.push_edge(first + i as u32, first + j as u32);
            }
        }
    }
    mesh
}

pub fn polygon_mesh(polygon: &Polygon3) -> Mesh3 {
    let mut mesh = Mesh3::default();
    let normal = polygon.area_vector().normalized().unwrap_or(Vec3::Z);
    outline(&mut mesh, &polygon.vertices, normal);
    mesh
}

/// Den delen av planet som ligger i boksen; tomt nett hvis planet går utenom.
pub fn plane_mesh(plane: &Plane, view: &ViewBox) -> Mesh3 {
    let mut mesh = Mesh3::default();
    let points = view.clip_plane(plane);
    if !points.is_empty() {
        outline(&mut mesh, &points, plane.unit_normal());
    }
    mesh
}

fn outline(mesh: &mut Mesh3, points: &[Point3], normal: Vec3) {
    let first = add_flat(mesh, points, normal);
    let n = points.len() as u32;
    for i in 0..n {
        mesh.push_edge(first + i, first + (i + 1) % n);
    }
}

/// Legger til en plan mangekant (mot klokka sett mot `normal`) og returnerer første indeks.
fn add_flat(mesh: &mut Mesh3, points: &[Point3], normal: Vec3) -> u32 {
    let first = mesh.vertex_count() as u32;
    for &p in points {
        mesh.push_vertex(p, normal);
    }
    for [a, b, c] in triangulate(points, normal) {
        mesh.push_triangle(first + a as u32, first + b as u32, first + c as u32);
    }
    first
}

/// Øreklipping av en enkel plan mangekant.
fn triangulate(points: &[Point3], normal: Vec3) -> Vec<[usize; 3]> {
    let (u, v) = normal.orthonormal_basis().unwrap_or((Vec3::X, Vec3::Y));
    let flat: Vec<(f64, f64)> =
        points.iter().map(|&p| ((p - points[0]).dot(u), (p - points[0]).dot(v))).collect();
    let turn = |a: usize, b: usize, c: usize| {
        let (a, b, c) = (flat[a], flat[b], flat[c]);
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let scale = flat.iter().map(|p| p.0.abs().max(p.1.abs())).fold(0.0, f64::max);
    let tiny = 1e-12 * scale * scale;
    let mut ring: Vec<usize> = (0..points.len()).collect();
    let mut out = Vec::new();
    while ring.len() > 3 {
        let n = ring.len();
        let corner = |i: usize| (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let ear = (0..n).find(|&i| {
            let (a, b, c) = corner(i);
            turn(a, b, c) > tiny
                && ring.iter().all(|&p| {
                    p == a
                        || p == b
                        || p == c
                        || turn(a, b, p) < -tiny
                        || turn(b, c, p) < -tiny
                        || turn(c, a, p) < -tiny
                })
        });
        if let Some(i) = ear {
            let (a, b, c) = corner(i);
            out.push([a, b, c]);
            ring.remove(i);
        } else if let Some(i) = (0..n).find(|&i| {
            let (a, b, c) = corner(i);
            turn(a, b, c).abs() <= tiny
        }) {
            ring.remove(i);
        } else {
            // Randen krysser seg selv: resten fylles som vifte.
            break;
        }
    }
    out.extend((1..ring.len() - 1).map(|i| [ring[0], ring[i], ring[i + 1]]));
    out
}
