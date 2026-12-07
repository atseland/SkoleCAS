//! Kjente numeriske rester etter kodegjennomgangen 3. desember 2026 (docs/review/2026-12-03,
//! STATUS.md «Kjente rester», CAS-3 og CAS-6).

mod common;

use skolecas_cas::{CasError, Mode, eval_command};
use skolecas_expr::{EmptyEnv, Expr, eval_f64, parse, to_text};

fn run(input: &str) -> Result<String, CasError> {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &common::on_domain(&name, args), Mode::Exact).map(|e| to_text(&e))
}

fn shown(input: &str) -> String {
    run(input).unwrap_or_else(|e| format!("FEIL: {e}"))
}

fn exact(table: &[(&str, &str)]) {
    let failures: Vec<String> = table
        .iter()
        .filter(|(input, expected)| shown(input) != *expected)
        .map(|(i, e)| format!("{i}\n    ventet: {e}\n    fikk:   {}", shown(i)))
        .collect();
    assert!(failures.is_empty(), "{} avvik:\n{}", failures.len(), failures.join("\n"));
}

/// Svaret skal være en feilmelding (eller den tomme mengden), aldri et punkt.
fn no_answer(inputs: &[&str]) {
    let failures: Vec<String> = inputs
        .iter()
        .filter_map(|i| match run(i) {
            Ok(got) if got != "{}" => Some(format!("{i} => {got}")),
            _ => None,
        })
        .collect();
    assert!(failures.is_empty(), "{} gale svar:\n{}", failures.len(), failures.join("\n"));
}

// Spisser utenfor origo.

#[test]
fn cusps_away_from_the_origin_are_minima() {
    exact(&[
        (
            "Ekstremalpunkt(abs(x - 1)^(1/6), -5, 5)",
            "{Toppunkt = (-5, 6^(1/6)), Bunnpunkt = (1, 0), Toppunkt = (5, cbrt(2))}",
        ),
        // Den deriverte skrives ut som `e^(2x)/6 - e^x/3`, som er ren avrundingsstøy ved spissen.
        (
            "Ekstremalpunkt(abs(e^x - 2)^(1/6), -5, 5)",
            "{Toppunkt = (-5, (2 - 1/e^5)^(1/6)), Bunnpunkt = (ln(2), 0), Toppunkt = (5, (e^5 - 2)^(1/6))}",
        ),
        (
            "Ekstremalpunkt(abs(e^x - 2), -5, 5)",
            "{Toppunkt = (-5, (2*e^5 - 1)/e^5), Bunnpunkt = (ln(2), 0), Toppunkt = (5, e^5 - 2)}",
        ),
        (
            "Ekstremalpunkt(sqrt(abs(e^x - 2)), -5, 5)",
            "{Toppunkt = (-5, sqrt(2 - 1/e^5)), Bunnpunkt = (ln(2), 0), Toppunkt = (5, sqrt(e^5 - 2))}",
        ),
        // Så bratt at avstanden til spissverdien ennå er stor helt inntil.
        ("Ekstremalpunkt(abs(x - 1)^(1/20))", "{Bunnpunkt = (1, 0)}"),
        (
            "Ekstremalpunkt(abs(x - 1)^(1/40), 0, 3)",
            "{Toppunkt = (0, 1), Bunnpunkt = (1, 0), Toppunkt = (3, 2^(1/40))}",
        ),
    ]);
}

/// Der spissen bare finnes numerisk, er verdien der likevel kjent: argumentet er null.
#[test]
fn a_numeric_cusp_has_the_exact_value_in_the_cusp() {
    exact(&[
        (
            "Ekstremalpunkt(abs(cos(x))^(1/6), 1, 2)",
            "{Toppunkt = (1, cos(1)^(1/6)), Bunnpunkt = (1.57079632679, 0), Toppunkt = (2, (-cos(2))^(1/6))}",
        ),
        // `x = 0` i enden er et toppunkt: der snur argumentet, som er negativt.
        (
            "Ekstremalpunkt(abs(e^x - x - 2)^(1/6), 0, 3)",
            "{Toppunkt = (0, 1), Bunnpunkt = (1.14619322062, 0), Toppunkt = (3, (e^3 - 5)^(1/6))}",
        ),
    ]);
}

