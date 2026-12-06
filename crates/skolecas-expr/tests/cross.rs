//! `×` er alltid vektorproduktet: aldri gange, og uten tallverdi.

use skolecas_expr::{BinaryOp, EmptyEnv, EvalError, Expr, eval_f64, parse, to_latex, to_text};

fn op(text: &str) -> BinaryOp {
    match parse(text).unwrap() {
        Expr::Binary { op, .. } => op,
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn cross_is_always_the_cross_product() {
    assert_eq!(op("a × b"), BinaryOp::Cross);
    assert_eq!(op("(1, 2, 3) × (4, 0, -1)"), BinaryOp::Cross);
    assert_eq!(op("2 × x"), BinaryOp::Cross);
    assert_eq!(op("a · b"), BinaryOp::Mul);
    assert_eq!(eval_f64(&parse("2 × 3").unwrap(), &EmptyEnv), Err(EvalError::Cross));
}

#[test]
fn cross_survives_the_text_round_trip() {
    let e = parse("a × (b + c)").unwrap();
    assert_eq!(parse(&to_text(&e)).unwrap(), e);
    assert!(to_latex(&e).contains(r"\times"));
}
