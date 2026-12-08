//! Hver løsning står for seg (ingen `±`), og produkter og kvotienter av røtter vises som én rot
//! når det er en ekvivalens.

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

/// Visning av et uttrykk som er skrevet rett inn (løsninger bygd for hånd).
fn shown(input: &str) -> String {
    display_text(&parse(input).unwrap_or_else(|e| panic!("{input}: {e}")))
}

#[test]
fn opposite_solutions_are_listed_separately() {
    assert_eq!(text("Løs(x^2 = a; x)"), "{x = -sqrt(a) når a ≥ 0, x = sqrt(a) når a ≥ 0}");
    assert!(!text("Løs(abs(x) = a; x)").contains('±'));
    assert_eq!(
        display_latex(&answer("Løs(A = π r^2; r)")),
        r"\left\{r = {-\sqrt{\frac{A}{\pi}}} \text{ når } A \geq 0, r = \sqrt{\frac{A}{\pi}} \text{ når } A \geq 0\right\}"
    );
}

#[test]
fn a_quotient_of_roots_is_one_root() {
    assert_eq!(text("Løs(A = π r^2; r)"), "{r = -sqrt(A/π) når A ≥ 0, r = sqrt(A/π) når A ≥ 0}");
    assert_eq!(text("Løs(A = π r^2, r > 0; r)"), "{r = sqrt(A/π) når A > 0}");
}

#[test]
fn a_product_of_roots_is_one_root_under_the_stated_conditions() {
    let t = text("Løs(E = 1/2 m v^2; v)");
    assert!(t.contains("v = -sqrt(2*E/m) når E/m ≥ 0"), "{t}");
    assert!(t.contains("v = sqrt(2*E/m) når E/m ≥ 0"), "{t}");
    assert!(!t.contains("sqrt(2)*"), "{t}");
}

#[test]
fn rational_factors_outside_the_root_stay_outside() {
    assert_eq!(
        text("Løs(x^2 = 2 a/3; x)"),
        "{x = -sqrt(6*a)/3 når a ≥ 0, x = sqrt(6*a)/3 når a ≥ 0}"
    );
    assert_eq!(shown("Når(x = 2*sqrt(3), a >= 0)"), "x = 2*sqrt(3) når a ≥ 0");
}

#[test]
fn constant_roots_join_without_conditions() {
    assert_eq!(shown("Når(x = sqrt(2)*sqrt(3), a >= 0)"), "x = sqrt(6) når a ≥ 0");
}

#[test]
fn undecidable_validity_stays_as_it_is() {
    assert_eq!(shown("Når(x = sqrt(a)*sqrt(b), a >= 0)"), "x = sqrt(a)*sqrt(b) når a ≥ 0");
    assert_eq!(
        shown("Når(x = sqrt(a)/sqrt(b), a >= 0, b >= 0)"),
        "x = sqrt(a)/sqrt(b) når a ≥ 0 og b ≥ 0"
    );
}

#[test]
fn numbers_and_unconditioned_answers_are_unchanged() {
    assert_eq!(text("Løs(x^2 = 4; x)"), "x = -2 ∨ x = 2");
    assert_eq!(text("Løs(x^2 = 2; x)"), "x = -sqrt(2) ∨ x = sqrt(2)");
    assert_eq!(text("Løs(x^2 = a^2; x)"), "x = -a ∨ x = a");
}

#[test]
fn solutions_are_written_with_or_not_as_a_set() {
    let two = answer("Løs(x^2 = 2; x)");
    assert_eq!(display_latex(&two), r"x = {-\sqrt{2}} \lor x = \sqrt{2}");
    let system = answer("Løs({x + y = 0, x^2 = 1}; x, y)");
    assert_eq!(display_text(&system), "(x = -1, y = 1) ∨ (x = 1, y = -1)");
    assert_eq!(display_latex(&system), r"(x = {-1}, y = 1) \lor (x = 1, y = {-1})");
    // Tomt svar og tallmengder står som mengder; verdien er en liste uansett.
    assert_eq!(display_text(&parse("{}").unwrap()), "{}");
    assert_eq!(display_text(&parse("{1, 2}").unwrap()), "{1, 2}");
    assert!(matches!(two, Expr::List(_)));
    // En liste med likninger for ulike navn er ikke alternativer.
    let list = display_text(&parse("{x = 1, y = 2}").unwrap());
    assert!(!list.contains('∨'), "{list}");
}
