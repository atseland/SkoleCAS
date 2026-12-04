//! Kjente numeriske rester etter kodegjennomgangen 3. desember 2026 (docs/review/2026-12-03,
//! STATUS.md «Kjente rester», CAS-3 og CAS-6).

use skolecas_cas::{CasError, Mode, eval_command};
use skolecas_expr::{EmptyEnv, Expr, eval_f64, parse, to_text};

fn run(input: &str) -> Result<String, CasError> {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &args, Mode::Exact).map(|e| to_text(&e))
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
        ("Ekstremalpunkt(abs(x - 1)^(1/6), -5, 5)", "{(1, 0)}"),
        // Den deriverte skrives ut som `e^(2x)/6 - e^x/3`, som er ren avrundingsstøy ved spissen.
        ("Ekstremalpunkt(abs(e^x - 2)^(1/6), -5, 5)", "{(ln(2), 0)}"),
        ("Ekstremalpunkt(abs(e^x - 2), -5, 5)", "{(ln(2), 0)}"),
        ("Ekstremalpunkt(sqrt(abs(e^x - 2)), -5, 5)", "{(ln(2), 0)}"),
        // Så bratt at avstanden til spissverdien ennå er stor helt inntil.
        ("Ekstremalpunkt(abs(x - 1)^(1/20))", "{(1, 0)}"),
        ("Ekstremalpunkt(abs(x - 1)^(1/40), 0, 3)", "{(1, 0)}"),
    ]);
}

/// Der spissen bare finnes numerisk, er verdien der likevel kjent: argumentet er null.
#[test]
fn a_numeric_cusp_has_the_exact_value_in_the_cusp() {
    exact(&[
        ("Ekstremalpunkt(abs(cos(x))^(1/6), 1, 2)", "{(1.57079632679, 0)}"),
        ("Ekstremalpunkt(abs(e^x - x - 2)^(1/6), 0, 3)", "{(1.14619322062, 0)}"),
    ]);
}

#[test]
fn jumps_are_still_not_extrema() {
    exact(&[
        ("Ekstremalpunkt(x^2 + abs(x - 1)/(x - 1), 0.5, 2)", "{}"),
        ("Ekstremalpunkt(abs(x - 1)^(1/6) + 3, -5, 5)", "{(1, 3)}"),
    ]);
}

// Hull og små verdier.

#[test]
fn holes_in_tiny_functions_are_not_roots() {
    no_answer(&[
        "Nullpunkt((x - sqrt(2))/(10^12 (x^2 - 2)), 0, 3)",
        "Nullpunkt((x - sqrt(2))/(10^13 (x^2 - 2)), 0, 3)",
        "NLøs((x - sqrt(2))/(10^13 (x^2 - 2)) = 0, x, 0, 3)",
        "NLøs((x - sqrt(2))/(10^13 (x^2 - 2)) = 0)",
        "NLøs((x - sqrt(2))^2/(x^2 - 2) = 0, x, 0, 3)",
        "NLøs((x - 1)^2/(x - 1) = 0, x, 0, 3)",
        "NLøs((x - pi)^2/sin(x) = 0, x, 1, 5)",
        "NLøs((x - 1)^3/(x - 1)^2 = 0, x, 0, 3)",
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
        ("NLøs((x - 10^(-11))/x = 0, x, -1, 1)", "{x = 0.00000000001}"),
        ("NLøs((x - 1)/(x - 1.001) = 0, x, 0, 3)", "{x = 1}"),
        ("Nullpunkt(sqrt(x - 1)/10^13, 0, 3)", "{x = 1}"),
        ("Nullpunkt((x - sqrt(2))*e^(-30), 0, 3)", "{x = 1.41421356237}"),
        ("Nullpunkt((x - 0.3)^2*e^(-40), -1, 1)", "{x = 0.3}"),
        ("Nullpunkt(sqrt(x) - x, -1, 2)", "{x = 0, x = 1}"),
    ]);
}

// CAS-3.