#[test]
fn jumps_are_still_not_extrema() {
    exact(&[
        (
            "Ekstremalpunkt(x^2 + abs(x - 1)/(x - 1), 0.5, 2)",
            "{Bunnpunkt = (1/2, -3/4), Toppunkt = (2, 5)}",
        ),
        (
            "Ekstremalpunkt(abs(x - 1)^(1/6) + 3, -5, 5)",
            "{Toppunkt = (-5, 3 + 6^(1/6)), Bunnpunkt = (1, 3), Toppunkt = (5, 3 + cbrt(2))}",
        ),
    ]);
}

// Hull og små verdier.

#[test]
fn holes_in_tiny_functions_are_not_roots() {
    no_answer(&[
        "Nullpunkt((x - sqrt(2))/(10^12 (x^2 - 2)), 0, 3)",
        "Nullpunkt((x - sqrt(2))/(10^13 (x^2 - 2)), 0, 3)",
        "NLøs((x - sqrt(2))/(10^13 (x^2 - 2)) = 0, 0 <= x <= 3; x)",
        "NLøs((x - sqrt(2))/(10^13 (x^2 - 2)) = 0)",
        "NLøs((x - sqrt(2))^2/(x^2 - 2) = 0, 0 <= x <= 3; x)",
        "NLøs((x - 1)^2/(x - 1) = 0, 0 <= x <= 3; x)",
        "NLøs((x - pi)^2/sin(x) = 0, 1 <= x <= 5; x)",
        "NLøs((x - 1)^3/(x - 1)^2 = 0, 0 <= x <= 3; x)",
    ]);
}

#[test]
fn small_positive_functions_have_no_roots() {
    no_answer(&[
        "NLøs((x^2 + 1)*e^(-40) = 0)",
        "Nullpunkt(((x - 0.3)^2 + 1)*e^(-40), -1, 1)",
        "Nullpunkt(cos(x)^2*e^(-40) + e^(-45), 0, 3)",
        "Nullpunkt(sqrt(x - 1)/10^13 + 10^(-14), 0, 3)",
    ]);
}

#[test]
fn real_roots_near_poles_and_edges_survive_the_hole_check() {
    exact(&[
        ("NLøs((x - 10^(-11))/x = 0, -1 <= x <= 1; x)", "{x = 0.00000000001}"),
        ("NLøs((x - 1)/(x - 1.001) = 0, 0 <= x <= 3; x)", "{x = 1}"),
        ("Nullpunkt(sqrt(x - 1)/10^13, 0, 3)", "{x = 1}"),
        ("Nullpunkt((x - sqrt(2))*e^(-30), 0, 3)", "{x = sqrt(2)}"),
        ("Nullpunkt((x - 0.3)^2*e^(-40), -1, 1)", "{x = 3/10}"),
        ("Nullpunkt(sqrt(x) - x, -1, 2)", "{x = 0, x = 1}"),
    ]);
}

fn refused_with(inputs: &[&str], code: &str) {
    for input in inputs {
        match run(input) {
            Err(e) => assert_eq!(e.message().code, code, "{input}"),
            Ok(got) => panic!("{input} => {got}"),
        }
    }
}

// CAS-3.

/// Overløp etter to tierpotenser: da finnes det ikke nok prøver til å si at noe vokser.
#[test]
fn cas3_overflow_is_not_divergence() {
    for input in ["Grense((1 + 1/x)^(x^2)/e^x; x, inf)", "Grense((1 + 2/x)^(x^2)/e^(2x); x, inf)"] {
        let got = run(input);
        assert!(got.is_err(), "{input}: {got:?}");
    }
    exact(&[("Grense(ln(x); x, 0)", "-∞"), ("Grense((1 + 1/x)^x; x, inf)", "2.71828")]);
}

// CAS-6.

fn close(input: &str, expected: f64) {
    match run(input) {
        Err(_) => {}
        Ok(got) => {
            let v = eval_f64(&parse(&got).unwrap(), &EmptyEnv).unwrap();
            assert!((v - expected).abs() <= 1e-9 * expected.abs(), "{input}: {got} != {expected}");
        }
    }
}

