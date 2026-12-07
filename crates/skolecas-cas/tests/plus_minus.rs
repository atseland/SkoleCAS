//! `x = ±r`: to løsninger som er hverandres negasjon under de samme betingelsene vises samlet, og
//! en kvotient av røtter vises som én rot når det er en ekvivalens.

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

#[test]
fn opposite_solutions_with_equal_conditions_are_merged() {
    assert_eq!(text("Løs(x^2 = a; x)"), "{x = ±sqrt(a) når a ≥ 0}");
    assert_eq!(text("Løs(a x^2 = b; x)"), "{x = ±sqrt(b/a) når b/a ≥ 0 og a ≠ 0}");
    assert_eq!(text("Løs(abs(x) = a; x)"), "{x = ±a når a ≥ 0}");
    assert_eq!(
        display_latex(&answer("Løs(x^2 = a; x)")),
        r"\left\{x = \pm \sqrt{a} \text{ når } a \geq 0\right\}"
    );
}

#[test]
fn a_quotient_of_roots_is_one_root_when_the_denominator_is_a_positive_constant() {
    assert_eq!(text("Løs(A = π r^2; r)"), "{r = ±sqrt(A/π) når A ≥ 0}");
    assert_eq!(text("Løs(A = π r^2, r > 0; r)"), "{r = sqrt(A/π) når A > 0}");
    assert_eq!(
        display_latex(&answer("Løs(A = π r^2; r)")),
        r"\left\{r = \pm \sqrt{\frac{A}{\pi}} \text{ når } A \geq 0\right\}"
    );
}

#[test]
fn numbers_and_unconditioned_answers_are_not_merged() {
    assert_eq!(text("Løs(x^2 = 4; x)"), "{x = -2, x = 2}");
    assert_eq!(text("Løs(x^2 = 2; x)"), "{x = -sqrt(2), x = sqrt(2)}");
    assert_eq!(text("Løs(x^2 = a^2; x)"), "{x = a, x = -a}");
}

#[test]
fn different_conditions_or_non_opposites_stay_apart() {
    let t = text("Løs((x - a)(x - b) = 0; x)");
    assert!(!t.contains('±'), "{t}");
    let t = text("Løs(x (x^2 - a) = 0; x)");
    assert!(t.contains("x = 0"), "{t}");
}

#[test]
fn a_sum_is_not_merged() {
    let t = text("Løs((x - 1)^2 = a; x)");
    assert!(!t.contains("±("), "{t}");
}
