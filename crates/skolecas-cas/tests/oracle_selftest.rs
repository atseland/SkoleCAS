//! Oraklet må selv avvise gale svar: her mates det med feil på hver av måtene motoren kan feile.

mod oracle;

use oracle::p;
use skolecas_cas::Solution;
use skolecas_expr::Expr;

fn values(pairs: &[(&str, &str)], exact: bool) -> Solution {
    Solution::Values {
        values: pairs.iter().map(|(v, e)| ((*v).to_owned(), p(e))).collect(),
        exact,
        conditions: Vec::new(),
    }
}

fn roots(list: &[&str]) -> Vec<Solution> {
    list.iter().map(|e| values(&[("x", e)], true)).collect()
}

fn decimals(list: &[&str]) -> Vec<Solution> {
    list.iter().map(|e| values(&[("x", e)], false)).collect()
}

fn bound(text: &str) -> Expr {
    match text {
        "inf" => p("inf"),
        "-inf" => p("-inf"),
        other => p(other),
    }
}

fn interval(a: &str, b: &str, left: bool, right: bool) -> Solution {
    Solution::Interval {
        var: "x".into(),
        interval: Expr::Interval {
            start: Box::new(bound(a)),
            end: Box::new(bound(b)),
            start_closed: left,
            end_closed: right,
        },
    }
}

#[test]
fn wrong_roots_are_rejected() {
    let cases: [(&str, Vec<Solution>); 16] = [
        // Poler.
        ("1/(x - 1) = 0", roots(&["1"])),
        ("1/(x - 1) = 0", decimals(&["1.00000000001"])),
        ("1/(x - sqrt(2)) = 0", roots(&["sqrt(2)"])),
        ("1/x = 0", decimals(&["0.000000000001"])),
        ("tan(x) = 0", roots(&["0", "pi/2"])),
        // Hull.
        ("(x^2 - 1)/(x - 1) = 2", roots(&["1"])),
        ("(x^2 - 1)/(x - 1) = 2", decimals(&["1.0000000001"])),
        ("(x^2 - 2)/(x - sqrt(2)) = 2 sqrt(2)", roots(&["sqrt(2)"])),
        ("x/(x - 1) = 1/(x - 1)", roots(&["1"])),
        // Falske røtter etter kvadrering og logaritmer.
        ("sqrt(x + 2) = x", roots(&["-1", "2"])),
        ("ln(x) + ln(x - 2) = ln(3)", roots(&["-1", "3"])),
        // Manglende røtter og feil verdi.
        ("x^2 = 4", roots(&["2"])),
        ("x^2 = 2", decimals(&["-1.4142", "1.4142"])),
        ("e^x = 10^10", roots(&[])),
        ("sin(x) = 0", roots(&["0", "pi", "-pi"])),
        ("x = 1", vec![Solution::All { vars: vec!["x".into()] }]),
    ];
    for (equation, answer) in cases {
        let verdict = oracle::equation(&p(equation), "x", &answer);
        assert!(verdict.is_err(), "{equation} godtok {answer:?}");
    }
}

#[test]
fn right_roots_pass() {
    let cases: [(&str, Vec<Solution>); 8] = [
        ("1/(x - 1) = 0", roots(&[])),
        ("sqrt(x + 2) = x", roots(&["2"])),
        (
            "x^2 - 20000000x + 1 = 0",
            roots(&["10000000 - 3 sqrt(11111111111111)", "10000000 + 3 sqrt(11111111111111)"]),
        ),
        ("2^(4x + 4) = 1/(x - 6)", decimals(&["6.00000000373"])),
        ("sqrt(x^2 + 6x - 1) = 0", roots(&["-3 - sqrt(10)", "-3 + sqrt(10)"])),
        ("963761198400x^5 + x + 963761198400 = 0", decimals(&["-1"])),
        ("x^2 = 2", decimals(&["-1.41421356237", "1.41421356237"])),
        ("sqrt(x) = 0", roots(&["0"])),
    ];
    for (equation, answer) in cases {
        let verdict = oracle::equation(&p(equation), "x", &answer);
        assert!(verdict.is_ok(), "{equation}: {verdict:?}");
    }
}