/// En smal topp sammen med annet innhold: den deriverte har ingen eksakte nullpunkter, og begge
/// oppdelingene overså toppen.
#[test]
fn cas6_narrow_peaks_beside_other_content() {
    let peak = (std::f64::consts::PI / 1e6).sqrt();
    let narrow = (std::f64::consts::PI / 1e8).sqrt();
    let c = "(x - 7.123456)";
    for (input, expected) in [
        (
            format!("Integral(e^(-10^6 {c}^2) + 1/(1 + x^2); x, -900, 1000)"),
            peak + 1000f64.atan() + 900f64.atan(),
        ),
        (
            format!("Integral(e^(-10^6 {c}^2) + e^(-x^2); x, -900, 1000)"),
            peak + std::f64::consts::PI.sqrt(),
        ),
        (format!("Integral(e^(-10^6 {c}^2) + x/10; x, -900, 1000)"), peak + 9500.0),
        (format!("Integral(e^(-10^8 {c}^2) + sin(x); x, 0, 1000)"), narrow + 1.0 - 1000f64.cos()),
        (format!("Integral(e^(-10^8 {c}^2) + floor(x); x, 0, 10)"), narrow + 45.0),
        (format!("Integral(e^(-10^8 {c}^2) + abs(x); x, -900, 1000)"), narrow + 905000.0),
        (
            format!("Integral(e^(-10^6 {c}^2 + sin(x)/10^9) + 1; x, -900, 1000)"),
            peak * (1.0 + 7.123456f64.sin() / 1e9) + 1900.0,
        ),
    ] {
        assert!(run(&input).is_ok(), "{input}: {}", shown(&input));
        close(&input, expected);
    }
}

// Funksjoner som er null på et helt intervall.

/// Meldingskoden og grensene i avslaget.
fn stretch(input: &str, code: &str, from: &str, to: &str) {
    let Err(e) = run(input) else { panic!("{input}: {}", shown(input)) };
    let message = e.message();
    assert_eq!(message.code, code, "{input}");
    let expected = skolecas_expr::msg!("cas.zeroOnInterval", from = from, to = to);
    assert_eq!(message.params, expected.params, "{input}");
}

#[test]
fn a_function_that_is_zero_on_a_stretch_says_so() {
    for (input, from, to) in [
        ("Nullpunkt(root(abs(x) - x, 3), -5.5, 6.25)", "0", "6.25"),
        ("Nullpunkt(abs(x - 1) + abs(x - 2) - 1, -5, 5)", "1", "2"),
        ("Nullpunkt(floor(x) - 1, -3, 3)", "1", "2"),
        // Før: bare `x = -2`, selv om hele `[-5, 1]` er nullpunkter.
        ("Nullpunkt(max(x - 1, 0) (x + 2), -5, 5)", "-5", "1"),
        ("Nullpunkt(max(x, 0) max(-x, 0), -3, 3)", "-3", "0"),
        ("Nullpunkt(x - x, 0, 1)", "0", "1"),
    ] {
        stretch(input, "cas.zeroOnInterval", from, to);
    }
    stretch("NLøs(abs(x) = x, -5 <= x <= 5; x)", "cas.holdsOnInterval", "0", "5");
    stretch("NLøs(sign(x) = 1, -3 <= x <= 3; x)", "cas.holdsOnInterval", "0", "3");
}

/// Underflyt gir prøver med verdien null uten at funksjonen er det.
#[test]
fn underflow_is_not_a_zero_stretch() {
    for input in [
        "Nullpunkt(e^(-x^2), 30, 40)",
        "Nullpunkt(abs(e^(-x^2)), 30, 40)",
        "Nullpunkt(sign(e^(-x^2)), 30, 40)",
        "Nullpunkt(max(0, e^(-x^2)), 30, 40)",
        "Nullpunkt(max(e^(-x^2), 0), 30, 40)",
        "Nullpunkt(floor(-e^(-x^2)), 30, 40)",
        // Argumentet er negativt, men underflyter til `-0`.
        "Nullpunkt(abs((x - 100) e^(-x^2)) - (x - 100) e^(-x^2), 30, 40)",
        "Nullpunkt(abs(x) - x, -5, -1)",
    ] {
        if let Err(e) = run(input) {
            // Med definisjonsmengden på funksjonen løses likningen først eksakt, og en ulikhet som
            // `|u| - u = 0` har da uendelig mange løsninger utenfor mengden.
            let code = e.message().code;
            assert!(
                code == "cas.noSolutionInInterval" || code == "cas.infinitelyManySolutions",
                "{input}: {code}"
            );
        } else {
            assert_eq!(shown(input), "{}", "{input}");
        }
    }
}

