//! Periodiske løsninger: generell form, k-begrensning og intervall.
use skolecas_cas::{Mode, eval_command, simplify};
use skolecas_expr::{Expr, parse};

fn shown(text: &str) -> String {
    let e = match text.split_once('(') {
        Some((head, rest)) if rest.contains(":=") && skolecas_cas::is_command(head) => {
            let inner = rest.strip_suffix(')').unwrap();
            Expr::call(head, vec![parse(inner).unwrap()])
        }
        _ => parse(text).unwrap(),
    };
    match e {
        Expr::Call { name, args } => eval_command(&name, &args, Mode::Exact),
        other => simplify(&other),
    }
    .map(|e| skolecas_cas::display_text(&e))
    .unwrap_or_else(|e| format!("FEIL: {e}"))
}

#[test]
fn tangent_with_sine_is_a_polynomial_in_them() {
    assert_eq!(
        shown("Løs(2 sin(x) = tan(x))"),
        "x = -π/3 + k·2π ∨ x = k·π ∨ x = π/3 + k·2π (k ∈ ℤ)"
    );
    assert_eq!(shown("Løs(2 sin(x) = tan(x), 0 <= x <= 6)"), "{x = 0, x = π/3, x = π, x = 5*π/3}");
}

#[test]
fn an_exact_interval_solution_does_not_include_undefined_points() {
    // `tan x = 0` har ikke `π/2` som løsning, og `cos x ≠ 0` holder ikke noen løsninger ute.
    assert_eq!(shown("Løs(tan(x) = 0, 0 <= x <= 7)"), "{x = 0, x = π, x = 2*π}");
    assert_eq!(shown("Løs(sin(x) = 1/2, 0 <= x <= 2π)"), "{x = π/6, x = 5*π/6}");
}

#[test]
fn restrictions_on_k_come_from_bounds_and_excluded_values() {
    assert_eq!(shown("Løs(sin(x)/x = 0)"), "x = k·π (k ∈ ℤ, k ≠ 0)");
    // Nevneren i antideriverten er ikke et unntak: `∫₀⁶ (sin(0·x) + 2) dx = 12`.
    assert_eq!(shown("Løs(Integral(sin(m x) + 2; x, 0, 6) = 12; m)"), "m = k·π/3 (k ∈ ℤ)");
    assert_eq!(shown("Løs(sin(x) = 0, x >= 0)"), "x = k·π (k ∈ ℤ, k ≥ 0)");
    // cos x = 1/2 har to familier; hver får sin egen grense.
    assert_eq!(
        shown("Løs({cos(x) = 1/2, x <= 1}; x)"),
        "x = -π/3 + k·2π når k ≤ 0 ∨ x = π/3 + k·2π når k ≤ -1 (k ∈ ℤ)"
    );
}

#[test]
fn extrema_have_a_general_form_and_terraces_do_not() {
    assert_eq!(
        shown("Ekstremalpunkt(2cos(x) + 1)"),
        "Toppunkt = (k·2π, 3) ∨ Bunnpunkt = (π + k·2π, -1) (k ∈ ℤ)"
    );
    assert_eq!(shown("Toppunkt(sin(x))"), "(π/2 + k·2π, 1) (k ∈ ℤ)");
    assert_eq!(
        shown("Terrassepunkt(sin(x))"),
        "FEIL: Det finnes uendelig mange punkter. Legg definisjonsmengden på funksjonen: f(x) := …, 0 <= x <= 5"
    );
}