#[test]
fn wrong_intervals_are_rejected() {
    let cases: [(&str, Vec<Solution>); 9] = [
        ("x^2 < 4", vec![interval("-2", "2", false, true)]),
        ("x^2 < 4", vec![interval("-2", "3", false, false)]),
        ("x^2 < 4", vec![]),
        ("1/(x - 1/2) >= 0", vec![interval("1/2", "inf", true, false)]),
        ("(x^2 - 1)/(x - 1) > 0", vec![interval("-1", "inf", false, false)]),
        ("sqrt(x) <= 1", vec![interval("-inf", "1", false, true)]),
        ("e^(ln(x)) < 1", vec![interval("-inf", "1", false, false)]),
        ("x^2 >= 0", vec![interval("0", "inf", true, false)]),
        ("x > 0", vec![Solution::All { vars: vec!["x".into()] }]),
    ];
    for (inequality, answer) in cases {
        let verdict = oracle::inequality(&p(inequality), "x", &answer);
        assert!(verdict.is_err(), "{inequality} godtok {answer:?}");
    }
    let right = [interval("-2", "2", false, false)];
    assert!(oracle::inequality(&p("x^2 < 4"), "x", &right).is_ok());
}

#[test]
fn wrong_calculus_is_rejected() {
    let x = |s: &str| p(s);
    assert!(oracle::same_function(&x("x + 1"), &x("x")).is_err());
    assert!(oracle::same_function(&x("pi x"), &x("pi x + 1/100000000")).is_ok());
    assert!(oracle::same_function(&x("pi x"), &x("pi x + 1/100000")).is_err());
    assert!(oracle::same_function(&x("x/x"), &x("1")).is_ok());
    assert!(oracle::derivative(&x("sin(2x)"), "x", &x("cos(2x)")).is_err());
    assert!(oracle::is_derivative(&x("sin(10x)/10"), &x("cos(sin(10x))"), "x").is_err());
    assert!(oracle::is_derivative(&x("ln(x)"), &x("1/x"), "x").is_err(), "udefinert for x < 0");
    assert!(oracle::is_derivative(&x("ln(abs(x))"), &x("1/x"), "x").is_ok());
    let definite =
        |f: &str, a: &str, b: &str, v: &str| oracle::definite(&p(f), "x", &p(a), &p(b), &p(v));
    assert!(definite("x^2", "0", "1", "1/2").is_err());
    assert!(definite("1/x^2", "-1", "1", "-2").is_err());
    assert!(definite("1/x", "-1", "1", "0").is_err());
    assert!(definite("(sqrt(x) x)^4", "-2", "0", "128/7").is_err());
    assert!(definite("1/sqrt(x)", "0", "1", "2").is_ok());
    let limit = |f: &str, at: f64, v: &str| oracle::limit(&p(f), "x", at, &p(v));
    assert!(limit("sin(x)/x", 0.0, "2").is_err());
    assert!(limit("x^(1/x)", f64::INFINITY, "inf").is_err());
    assert!(limit("abs(x)/x", 0.0, "1").is_err());
    assert!(limit("sin(x)/x", 0.0, "1").is_ok());
}

#[test]
fn wrong_systems_are_rejected() {
    let check = |equations: &[&str], answers: &[(&str, &str)]| {
        let equations: Vec<Expr> = equations.iter().map(|e| p(e)).collect();
        let sols: Vec<Solution> =
            answers.iter().map(|(a, b)| values(&[("x", a), ("y", b)], true)).collect();
        oracle::system(&equations, &sols)
    };
    let radical = ["y = sqrt(x)", "y = x - 2"];
    assert!(check(&radical, &[("4", "2"), ("1", "-1")]).is_err(), "falsk rot");
    assert!(check(&radical, &[]).is_err(), "manglende løsning");
    assert!(check(&radical, &[("4", "2")]).is_ok());
    assert!(check(&["x/y = 1", "x + y = 0"], &[("0", "0")]).is_err(), "hull");
    assert!(check(&["x y = 6", "x + y = 5"], &[("2", "3")]).is_err(), "mangler (3, 2)");
}