// Endepunkter.

/// Et intervall velger ut punktene til funksjonen selv, endepunktene medregnet, også der
/// flyttallene bare nesten treffer dem. `(0, 0)` er et bunnpunkt for `|sin x|`; før manglet
/// `(π, 0)` i andre enden. Periodiske funksjoner har eksakte punkter i intervallet (generell
/// løsning med heltallsparameter), ikke desimaltall.
#[test]
fn points_in_the_ends_of_an_interval_are_included_at_both_ends() {
    exact(&[
        (
            "Ekstremalpunkt(abs(sin(x)), 0, pi)",
            "{Bunnpunkt = (0, 0), Toppunkt = (π/2, 1), Bunnpunkt = (π, 0)}",
        ),
        (
            "Ekstremalpunkt(abs(sin(x)), -pi, 0)",
            "{Bunnpunkt = (-π, 0), Toppunkt = (-π/2, 1), Bunnpunkt = (0, 0)}",
        ),
        ("Ekstremalpunkt(sin(x), 0, pi/2)", "{Bunnpunkt = (0, 0), Toppunkt = (π/2, 1)}"),
        ("Ekstremalpunkt(sin(x), pi/2, 3)", "{Toppunkt = (π/2, 1), Bunnpunkt = (3, sin(3))}"),
        (
            "Ekstremalpunkt(e^x - 2x, 0, ln(2))",
            "{Toppunkt = (0, 1), Bunnpunkt = (ln(2), 2 - 2*ln(2))}",
        ),
        ("Nullpunkt(sin(x), 0, pi)", "{x = 0, x = π}"),
        ("Nullpunkt(cos(x), 0, pi/2)", "{x = π/2}"),
        // Lukket definisjonsmengde: der `f` er størst eller minst fordi intervallet slutter, er
        // endepunktet et topp- eller bunnpunkt.
        ("Ekstremalpunkt(x^2, 1, 3)", "{Bunnpunkt = (1, 1), Toppunkt = (3, 9)}"),
        ("Ekstremalpunkt(x, 0, 1)", "{Bunnpunkt = (0, 0), Toppunkt = (1, 1)}"),
        ("Ekstremalpunkt(sqrt(x), 0, 3)", "{Bunnpunkt = (0, 0), Toppunkt = (3, sqrt(3))}"),
    ]);
    no_answer(&["Nullpunkt(x - 1, 0, 1 - 10^(-8))", "Nullpunkt(sin(x)/(x - pi), 1, pi)"]);
}

// Høye potenser av røtter og flate polynomknekker.

/// Nevneren i den deriverte er én generator i potens over 100, og trenger ingen faktorisering.
#[test]
fn small_root_exponents_are_not_too_large() {
    exact(&[
        (
            "Ekstremalpunkt(abs(x - 1)^(1/100), -5, 5)",
            "{Toppunkt = (-5, 6^(1/100)), Bunnpunkt = (1, 0), Toppunkt = (5, 4^(1/100))}",
        ),
        ("Ekstremalpunkt(abs(x - 1)^(1/100))", "{Bunnpunkt = (1, 0)}"),
        (
            "Ekstremalpunkt(abs(x - 1)^(1/51), -5, 5)",
            "{Toppunkt = (-5, 6^(1/51)), Bunnpunkt = (1, 0), Toppunkt = (5, 4^(1/51))}",
        ),
        ("Deriver(abs(x - 1)^(1/100))", "(x/100 - 1/100)/abs(x - 1)^(199/100)"),
    ]);
}

