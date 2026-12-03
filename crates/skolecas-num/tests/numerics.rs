//! Rotsøk og integrasjon: heller et riktig svar eller et varsel enn et stille galt svar.

use std::f64::consts::PI;

use skolecas_expr::{EmptyEnv, parse};
use skolecas_num::{
    Binomial, Discrete, Hypergeometric, Poisson, extrema, integrate, roots, roots_checked,
};

fn r(text: &str, a: f64, b: f64) -> Vec<f64> {
    roots(&parse(text).unwrap(), "x", &EmptyEnv, a, b)
}

#[track_caller]
fn none(text: &str, a: f64, b: f64) {
    let found = r(text, a, b);
    assert!(found.is_empty(), "{text} på [{a}, {b}]: {} treff, {:?}", found.len(), &found[..1]);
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
    assert_eq!(r("(x - 1)^30", -3.0, 5.0), vec![1.0]);
    assert_eq!(r("(x - 1)^30", 1.0, 5.0), vec![1.0]);
    // Null på et helt delintervall: ett punkt.
    assert_eq!(r("max(0, x - 1)", -3.0, 3.0).len(), 1);
    assert_eq!(r("If(x < 0, x, x < 1, 0, x - 1)", -3.0, 3.0).len(), 1);
}

#[track_caller]
fn all(text: &str, a: f64, b: f64, spacing: f64, count: usize) {
    let found = roots_checked(&parse(text).unwrap(), "x", &EmptyEnv, a, b);
    assert!(found.complete, "{text}: meldt ufullstendig ({} treff)", found.points.len());
    assert_eq!(found.points.len(), count, "{text}");
    for x in &found.points {
        let k = x / spacing;
        assert!((k - k.round()).abs() < 1e-6, "{text}: {x}");
    }
}

#[test]
fn many_roots_are_all_found() {
    all("sin(1000x)", 0.0, 10.0, PI / 1000.0, 3184);
    // Like tett som prøvepunktene: uten kontroll ser alt ut som støy.
    all("sin(2000 pi x)", 0.0, 10.0, 1.0 / 2000.0, 20_001);
    all("sin(x)", -100.0, 100.0, PI, 63);
}

#[test]
fn a_search_that_cannot_see_every_root_says_so() {
    for (text, a, b) in
        [("sin(10000000x)", 0.0, 10.0), ("sin(x)", -1e7, 1e7), ("sin(1/x)", 0.0, 1.0)]
    {
        let found = roots_checked(&parse(text).unwrap(), "x", &EmptyEnv, a, b);
        assert!(!found.complete, "{text}: {} treff", found.points.len());
    }
    let found = roots_checked(&parse("x^2 - 2").unwrap(), "x", &EmptyEnv, -5.0, 5.0);
    assert!(found.complete && found.points.len() == 2);
    // Avrundingsstøy rundt null er ikke titusener av nullpunkter.
    none("sin(x)^2 + cos(x)^2 - 1", -10.0, 10.0);
    let noisy = parse("x^6 - 6x^5 + 15x^4 - 20x^3 + 15x^2 - 6x + 1").unwrap();
    let found = roots_checked(&noisy, "x", &EmptyEnv, 0.9, 1.1);
    assert!(!found.complete && found.points.len() < 200, "{}", found.points.len());
}

#[test]
fn many_extrema_are_all_found() {
    let found = extrema(&parse("sin(1000x)").unwrap(), "x", &EmptyEnv, 0.0, 10.0);
    assert_eq!(found.len(), 3183);
}

/// En smal topp skal enten regnes riktig eller meldes som usikker.
#[test]
fn narrow_peaks_are_not_silently_zero() {
    for (text, a, b, want) in [
        ("exp(-10000(x - 50)^2)", 0.0, 1000.0, (PI / 1e4).sqrt()),
        ("exp(-x^2)", -1e4, 1e4, PI.sqrt()),
        ("exp(-100000(x - 0.31234)^2)", -10000.0, 10000.0, (PI / 1e5).sqrt()),
        ("1/(1 + 10000000000(x - 50.1)^2)", 0.0, 1000.0, PI / 1e5),
        ("If(abs(x - 50.1234) < 0.000001, 1000000, 0)", 0.0, 1000.0, 2.0),
    ] {
        let got = integrate(&parse(text).unwrap(), "x", &EmptyEnv, a, b);
        assert!(
            !got.converged || (got.value - want).abs() <= 1e-6 * want,
            "{text}: {got:?}, riktig {want}"
        );
    }
    for (text, a, b, want) in [
        ("exp(-10000(x - 50)^2)", 0.0, 1000.0, (PI / 1e4).sqrt()),
        ("exp(-x^2)", -1e4, 1e4, PI.sqrt()),
    ] {
        let got = integrate(&parse(text).unwrap(), "x", &EmptyEnv, a, b);
        assert!(got.converged && (got.value - want).abs() <= 1e-9, "{text}: {got:?}");
    }
    let zero = integrate(&parse("0").unwrap(), "x", &EmptyEnv, 0.0, 1.0);
    assert!(zero.converged && zero.value == 0.0);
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
