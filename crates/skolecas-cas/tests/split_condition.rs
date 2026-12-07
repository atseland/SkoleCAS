//! Felles betingelse tas ut av svaret og vises for seg (bare visning; verdien er uendret).

use skolecas_cas::{Mode, display_text, eval_command, split_condition};
use skolecas_expr::{Expr, parse};

fn answer(input: &str) -> Expr {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &args, Mode::Exact)
        .unwrap_or_else(|e| panic!("{input}: {}", e.message().code))
}

fn split(input: &str) -> Option<(String, String, String, String)> {
    split_condition(&answer(input)).map(|s| (s.text, s.latex, s.condition_text, s.condition_latex))
}

#[test]
fn a_condition_shared_by_all_solutions_is_taken_out_of_the_answer() {
    let (text, latex, when, when_latex) = split("Løs(E = 1/2 m v^2; v)").unwrap();
    assert!(!text.contains("når") && !latex.contains("text"), "{text} / {latex}");
    assert!(text.starts_with("{v = ") && text.contains(", v = "), "{text}");
    assert!(when.starts_with("når "), "{when}");
    assert!(when_latex.contains(r"\geq 0") && when_latex.contains(r"\neq 0"), "{when_latex}");
    // Verdien (visningen med betingelser) er uendret: betingelsen står på hver løsning.
    assert_eq!(display_text(&answer("Løs(E = 1/2 m v^2; v)")).matches("når").count(), 2);
}

#[test]
fn one_solution_with_a_condition_is_split_too() {
    let (text, _, when, _) = split("Løs(p V = n R T; T)").unwrap();
    assert!(text.starts_with("{T = ") && !text.contains("når"), "{text}");
    assert!(when.starts_with("når ") && when.contains("n ≠ 0") && when.contains("R ≠ 0"), "{when}");
}

#[test]
fn different_or_missing_conditions_are_not_split() {
    assert_eq!(split("Løs(a x + y = 2, x - y = 0; x, y)"), None);
    assert_eq!(split("Løs(x^2 = 4; x)"), None);
}