/// Flate knekkpunkter i polynomer regnes eksakt i tusenvis av punkter. Med brøkregning tok de
/// 3,5–4 s mot et budsjett på 4 s, og de to siste ble avvist som for store.
#[test]
fn flat_polynomial_kinks_are_well_within_the_budget() {
    exact(&[
        (
            "Ekstremalpunkt(sqrt(abs(x^2 - 2x + 1)), 0, 3)",
            "{Toppunkt = (0, 1), Bunnpunkt = (1, 0), Toppunkt = (3, 2)}",
        ),
        (
            "Ekstremalpunkt(abs(x^4 - 4x^3 + 6x^2 - 4x + 1)^(1/3), 0, 3)",
            "{Toppunkt = (0, 1), Bunnpunkt = (1, 0), Toppunkt = (3, 2*cbrt(2))}",
        ),
        (
            "Ekstremalpunkt(abs(x^2 - 2)^5, 0, 3)",
            "{Toppunkt = (0, 32), Bunnpunkt = (sqrt(2), 0), Toppunkt = (3, 16807)}",
        ),
        (
            "Ekstremalpunkt(abs((x - 1)^5), 0, 3)",
            "{Toppunkt = (0, 1), Bunnpunkt = (1, 0), Toppunkt = (3, 32)}",
        ),
        (
            "Ekstremalpunkt(abs(x^2 - 2)^7, 0, 3)",
            "{Toppunkt = (0, 128), Bunnpunkt = (sqrt(2), 0), Toppunkt = (3, 823543)}",
        ),
    ]);
}

// Begrensninger som står i LIMITATIONS.md.

/// Verdier under `10^-12` i en lukket kant, og dumper som går ned til flyttallsstøyen, kan ikke
/// skilles fra avrunding og meldes fortsatt som nullpunkter.
#[test]
fn offsets_below_rounding_noise_are_still_reported_as_roots() {
    exact(&[("NLøs(sqrt(x - 1) + 10^(-13) = 0, 0 <= x <= 3; x)", "{x = 1}")]);
    // Det numeriske søket i et valgt intervall (biblioteket; kommandoen har ikke intervallet) kan
    // ikke skille et tillegg under `10^-12` fra avrunding. Med definisjonsmengden på funksjonen
    // løses likningen eksakt først og har da ingen reelle røtter.
    let f = skolecas_expr::parse("(x - 0.3)^2 + 10^(-18)").unwrap();
    let found = skolecas_cas::roots(&f, "x", Some((-1.0, 1.0))).unwrap();
    assert_eq!(found.iter().map(to_text).collect::<Vec<_>>(), ["x = 0.3"]);
    assert_eq!(shown("Nullpunkt((x - 0.3)^2 + 10^(-18), -1, 1)"), "{}");
}

// Andre ekstremalpunkter tett ved en knekk.

#[test]
fn a_minimum_close_beside_a_kink_is_not_replaced_by_the_kink() {
    exact(&[
        (
            "Ekstremalpunkt((x - 1 - 10^(-4))^2 + abs(x - 1)/10^5, 0, 3)",
            "{Toppunkt = (0, 100021001/100000000), Bunnpunkt = (200019/200000, 39/40000000000), Toppunkt = (3, 399962001/100000000)}",
        ),
        (
            "Ekstremalpunkt((x - 1 - 10^(-5))^2 + abs(x - 1)/10^6, 0, 3)",
            "{Toppunkt = (0, 10000210001/10000000000), Bunnpunkt = (2000019/2000000, 39/4000000000000), Toppunkt = (3, 39999620001/10000000000)}",
        ),
        // Flate knekkpunkter har støy tett ved, og den skal fortsatt forkastes.
        (
            "Ekstremalpunkt(abs(e^x - 2)^3, -5, 5)",
            "{Toppunkt = (-5, (6*e^5 - 1 - 12*e^10 + 8*e^15)/e^15), Bunnpunkt = (ln(2), 0), Toppunkt = (5, e^15 - 8 - 6*e^10 + 12*e^5)}",
        ),
        (
            "Ekstremalpunkt(abs(ln(x) - 1)^3, 1, 5)",
            "{Toppunkt = (1, 1), Bunnpunkt = (e, 0), Toppunkt = (5, ln(5)^3 - 1 - 3*ln(5)^2 + 3*ln(5))}",
        ),
    ]);
}

// Dokumenterte begrensninger (LIMITATIONS.md). Testene låser oppførselen, også der den er gal.

#[test]
fn an_extremum_inside_the_kink_margin_is_reported_in_the_kink() {
    exact(&[(
        "Ekstremalpunkt((x - 1 - 10^(-7))^2 + abs(x - 1)/10^8, 0, 3)",
        "{Toppunkt = (0, 100000021000001/100000000000000), Bunnpunkt = (1, 1/100000000000000), Toppunkt = (3, 399999962000001/100000000000000)}",
    )]);
}

