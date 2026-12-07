//! O4: integranden forenkles (fullstendig kvadrat under rot) før integrasjon, så buelengde og
//! rotasjonsflater blir eksakte når det går.

use skolecas_cas::{CasError, Mode, eval_command};
use skolecas_expr::{Expr, parse, to_text};

fn run(input: &str) -> Result<String, CasError> {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &args, Mode::Exact).map(|e| to_text(&e))
}

fn shown(input: &str) -> String {
    run(input).unwrap_or_else(|e| format!("FEIL: {e}"))
}

#[test]
fn surface_of_revolution_is_exact() {
    let start = std::time::Instant::now();
    let text = shown(
        "Integral(2 pi (x^4/4 + 1/(8 x^2)) sqrt(1 + (Deriver(x^4/4 + 1/(8 x^2); x))^2); x, 1, 2)",
    );
    println!("tid: {:?}", start.elapsed());
    assert_eq!(text, "16911*π/1024");
}

#[test]
fn arc_length_with_perfect_square_is_exact() {
    assert_eq!(shown("Integral(sqrt(1 + (Deriver(x^3/6 + 1/(2x); x))^2); x, 1, 2)"), "17/12");
    // Fortegnet skifter i -1: abs deles ved nullpunktet.
    assert_eq!(shown("Integral(sqrt(x^2 + 2x + 1); x, -3, 0)"), "5/2");
    assert_eq!(shown("Integral(sqrt(x^2 + 2x + 1); x, 0, 1)"), "3/2");
}

#[test]
fn parabola_arc_length_is_exact() {
    assert_eq!(
        shown("Integral(sqrt(1 + (Deriver(x^2; x))^2); x, 0, 1)"),
        "ln(2 + sqrt(5))/4 + sqrt(5)/2"
    );
}

#[test]
fn no_elementary_form_stays_numeric() {
    assert_eq!(shown("Integral(sqrt(1 + x^4); x, 0, 1)"), "1.08942941322");
}

#[test]
fn indefinite_does_not_assume_a_sign() {
    // F18: svaret bruker abs og er kontinuerlig; det antar ikke x + 1 > 0.
    assert_eq!(shown("Integral(sqrt(x^2 + 2x + 1); x)"), "abs(x + 1)*(x + 1)/2");
}
