//! Rotsøk og integrasjon: heller et riktig svar eller et varsel enn et stille galt svar.

use std::f64::consts::{FRAC_PI_2, PI};

use skolecas_expr::{BindVar, EmptyEnv, eval_f64, parse};
use skolecas_num::{Binomial, Discrete, Hypergeometric, Poisson, Roots, roots_in_checked};

/// Nullpunktene til `text` i `[a, b]` med det ene numeriske søket.
fn search(text: &str, a: f64, b: f64) -> Roots {
    let expr = parse(text).unwrap();
    let f = |x: f64| {
        eval_f64(&expr, &BindVar { name: "x", value: x, parent: &EmptyEnv }).unwrap_or(f64::NAN)
    };
    roots_in_checked(&f, a, b, &|_| false)
}

fn r(text: &str, a: f64, b: f64) -> Vec<f64> {
    search(text, a, b).points
}

#[track_caller]
fn none(text: &str, a: f64, b: f64) {
    let found = r(text, a, b);
    assert!(found.is_empty(), "{text} på [{a}, {b}]: {} treff, {:?}", found.len(), &found[..1]);
}

#[track_caller]
fn close_all(got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{got:?} != {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= tol, "{got:?} != {want:?}");
    }
}

// KJ-12.
#[test]
fn underflow_is_not_a_root() {
    none("exp(-x^2)", -100.0, 100.0);
    none("exp(-x^2)", -30.0, 30.0);
    none("exp(-x^2)", -1000.0, 1000.0);
    none("exp(x)", -1000.0, 10.0);
    none("exp(x)", -700.0, 100_000.0);
    none("exp(-x)", 0.0, 745.2);
    none("3exp(-x^2) + 0", -40.0, 41.7);
    // Endepunktet er ikke et nullpunkt bare fordi neste prøve er enormt mye større.
    none("exp(x)", -30.0, 100_000.0);
    assert_eq!(r("x exp(-x^2)", -100.0, 100.0), vec![0.0]);
}

#[test]
fn flat_and_high_order_zeros_are_still_roots() {
    assert_eq!(r("x^101", -10.0, 10.0), vec![0.0]);
    assert_eq!(r("(x - 1)^30", 0.9, 5.0), vec![1.0]);
    assert_eq!(r("(x - 1)^30", 1.0, 5.0), vec![1.0]);
    // Null på et helt delintervall gir ingen enkeltrøtter; motoren sier fra om strekket.
    none("max(0, x - 1)", -3.0, 3.0);
}

#[track_caller]
fn all(text: &str, a: f64, b: f64, spacing: f64, count: usize) {
    let found = search(text, a, b);
    assert!(found.complete, "{text}: meldt ufullstendig ({} treff)", found.points.len());
    assert_eq!(found.points.len(), count, "{text}");
    for x in &found.points {
        let k = x / spacing;
        assert!((k - k.round()).abs() < 1e-6, "{text}: {x}");
    }
}

#[test]
fn many_roots_are_all_found() {
    all("sin(x)", -100.0, 100.0, PI, 63);
    all("sin(50x)", 0.0, 10.0, PI / 50.0, 160);
}

#[test]
fn a_search_that_cannot_see_every_root_says_so() {
    for (text, a, b) in
        [("sin(10000000x)", 0.0, 10.0), ("sin(x)", -1e7, 1e7), ("sin(1/x)", 0.0, 1.0)]
    {
        let found = search(text, a, b);
        assert!(!found.complete, "{text}: {} treff", found.points.len());
    }
    // Mer enn søket lister opp: det første stykket gis, merket ufullstendig.
    let found = search("sin(1000x)", 0.0, 10.0);
    assert!(!found.complete && found.points.len() == 1000, "{}", found.points.len());
    let found = search("x^2 - 2", -5.0, 5.0);
    assert!(found.complete && found.points.len() == 2);
    // Avrundingsstøy rundt null er ikke titusener av nullpunkter.
    none("sin(x)^2 + cos(x)^2 - 1", -10.0, 10.0);
}

