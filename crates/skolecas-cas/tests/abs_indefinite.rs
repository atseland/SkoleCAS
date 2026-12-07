use skolecas_cas::{CasError, Mode, eval_command};
use skolecas_expr::{BindVar, EmptyEnv, Expr, eval_f64, parse, to_text};

fn run(input: &str) -> Result<String, CasError> {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &args, Mode::Exact).map(|e| to_text(&e))
}

fn shown(input: &str) -> String {
    run(input).unwrap_or_else(|e| format!("FEIL: {e}"))
}

/// Verdien av svaret (tekst) i `x`.
fn at(answer: &str, x: f64) -> f64 {
    let bound = BindVar { name: "x", value: x, parent: &EmptyEnv };
    eval_f64(&parse(answer).unwrap(), &bound).unwrap_or_else(|e| panic!("{answer} i {x}: {e}"))
}

/// Den deriverte (sentral differanse) av svaret er integranden i hvert punkt.
fn assert_derivative(answer: &str, integrand: &str, points: &[f64]) {
    for &p in points {
        let h = 1e-5;
        let slope = (at(answer, p + h) - at(answer, p - h)) / (2.0 * h);
        let want = at(integrand, p);
        assert!(
            (slope - want).abs() < 1e-5 * want.abs().max(1.0),
            "{answer} i {p}: {slope} != {want}"
        );
    }
}

#[test]
fn square_root_of_square_is_abs() {
    assert_eq!(shown("Integral(sqrt(x^2+2x+1), x)"), shown("Integral(abs(x+1), x)"));
    assert_eq!(shown("Integral(abs(x+1), x)"), "abs(x + 1)*(x + 1)/2");
}

#[test]
fn single_kink_is_one_continuous_formula() {
    let a = shown("Integral(abs(x^3-1), x)");
    assert_eq!(a, "abs(x - 1)*(x^3/4 + x^2/4 + x/4 - 3/4)");
    assert_derivative(&a, "abs(x^3-1)", &[-2.0, -0.5, 0.5, 2.0, 3.0]);
    // Kontinuerlig over knekkpunktet: F(3) - F(0) er arealet.
    let area = shown("Integral(abs(x^3-1), x, 0, 3)");
    let by_limits = at(&a, 3.0) - at(&a, 0.0);
    assert!((by_limits - at(&area, 0.0)).abs() < 1e-9, "{by_limits} vs {area}");
    let a = shown("Integral(x*abs(x), x)");
    assert_derivative(&a, "x*abs(x)", &[-2.0, -1.0, 1.0, 3.0]);
}

#[test]
fn single_kink_with_non_polynomial_antiderivative() {
    let a = shown("Integral(abs(exp(x)-2), x)");
    assert_derivative(&a, "abs(exp(x)-2)", &[-1.0, 0.0, 1.0, 2.0]);
    let area = shown("Integral(abs(exp(x)-2), x, -1, 2)");
    assert!((at(&a, 2.0) - at(&a, -1.0) - at(&area, 0.0)).abs() < 1e-8);
}

#[test]
fn no_sign_change_drops_abs() {
    assert_eq!(shown("Integral(abs(x^2+1), x)"), "x^3/3 + x");
    assert_eq!(shown("Integral(abs(x^2+2x+1), x)"), "x^3/3 + x^2 + x");
}

#[test]
fn several_or_inexact_kinks_give_a_clear_message() {
    for input in
        ["Integral(abs(x^2-1), x)", "Integral(abs(x^5-x-1), x)", "Integral(abs(sin(x)), x)"]
    {
        let text = shown(input);
        assert!(text.contains("bestemt integral"), "{input}: {text}");
        assert!(matches!(run(input), Err(CasError::Unsupported(_))), "{input}");
    }
    // Det bestemte integralet gir fortsatt svaret.
    assert_eq!(shown("Integral(abs(x^2-1), x, -2, 2)"), "4");
}
