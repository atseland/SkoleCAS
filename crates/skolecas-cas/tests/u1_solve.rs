//! U1 for `Løs` og `NLøs`: de ukjente står etter semikolon, og søkeområdet er en betingelse i
//! settet. Formene med variabel eller intervall som kommaledd er feil med en melding.

use skolecas_cas::{CasError, Mode, eval_command};
use skolecas_expr::{Expr, parse, to_text};

fn run(input: &str) -> Result<String, CasError> {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &args, Mode::Exact).map(|e| to_text(&e))
}

fn shown(input: &str) -> String {
    run(input).unwrap_or_else(|e| format!("FEIL: {}", e.message().code))
}

#[test]
fn unknowns_come_after_the_semicolon() {
    assert_eq!(shown("Løs(x^2 = 4; x)"), "{x = -2, x = 2}");
    assert_eq!(shown("Løs(x + y = 2, x - y = 0; x, y)"), "{{x = 1, y = 1}}");
    assert_eq!(shown("Løs(x + y = 2, x - y = 0)"), "{{x = 1, y = 1}}");
}

#[test]
fn a_search_range_is_a_condition_in_the_set() {
    assert_eq!(shown("Løs(cos(x) = 1/2, 0 <= x <= 2pi)"), "{x = π/3, x = 5*π/3}");
    assert_eq!(shown("Løs(cos(x) = 1/2, x > 0, x < pi; x)"), "{x = π/3}");
}

#[test]
fn the_old_forms_are_errors_with_a_message() {
    assert_eq!(shown("Løs(x^2 = 4, x)"), "FEIL: cas.solveUnknowns");
    assert_eq!(shown("Løs(cos(x) = 1/2, x, 0, 2pi)"), "FEIL: cas.solveUnknowns");
    assert_eq!(shown("Løs(cos(x) = 1/2, 0, 2pi)"), "FEIL: cas.solveInterval");
    assert_eq!(shown("NLøs(sin(x) = 0.5, x, 6, 12)"), "FEIL: cas.solveUnknowns");
}

#[test]
fn nsolve_takes_its_range_as_a_condition() {
    let found = shown("NLøs(sin(x) = 0.5, 6 <= x <= 12)");
    assert!(found.contains("x = 6.8067"), "{found}");
    let found = shown("NLøs({x^3 - x = 0.2, x >= 0.5, x <= 2})");
    assert!(!found.starts_with("FEIL"), "{found}");
    assert_eq!(shown("NLøs(sin(x) = 0.5, x >= 6)"), "FEIL: cas.numericRange");
}

#[test]
fn a_range_is_a_condition_even_when_it_is_empty_or_everything() {
    assert_eq!(shown("Løs(sin(x) = 1/2, 6 <= x <= 0; x)"), "{}");
    assert_eq!(shown("Løs(x = x, 0 <= x <= 1; x)"), "{0 <= x and x <= 1}");
    assert_eq!(shown("KLøs(x^2 = 1, 0 <= x <= 1; x)"), "{x = 1}");
}
