//! Nett for funksjonsflater `z = f(x, y)` og parametriske flater.

use std::collections::HashMap;

use skolecas_expr::{Env, Expr};

use crate::env::{Bound, Errors};
use crate::sample::{BOUNDARY_STEPS, is_jump};
use crate::{Mesh3, Point3, SpaceError, Vec3, ViewBox};

const MAX_CELLS: usize = 500;

/// Oppløsning for flater.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    /// Antall ruter langs første variabel (2–500).
    pub nu: usize,
    /// Antall ruter langs andre variabel (2–500).
    pub nv: usize,
    /// Omtrent hvor mange rutelinjer som legges i [`Mesh3::edges`] i hver retning; 0 for ingen.
    pub lines: usize,
}

impl Default for Grid {
    fn default() -> Self {
        Grid { nu: 100, nv: 100, lines: 20 }
    }
}

impl Grid {
    pub fn square(n: usize) -> Self {
        Grid { nu: n, nv: n, ..Grid::default() }
    }
}

/// Flaten `z = expr` der `vars[0]` går langs x-aksen og `vars[1]` langs y-aksen over utsnittet.
/// Flaten klippes mot bunnen og toppen av boksen, hull der funksjonen er udefinert får skarp kant,
/// og det trekkes ikke vegger over sprang og poler.
pub fn function_surface(
    expr: &Expr,
    vars: [&str; 2],
    env: &dyn Env,
    view: &ViewBox,
    grid: Grid,
) -> Result<Mesh3, SpaceError> {
    view.validate()?;
    let errors = Errors::default();
    let mesh = {
        let mut bound = Bound { names: vars, values: [0.0; 2], parent: env };
        let eval = |x: f64, y: f64| {
            bound.values = [x, y];
            Vec3::new(x, y, errors.eval(expr, &bound))
        };
        let range = [(view.min.x, view.max.x), (view.min.y, view.max.y)];
        build(eval, range, grid, view, Normals::Height)
    };
    Ok(errors.finish(mesh)?)
}

/// Flaten `(x(u, v), y(u, v), z(u, v))`, klippet mot hele boksen.
pub fn parametric_surface(
    components: &[Expr; 3],
    params: [&str; 2],
    ranges: [(f64, f64); 2],
    env: &dyn Env,
    view: &ViewBox,
    grid: Grid,
) -> Result<Mesh3, SpaceError> {
    view.validate()?;
    if ranges.iter().any(|r| !(r.0.is_finite() && r.1.is_finite() && r.0 < r.1)) {
        return Err(SpaceError::Degenerate(
            "parameterområdet må gå fra en mindre til en større verdi",
        ));
    }
    let errors = Errors::default();
    let mesh = {
        let mut bound = Bound { names: params, values: [0.0; 2], parent: env };
        let eval = |u: f64, v: f64| {
            bound.values = [u, v];
            let [x, y, z] = errors.eval_all(components.each_ref(), &bound);
            Vec3::new(x, y, z)
        };
        build(eval, ranges, grid, view, Normals::Partials)
    };
    Ok(errors.finish(mesh)?)
}

#[derive(Clone, Copy)]
enum Normals {
    /// Av nabopunktene i rutenettet (ingen ekstra evalueringer).
    Height,
    /// Numeriske partiellderiverte i hvert punkt.
    Partials,
}

#[derive(Clone, Copy)]
struct Vertex {
    p: Point3,
    n: Vec3,
    /// Hjørnet i rutenettet, når det kan deles mellom trekanter.
    node: Option<usize>,
}

struct Builder<'a, F> {
    eval: F,
    view: &'a ViewBox,
    kind: Normals,
    nu: usize,
    nv: usize,
    us: Vec<f64>,
    vs: Vec<f64>,
    points: Vec<Point3>,
    /// Indeksen til hvert rutehjørne i nettet; `u32::MAX` før det er brukt.
    slots: Vec<u32>,
    normals: Vec<Option<Vec3>>,
    jumps: HashMap<(usize, usize), bool>,
    mesh: Mesh3,
}

