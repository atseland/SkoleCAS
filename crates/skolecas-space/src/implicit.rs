//! Implisitte flater `F(x, y, z) = 0` med marsjerende tetraedre.
//!
//! Hver terning i rutenettet deles i seks tetraedre rundt romdiagonalen. Oppdelingen stemmer
//! overens mellom naboterninger, så nettet blir tett uten oppslagstabeller.

use std::collections::HashMap;

use skolecas_expr::{BinaryOp, Env, Expr};

use crate::env::{Bound, Errors};
use crate::{Mesh3, Point3, SpaceError, Vec3, ViewBox};

const MAX_CELLS: usize = 128;
const BISECTIONS: u32 = 8;

/// De seks tetraedrene: hjørnene er terningshjørner som bitmasker (1 = x, 2 = y, 4 = z).
const TETRAHEDRA: [[usize; 4]; 6] =
    [[0, 1, 3, 7], [0, 1, 5, 7], [0, 2, 3, 7], [0, 2, 6, 7], [0, 4, 5, 7], [0, 4, 6, 7]];

/// Flaten `expr = 0` (en likning leses som `venstre − høyre = 0`) i boksen, med `cells` ruter
/// langs hver akse (4–128). Normalene peker mot økende `F`. Flater der `F` ikke skifter fortegn
/// og detaljer mindre enn en rute finnes ikke.
pub fn implicit_surface(
    expr: &Expr,
    vars: [&str; 3],
    env: &dyn Env,
    view: &ViewBox,
    cells: usize,
) -> Result<Mesh3, SpaceError> {
    view.validate()?;
    let difference;
    let expr = match expr {
        Expr::Equation { lhs, rhs } => {
            difference = Expr::binary(BinaryOp::Sub, (**lhs).clone(), (**rhs).clone());
            &difference
        }
        other => other,
    };
    let errors = Errors::default();
    let mesh = {
        let mut bound = Bound { names: vars, values: [0.0; 3], parent: env };
        let f = |p: Point3| {
            bound.values = [p.x, p.y, p.z];
            errors.eval(expr, &bound)
        };
        march(f, view, cells.clamp(4, MAX_CELLS))
    };
    Ok(errors.finish(mesh)?)
}

struct Lattice {
    n: usize,
    min: Point3,
    step: Vec3,
    values: Vec<f64>,
}

impl Lattice {
    fn position(&self, node: usize) -> Point3 {
        let side = self.n + 1;
        let (i, j, k) = (node % side, node / side % side, node / (side * side));
        self.min + Vec3::new(i as f64 * self.step.x, j as f64 * self.step.y, k as f64 * self.step.z)
    }
}

struct Marcher<F> {
    f: F,
    lattice: Lattice,
    /// Nettindeksen til skjæringen på en kant; `None` hvis fortegnsskiftet er en pol.
    crossings: HashMap<(usize, usize), Option<u32>>,
    mesh: Mesh3,
    /// Hjørner uten brukbar gradient får normalen av trekantene rundt.
    flat: Vec<u32>,
}

fn march<F: FnMut(Point3) -> f64>(mut f: F, view: &ViewBox, n: usize) -> Mesh3 {
    let step = view.size() / n as f64;
    let side = n + 1;
    let mut lattice = Lattice { n, min: view.min, step, values: Vec::new() };
    lattice.values = (0..side * side * side).map(|node| f(lattice.position(node))).collect();
    let mut m =
        Marcher { f, lattice, crossings: HashMap::new(), mesh: Mesh3::default(), flat: Vec::new() };
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let corner = |bits: usize| {
                    (k + (bits >> 2 & 1)) * side * side
                        + (j + (bits >> 1 & 1)) * side
                        + i
                        + (bits & 1)
                };
                let cube: [usize; 8] = std::array::from_fn(corner);
                let values = cube.map(|c| m.lattice.values[c]);
                if values.iter().all(|v| *v < 0.0) || values.iter().all(|v| *v >= 0.0) {
                    continue;
                }
                for tet in TETRAHEDRA {
                    m.tetrahedron(tet.map(|c| cube[c]));
                }
            }
        }
    }
    m.fix_flat_normals();
    m.mesh.edges_from_triangles();
    m.mesh
}

