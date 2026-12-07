//! G3/G8: eksakte bestemte integraler (abs, π-former, delvis integrasjon) og analysens
//! fundamentalteorem.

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

fn table(rows: &[(&str, &str)]) {
    for (input, expected) in rows {
        assert_eq!(shown(input), *expected, "{input}");
    }
}

#[test]
fn absolute_value_splits_at_the_zeros() {
    table(&[
        ("Integral(abs(x^2 - 4x + 3), x, 0, 3)", "8/3"),
        ("Integral(abs(x^3 - x^2 - 6x), x, -2, 3)", "253/12"),
        ("Integral(abs(cos(x) sqrt(sin(x))), x, 0, pi)", "4/3"),
        ("Integral(abs(sin(x)), x, 0, 4 pi)", "8"),
        ("Integral(abs(x), x, 3, -2)", "-13/2"),
        ("Integral(abs(x^2 - 1) + abs(x - 1/2), x, 0, 2)", "13/4"),
        ("Integral(abs(x^2 + 1), x, 0, 1)", "4/3"),
        ("Integral(abs(e^x - 2), x, 0, 2)", "e^2 - 7 + 4*ln(2)"),
    ]);
}

#[test]
fn circles_and_roots_of_quadratics_give_pi() {
    table(&[
        ("Integral(sqrt(4 - x^2), x, -2, 2)", "2*π"),
        ("Integral((3 + sqrt(1 - x^2))^2 - (3 - sqrt(1 - x^2))^2, x, -1, 1)", "6*π"),
        ("Integral(sqrt(2x - x^2), x, 0, 2)", "π/2"),
        ("Integral(sqrt(x^2 + 1), x, 0, 1)", "ln(1 + sqrt(2))/2 + sqrt(2)/2"),
        ("Integral(sqrt(2 - x) sqrt(1 + (Deriver(sqrt(2 - x), x))^2), x, 0, 2)", "13/6"),
        ("Integral(sqrt(x) sqrt(1 + (Deriver(sqrt(x), x))^2), x, 1, 2)", "9/4 - 5*sqrt(5)/12"),
    ]);
}

#[test]
fn logarithm_times_a_fractional_power_by_parts() {
    table(&[
        ("Integral(ln(x)/sqrt(x), x)", "2*sqrt(x)*ln(x) - 4*sqrt(x)"),
        ("Integral(ln(x)/sqrt(x), x, 1, 9)", "12*ln(3) - 8"),
    ]);
}

#[test]
fn fundamental_theorem_needs_no_antiderivative() {
    table(&[
        ("Deriver(Integral(cos(t^2), t, 0, x), x)", "cos(x^2)"),
        ("Deriver(Integral(sqrt(t^2 + 1), t, 1, x), x)", "sqrt(x^2 + 1)"),
        ("Deriver(Integral(cos(t^2), t, x, x^2), x)", "2*x*cos(x^4) - cos(x^2)"),
    ]);
}
