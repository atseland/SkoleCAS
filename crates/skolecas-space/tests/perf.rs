//! Tidsgrenser. Kjøres med `cargo test --release -p skolecas-space --test perf -- --nocapture`;
//! i feilsøkingsbygg hoppes de over.

mod common;

use std::time::{Duration, Instant};

use common::expr;
use skolecas_expr::EmptyEnv;
use skolecas_space::{Grid, Mesh3, ViewBox, function_surface};

fn best_of(runs: usize, mut f: impl FnMut() -> Mesh3) -> (Duration, Mesh3) {
    let mut best = Duration::MAX;
    let mut mesh = Mesh3::default();
    for _ in 0..runs {
        let start = Instant::now();
        mesh = f();
        best = best.min(start.elapsed());
    }
    (best, mesh)
}

#[test]
#[cfg_attr(debug_assertions, ignore = "tidsmåling gjelder release-bygg")]
fn function_surface_200x200_is_fast() {
    let view = ViewBox::cube(5.0);
    let functions = [
        "x^2/10 - y^2/10",
        "sin(x) cos(y)",
        "sin(sqrt(x^2 + y^2))",
        "x^2 + y^2",
        "1/(x y)",
        // Bratte, men kontinuerlige: mange kanter må sjekkes for sprang.
        "4 sin(3x) cos(3y)",
        "3 sin(x y)",
    ];
    for src in functions {
        let e = expr(src);
        let (time, mesh) = best_of(7, || {
            function_surface(&e, ["x", "y"], &EmptyEnv, &view, Grid::square(200)).unwrap()
        });
        println!("{src}: {time:?}, {} trekanter", mesh.triangle_count());
        assert!(time < Duration::from_millis(30), "{src}: {time:?}");
    }
}