/// Overløp etter to tierpotenser: da finnes det ikke nok prøver til å si at noe vokser.
#[test]
fn cas3_overflow_is_not_divergence() {
    for input in ["Grense((1 + 1/x)^(x^2)/e^x, x, inf)", "Grense((1 + 2/x)^(x^2)/e^(2x), x, inf)"] {
        let got = run(input);
        assert!(got.is_err(), "{input}: {got:?}");
    }
    exact(&[("Grense(ln(x), x, 0)", "-∞"), ("Grense((1 + 1/x)^x, x, inf)", "2.71828")]);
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
            format!("Integral(e^(-10^6 {c}^2) + 1/(1 + x^2), x, -900, 1000)"),
            peak + 1000f64.atan() + 900f64.atan(),
        ),
        (
            format!("Integral(e^(-10^6 {c}^2) + e^(-x^2), x, -900, 1000)"),
            peak + std::f64::consts::PI.sqrt(),
        ),
        (format!("Integral(e^(-10^6 {c}^2) + x/10, x, -900, 1000)"), peak + 9500.0),
        (format!("Integral(e^(-10^8 {c}^2) + sin(x), x, 0, 1000)"), narrow + 1.0 - 1000f64.cos()),
        (format!("Integral(e^(-10^8 {c}^2) + floor(x), x, 0, 10)"), narrow + 45.0),
        (format!("Integral(e^(-10^8 {c}^2) + abs(x), x, -900, 1000)"), narrow + 905000.0),
        (
            format!("Integral(e^(-10^6 {c}^2 + sin(x)/10^9) + 1, x, -900, 1000)"),
            peak * (1.0 + 7.123456f64.sin() / 1e9) + 1900.0,
        ),
    ] {
        assert!(run(&input).is_ok(), "{input}: {}", shown(&input));
        close(&input, expected);
    }
}

// Begrensninger som står i LIMITATIONS.md.

/// Verdier under `10^-12` i en lukket kant, og dumper som går ned til flyttallsstøyen, kan ikke
/// skilles fra avrunding og meldes fortsatt som nullpunkter.
#[test]
fn offsets_below_rounding_noise_are_still_reported_as_roots() {
    exact(&[
        ("NLøs(sqrt(x - 1) + 10^(-13) = 0, x, 0, 3)", "{x = 1}"),
        ("Nullpunkt((x - 0.3)^2 + 10^(-18), -1, 1)", "{x = 0.3}"),
    ]);
}

// Andre ekstremalpunkter tett ved en knekk.

#[test]
fn a_minimum_close_beside_a_kink_is_not_replaced_by_the_kink() {
    exact(&[
        (
            "Ekstremalpunkt((x - 1 - 10^(-4))^2 + abs(x - 1)/10^5, 0, 3)",
            "{(1.000095, 0.000000000975)}",
        ),
        (
            "Ekstremalpunkt((x - 1 - 10^(-5))^2 + abs(x - 1)/10^6, 0, 3)",
            "{(1.0000095, 0.00000000000975)}",
        ),
        // Flate knekkpunkter har støy tett ved, og den skal fortsatt forkastes.
        ("Ekstremalpunkt(abs(e^x - 2)^3, -5, 5)", "{(ln(2), 0)}"),
        ("Ekstremalpunkt(abs(ln(x) - 1)^3, 1, 5)", "{(e, 0)}"),
    ]);
}

// Dokumenterte begrensninger (LIMITATIONS.md). Testene låser oppførselen, også der den er gal.

#[test]
fn an_extremum_inside_the_kink_margin_is_reported_in_the_kink() {
    exact(&[(
        "Ekstremalpunkt((x - 1 - 10^(-7))^2 + abs(x - 1)/10^8, 0, 3)",
        "{(1, 1/100000000000000)}",
    )]);
}

#[test]
fn a_very_flat_cusp_is_taken_for_a_jump() {
    exact(&[("Ekstremalpunkt(abs(x - 1)^(1/200), -5, 5)", "{}")]);
}

#[test]
fn a_real_root_beside_a_pole_is_taken_for_the_hole() {
    // Roten er `1 + e^(-28)`, omtrent `7·10^-13` fra kanten.
    no_answer(&["NLøs(ln(x - 1) + 28 = 0, x, 0, 3)"]);
}

#[test]
fn a_narrow_peak_away_from_every_hint_can_still_be_missed() {
    // Sann verdi er omtrent 0.5012621.
    exact(&[("Integral(e^(-10^8 ln(x/7.123456)^2) + abs(x)/10^6, x, 1, 1000)", "0.4999995")]);
}

#[test]
fn a_narrow_peak_with_cancellation_is_refused_as_divergent() {
    assert_eq!(
        run("Integral(e^(-10^12 (atan(x) - 1)^2 - 1), x, -900, 1000)"),
        Err(CasError::DivergentIntegral)
    );
}
