//! Doblingskjeden `a_n(x) = a_{n-1}(x) + a_{n-1}(x)` for n = 1..40: tid for `objects()` og første
//! `draw_list` (500×500 px). `cargo run --release -p skolecas-api --example bench_kjede`. Se
//! docs/ytelse.md.

use std::time::Instant;

use skolecas_api::{InputResult, Session, Viewport};

fn main() {
    let mut s = Session::new();
    let start = Instant::now();
    for i in 0..=40 {
        let text = if i == 0 {
            "a_0(x) = x".to_owned()
        } else {
            format!("a_{i}(x) = a_{}(x) + a_{}(x)", i - 1, i - 1)
        };
        assert!(matches!(s.eval_input(&text), InputResult::Ok { .. }), "{text}");
    }
    println!("41 objekter skrevet inn: {:?}", start.elapsed());
    let start = Instant::now();
    let objects = s.objects();
    println!("objects() ({} objekter): {:?}", objects.len(), start.elapsed());
    let vp = Viewport {
        xmin: -5.0,
        xmax: 5.0,
        ymin: -5.0,
        ymax: 5.0,
        width_px: 500.0,
        height_px: 500.0,
    };
    let start = Instant::now();
    let list = s.draw_list("graphics", &vp);
    println!("draw_list 500×500 ({} elementer): {:?}", list.items.len(), start.elapsed());
}
