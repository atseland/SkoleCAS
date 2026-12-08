// Funksjonene evaluatoren regner ut, sett gjennom konstruksjonen (KJ-5, KJ-6, KJ-7, KJ-9).
use skolecas_geo::{Construction, LimitReached};

#[track_caller]
fn value(c: &mut Construction, text: &str) -> f64 {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    let id = c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0];
    let v = c.value(id).unwrap();
    v.as_number().unwrap_or_else(|| panic!("{text}: {v:?}"))
}

#[test]
fn numbers_in_the_algebra_view() {
    let mut c = Construction::new();
    for (text, want) in [
        ("a = gcd(12, 8)", 4.0),
        ("b = lcm(4, 6)", 12.0),
        ("d = If(2 < 1, 1, 3 > 1, 2, 3)", 2.0),
        ("g = If(1 == 1, 2, 3)", 2.0),
        ("h = If(a == 4, a, b)", 4.0),
    ] {
        assert_eq!(value(&mut c, text), want, "{text}");
    }
    // Følger verdiene.
    let a = c.find("a").unwrap();
    let h = c.find("h").unwrap();
    let expr = c.parse("a = gcd(18, 12)").unwrap();
    c.input(expr).unwrap();
    assert_eq!(c.value(a).unwrap().as_number(), Some(6.0));
    assert_eq!(c.value(h).unwrap().as_number(), Some(12.0));
    let message = c.parse("k = 5!=120").unwrap_err().message.to_string();
    assert!(message.contains('≠'), "{message}");
}

/// Funksjonene `a_0(x) = x` og `a_i(x) = a_{i-1}(x) + a_{i-1}(x + step(i))` for i = 1..=top.
fn doubling_chain(
    c: &mut Construction,
    top: i32,
    step: fn(i32) -> f64,
) -> Vec<skolecas_geo::ObjectId> {
    let mut ids = Vec::new();
    for i in 0..=top {
        let text = if i == 0 {
            "a_0(x) = x".to_owned()
        } else {
            format!("a_{i}(x) = a_{p}(x) + a_{p}(x + {})", step(i), p = i - 1)
        };
        ids.push(c.input(c.parse(&text).unwrap()).unwrap()[0]);
    }
    ids
}

#[test]
fn reaching_the_call_limit_is_reported() {
    let mut c = Construction::new();
    // Argumentene `x + 2^-i` gjør hvert kall ulikt, så ingen verdi kan gjenbrukes.
    let ids = doubling_chain(&mut c, 14, |i| 0.5f64.powi(i));
    // `a_13` trenger 16 383 kall og ligger under taket; `a_14` trenger 32 767 og går over.
    // a_n(1) = 2^n + 2^(n-1)·(1 - 2^-n).
    assert_eq!(c.eval_function_checked(ids[13], &[1.0]), Ok(Some(12287.5)));
    assert_eq!(c.eval_function_checked(ids[14], &[1.0]), Err(LimitReached));
    assert!(c.eval_function(ids[14], &[1.0]).is_some_and(f64::is_nan));
}

/// Samme kall regnes ut én gang per utregning, så en kjede der hvert ledd kaller det forrige to
/// ganger med samme argument, koster ett kall per ledd og ikke 2^n.
#[test]
fn a_doubling_chain_with_equal_arguments_is_quick() {
    let mut c = Construction::new();
    let ids = doubling_chain(&mut c, 60, |_| 0.0);
    let start = std::time::Instant::now();
    for (n, id) in ids.iter().enumerate() {
        let want = 2f64.powi(n as i32);
        assert_eq!(c.eval_function_checked(*id, &[1.0]), Ok(Some(want)), "a_{n}");
    }
    // Romslig grense; uten hukommelse ville a_20 alene nådd kalltaket.
    assert!(start.elapsed() < std::time::Duration::from_secs(2), "{:?}", start.elapsed());
}

#[test]
fn piecewise_function_with_several_branches() {
    let mut c = Construction::new();
    let expr = c.parse("f(x) = If(x < 0, -x, x == 0, 5, x < 2, x^2, 4)").unwrap();
    let f = c.input(expr).unwrap()[0];
    for (x, y) in [(-3.0, 3.0), (0.0, 5.0), (1.5, 2.25), (7.0, 4.0)] {
        assert_eq!(c.eval_function(f, &[x]), Some(y), "{x}");
    }
}

/// En sum av potenser (brøker med mange siffer) stemmer med flyttallssummen til 1e-9. Testen
/// sjekker ikke at svaret er en eksakt brøk.
#[test]
fn a_sum_of_powers_matches_the_floating_point_sum() {
    let mut c = Construction::new();
    for t in [0.000000123456789012, 0.000123456789012, 1.24938268] {
        value(&mut c, &format!("t = {t:.18}"));
        let want: f64 = (1..=20).map(|k| (t / 5.0f64).powi(k) / f64::from(k)).sum();
        let got = value(&mut c, "q = Sum((t/5)^k/k; k, 1, 20)");
        assert!((got / want - 1.0).abs() < 1e-9, "{t}: {got} != {want}");
    }
}

/// KJ-9: likhet som vilkår i `Filtrer`.
#[test]
fn filtering_a_list_on_equality() {
    let mut c = Construction::new();
    let mut run = |text: &str| {
        let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
        let id = c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0];
        format!("{:?}", c.value(id).unwrap())
    };
    run("l = {1, 2, 3, 2}");
    assert_eq!(run("a = Filtrer(l, x == 2)"), "List([Number(2.0), Number(2.0)])");
    assert_eq!(run("b = Filtrer(l, t == 2t - 3, t)"), "List([Number(3.0)])");
    assert_eq!(run("d = Filtrer(l, x != 2)"), "List([Number(1.0), Number(3.0)])");
}
