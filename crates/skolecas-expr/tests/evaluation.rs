//! Evaluatoren: alt parseren godtar kan regnes ut, vilkår og udefinerte verdier, grenseområder.

use skolecas_expr::{
    EmptyEnv, Expr, Number, ParseContext, builtin_function_names, eval_f64, parse, parse_stored,
    to_text,
};

#[track_caller]
fn value(text: &str) -> f64 {
    let e = parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    eval_f64(&e, &EmptyEnv).unwrap_or_else(|e| panic!("{text}: {e}"))
}

#[track_caller]
fn close(text: &str, want: f64) {
    let got = value(text);
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{text} = {got}, ikke {want}");
}

#[track_caller]
fn undefined(text: &str) {
    let got = value(text);
    assert!(got.is_nan(), "{text} = {got}, skulle vært udefinert");
}

/// KJ-5: hver innebygd funksjon (og hvert alias) har et eksempel som lar seg regne ut.
#[test]
fn every_builtin_can_be_evaluated() {
    let samples: &[(&str, &str, f64)] = &[
        ("sin", "(0)", 0.0),
        ("cos", "(0)", 1.0),
        ("tan", "(0)", 0.0),
        ("cot", "(pi/4)", 1.0),
        ("sec", "(0)", 1.0),
        ("csc", "(pi/2)", 1.0),
        ("asin", "(0)", 0.0),
        ("acos", "(1)", 0.0),
        ("atan", "(0)", 0.0),
        ("acot", "(1)", std::f64::consts::FRAC_PI_4),
        ("sinh", "(0)", 0.0),
        ("cosh", "(0)", 1.0),
        ("tanh", "(0)", 0.0),
        ("asinh", "(0)", 0.0),
        ("acosh", "(1)", 0.0),
        ("atanh", "(0)", 0.0),
        ("sqrt", "(9)", 3.0),
        ("cbrt", "(27)", 3.0),
        ("exp", "(0)", 1.0),
        ("ln", "(1)", 0.0),
        ("lg", "(100)", 2.0),
        ("log", "(100)", 2.0),
        ("log10", "(100)", 2.0),
        ("log2", "(8)", 3.0),
        ("abs", "(-2)", 2.0),
        ("atan2", "(0, 1)", 0.0),
        ("root", "(8, 3)", 2.0),
        ("floor", "(1.5)", 1.0),
        ("ceil", "(1.5)", 2.0),
        ("round", "(1.4)", 1.0),
        ("sign", "(-3)", -1.0),
        ("min", "(3, 1, 2)", 1.0),
        ("max", "(3, 1, 2)", 3.0),
        ("gcd", "(12, 8)", 4.0),
        ("lcm", "(4, 6)", 12.0),
        ("nCr", "(5, 2)", 10.0),
        ("nPr", "(5, 2)", 20.0),
        ("binom", "(5, 2)", 10.0),
        ("factorial", "(5)", 120.0),
        ("mod", "(7, 3)", 1.0),
        ("sum", "(k^2, k, 1, 4)", 30.0),
        ("product", "(k, k, 1, 5)", 120.0),
        ("If", "(2 < 1, 7, 3 > 1, 8, 9)", 8.0),
        ("arcsin", "(0)", 0.0),
        ("arccos", "(1)", 0.0),
        ("arctan", "(0)", 0.0),
        ("fakultet", "(4)", 24.0),
        ("if", "(1 < 2, 5)", 5.0),
        ("Hvis", "(1 > 2, 5, 6)", 6.0),
    ];
    for name in builtin_function_names() {
        let (_, args, want) = samples
            .iter()
            .find(|(n, ..)| *n == name)
            .unwrap_or_else(|| panic!("mangler et eksempel for «{name}»"));
        close(&format!("{name}{args}"), *want);
    }
}

/// KJ-5.
#[test]
fn divisors_multiples_and_series() {
    close("gcd(0, 0)", 0.0);
    close("gcd(-12, 18)", 6.0);
    close("gcd(12, 18, 27)", 3.0);
    close("lcm(0, 5)", 0.0);
    close("lcm(2, 3, 4)", 12.0);
    undefined("gcd(1.5, 3)");
    undefined("lcm(2, 0.5)");
    close("sum(i; i, 1, 100)", 5050.0);
    close("sum(e^2; e, 1, 3)", 14.0);
    close("sum(k; k, 3, 1)", 0.0);
    close("product(k; k, 3, 1)", 1.0);
    close("sum({1, 2, 3})", 6.0);
    close("product({2, 3, 4})", 24.0);
    undefined("sum(k; k, 1, 1.5)");
    undefined("sum(k; k, 1, 10^9)");
}

/// KJ-5: flere grener.
#[test]
fn conditional_with_several_branches() {
    close("If(2 < 1, 1, 3 > 1, 2, 3)", 2.0);
    close("If(2 < 1, 1, 3 < 1, 2, 3)", 3.0);
    close("If(2 < 1, 1, 3 > 1, 2)", 2.0);
    undefined("If(2 < 1, 1, 3 < 1, 2)");
    // Grener som ikke velges, regnes ikke ut.
    close("If(1 < 2, 4, ukjent, 5, 6)", 4.0);
}

