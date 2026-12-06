//! Tidsmålinger. `cargo test --release -p skolecas-geo --test perf -- --ignored --nocapture`

use std::time::Instant;

use skolecas_geo::{Construction, ObjectId};

fn input(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input_with(expr, skolecas_geo::Sliders::Create).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

/// Millisekunder per steg når `A` dras og `n` objekter laget av `template` følger med.
fn drag_step(template: &str, n: usize) -> f64 {
    let mut c = Construction::new();
    let a = input(&mut c, "A = (0, 0)");
    input(&mut c, "B = (5, 5)");
    for i in 0..n {
        input(&mut c, &template.replace("{i}", &i.to_string()));
    }
    let steps = 20;
    let started = Instant::now();
    for step in 0..steps {
        c.drag_point(a, 0.1 * f64::from(step), 0.2).unwrap();
    }
    started.elapsed().as_secs_f64() * 1000.0 / f64::from(steps)
}

/// Skrevne argumenter koster det samme per objekt uansett hvor mange objekter det er: fire ganger
/// så mange tar om lag fire ganger så lang tid, ikke seksten.
#[test]
#[ignore = "tidsmåling"]
fn written_arguments_cost_the_same_per_object() {
    for template in [
        "g{i} = Linje(A, B)",
        "g{i} = Linje(A, ({i}, 1))",
        "g{i} = Linje(A, Midtpunkt(B, ({i}, 1)))",
        "d{i} = Avstand(A, ({i}, 1))",
    ] {
        let (few, many) = (drag_step(template, 200), drag_step(template, 800));
        println!("{template}: {few:.3} ms (200), {many:.3} ms (800)");
        assert!(many < 7.0 * few, "{template}: {few:.3} ms -> {many:.3} ms");
    }
}