fn build<F: FnMut(f64, f64) -> Point3>(
    mut eval: F,
    range: [(f64, f64); 2],
    grid: Grid,
    view: &ViewBox,
    kind: Normals,
) -> Mesh3 {
    let (nu, nv) = (grid.nu.clamp(2, MAX_CELLS), grid.nv.clamp(2, MAX_CELLS));
    let steps = |r: (f64, f64), n: usize| -> Vec<f64> {
        (0..=n)
            .map(|i| if i == n { r.1 } else { r.0 + (r.1 - r.0) * i as f64 / n as f64 })
            .collect()
    };
    let (us, vs) = (steps(range[0], nu), steps(range[1], nv));
    let count = (nu + 1) * (nv + 1);
    let mut points = Vec::with_capacity(count);
    for &v in &vs {
        for &u in &us {
            points.push(eval(u, v));
        }
    }
    let mut mesh = Mesh3::default();
    mesh.positions.reserve(count);
    mesh.normals.reserve(count);
    mesh.indices.reserve(6 * nu * nv);
    let mut b = Builder {
        eval,
        view,
        kind,
        nu,
        nv,
        us,
        vs,
        points,
        slots: vec![u32::MAX; count],
        normals: vec![None; count],
        jumps: HashMap::new(),
        mesh,
    };
    for j in 0..nv {
        for i in 0..nu {
            let a = b.node(i, j);
            let (right, diagonal, up) = (a + 1, a + nu + 2, a + nu + 1);
            b.triangle([a, right, diagonal]);
            b.triangle([a, diagonal, up]);
        }
    }
    if grid.lines > 0 {
        b.grid_lines(grid.lines);
    }
    b.mesh
}