#[test]
fn wrong_analysis_is_rejected() {
    let list = |items: &[&str]| -> Vec<Expr> { items.iter().map(|s| p(s)).collect() };
    let cubic = p("x^3 - 3x");
    let extrema = |got: &[&str]| oracle::extrema(&cubic, &list(got), -3.0, 3.0);
    assert!(extrema(&["(-1, 2)", "(1, -2)"]).is_ok());
    assert!(extrema(&["(-1, 2)"]).is_err(), "manglende punkt");
    assert!(extrema(&["(-1, 2)", "(1, -2)", "(0, 0)"]).is_err(), "ikke et ekstremalpunkt");
    assert!(extrema(&["(-1, 2)", "(1, 5)"]).is_err(), "gal funksjonsverdi");
    let inflections = |got: &[&str]| oracle::inflections(&cubic, &list(got), -3.0, 3.0);
    assert!(inflections(&["(0, 0)"]).is_ok());
    assert!(inflections(&[]).is_err(), "manglende vendepunkt");
    assert!(inflections(&["(0, 0)", "(1, -2)"]).is_err(), "ikke et vendepunkt");
    let square = p("x^2 - 4");
    let zeros = |got: &[&str]| oracle::zeros(&square, &list(got), -5.0, 5.0);
    assert!(zeros(&["x = -2", "x = 2"]).is_ok());
    assert!(zeros(&["x = 2"]).is_err(), "manglende nullpunkt");
    assert!(zeros(&["x = -2", "x = 2", "x = 0"]).is_err(), "ikke et nullpunkt");
    let tangent = |line: &str| oracle::tangent(&p("x^2"), 1.0, &p(line));
    assert!(tangent("y = 2x - 1").is_ok());
    assert!(tangent("y = 3x - 2").is_err(), "gal stigning");
    assert!(tangent("y = 2x").is_err(), "går ikke gjennom punktet");
    assert!(oracle::tangent(&p("ln(x)"), -1.0, &p("y = -x")).is_err(), "udefinert punkt");
}

fn when(var: &str, value: &str, conditions: &[&str]) -> Solution {
    Solution::Values {
        values: vec![(var.to_owned(), p(value))],
        exact: true,
        conditions: conditions.iter().map(|c| p(c)).collect(),
    }
}

/// Fasiten for betingede løsninger må avvise manglende betingelser og manglende løsninger.
#[test]
fn conditions_are_checked() {
    let check = |input: &str, sols: &[Solution]| oracle::conditional(&p(input), "x", sols, &[]);
    assert!(check("sqrt(x) = a", &[when("x", "a^2", &["a >= 0"])]).is_ok());
    assert!(check("sqrt(x) = a", &[when("x", "a^2", &[])]).is_err());
    assert!(check("sqrt(x) = a", &[when("x", "a^2", &["a > 1"])]).is_err());
    let both = [when("x", "a", &["a >= 0"]), when("x", "-a", &["a >= 0"])];
    assert!(check("abs(x) = a", &both).is_ok());
    assert!(check("abs(x) = a", &both[..1]).is_err());
    assert!(check("a x = 1", &[when("x", "1/a", &["a != 0"])]).is_ok());
    assert!(check("a x = 1", &[]).is_err());
    assert!(oracle::partial_form(&p("1/(2(x - 1)) - 1/(2(x + 1))"), "x").is_ok());
    assert!(oracle::partial_form(&p("1/(x^2 - 1)"), "x").is_err());
    assert!(oracle::partial_form(&p("x/(x - 1)"), "x").is_err());
}

