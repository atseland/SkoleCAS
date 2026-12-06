//! `×` er kryssprodukt mellom to uttrykk og vanlig gange mot et tall.

use skolecas_expr::{BinaryOp, EmptyEnv, Expr, eval_f64, parse, to_latex, to_text};

fn op(text: &str) -> BinaryOp {
    match parse(text).unwrap() {
        Expr::Binary { op, .. } => op,
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn cross_is_kept_between_expressions_and_is_multiplication_next_to_a_number() {
    assert_eq!(op("a × b"), BinaryOp::Cross);
    assert_eq!(op("(1, 2, 3) × (4, 0, -1)"), BinaryOp::Cross);
    assert_eq!(op("2 × x"), BinaryOp::Mul);
    assert_eq!(op("x × 2"), BinaryOp::Mul);
    assert_eq!(op("a · b"), BinaryOp::Mul);
    assert_eq!(eval_f64(&parse("2 × 3").unwrap(), &EmptyEnv), Ok(6.0));
}

#[test]
fn cross_survives_the_text_round_trip() {
    let e = parse("a × (b + c)").unwrap();
    assert_eq!(parse(&to_text(&e)).unwrap(), e);
    assert!(to_latex(&e).contains(r"\times"));
}