impl<F: FnMut(Point3) -> f64> Marcher<F> {
    fn tetrahedron(&mut self, nodes: [usize; 4]) {
        let values = nodes.map(|c| self.lattice.values[c]);
        if values.iter().any(|v| !v.is_finite()) {
            return;
        }
        let (below, above): (Vec<usize>, Vec<usize>) =
            nodes.into_iter().partition(|&c| self.lattice.values[c] < 0.0);
        let polygon: Vec<(usize, usize)> = match (below.as_slice(), above.as_slice()) {
            ([a], [b, c, d]) => vec![(*a, *b), (*a, *c), (*a, *d)],
            ([b, c, d], [a]) => vec![(*b, *a), (*c, *a), (*d, *a)],
            ([a, b], [c, d]) => vec![(*a, *c), (*a, *d), (*b, *d), (*b, *c)],
            _ => return,
        };
        let centroid = |side: &[usize]| {
            side.iter().fold(Vec3::ZERO, |acc, &c| acc + self.lattice.position(c))
                / side.len() as f64
        };
        let outward = centroid(&above) - centroid(&below);
        // Omløpet bestemmes av kantmidtpunktene, som aldri ligger oppå hverandre.
        let middle: Vec<Point3> = polygon
            .iter()
            .map(|&(a, b)| self.lattice.position(a).midpoint(self.lattice.position(b)))
            .collect();
        let reverse = (middle[1] - middle[0]).cross(middle[2] - middle[0]).dot(outward) < 0.0;
        let ids: Option<Vec<u32>> = polygon.iter().map(|&(a, b)| self.crossing(a, b)).collect();
        let Some(mut ids) = ids else {
            return;
        };
        if reverse {
            ids.reverse();
        }
        for i in 1..ids.len() - 1 {
            self.mesh.push_triangle(ids[0], ids[i], ids[i + 1]);
        }
    }

    fn crossing(&mut self, a: usize, b: usize) -> Option<u32> {
        let key = (a.min(b), a.max(b));
        if let Some(&known) = self.crossings.get(&key) {
            return known;
        }
        let (va, vb) = (self.lattice.values[key.0], self.lattice.values[key.1]);
        let (pa, pb) = (self.lattice.position(key.0), self.lattice.position(key.1));
        let id = self.locate(pa, va, pb, vb).map(|p| {
            let gradient = self.gradient(p).normalized();
            let id = self.mesh.push_vertex(p, gradient.unwrap_or(Vec3::Z));
            if gradient.is_none() {
                self.flat.push(id);
            }
            id
        });
        self.crossings.insert(key, id);
        id
    }

    /// Nullpunktet på kanten fra `a` til `b`, der `F` har ulikt fortegn. `None` når
    /// fortegnsskiftet skyldes en pol eller et udefinert område.
    fn locate(&mut self, a: Point3, va: f64, b: Point3, vb: f64) -> Option<Point3> {
        let (mut t0, mut f0, mut t1, mut f1) = (0.0, va, 1.0, vb);
        for _ in 0..BISECTIONS {
            let t = f64::midpoint(t0, t1);
            let f = (self.f)(a.lerp(b, t));
            if !f.is_finite() {
                return None;
            }
            if (f < 0.0) == (va < 0.0) {
                (t0, f0) = (t, f);
            } else {
                (t1, f1) = (t, f);
            }
        }
        // Mot et nullpunkt blir |F| mindre i intervallet; mot en pol vokser den i begge ender.
        if f0.abs().min(f1.abs()) > va.abs().min(vb.abs()) {
            return None;
        }
        let t = t0 + (t1 - t0) * (f0 / (f0 - f1)).clamp(0.0, 1.0);
        // Holdes litt unna hjørnene så hver kant får sitt eget punkt.
        Some(a.lerp(b, t.clamp(1e-4, 1.0 - 1e-4)))
    }

    fn gradient(&mut self, p: Point3) -> Vec3 {
        let mut g = Vec3::ZERO;
        for axis in 0..3 {
            let h = self.lattice.step.get(axis) * 1e-3;
            let (mut lo, mut hi) = (p, p);
            lo.set(axis, p.get(axis) - h);
            hi.set(axis, p.get(axis) + h);
            g.set(axis, ((self.f)(hi) - (self.f)(lo)) / (2.0 * h));
        }
        g
    }

    fn fix_flat_normals(&mut self) {
        if self.flat.is_empty() {
            return;
        }
        let mut sums: HashMap<u32, Vec3> = self.flat.iter().map(|&i| (i, Vec3::ZERO)).collect();
        for t in 0..self.mesh.triangle_count() {
            let [a, b, c] = self.mesh.triangle(t);
            let n = (b - a).cross(c - a);
            for k in 0..3 {
                if let Some(sum) = sums.get_mut(&self.mesh.indices[3 * t + k]) {
                    *sum += n;
                }
            }
        }
        for (i, sum) in sums {
            self.mesh.normals[i as usize] = sum.normalized().unwrap_or(Vec3::Z).to_f32();
        }
    }
}
