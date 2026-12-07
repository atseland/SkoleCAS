//! G10: ensidig grense `Grense(f; x, a, +)` / `Grense(f; x, a, -)` og eksakt sann/usann.

use skolecas_cas::{CasError, Mode, decide, eval_command};
use skolecas_expr::{Expr, parse, to_text};

fn shown(input: &str) -> String {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    match eval_command(&name, &args, Mode::Exact) {
        Ok(e) => to_text(&e),
        Err(CasError::NoLimit) => "noLimit".into(),
        Err(e) => e.message().code.to_string(),
    }
}

#[test]
fn one_sided_limits() {
    let table = [
        ("Grense(1/x; x, 0, +)", "∞"),
        ("Grense(1/x; x, 0, -)", "-∞"),
        ("Grense(1/x; x, 0, \"+\")", "∞"),
        ("Grense(1/x; x, 0)", "noLimit"),
        ("Grense(abs(x)/x; x, 0, +)", "1"),
        ("Grense(abs(x)/x; x, 0, -)", "-1"),
        ("Grense(sqrt(x); x, 0, +)", "0"),
        ("Grense(sqrt(x); x, 0, -)", "cas.limitNoDomain"),
        ("Grense(1/(x - 1); x, 1, -)", "-∞"),
        ("Grense(x^2; x, 2, +)", "4"),
        ("Grense(1/x; x, 0, 1)", "cas.limitSide"),
        ("Grense(1/x; x, 0, y)", "cas.limitSide"),
    ];
    for (input, expected) in table {
        assert_eq!(shown(input), expected, "{input}");
    }
}

#[test]
fn comparisons_are_decided_exactly() {
    let table = [
        ("2^40 > 3^25", Some(true)),
        ("2^40 < 3^25", Some(false)),
        ("1/3 = 2/6", Some(true)),
        ("1/3 != 1/4", Some(true)),
        ("0.1 + 0.2 = 0.3", Some(true)),
        ("sqrt(2) >= 1.41", Some(true)),
        ("sqrt(2)*10^30 > 1.4142135623730951*10^30", Some(false)),
        ("sin(1)^2 + cos(1)^2 = 1", Some(true)),
        ("2 > 1 and 3 > 4", Some(false)),
        ("x = 2", None),
        ("x > 2", None),
        ("3 + 4", None),
    ];
    for (input, expected) in table {
        let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
        assert_eq!(decide(&expr), expected, "{input}");
    }
}
