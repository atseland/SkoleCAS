//! Det minste tilfellet av hver feil den fulle fuzzrunden har funnet (frøene står ved hver test).
//! Der feilen lå i fasiten, holder testen fast hva motoren skal svare.

mod oracle;

use oracle::p;
use skolecas_expr::{Expr, to_text};

fn texts(list: &[Expr]) -> Vec<String> {
    list.iter().map(to_text).collect()
}

fn solve(text: &str) -> skolecas_cas::Result<Vec<skolecas_cas::Solution>> {
    skolecas_cas::solve(&p(text), &["x".into()])
}

fn zeros(text: &str) -> Vec<String> {
    texts(&skolecas_cas::roots(&p(text), "x", Some((-5.5, 6.25))).unwrap())
}

/// Punktene inne i intervallet; endepunktene av det lukkede intervallet er topp- eller bunnpunkter
/// for seg og hører ikke til det disse testene sjekker.
fn extrema(text: &str) -> Vec<String> {
    let mut found = texts(&skolecas_cas::extrema(&p(text), "x", Some((-5.5, 6.25))).unwrap());
    found.retain(|point| !point.starts_with("(-11/2,") && !point.starts_with("(25/4,"));
    found
}

/// Frø 773: en rot `e^(-22)` fra kanten av definisjonsmengden ble slått sammen med kanten.
#[test]
fn root_just_inside_the_domain_edge_keeps_the_edge() {
    for text in [
        "e^(-11) >= sqrt(x + 3)",
        "e^(x^2 + 6x - 2) >= root(x + 3, 2)",
        "e^(x^2 + 6x - 2) < root(x + 3, 2)",
    ] {
        let found = solve(text).unwrap();
        oracle::inequality(&p(text), "x", &found).unwrap_or_else(|m| panic!("{text}: {m}"));
    }
    let found = solve("e^(-11) >= sqrt(x + 3)").unwrap();
    let [skolecas_cas::Solution::Interval { interval, .. }] = &found[..] else {
        panic!("ventet ett intervall, fikk {found:?}");
    };
    assert_eq!(to_text(interval), "[-3, (1 - 3*e^22)/e^22]");
}

/// Frø 999 og 11896: `sin(π)` er null, også under en rot (feilen lå i fasiten).
#[test]
fn sine_of_pi_is_zero_under_a_root() {
    let f = p("root(sin(pi), 4) - cot(x)");
    let g = skolecas_cas::integrate(&f, "x").unwrap();
    assert_eq!(to_text(&g), "-ln(abs(sin(x)))");
    oracle::is_derivative(&g, &f, "x").unwrap();
    let line = skolecas_cas::tangent(&p("(sin(pi))^(1/3)"), "x", &p("-4")).unwrap();
    assert_eq!(to_text(&line), "y = 0");
}

/// Frø 9713: `cot(e^30)` har ingen pålitelig flyttallsverdi.
#[test]
fn integrals_of_lost_angles_stay_exact_or_are_refused() {
    let definite = |f: &str| skolecas_cas::integrate_definite(&p(f), "x", &p("3"), &p("7"));
    assert_eq!(to_text(&definite("cot(e^30)").unwrap()), "4*cot(e^30)");
    assert!(definite("cot(e^30)*x").is_err());
}

/// Frø 3311: for `x > 0` er radikanden null, og kjerneregelen gir `0/0`; for `x < 0` gjelder den.
#[test]
fn derivative_of_a_root_that_is_flat_on_one_side() {
    let f = p("root(abs(x) - x, 3)");
    let d = skolecas_cas::derivative(&f, "x", 1).unwrap();
    oracle::derivative(&f, "x", &d).unwrap();
    let at = |e: &Expr| oracle::ev(e, &oracle::Vals::one("x", -2.0));
    assert!((at(&d) - at(&p("-2/(3 (-2x)^(2/3))"))).abs() < 1e-12);
}

/// Frø 6782: hullet i `x/x` gir intet bunnpunkt (feilen lå i fasiten).
#[test]
fn no_extremum_in_a_hole() {
    assert!(extrema("3x^2 + (x/x)").is_empty());
    assert_eq!(extrema("3x^2 + 1"), ["(0, 1)"]);
}

