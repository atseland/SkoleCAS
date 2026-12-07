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

/// Millisekunder per sliderverdi når grafkommandoene `commands` følger med funksjonen.
fn slider_step(function: &str, commands: &[&str]) -> f64 {
    let mut c = Construction::new();
    let a = input(&mut c, "a = 1");
    input(&mut c, function);
    for command in commands {
        input(&mut c, command);
    }
    let steps = 30;
    let started = Instant::now();
    for step in 0..steps {
        c.set_number(a, 1.0 + 0.05 * f64::from(step)).unwrap();
    }
    started.elapsed().as_secs_f64() * 1000.0 / f64::from(steps)
}

/// Grafpunkter regnes ut på nytt for hver verdi glideren får.
#[test]
#[ignore = "tidsmåling"]
fn graph_points_follow_a_slider() {
    for (function, commands) in [
        ("f(x) = x^3 - a x", ["A = Nullpunkt(f, 1)", "B = Ekstremalpunkt(f, 1)"]),
        ("f(x) = (x - a)(x + 2)(x - 3)", ["A = Nullpunkt(f, 1)", "B = Ekstremalpunkt(f, 1)"]),
        ("f(x) = x^2 e^(-x) - a/10", ["A = Ekstremalpunkt(f, 1)", "B = Nullpunkt(f, 1)"]),
        ("f(x) = sin(a x)", ["A = Nullpunkt(f, 1)", "B = Ekstremalpunkt(f, 1)"]),
        ("f(x) = x + e^x - a", ["A = Nullpunkt(f, 1)", "B = Nullpunkt(f, 1)"]),
    ] {
        let ms = slider_step(function, &commands);
        println!("{function}: {ms:.3} ms per glidersteg");
    }
}