#[test]
fn cubic_and_tangent_roots() {
    close_all(&r("x^3 - x", -5.0, 5.0), &[-1.0, 0.0, 1.0], 0.0);
    close_all(&r("x^3 - x", -5.0, 5.137), &[-1.0, 0.0, 1.0], 1e-12);
    close_all(&r("x^2 - 2", -3.0, 3.0), &[-(2f64.sqrt()), 2f64.sqrt()], 1e-14);
    close_all(&r("(x - 1)^2", -3.0, 3.1), &[1.0], 1e-8);
    close_all(&r("(x - 0.3333)^4", -3.0, 3.1), &[0.3333], 1e-3);
    close_all(&r("(x - 1)(x - 1.0001)", -3.0, 3.1), &[1.0, 1.0001], 1e-10);
    close_all(&r("cos(x) + 1", 0.0, 7.0), &[PI], 1e-7);
    none("x^2 + 0.000001", -3.0, 3.1);
    none("5", -3.0, 3.0);
    none("0", -3.0, 3.0);
}

#[test]
fn expanded_tangent_roots_zoomed_in() {
    for (a, b) in [(0.5, 1.6), (0.9, 1.13), (0.999, 1.0013), (-30.0, 41.7)] {
        for s in ["x^2 - 2x + 1", "x^3 - 3x + 2"] {
            let got: Vec<f64> = r(s, a, b).into_iter().filter(|&x| x > 0.0).collect();
            close_all(&got, &[1.0], 1e-6);
        }
    }
    for (a, b) in [(1.0, 2.1), (1.5, 1.6), (1.57, 1.5715)] {
        close_all(&r("sin(x) - 1", a, b), &[FRAC_PI_2], 1e-6);
    }
    none("0.00000000000000000001(x^2 + 1)", -3.0, 3.1);
    close_all(&r("x^2 - 200x + 10000", 99.0, 101.3), &[100.0], 1e-5);
    none("x^2 - 2x + 1.000001", 0.9, 1.13);
}

#[test]
fn poles_jumps_endpoints_and_domain_edges() {
    none("1/x", -5.0, 5.1);
    none("floor(x) + 0.5", -3.0, 3.1);
    close_all(&r("tan(x)", -2.0, 4.0), &[0.0, PI], 1e-12);
    close_all(&r("sin(x)", 0.0, PI), &[0.0, PI], 1e-12);
    // Røtter på selve kanten av definisjonsmengden (`sqrt(x - 1)` i 1) finner motoren ut fra
    // betingelsene, ikke dette søket.
    none("ln(x)", -3.0, 0.5);
    close_all(&r("ln(x)", -3.0, 3.0), &[1.0], 1e-12);
    close_all(&r("1000000000000(x - 0.7)", -3.0, 3.0), &[0.7], 1e-14);
    close_all(&r("cbrt(x - 0.7)", -3.0, 3.0), &[0.7], 1e-12);
}

// KJ-18.
#[track_caller]
fn close(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs(), "{got:e} != {want:e}");
}

#[test]
fn discrete_tails_do_not_drown_in_one_minus_cdf() {
    let b = Binomial::new(100, 0.5).unwrap();
    let tail: f64 = (90..=100).map(|k| b.pmf(k)).sum();
    close(b.between(90, 100), tail);
    assert!(b.inverse_cdf(1.0 - 1e-15) == Some(87), "{:?}", b.inverse_cdf(1.0 - 1e-15));

    let p = Poisson::new(3.0).unwrap();
    close(p.between(30, 40), (30..=40).map(|k| p.pmf(k)).sum());

    // Halen langt over forventningen er lengre i k enn den under.
    let h = Hypergeometric::new(10_000, 1000, 1000).unwrap();
    close(h.between(250, 1000), (250..=1000).map(|k| h.pmf(k)).sum());
    // Og speilvendt: en liten nedre hale som er den lengste.
    let h = Hypergeometric::new(10_000, 9000, 1000).unwrap();
    close(h.cdf(750), (0..=750).map(|k| h.pmf(k)).sum());
}

/// Den kumulative sannsynligheten gir tilbake samme `k`, også langt ute i halen.
#[test]
fn discrete_inverse_returns_the_value_it_came_from() {
    let b = Binomial::new(40, 0.3).unwrap();
    let p = Poisson::new(7.5).unwrap();
    let h = Hypergeometric::new(60, 25, 20).unwrap();
    let all: [&dyn Discrete; 3] = [&b, &p, &h];
    for d in all {
        for k in 0..=18 {
            assert_eq!(d.inverse_cdf(d.cdf(k)), Some(k), "k = {k}, F = {}", d.cdf(k));
        }
    }
}