/// Frø 9244: en så bratt spiss at nabopunktene ligger langt over bunnen, er likevel et bunnpunkt.
#[test]
fn steep_cusps_are_extrema() {
    assert_eq!(extrema("root(root(x*x, 3), 4) + 3"), ["(0, 3)"]);
    assert_eq!(extrema("abs(x)^(1/6)"), ["(0, 0)"]);
}

/// Frø 12741: to røtter mellom to prøvepunkter gir ikke noe synlig fortegnsskifte.
#[test]
fn two_roots_between_samples_are_both_found() {
    assert_eq!(zeros("(x - 4)(x - 4 - 1/1000)"), ["x = 4", "x = 4.001"]);
    assert_eq!(zeros("(x - 4)(4 + 1/1000 - x)"), ["x = 4", "x = 4.001"]);
    assert_eq!(zeros("(x - 4)^2"), ["x = 4"]);
}

/// Frø 15236 og 16769: én rot ved hver pol til `cot` gir uendelig mange; en liste med dem søket
/// tilfeldigvis fant, ville sett komplett ut.
#[test]
fn roots_following_endless_poles_are_refused() {
    for text in [
        "x^2 = cot(x + 3)",
        "ln(4x + 2) + 6x^2 = cot(x + 4)",
        "x = e^(-x) + cot(x)",
        "x = ln(sin(x)) + 3",
    ] {
        assert!(solve(text).is_err(), "{text}");
        assert!(skolecas_cas::nsolve(&p(text), &["x".into()]).is_err(), "NLøs: {text}");
    }
    // Er definisjonsmengden eller røttene begrenset, gis svaret fortsatt.
    for (text, count) in [("sqrt(25 - x^2) = cot(x)", 4), ("x^2 + 1/sin(x)^2 = 4", 4)] {
        let found = solve(text).unwrap();
        assert_eq!(found.len(), count, "{text}");
        oracle::equation(&p(text), "x", &found).unwrap_or_else(|m| panic!("{text}: {m}"));
    }
}

/// Frø 19251: grensen er `-∞`, selv om verdiene er små (feilen lå i fasiten).
#[test]
fn slow_divergence_with_a_small_factor() {
    let v = skolecas_cas::limit(&p("ln(sqrt(x + x))/(e^4)^3"), "x", &p("0")).unwrap();
    assert_eq!(to_text(&v), "-∞");
}

/// Frø 19698: i en spiss rot er verdien langt fra null i alle flyttall tett ved.
#[test]
fn cusp_roots_are_found() {
    assert_eq!(zeros("abs((x + 2) root(x, 3))"), ["x = -2", "x = 0"]);
    assert_eq!(zeros("abs(root(x^2 - 2, 3))"), ["x = -1.41421356237", "x = 1.41421356237"]);
    let found = skolecas_cas::nsolve_interval(&p("abs((x + 2) root(x, 3)) = 0"), "x", -5.0, 5.0);
    assert_eq!(found.unwrap().len(), 2);
    // Et hull i et irrasjonalt punkt er ingen rot, heller ikke når flyttallet nærmest hullet gir
    // uttrykket en verdi.
    for (text, a, b) in [
        ("(x^2 - 2)/(x - sqrt(2)) = 0", 0.0, 3.0),
        ("(x - sqrt(2))/(x^2 - 2) = 0", 0.0, 3.0),
        ("abs(x^2 - 2)/(x - sqrt(2)) = 0", 0.0, 3.0),
        ("sin(x) tan(x - pi/2) = 0", 3.0, 3.3),
        ("sin(x)/(x - pi) = 0", 1.0, 5.0),
    ] {
        let found = skolecas_cas::nsolve_interval(&p(text), "x", a, b);
        assert!(found.is_err(), "{text}: {found:?}");
    }
    // Der resten av uttrykket ikke har en verdi, er det ingen rot.
    assert_eq!(zeros("abs(root(x, 3) (x - 1)/x)"), ["x = 1"]);
}
