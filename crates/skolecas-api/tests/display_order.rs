//! Svar viser symboler i den rekkefølgen eleven skrev dem i raden (bare visning).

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
fn factors_follow_the_students_order() {
    assert_eq!(run("Løs(p V = n R T; T)"), "{T = p*V/(n*R) når n ≠ 0 og R ≠ 0}");
    assert_eq!(run("Løs(E = m c^2; m)"), "{m = E/c^2 når c ≠ 0}");
}

#[test]
fn constants_stay_first() {
    let out = run("Løs(A = π r^2; r)");
    assert!(out.contains("π") && !out.contains("r*π"), "{out}");
}

#[test]
fn terms_follow_the_students_order() {
    assert_eq!(run("Utvid((b + a)^2)"), "b^2 + 2*b*a + a^2");
    assert_eq!(run("Utvid((a + b)^2)"), "a^2 + 2*a*b + b^2");
}

#[test]
fn polynomial_in_one_variable_keeps_descending_degree() {
    assert_eq!(run("Utvid((x + 1)^2)"), "x^2 + 2*x + 1");
    assert_eq!(run("Utvid((z - 1)(z + 2))"), "z^2 + z - 2");
}
