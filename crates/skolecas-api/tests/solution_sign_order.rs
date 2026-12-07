//! Løsninger som bare skiller seg i fortegn: minus-løsningen kommer først.

use skolecas_api::{CasMode, CasResult, Session};

fn run(input: &str) -> String {
    let mut s = Session::new();
    match s.cas_eval(1, input, CasMode::Exact) {
        CasResult::Ok { row } => match (row.output, row.error) {
            (Some(o), _) => o.text,
            (None, error) => format!("FEIL {}", error.map(|e| e.message).unwrap_or_default()),
        },
        CasResult::Error { error, .. } => format!("FEIL {}", error.message),
    }
}

#[test]
fn minus_solution_comes_first() {
    assert_eq!(run("Løs(abs(x) = a; x)"), "{x = -a når a ≥ 0, x = a når a ≥ 0}");
    assert_eq!(run("Løs(x^2 = a; x)"), "{x = -sqrt(a) når a ≥ 0, x = sqrt(a) når a ≥ 0}");
    assert_eq!(run("Løs(A = π r^2; r)"), "{r = -sqrt(A/π) når A ≥ 0, r = sqrt(A/π) når A ≥ 0}");
    assert_eq!(run("Løs(x^2 = a^2; x)"), "{x = -a, x = a}");
}

#[test]
fn numeric_answers_stay_ascending() {
    assert_eq!(run("Løs(x^2 = 4; x)"), "{x = -2, x = 2}");
    assert_eq!(run("Løs(x^2 = 2; x)"), "{x = -sqrt(2), x = sqrt(2)}");
}

#[test]
fn element_one_of_abs_is_the_minus_solution() {
    let mut s = Session::new();
    s.cas_eval(1, "Løs(abs(x) = a; x)", CasMode::Exact);
    let CasResult::Ok { row } = s.cas_eval(2, "Element($1, 1)", CasMode::Exact) else {
        panic!("feil")
    };
    let text = row.output.map(|o| o.text).unwrap_or_default();
    assert!(text.contains("-a") && !text.contains("= a"), "{text}");
}
