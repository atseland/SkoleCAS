#![allow(
    dead_code,
    reason = "delt mellom flere testfiler, og hver bruker bare en del av hjelperne"
)]

use std::collections::HashMap;

use skolecas_expr::{Expr, parse};
use skolecas_space::{Mesh3, Vec3, ViewBox};

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn expr(s: &str) -> Expr {
    parse(s).unwrap()
}

pub fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} != {b} (±{tol})");
}

pub fn vclose(a: Vec3, b: Vec3, tol: f64) {
    assert!(a.distance(b) <= tol, "{a:?} != {b:?} (±{tol})");
}

/// Indekser i området, endelige koordinater, enhetsnormaler.
pub fn check_valid(mesh: &Mesh3) {
    assert_eq!(mesh.positions.len(), mesh.normals.len());
    assert_eq!(mesh.indices.len() % 3, 0);
    assert_eq!(mesh.edges.len() % 2, 0);
    let n = mesh.positions.len() as u32;
    assert!(mesh.indices.iter().chain(&mesh.edges).all(|&i| i < n), "indeks utenfor");
    assert!(mesh.positions.iter().flatten().all(|c| c.is_finite()));
    for normal in &mesh.normals {
        close(Vec3::from_f32(*normal).length(), 1.0, 1e-5);
    }
}

pub fn check_inside(mesh: &Mesh3, view: &ViewBox) {
    for p in &mesh.positions {
        for a in 0..3 {
            let lo = [view.min.x, view.min.y, view.min.z][a];
            let hi = [view.max.x, view.max.y, view.max.z][a];
            assert!(f64::from(p[a]) >= lo - 1e-5 && f64::from(p[a]) <= hi + 1e-5, "{p:?}");
        }
    }
}

/// Andelen trekanter der omløpet stemmer med hjørnenormalene.
pub fn orientation_agreement(mesh: &Mesh3) -> f64 {
    let mut agree = 0;
    for i in 0..mesh.triangle_count() {
        let [a, b, c] = mesh.triangle(i);
        let face = (b - a).cross(c - a);
        let normal = (0..3).fold(Vec3::ZERO, |acc, k| {
            acc + Vec3::from_f32(mesh.normals[mesh.indices[3 * i + k] as usize])
        });
        if face.dot(normal) >= 0.0 {
            agree += 1;
        }
    }
    f64::from(agree) / mesh.triangle_count() as f64
}

/// Slår sammen hjørner på samme sted og returnerer Euler-karakteristikken til et lukket,
/// konsistent orientert nett (hver rettet kant nøyaktig én gang og møtt av sin motsatte).
pub fn closed_euler(mesh: &Mesh3, weld: bool) -> i64 {
    let mut ids: HashMap<[i64; 3], usize> = HashMap::new();
    let map: Vec<usize> = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if !weld {
                return i;
            }
            let key = p.map(|c| (f64::from(c) * 1e5).round() as i64);
            let next = ids.len();
            *ids.entry(key).or_insert(next)
        })
        .collect();
    let mut directed: HashMap<(usize, usize), u32> = HashMap::new();
    let mut used = std::collections::HashSet::new();
    for t in mesh.indices.chunks(3) {
        let t: Vec<usize> = t.iter().map(|&i| map[i as usize]).collect();
        for k in 0..3 {
            used.insert(t[k]);
            *directed.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
        }
    }
    for (&(a, b), &count) in &directed {
        assert_eq!(count, 1, "rettet kant brukt flere ganger");
        assert_eq!(directed.get(&(b, a)), Some(&1), "åpen eller feilorientert kant");
    }
    used.len() as i64 - directed.len() as i64 / 2 + mesh.triangle_count() as i64
}