impl<F: FnMut(f64, f64) -> Point3> Builder<'_, F> {
    fn node(&self, i: usize, j: usize) -> usize {
        j * (self.nu + 1) + i
    }

    fn param(&self, node: usize) -> (f64, f64) {
        (self.us[node % (self.nu + 1)], self.vs[node / (self.nu + 1)])
    }

    fn triangle(&mut self, nodes: [usize; 3]) {
        let p = nodes.map(|k| self.points[k]);
        let finite = p.map(Vec3::is_finite);
        if !finite.contains(&true) {
            return;
        }
        let all_finite = !finite.contains(&false);
        let mut shared = 0;
        if all_finite {
            let codes = p.map(|q| self.view.outcode(q));
            if codes[0] & codes[1] & codes[2] != 0 {
                return;
            }
            shared = codes[0] | codes[1] | codes[2];
        }
        for k in 0..3 {
            let (a, b) = (nodes[k], nodes[(k + 1) % 3]);
            if finite[k] && finite[(k + 1) % 3] && self.jumps_between(a, b) {
                return;
            }
        }
        if all_finite && shared == 0 {
            // Vanligste tilfelle: hele trekanten er synlig.
            if degenerate(p[0], p[1], p[2]) {
                return;
            }
            let [a, b, c] = nodes.map(|k| self.slot(k));
            self.mesh.push_triangle(a, b, c);
            return;
        }
        let mut polygon = Vec::with_capacity(4);
        for k in 0..3 {
            let l = (k + 1) % 3;
            if finite[k] {
                polygon.push(self.vertex(nodes[k]));
            }
            if finite[k] != finite[l] {
                let (good, bad) = if finite[k] { (k, l) } else { (l, k) };
                polygon.push(self.domain_edge(nodes[good], nodes[bad]));
            }
        }
        self.emit(clip(polygon, self.view));
    }

    fn jumps_between(&mut self, a: usize, b: usize) -> bool {
        let (pa, pb) = (self.points[a], self.points[b]);
        let limit = 0.02 * self.view.diagonal();
        if (pa - pb).length_squared() <= limit * limit {
            return false;
        }
        let key = (a.min(b), a.max(b));
        if let Some(&known) = self.jumps.get(&key) {
            return known;
        }
        let ((ua, va), (ub, vb)) = (self.param(key.0), self.param(key.1));
        let (first, last) = (self.points[key.0], self.points[key.1]);
        let eval = &mut self.eval;
        let jump = is_jump(|t| eval(ua + (ub - ua) * t, va + (vb - va) * t), first, last);
        self.jumps.insert(key, jump);
        jump
    }

    /// Punktet nær kanten av definisjonsområdet mellom et definert og et udefinert hjørne.
    fn domain_edge(&mut self, good: usize, bad: usize) -> Vertex {
        let ((ug, vg), (ub, vb)) = (self.param(good), self.param(bad));
        let (mut lo, mut hi) = (0.0, 1.0);
        let mut best = self.points[good];
        for _ in 0..BOUNDARY_STEPS {
            let t = 0.5 * (lo + hi);
            let p = (self.eval)(ug + (ub - ug) * t, vg + (vb - vg) * t);
            if p.is_finite() {
                lo = t;
                best = p;
            } else {
                hi = t;
            }
        }
        Vertex { p: best, n: self.normal(good), node: None }
    }

    fn vertex(&mut self, node: usize) -> Vertex {
        Vertex { p: self.points[node], n: self.normal(node), node: Some(node) }
    }

    fn slot(&mut self, node: usize) -> u32 {
        if self.slots[node] == u32::MAX {
            let n = self.normal(node);
            self.slots[node] = self.mesh.push_vertex(self.points[node], n);
        }
        self.slots[node]
    }

    fn emit(&mut self, polygon: Vec<Vertex>) {
        if polygon.len() < 3 {
            return;
        }
        let mut ids: Vec<Option<u32>> = vec![None; polygon.len()];
        for i in 1..polygon.len() - 1 {
            let corners = [0, i, i + 1];
            if degenerate(polygon[0].p, polygon[i].p, polygon[i + 1].p) {
                continue;
            }
            let [a, b, c] = corners.map(|k| match ids[k] {
                Some(id) => id,
                None => {
                    let v = polygon[k];
                    let id = match v.node {
                        Some(node) => self.slot(node),
                        None => self.mesh.push_vertex(v.p, v.n),
                    };
                    ids[k] = Some(id);
                    id
                }
            });
            self.mesh.push_triangle(a, b, c);
        }
    }

    fn normal(&mut self, node: usize) -> Vec3 {
        if let Some(n) = self.normals[node] {
            return n;
        }
        let n = match self.kind {
            Normals::Height => self.height_normal(node),
            Normals::Partials => self.partial_normal(node),
        };
        let n = n.normalized().unwrap_or(Vec3::Z);
        self.normals[node] = Some(n);
        n
    }

    fn height_normal(&self, node: usize) -> Vec3 {
        let (i, j) = (node % (self.nu + 1), node / (self.nu + 1));
        // Stigningen langs en gitterlinje; andreordens også i endene.
        let slope = |at: &dyn Fn(usize) -> f64, k: usize, last: usize, h: f64| -> f64 {
            let z = |m: usize| Some(at(m)).filter(|v| v.is_finite());
            let here = at(k);
            let before = if k > 0 { z(k - 1) } else { None };
            let after = if k < last { z(k + 1) } else { None };
            match (before, after) {
                (Some(a), Some(b)) => (b - a) / (2.0 * h),
                (None, Some(b)) => match (k + 2 <= last).then(|| z(k + 2)).flatten() {
                    Some(c) => (-3.0 * here + 4.0 * b - c) / (2.0 * h),
                    None => (b - here) / h,
                },
                (Some(a), None) => match (k >= 2).then(|| z(k - 2)).flatten() {
                    Some(c) => (3.0 * here - 4.0 * a + c) / (2.0 * h),
                    None => (here - a) / h,
                },
                (None, None) => 0.0,
            }
        };
        let dx = slope(
            &|m| self.points[self.node(m, j)].z,
            i,
            self.nu,
            (self.us[self.nu] - self.us[0]) / self.nu as f64,
        );
        let dy = slope(
            &|m| self.points[self.node(i, m)].z,
            j,
            self.nv,
            (self.vs[self.nv] - self.vs[0]) / self.nv as f64,
        );
        Vec3::new(-dx, -dy, 1.0)
    }

    fn partial_normal(&mut self, node: usize) -> Vec3 {
        let (u, v) = self.param(node);
        let (umin, umax) = (self.us[0], self.us[self.nu]);
        let (vmin, vmax) = (self.vs[0], self.vs[self.nv]);
        let (hu, hv) = ((umax - umin) * 1e-6, (vmax - vmin) * 1e-6);
        // I en singularitet (en pol) flyttes punktet litt innover.
        for nudge in [0.0, 1e-4, 1e-2] {
            let u = u + (0.5 * (umin + umax) - u) * nudge;
            let v = v + (0.5 * (vmin + vmax) - v) * nudge;
            let here = (self.eval)(u, v);
            let mut partial = |du: f64, dv: f64| {
                let a = (self.eval)(u - du, v - dv);
                let b = (self.eval)(u + du, v + dv);
                match (a.is_finite(), b.is_finite()) {
                    (true, true) => (b - a) * 0.5,
                    (false, true) => b - here,
                    (true, false) => here - a,
                    (false, false) => Vec3::ZERO,
                }
            };
            let pu = partial(hu, 0.0);
            let pv = partial(0.0, hv);
            let n = pu.cross(pv);
            if n.is_finite() && n.length() > 1e-8 * pu.length() * pv.length() && n.max_abs() > 0.0 {
                return n;
            }
        }
        Vec3::Z
    }

    fn grid_lines(&mut self, lines: usize) {
        for (along_u, cells, other) in [(true, self.nu, self.nv), (false, self.nv, self.nu)] {
            let every = (other / lines.max(1)).max(1);
            for line in (0..=other).filter(|l| l % every == 0 || *l == other) {
                for k in 0..cells {
                    let (a, b) = if along_u {
                        (self.node(k, line), self.node(k + 1, line))
                    } else {
                        (self.node(line, k), self.node(line, k + 1))
                    };
                    let (sa, sb) = (self.slots[a], self.slots[b]);
                    let visible = sa != u32::MAX
                        && sb != u32::MAX
                        && self.view.contains(self.points[a])
                        && self.view.contains(self.points[b])
                        && !self.jumps_between(a, b);
                    if visible {
                        self.mesh.push_edge(sa, sb);
                    }
                }
            }
        }
    }
}

