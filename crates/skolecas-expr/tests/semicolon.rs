//! Semikolon: grupper i kall (U1), delt forskrift, `Liste` og `Matrise` (docs/inntasting.md).

use skolecas_expr::{Expr, parse, to_text};

fn error_code(input: &str) -> String {
    parse(input).expect_err(input).message.code.to_string()
}

fn round_trips(input: &str) {
    let parsed = parse(input).unwrap_or_else(|e| panic!("{input}: {e:?}"));
    let again = parse(&to_text(&parsed)).unwrap_or_else(|e| panic!("{}: {e:?}", to_text(&parsed)));
    assert_eq!(parsed, again, "{input} -> {}", to_text(&parsed));
}

#[test]
fn options_come_after_a_semicolon() {
    for input in [
        "Deriver(x^2; x)",
        "Deriver(x^2; x, 2)",
        "Integral(x^2; x, 0, 1)",
        "Grense(sin(x)/x; x, 0)",
        "Grense(1/x; x, 0, -)",
        "Taylor(sin(x); x, 0, 3)",
        "Numerisk(pi; 5)",
        "Sum(k^2; k, 1, 10)",
        "sum(k^2; k, 1, 10)",
        "Produkt(k; k, 1, 5)",
        "Løs(a x + y = 2, x - y = 0; a, x, y)",
        "RegLin(0, 1, 2; 1, 3, 4)",
        "RegPoly((0, 1), (1, 3), (2, 9); 2)",
    ] {
        round_trips(input);
    }
}

#[test]
fn the_semicolon_form_is_flat_for_fixed_commands() {
    let Expr::Call { args, .. } = parse("Integral(x^2; x, 0, 1)").unwrap() else { panic!() };
    assert_eq!(args.len(), 4);
    assert_eq!(to_text(&parse("Integral(x^2; x, 0, 1)").unwrap()), "Integral(x^2; x, 0, 1)");
}

#[test]
fn a_comma_before_the_options_names_the_correct_writing() {
    let error = parse("Deriver(x^2, x)").unwrap_err();
    assert_eq!(error.message.code, "parse.optionsSemicolon");
    assert!(format!("{:?}", error.message.params).contains("Deriver(x^2; x)"));
    assert_eq!(error_code("Integral(x^2, x, 0, 1)"), "parse.optionsSemicolon");
    assert_eq!(error_code("Taylor(sin(x), x, 0, 3)"), "parse.optionsSemicolon");
}

#[test]
fn a_semicolon_needs_a_command_with_options() {
    assert_eq!(error_code("Midtpunkt(A; B)"), "parse.noOptions");
    assert_eq!(error_code("f(1; 2)"), "parse.noOptions");
    assert_eq!(error_code("Deriver(x; y; z)"), "parse.semicolonTwice");
    assert_eq!(error_code("Deriver(x, y; z)"), "parse.optionsMain");
}

#[test]
fn list_and_matrix_commands() {
    assert_eq!(parse("Liste(1, 2, 3)").unwrap(), parse("{1, 2, 3}").unwrap());
    assert_eq!(parse("Matrise(1, 2; 3, 4)").unwrap(), parse("[[1, 2], [3, 4]]").unwrap());
    assert_eq!(parse("l := Liste(1, 2)").unwrap(), parse("l := {1, 2}").unwrap());
    assert_eq!(error_code("Matrise(1, 2; 3)"), "parse.matrixRows");
    assert_eq!(error_code("Liste(1; 2)"), "parse.listSemicolon");
}

#[test]
fn piecewise_definition() {
    let input = "f(x) := x^2 - 1, x < -1; 1 - x^2, -1 <= x < 1; x^2 - 1, x >= 1";
    let Expr::Assign { name, params, pieces } = parse(input).unwrap() else { panic!() };
    assert_eq!(name, "f");
    assert_eq!(params, Some(vec!["x".to_owned()]));
    assert_eq!(pieces.len(), 3);
    assert!(pieces.iter().all(|p| p.condition.is_some()));
    round_trips(input);
    // Uten kolon, med likhetstegn.
    assert_eq!(
        parse("f(x) = x, x < 0; 2x, x >= 0").unwrap(),
        parse("f(x) := x, x < 0; 2x, x >= 0").unwrap()
    );
    // Hull er lov.
    assert!(parse("f(x) := x, x < 0; 2x, x > 1").is_ok());
    // Én bit med betingelse er som før.
    assert!(parse("f(x) := x^2, 0 <= x < 5").is_ok());
}

#[test]
fn overlapping_pieces_are_refused() {
    assert_eq!(error_code("f(x) := x, x < 1; 2x, x >= 0"), "parse.pieceOverlap");
    assert_eq!(error_code("f(x) := x, x <= 1; 2x, x >= 1"), "parse.pieceOverlap");
    assert!(parse("f(x) := x, x < 1; 2x, x >= 1").is_ok());
    // Symbolske grenser kan ikke kontrolleres; rekkefølgen beholdes.
    let Expr::Assign { pieces, .. } = parse("f(x) := x, x < k; 2x, x >= k").unwrap() else {
        panic!()
    };
    assert_eq!(pieces.len(), 2);
}

#[test]
fn every_piece_of_a_piecewise_definition_needs_a_condition() {
    assert_eq!(error_code("f(x) := x, x < 0; 2x"), "parse.pieceCondition");
    assert_eq!(error_code("f(x) := x, x < 0; 2x, x > 1, 3"), "parse.pieceShape");
}