#[test]
fn a_flat_kink_found_only_numerically_can_be_missing() {
    // Bunnpunktet i `(1.14619322062, 0)` mangler: den deriverte er avrundingsstøy rundt det.
    exact(&[(
        "Ekstremalpunkt(abs(e^x - x - 2)^3, 0, 3)",
        "{Toppunkt = (0, 1), Toppunkt = (3, e^9 - 125 - 15*e^6 + 75*e^3)}",
    )]);
}

#[test]
fn a_very_flat_cusp_is_taken_for_a_jump() {
    exact(&[(
        "Ekstremalpunkt(abs(x - 1)^(1/200), -5, 5)",
        "{Toppunkt = (-5, 6^(1/200)), Toppunkt = (5, 4^(1/200))}",
    )]);
}

#[test]
fn a_real_root_beside_a_pole_is_taken_for_the_hole() {
    // Roten er `1 + e^(-28)`, omtrent `7·10^-13` fra kanten.
    no_answer(&["NLøs(ln(x - 1) + 28 = 0, 0 <= x <= 3; x)"]);
}

/// En smal topp der et indre uttrykk (`ln(x/c)`, `sqrt(x) - 3`, `ln(x) - 2`) er null eller snur,
/// ved siden av innhold uten kjente topper. Ga før svar uten toppen.
#[test]
fn cas6_narrow_peaks_in_composed_expressions() {
    let width = (std::f64::consts::PI / 1e8).sqrt();
    // Arealet under `e^(-10^8 ln(x/c)^2)` er `c·sqrt(π/10^8)·e^(1/(4·10^8))`.
    let log_peak = |c: f64| c * width * (0.25e-8f64).exp();
    for (input, expected) in [
        (
            "Integral(e^(-10^8 ln(x/7.123456)^2) + abs(x)/10^6; x, 1, 1000)",
            log_peak(7.123456) + (1e6 - 1.0) / 2e6,
        ),
        (
            "Integral((x/7.123456)^(10^4 ln(7.123456/x)) + abs(x)/10^6; x, 1, 1000)",
            7.123456 * (std::f64::consts::PI / 1e4).sqrt() * (0.25e-4f64).exp() + (1e6 - 1.0) / 2e6,
        ),
        // Toppen ligger der `ln(x) - 2` er null, med uttrykket i en nevner.
        (
            "Integral(1/(1 + 10^10 (ln(x) - 2)^2) + abs(x)/10^6; x, 1, 1000)",
            // Halene gjør at det ikke finnes en kort formel; regnet uavhengig med substitusjon.
            0.500_231_641_396,
        ),
    ] {
        assert!(run(input).is_ok(), "{input}: {}", shown(input));
        close(input, expected);
    }
}

/// Integralet finnes, men avrundingen i `atan(x) - 1` er for stor for feilkravet. Meldingen
/// skal ikke påstå at det divergerer.
#[test]
fn a_narrow_peak_with_cancellation_is_refused_as_imprecise() {
    refused_with(
        &["Integral(e^(-10^12 (atan(x) - 1)^2 - 1); x, -900, 1000)"],
        "cas.integralImprecise",
    );
}

/// Integrerbare singulariteter inne i intervallet som kvadraturen ikke klarer, divergerer ikke.
#[test]
fn integrable_singularities_are_not_called_divergent() {
    // Med kjent nullpunkt deles integralet ved abs og regnes eksakt (G3).
    exact(&[("Integral(1/sqrt(abs(x - sqrt(2))); x, 0, 3)", "2*2^(1/4) + 2*sqrt(3 - sqrt(2))")]);
    refused_with(&["Integral(1/sqrt(abs(e^x - x - 2)); x, 0, 3)"], "cas.integralImprecise");
}

#[test]
fn real_divergence_is_still_called_divergent() {
    for input in [
        "Integral(1/abs(x - sqrt(2)); x, 0, 3)",
        "Integral(1/(x - sqrt(2))^2; x, 0, 3)",
        "Integral(1/abs(sin(x) - x/2); x, 1, 3)",
        "Integral(1/abs(cos(x) - x)^(3/2); x, 0, 3)",
        "Integral(1/abs(e^x - x - 2); x, 0, 3)",
        "Integral(1/x; x, 0, 1)",
    ] {
        assert_eq!(run(input), Err(CasError::DivergentIntegral), "{input}");
    }
}
