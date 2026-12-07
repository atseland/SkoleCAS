//! Svar med flere tilfeller: visning som klamme (F1), «alle verdier» (F3) og casedrøfting av én
//! likning med parameter (F4).

use skolecas_cas::{Mode, display_latex, display_text, eval_command};
use skolecas_expr::{Expr, parse};

fn answer(input: &str) -> Expr {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &args, Mode::Exact)
        .unwrap_or_else(|e| panic!("{input}: {}", e.message().code))
}

fn text(input: &str) -> String {
    display_text(&answer(input))
}

fn latex(input: &str) -> String {
    display_latex(&answer(input))
}

#[test]
fn several_cases_are_shown_as_a_brace_with_one_row_each() {
    assert_eq!(
        latex("Løs(a x + y = 2, x - y = 0; x, y)"),
        r"\begin{cases} \left\{x = \frac{2}{a + 1}, y = \frac{2}{a + 1}\right\} & \text{når } a \neq -1 \\ \left\{\right\} & \text{når } a = -1 \end{cases}"
    );
    // Teksten har fortsatt én linje.
    assert_eq!(
        text("Løs(a x + y = 2, x - y = 0; x, y)"),
        "{{x = 2/(a + 1), y = 2/(a + 1)} når a ≠ -1, {} når a = -1}"
    );
}

#[test]
fn one_case_alone_and_same_conditions_are_not_a_brace() {
    assert_eq!(latex("Løs(x/a = 1; x)"), r"\left\{x = a \text{ når } a \neq 0\right\}");
    // To løsninger under samme betingelse er ikke to tilfeller.
    assert!(!latex("Løs(x^2 = a; x)").contains("cases"));
    // En løsning uten betingelse blant tilfeller er en union, ikke en klamme.
    assert!(!latex("Løs(x (x^2 - a) = 0; x)").contains("cases"));
}

#[test]
fn every_unknown_free_is_shown_as_all_values() {
    assert_eq!(
        text("Løs(a x + a y = 0, a x = 0; x, y)"),
        "{{x = 0, y = 0} når a ≠ 0, x, y ∈ ℝ når a = 0}"
    );
    assert!(
        latex("Løs(a x + a y = 0, a x = 0; x, y)")
            .contains(r"x, y \in \mathbb{R} & \text{når } a = 0")
    );
    // Uten betingelse.
    assert_eq!(text("Løs(x + y = x + y; x, y)"), "{x, y ∈ ℝ}");
    // Én ukjent vises på samme måte.
    assert_eq!(text("Løs(x = x)"), "{x ∈ ℝ}");
    assert_eq!(text("Løs(x^2 + 1 > 0)"), "{x ∈ ℝ}");
}

#[test]
fn one_equation_with_a_parameter_gets_the_cases_of_a_system() {
    assert_eq!(text("Løs(a x = 1; x)"), "{x = 1/a når a ≠ 0, {} når a = 0}");
    assert_eq!(text("Løs(a x = a; x)"), "{x = 1 når a ≠ 0, x ∈ ℝ når a = 0}");
    // Uten nullpunkt i koeffisienten er det ingen tilfeller.
    assert_eq!(text("Løs(x + a = 3; x)"), "{x = 3 - a}");
}

#[test]
fn equations_with_conditions_on_the_unknown_keep_the_old_answer() {
    assert_eq!(text("Løs(a/x = a; x)"), "{x = 1 når a ≠ 0}");
    assert_eq!(text("Løs(1/x = a; x)"), "{x = 1/a når a ≠ 0}");
}

#[test]
fn a_union_is_not_mixed_with_cases() {
    assert_eq!(text("Løs(a x = 1 ∨ x = 3; x)"), "{x = 1/a når a ≠ 0, x = 3}");
}

#[test]
fn full_cases_for_one_equation_need_exactly_one_parameter() {
    // Med to eller flere parametre gis det generelle svaret med betingelser, som før.
    assert_eq!(text("Løs(a x + b = 0; x)"), "{x = -b/a når a ≠ 0}");
    assert_eq!(text("Løs(p V = n R T; T)"), "{T = V*p/(R*n) når R ≠ 0 og n ≠ 0}");
    assert_eq!(text("Løs(y = a x + b; x)"), "{x = (y - b)/a når a ≠ 0}");
    // Et likningssett drøftes fullt, også med flere parametre.
    assert_eq!(
        text("Løs(a x + b y = 1, x + y = 2; x, y)"),
        "{{x = (1 - 2*b)/(a - b), y = (2*a - 1)/(a - b)} når a ≠ b, x = 2 - y når a = 1/2 og b = 1/2, {} når a = b og b ≠ 1/2}"
    );
}