/// Unntakene for det flyttall ikke kan avgjøre, må ikke slippe gjennom gale svar av samme form.
#[test]
fn float_exceptions_stay_narrow() {
    // `sin(π)` er eksakt 0, men bare den.
    let noisy = p("root(sin(pi), 4) - x");
    assert!(oracle::is_derivative(&p("-x^2/2"), &noisy, "x").is_ok());
    assert!(oracle::is_derivative(&p("x/10 - x^2/2"), &noisy, "x").is_err());
    assert!(oracle::tangent(&p("1 - sin(pi)^(1/3)"), -4.0, &p("y = 1")).is_ok());
    assert!(oracle::tangent(&p("1 - sin(pi)^(1/3)"), -4.0, &p("y = 0.9")).is_err());
    // Hull tett ved et prøvepunkt: ingen bunn der, men andre bunner kan ikke mangle.
    assert!(oracle::extrema(&p("3x^2 + (x/x)"), &[], -5.4, 6.2).is_ok());
    assert!(oracle::extrema(&p("3x^2 + 1"), &[], -5.4, 6.2).is_err());
    assert!(oracle::extrema(&p("3(x - 1)^2 + (x/x)"), &[], -5.4, 6.2).is_err());
    // Grense mot uendelig med små funksjonsverdier.
    let slow = p("ln(sqrt(x + x))/10^5");
    assert!(oracle::limit(&slow, "x", 0.0, &p("-inf")).is_ok());
    assert!(oracle::limit(&p("x/10^5"), "x", 0.0, &p("-inf")).is_err());
    assert!(oracle::limit(&p("1 + x"), "x", 0.0, &p("inf")).is_err());
    assert!(oracle::limit(&p("x^2/10^5 + 1/10^5"), "x", 0.0, &p("inf")).is_err());
    // Kjerneregelen er `0/0` der et radikand er null på et helt stykke, og bare der.
    let flat = p("root(abs(x) - x, 3)");
    let chain = p("(x/abs(x) - 1)/(3 (abs(x) - x)^(2/3))");
    assert!(oracle::derivative(&flat, "x", &chain).is_ok());
    assert!(oracle::derivative(&flat, "x", &p("0")).is_err());
    assert!(oracle::derivative(&p("root(x, 3)"), "x", &p("0/0")).is_err());
    // Trigonometri av store tall kan ikke prøves; av små kan den.
    let (a, b) = (p("3"), p("7"));
    assert!(oracle::definite(&p("cot(e^30)"), "x", &a, &b, &p("4 cot(e^30)")).is_ok());
    assert!(oracle::definite(&p("cot(e^2)"), "x", &a, &b, &p("5 cot(e^2)")).is_err());
}

// --- ode ---
#[test]
fn wrong_ode_solutions_are_rejected() {
    let check = |equation: &str, order: u32, given: &[oracle::ode::Given], answer: &str| {
        oracle::ode::solution(&p(equation), "x", "y", order, given, &p(answer))
    };
    assert!(check("y' = 2y", 1, &[], "y = C_1 e^(2x)").is_ok());
    assert!(check("y' = 2y", 1, &[], "y = C_1 e^(3x)").is_err(), "gal eksponent");
    assert!(check("y' = 2y", 1, &[], "y = e^(2x)").is_err(), "konstanten mangler");
    assert!(check("y' = 2y", 1, &[(0, 0.0, 3.0)], "y = 3 e^(2x)").is_ok());
    assert!(check("y' = 2y", 1, &[(0, 0.0, 3.0)], "y = 2 e^(2x)").is_err(), "gal startverdi");
    assert!(check("y'' + y = 0", 2, &[], "y = C_1 cos(x) + C_2 sin(x)").is_ok());
    assert!(check("y'' + y = 0", 2, &[], "y = (C_1 + C_2) cos(x)").is_err(), "avhengige");
    assert!(check("y'' - y = e^x", 2, &[], "y = C_1 e^x + C_2 e^(-x) + e^x/2").is_err());
    assert!(check("y' = y^2", 1, &[], "{y = -1/(x + C_1), y = 1}").is_err(), "gal tapt løsning");
}
// --- /ode ---
