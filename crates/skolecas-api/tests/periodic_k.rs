//! Periodiske løsninger med grenser på `k`, og trigonometriske likninger og ulikheter på intervall.
//! Svarene slik brukeren ser dem i en CAS-rad.

use serde_json::to_value;
use skolecas_api::{CasMode, CasResult, Session};

/// Radene kjørt i rekkefølge i én økt; svaret på den siste som tekst, eller feilkoden.
fn run(rows: &[&str]) -> String {
    let mut session = Session::new();
    let mut last = String::new();
    for (i, text) in rows.iter().enumerate() {
        let CasResult::Ok { row } = session.cas_eval(i + 1, text, CasMode::Exact) else {
            panic!("{text}: kunne ikke leses")
        };
        let row = to_value(row).unwrap();
        last = match row["error"]["code"].as_str() {
            Some(code) => format!("ERR {code}"),
            None => row["output"]["text"].as_str().unwrap_or("").to_owned(),
        };
    }
    last
}

#[test]
fn trigonometric_equations_on_an_interval_are_exact() {
    // `tan` er ikke definert der `cos x = 0`; løsningene settes inn i intervallet.
    assert_eq!(
        run(&["Løs(2 sin(x) = tan(x), 0 <= x <= 6)"]),
        "x = 0 ∨ x = π/3 ∨ x = π ∨ x = 5*π/3"
    );
    assert_eq!(run(&["Løs(sin(x) = 1/2, 0 <= x <= 2π)"]), "x = π/6 ∨ x = 5*π/6");
}

#[test]
fn a_system_with_bounds_on_t_is_solved_on_the_interval_with_decimals_from_decimal_data() {
    assert_eq!(
        run(&["Løs({63000 + 37000 sin(0.24t - 3) > 90000, t >= 0, t <= 24}; t)"]),
        "{15.90802743 < t and t < 22.18194196}"
    );
    // Uten desimaltall i oppgaven er svaret eksakt.
    assert_eq!(run(&["Løs({sin(x) > 1/2, x >= 0, x <= 2π}; x)"]), "{π/6 < x and x < 5*π/6}");
}

#[test]
fn decimal_bounds_of_a_search_interval_make_the_answer_decimal() {
    // Brukerens valg 2026-12-07: grensene teller som desimaldata.
    assert_eq!(
        run(&[
            "v(t) := -6 sin(360t - pi/2) + 54",
            "Løs(Integral(v(s); s, 0, t)/t = 54, 0.001 <= t <= 0.01; t)"
        ]),
        "t = 0.00872664626"
    );
    assert_eq!(run(&["Løs(sin(t) = 0, 3.1 <= t <= 6.6; t)"]), "t = 3.141592654 ∨ t = 6.283185307");
    assert_eq!(run(&["Løs(sin(t) = 0, 0 <= t <= 0.01; t)"]), "t = 0");
    // Heltallsgrenser gir eksakt svar.
    assert_eq!(run(&["Løs(sin(t) = 0, 1 <= t <= 7; t)"]), "t = π ∨ t = 2*π");
}

#[test]
fn a_family_excludes_the_value_the_equation_is_undefined_in() {
    // `m = 0` gir en nevner null i den antideriverte, men er en løsning: integralet av
    // `sin(0·x) + 2` er 12.
    assert_eq!(run(&["Løs(Integral(sin(m x) + 2; x, 0, 6) = 12; m)"]), "m = k·π/3 (k ∈ ℤ)");
    assert_eq!(run(&["Integral(sin(0 x); x, 0, 1)"]), "0");
    assert_eq!(run(&["Løs(sin(x)/x = 0)"]), "x = k·π (k ∈ ℤ, k ≠ 0)");
}

#[test]
fn a_one_sided_bound_limits_k_in_the_general_solution() {
    assert_eq!(run(&["Løs(sin(x) = 0, x >= 0)"]), "x = k·π (k ∈ ℤ, k ≥ 0)");
    assert_eq!(run(&["Løs({sin(x) = 0, x > 0}; x)"]), "x = k·π (k ∈ ℤ, k ≥ 1)");
    // Grensen langt fra null: `kπ ≥ 1000` gir `k ≥ 319`.
    assert_eq!(run(&["Løs({sin(x) = 0, x >= 1000}; x)"]), "x = k·π (k ∈ ℤ, k ≥ 319)");
    assert_eq!(run(&["f(x) := sin(x), x >= 0", "Løs(f(x) = 0)"]), "x = k·π (k ∈ ℤ, k ≥ 0)");
}

#[test]
fn zeros_and_extrema_of_a_periodic_function_have_a_general_form() {
    assert_eq!(run(&["Nullpunkt(sin(x))"]), "x = k·π (k ∈ ℤ)");
    assert_eq!(
        run(&["Ekstremalpunkt(sin(x))"]),
        "Toppunkt = (π/2 + k·2π, 1) ∨ Bunnpunkt = (3*π/2 + k·2π, -1) (k ∈ ℤ)"
    );
    assert_eq!(run(&["Toppunkt(sin(x))"]), "(π/2 + k·2π, 1) (k ∈ ℤ)");
    assert_eq!(run(&["Bunnpunkt(sin(x))"]), "(3*π/2 + k·2π, -1) (k ∈ ℤ)");
    // Med en halvåpen definisjonsmengde: grense på `k`.
    assert_eq!(run(&["f(x) := sin(x), x >= 0", "Nullpunkt(f)"]), "x = k·π (k ∈ ℤ, k ≥ 0)");
    assert_eq!(run(&["f(x) := sin(x), x >= 0", "Toppunkt(f)"]), "(π/2 + k·2π, 1) (k ∈ ℤ, k ≥ 0)");
}