/// Trekanter uten areal (f.eks. ved poler) tas ikke med.
fn degenerate(a: Point3, b: Point3, c: Point3) -> bool {
    let (u, v) = (b - a, c - a);
    u.cross(v).length_squared() <= 1e-20 * u.length_squared() * v.length_squared()
}

/// Klipper en konveks mangekant mot de seks sidene i boksen (Sutherland–Hodgman).
fn clip(mut polygon: Vec<Vertex>, view: &ViewBox) -> Vec<Vertex> {
    let tol = view.slack();
    for axis in 0..3 {
        for (bound, sign) in [(view.min.get(axis), 1.0), (view.max.get(axis), -1.0)] {
            let depth = |v: &Vertex| sign * (v.p.get(axis) - bound);
            if polygon.iter().all(|v| depth(v) >= -tol) {
                continue;
            }
            let mut out = Vec::with_capacity(polygon.len() + 1);
            for (i, a) in polygon.iter().enumerate() {
                let b = &polygon[(i + 1) % polygon.len()];
                let (da, db) = (depth(a), depth(b));
                if da >= -tol {
                    out.push(*a);
                }
                if (da > tol && db < -tol) || (da < -tol && db > tol) {
                    let t = da / (da - db);
                    let mut p = a.p.lerp(b.p, t);
                    p.set(axis, bound);
                    out.push(Vertex { p, n: a.n.lerp(b.n, t), node: None });
                }
            }
            polygon = out;
        }
    }
    polygon
}