/// KJ-9.
#[test]
fn equality_in_conditions() {
    close("If(1 == 1, 2, 3)", 2.0);
    close("If(1 = 2, 2, 3)", 3.0);
    close("If(0.1 + 0.2 == 0.3, 2, 3)", 2.0);
    close("If(0.1 + 0.2 != 0.3, 2, 3)", 3.0);
    close("If(1 == 1 and 2 == 2, 2, 3)", 2.0);
    close("If(1 == 2 or 2 == 2, 2, 3)", 2.0);
    close("If(not (1 == 2), 2, 3)", 2.0);
    close("If(1 == 2, 1, 2 == 2, 5, 6)", 5.0);
    undefined("If(0/0 == 1, 2, 3)");
}

/// KJ-8: udefinert er verken sant eller usant, men avgjør ikke noe annet alt har avgjort.
#[test]
fn undefined_values_are_not_true() {
    undefined("If(0/0, 1, 2)");
    undefined("If(sqrt(-1), 1, 2)");
    undefined("If(sqrt(-1) > 0, 1, 2)");
    undefined("If(0/0 != 1, 1, 2)");
    undefined("not (0/0)");
    undefined("0/0 < 1");
    undefined("min(1, 0/0)");
    undefined("max(0/0, 1)");
    undefined("(0/0 > 1) and (1 < 2)");
    undefined("(0/0 > 1) or (1 > 2)");
    close("(0/0 > 1) and (1 > 2)", 0.0);
    close("(1 > 2) and (0/0 > 1)", 0.0);
    close("(0/0 > 1) or (1 < 2)", 1.0);
    close("If(0 > 1 and sqrt(-1) < 2, 1, 2)", 2.0);
}

/// KJ-7.
#[test]
fn factorials_and_powers_at_the_edges() {
    undefined("(-1)!");
    undefined("(-2)!");
    undefined("factorial(-3)");
    assert_eq!(value("800!"), f64::INFINITY);
    assert_eq!(value("171!"), f64::INFINITY);
    assert!(value("170!") > 7e306 && value("170!").is_finite());
    let got = value("150.5!");
    // Mellom 150! og 151!.
    assert!(got > value("150!") && got < value("151!"), "{got}");
    close("150.5! / 149.5!", 150.5);
    close("0.5!", std::f64::consts::PI.sqrt() / 2.0);
    close("(-1.5)!", -2.0 * std::f64::consts::PI.sqrt());
    close("(-8)^(1/11)", -(8f64.powf(1.0 / 11.0)));
    close("(-8)^(2/13)", 8f64.powf(2.0 / 13.0));
    close("(-32)^(1/5)", -2.0);
    close("root(-8, 11)", -(8f64.powf(1.0 / 11.0)));
    close("root(-1, 101)", -1.0);
    undefined("(-8)^(1/4)");
    undefined("(-8)^0.1234567");
    undefined("root(-8, 2)");
}

/// KJ-6: `5!=120` kan leses på to måter og skal ikke gi «sant» av feil grunn.
#[test]
fn glued_not_equal_is_ambiguous() {
    for text in ["5!=120", "n!=120", "(n+1)!=6", "3!=7", "x!=0", "If(x!=0, 1, 2)", "|x|!=1"] {
        let error = parse(text).expect_err(text);
        assert!(
            error.message.to_string().contains('≠') && error.message.to_string().contains("! ="),
            "{error}"
        );
    }
    close("5! = 120 or 1 > 2", 1.0);
    close("If(5! = 120, 1, 2)", 1.0);
    for (text, canonical) in [("3 != 7", "3 != 7"), ("3 !=7", "3 != 7"), ("3≠7", "3 != 7")] {
        assert_eq!(to_text(&parse(text).unwrap()), canonical);
    }
    close("3 != 7", 1.0);
    // Lagret tekst fra eldre filer leses som før.
    let stored = parse_stored("x!=3", &ParseContext::default()).unwrap();
    assert_eq!(to_text(&stored), "x != 3");
}

/// Eksakte brøker med hundrevis av siffer skrives som heltall delt på heltall; hver for seg er
/// de for store for et flyttall.
#[test]
fn quotients_of_huge_integers() {
    let digits = |lead: &str, zeros: usize| format!("{lead}{}", "0".repeat(zeros));
    close(&format!("{} / {}", digits("3", 400), digits("2", 400)), 1.5);
    close(&format!("-{} / {}", digits("3", 400), digits("2", 399)), -15.0);
    close(&format!("{} / -{}", digits("1", 350), digits("4", 350)), -0.25);
    // Bare den ene siden er for stor, men kvotienten er endelig.
    let got = value(&format!("{} / {}", digits("1", 300), digits("1", 400)));
    assert!((got / 1e-100 - 1.0).abs() < 1e-12, "{got}");
    close(&format!("{} / {}", digits("1", 310), digits("1", 300)), 1e10);
    // Kvotienten er virkelig utenfor området.
    assert_eq!(value(&format!("{} / 2", digits("1", 400))), f64::INFINITY);
    assert_eq!(value(&format!("2 / {}", digits("1", 400))), 0.0);
    // Som ett tall (brøk laget av programmet).
    let fraction = Expr::Number(Number::Rational { num: digits("3", 400), den: digits("2", 400) });
    assert_eq!(eval_f64(&fraction, &EmptyEnv), Ok(1.5));
}
