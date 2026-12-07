//! G7: kjente uendelige rekker og summer.

use skolecas_cas::{CasError, Mode, eval_command};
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
fn known_series() {
    let table = [
        ("Sum(1/(n*2^n); n, 1, inf)", "ln(2)"),
        ("Rekke(1/(n*2^n); n, 1, ∞)", "ln(2)"),
        ("Rekke(1/(n*3^n); n, 1, ∞)", "ln(3/2)"),
        ("Rekke(1/(n*2^n); n, 2, ∞)", "ln(2) - 1/2"),
        ("Rekke(x^n/n; n, 1, ∞)", "Når(-ln(-x + 1), abs(x) < 1)"),
        ("Rekke(x^n/n!; n, 0, ∞)", "e^x"),
        ("Rekke(1/n!; n, 0, ∞)", "e"),
        ("Rekke(2^n/n!; n, 0, ∞)", "e^2"),
        ("Rekke(1/2^k; k, 0, ∞)", "2"),
        ("Rekke(3 x^(-k); k, 0, ∞)", "Når(3*x/(x - 1), abs(1/x) < 1)"),
        ("Rekke(1/n; n, 1, ∞)", "cas.seriesDiverges"),
        ("Rekke(2^n/n; n, 1, ∞)", "cas.seriesDiverges"),
        ("Rekke(2^k; k, 0, ∞)", "cas.geometricQuotient"),
    ];
    for (input, expected) in table {
        assert_eq!(shown(input), expected, "{input}");
    }
}

#[test]
fn telescoping_logarithms() {
    let table = [
        ("Sum(ln(1 + 1/i); i, 1, n)", "ln(n + 1)"),
        ("Sum(ln((i + 1)/i); i, 1, n)", "ln(n + 1)"),
        ("Sum(2 ln(1 + 1/i); i, 2, n)", "2*ln(n + 1) - 2*ln(2)"),
        // Ikke teleskoperende: ingen lukket form.
        ("Sum(ln(1 + 1/i^2); i, 1, n)", "cas.noClosedForm"),
    ];
    for (input, expected) in table {
        assert_eq!(shown(input), expected, "{input}");
    }
}
