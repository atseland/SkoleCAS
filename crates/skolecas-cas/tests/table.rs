//! Tabelldrevne tester av den offentlige flaten, skrevet som kommandoer.

mod common;

use skolecas_cas::{CasError, Mode, eval_command};
use skolecas_expr::{Expr, parse, to_text};

fn run_mode(input: &str, mode: Mode) -> Result<String, CasError> {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &common::on_domain(&name, args), mode).map(|e| to_text(&e))
}

fn run(input: &str) -> Result<String, CasError> {
    run_mode(input, Mode::Exact)
}

/// Kjør hele tabellen og rapporter alle avvik samlet.
fn check(table: &[(&str, &str)]) {
    let mut failures = Vec::new();
    for (input, expected) in table {
        let got = run(input).unwrap_or_else(|e| format!("FEIL: {e}"));
        if got != *expected {
            failures.push(format!("{input}\n    ventet: {expected}\n    fikk:   {got}"));
        }
    }
    assert!(failures.is_empty(), "{} avvik:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn simplify_arithmetic_and_polynomials() {
    check(&[
        ("Forenkle(2 + 3*4)", "14"),
        ("Forenkle(1/3 + 1/6)", "1/2"),
        ("Forenkle(0.1 + 0.2)", "3/10"),
        ("Forenkle(2^10)", "1024"),
        ("Forenkle(2^-2)", "1/4"),
        ("Forenkle(5!)", "120"),
        ("Forenkle(nCr(5, 2))", "10"),
        ("Forenkle(25%)", "1/4"),
        ("Forenkle(x + x)", "2*x"),
        ("Forenkle(3x - x + 2)", "2*x + 2"),
        ("Forenkle(x*x*x)", "x^3"),
        ("Forenkle(x^2*x^3)", "x^5"),
        ("Forenkle(x^5/x^2)", "x^3"),
        ("Forenkle(2(x + 1) - 2)", "2*x"),
        ("Forenkle((x + 1)^2 - x^2)", "2*x + 1"),
        ("Forenkle((x + 1)(x - 1) - x^2)", "-1"),
        ("Forenkle(a*b + b*a)", "2*a*b"),
        ("Forenkle((x + 1)^2)", "(x + 1)^2"),
        ("Forenkle(x - x)", "0"),
    ]);
}

#[test]
fn simplify_rational_expressions() {
    check(&[
        ("Forenkle((x^2 - 4)/(x - 2))", "x + 2"),
        ("Forenkle((x^2 - 5x + 6)/(x - 3))", "x - 2"),
        ("Forenkle((x^2 - y^2)/(x - y))", "x + y"),
        ("Forenkle((x + 1)/(x^2 + 2x + 1))", "1/(x + 1)"),
        ("Forenkle((2x + 4)/2)", "x + 2"),
        ("Forenkle(1/x + 1/x)", "2/x"),
        ("Forenkle(1/x + 1/y)", "(x + y)/(x*y)"),
        ("Forenkle(1/(x - 1) - 1/(x + 1))", "2/(x^2 - 1)"),
        ("Forenkle(x/(x - 1) - 1/(x - 1))", "1"),
        ("Forenkle((a^2 + 2a*b + b^2)/(a + b))", "a + b"),
        ("Forenkle((6x^2)/(3x))", "2*x"),
    ]);
}

#[test]
fn simplify_roots() {
    check(&[
        ("Forenkle(sqrt(12))", "2*sqrt(3)"),
        ("Forenkle(sqrt(16))", "4"),
        ("Forenkle(sqrt(50))", "5*sqrt(2)"),
        ("Forenkle(sqrt(2)*sqrt(2))", "2"),
        ("Forenkle(sqrt(2)*sqrt(3))", "sqrt(6)"),
        ("Forenkle(sqrt(2)*sqrt(6))", "2*sqrt(3)"),
        ("Forenkle(sqrt(8) + sqrt(2))", "3*sqrt(2)"),
        ("Forenkle(1/sqrt(2))", "sqrt(2)/2"),
        ("Forenkle(6/sqrt(3))", "2*sqrt(3)"),
        ("Forenkle(1/(1 + sqrt(2)))", "sqrt(2) - 1"),
        ("Forenkle(1/(sqrt(3) - 1))", "1/2 + sqrt(3)/2"),
        ("Forenkle((1 + sqrt(2))*(1 - sqrt(2)))", "-1"),
        ("Forenkle(sqrt(4/9))", "2/3"),
        ("Forenkle(cbrt(54))", "3*cbrt(2)"),
        ("Forenkle(cbrt(-8))", "-2"),
        ("Forenkle(8^(2/3))", "4"),
        ("Forenkle(4^(1/4))", "sqrt(2)"),
        ("Forenkle(sqrt(x^2))", "abs(x)"),
        ("Forenkle(sqrt(x)^2)", "x"),
        ("Forenkle(sqrt(4x^2))", "2*abs(x)"),
        ("Forenkle(sqrt(-4))", "2*i"),
        ("Forenkle(i^2)", "-1"),
        ("Forenkle(abs(-5))", "5"),
        ("Forenkle(abs(1 - sqrt(2)))", "sqrt(2) - 1"),
    ]);
}

#[test]
fn simplify_transcendental() {
    check(&[
        ("Forenkle(ln(e^x))", "x"),
        ("Forenkle(e^(ln(x)))", "x"),
        ("Forenkle(e^(2ln(x)))", "x^2"),
        ("Forenkle(ln(e))", "1"),
        ("Forenkle(ln(1))", "0"),
        ("Forenkle(ln(8)/ln(2))", "3"),
        ("Forenkle(lg(1000))", "3"),
        ("Forenkle(10^(lg(x)))", "x"),
        ("Forenkle(log(2, 8))", "3"),
        ("Forenkle(e^x*e^x)", "e^(2*x)"),
        ("Forenkle(sin(π/6))", "1/2"),
        ("Forenkle(sin(π/4))", "sqrt(2)/2"),
        ("Forenkle(cos(π/3))", "1/2"),
        ("Forenkle(cos(π))", "-1"),
        ("Forenkle(sin(7π/6))", "-1/2"),
        ("Forenkle(tan(π/4))", "1"),
        ("Forenkle(tan(π/3))", "sqrt(3)"),
        ("Forenkle(sin(30°))", "1/2"),
        ("Forenkle(cos(90°))", "0"),
        ("Forenkle(sin(-x))", "-sin(x)"),
        ("Forenkle(cos(-x))", "cos(x)"),
        ("Forenkle(asin(1/2))", "π/6"),
        ("Forenkle(acos(0))", "π/2"),
        ("Forenkle(atan(1))", "π/4"),
        ("Forenkle(sin(x)^2 + cos(x)^2)", "1"),
        ("Forenkle(3sin(x)^2 + 3cos(x)^2)", "3"),
        ("Forenkle(1 - sin(x)^2)", "cos(x)^2"),
        ("Forenkle(sin(x)/cos(x))", "tan(x)"),
    ]);
}

#[test]
fn expand() {
    check(&[
        ("Utvid((x + 1)^2)", "x^2 + 2*x + 1"),
        ("Utvid((x - 2)(x + 3))", "x^2 + x - 6"),
        ("Utvid((a + b)^3)", "a^3 + 3*a^2*b + 3*a*b^2 + b^3"),
        ("Utvid((a - b)(a + b))", "a^2 - b^2"),
        ("Utvid(3(x + 2y))", "3*x + 6*y"),
        ("Utvid((x^2 - 1)/(x - 1))", "x + 1"),
        ("Utvid((x + 1)^2/x)", "x + 2 + 1/x"),
        ("Utvid((sqrt(2) + 1)^2)", "3 + 2*sqrt(2)"),
    ]);
}

#[test]
fn factor() {
    check(&[
        ("Faktoriser(x^2 - 5x + 6)", "(x - 3)*(x - 2)"),
        ("Faktoriser(x^2 - 4)", "(x - 2)*(x + 2)"),
        ("Faktoriser(x^2 + 2x + 1)", "(x + 1)^2"),
        ("Faktoriser(2x^2 - 8)", "2*(x - 2)*(x + 2)"),
        ("Faktoriser(x^3 - x)", "x*(x - 1)*(x + 1)"),
        ("Faktoriser(x^2 + 1)", "x^2 + 1"),
        ("Faktoriser(x^3 - 8)", "(x - 2)*(x^2 + 2*x + 4)"),
        ("Faktoriser(6x^2 + 7x + 2)", "(2*x + 1)*(3*x + 2)"),
        ("Faktoriser(x^4 - 1)", "(x - 1)*(x + 1)*(x^2 + 1)"),
        ("Faktoriser(x^4 + 4)", "(x^2 - 2*x + 2)*(x^2 + 2*x + 2)"),
        ("Faktoriser(x^3 - 6x^2 + 12x - 8)", "(x - 2)^3"),
        ("Faktoriser(-x^2 + 1)", "-(x - 1)*(x + 1)"),
        ("Faktoriser(x^2/4 - 1)", "(x - 2)*(x + 2)/4"),
        ("Faktoriser(a*x + a*y)", "a*(x + y)"),
        ("Faktoriser(a*x + a*y + b*x + b*y)", "(a + b)*(x + y)"),
        ("Faktoriser(x^2 - y^2)", "(x - y)*(x + y)"),
        ("Faktoriser(4a^2 - 9b^2)", "(2*a - 3*b)*(2*a + 3*b)"),
        ("Faktoriser(x^2 + 2x*y + y^2)", "(x + y)^2"),
        ("Faktoriser(3x^2*y - 6x*y^2)", "3*x*y*(x - 2*y)"),
        ("Faktoriser(e^(2x) - 1)", "(e^x - 1)*(e^x + 1)"),
        ("Faktoriser((x^2 - 1)/(x^2 + 2x + 1))", "(x - 1)/(x + 1)"),
        ("Faktoriser(360)", "2^3*3^2*5"),
    ]);
}

#[test]
fn solve_polynomial_and_rational() {
    check(&[
        ("Løs(2x + 3 = 7)", "{x = 2}"),
        ("Løs(3x - 1 = x + 4)", "{x = 5/2}"),
        ("Løs(0.5x = 1)", "{x = 2}"),
        (
            "Løs(a*x + b = 0; x)",
            "{Når(x = -b/a, a != 0), Når(x = x, a = 0, b = 0), Når({}, a = 0, b != 0)}",
        ),
        ("Løs(x^2 - 5x + 6 = 0)", "{x = 2, x = 3}"),
        ("Løs(x^2 = 4)", "{x = -2, x = 2}"),
        ("Løs(x^2 = 2)", "{x = -sqrt(2), x = sqrt(2)}"),
        ("Løs(x^2 - 2x - 1 = 0)", "{x = 1 - sqrt(2), x = 1 + sqrt(2)}"),
        ("Løs(x^2 + 2x + 1 = 0)", "{x = -1}"),
        ("Løs(x^2 + 1 = 0)", "{}"),
        ("Løs(x^3 - 6x^2 + 11x - 6 = 0)", "{x = 1, x = 2, x = 3}"),
        ("Løs(x^3 = 8)", "{x = 2}"),
        ("Løs(x^3 = 2)", "{x = cbrt(2)}"),
        ("Løs(x^4 - 5x^2 + 4 = 0)", "{x = -2, x = -1, x = 1, x = 2}"),
        ("Løs(x/(x - 1) = 2)", "{x = 2}"),
        ("Løs(1/x = 3)", "{x = 1/3}"),
        ("Løs((x^2 - 1)/(x - 1) = 0)", "{x = -1}"),
        ("Løs(x^2/x = 0)", "{}"),
        ("Løs(1/(x - 2) + 1/(x + 2) = 4/(x^2 - 4))", "{}"),
        ("Løs(x = x)", "{x = x}"),
        ("Løs(x + 1 = x)", "{}"),
        ("Løs(x*(x - 4) = 0)", "{x = 0, x = 4}"),
        ("Løs(t^2 = 9; t)", "{t = -3, t = 3}"),
    ]);
}

#[test]
fn solve_exponential_logarithmic_and_radical() {
    check(&[
        ("Løs(2^x = 8)", "{x = 3}"),
        ("Løs(3*2^x = 12)", "{x = 2}"),
        ("Løs(5^x = 7)", "{x = ln(7)/ln(5)}"),
        ("Løs(e^x = 5)", "{x = ln(5)}"),
        ("Løs(e^x = -1)", "{}"),
        ("Løs(2^(x + 1) = 16)", "{x = 3}"),
        ("Løs(4^x - 3*2^x + 2 = 0)", "{x = 0, x = 1}"),
        ("Løs(e^(2x) - 3e^x + 2 = 0)", "{x = 0, x = ln(2)}"),
        ("Løs(100*1.05^x = 200)", "{x = ln(2)/ln(21/20)}"),
        ("Løs(2^x = 3^(x - 1))", "{x = ln(3)/(ln(3) - ln(2))}"),
        ("Løs(x*e^x - e^x = 0)", "{x = 1}"),
        ("Løs(ln(x) = 2)", "{x = e^2}"),
        ("Løs(lg(x) = 3)", "{x = 1000}"),
        ("Løs(ln(x) + ln(x - 1) = ln(6))", "{x = 3}"),
        ("Løs(ln(x)^2 - ln(x) = 0)", "{x = 1, x = e}"),
        ("Løs(sqrt(x + 2) = x)", "{x = 2}"),
        ("Løs(sqrt(x) = -1)", "{}"),
        ("Løs(sqrt(x + 5) - sqrt(x) = 1)", "{x = 4}"),
        ("Løs(abs(x - 1) = 3)", "{x = -2, x = 4}"),
    ]);
}

#[test]
fn solve_trigonometric() {
    check(&[
        (
            "Løs(sin(x) = 1/2)",
            "{Når(x = 2*π*k + π/6, Heltall(k)), Når(x = 2*π*k + 5*π/6, Heltall(k))}",
        ),
        ("Løs(cos(x) = 0)", "{Når(x = π*k + π/2, Heltall(k))}"),
        ("Løs(tan(x) = 1)", "{Når(x = π*k + π/4, Heltall(k))}"),
        ("Løs(sin(x) = 2)", "{}"),
        ("Løs(sin(x) - cos(x) = 0)", "{Når(x = π*k + π/4, Heltall(k))}"),
    ]);
}

#[test]
fn solve_systems() {
    check(&[
        ("Løs({x + y = 3, x - y = 1})", "{{x = 2, y = 1}}"),
        ("Løs({2x + 3y = 7, 4x - y = 7}; x, y)", "{{x = 2, y = 1}}"),
        ("Løs({x + y + z = 6, x - y = 0, z = 3})", "{{x = 3/2, y = 3/2, z = 3}}"),
        ("Løs({x + y = 1, x + y = 2})", "{}"),
        ("Løs({x + y = 1, 2x + 2y = 2})", "{x = -y + 1}"),
        ("Løs({a*x + y = 1, y = 0}; x, y)", "{Når({x = 1/a, y = 0}, a != 0), Når({}, a = 0)}"),
        ("Løs({x + y = 2, x + y = a}; x, y)", "{Når(x = -y + 2, a = 2), Når({}, a != 2)}"),
        ("Løs({y = x + 1, x^2 + y^2 = 25})", "{{x = -4, y = -3}, {x = 3, y = 4}}"),
        ("Løs({x*y = 6, x + y = 5})", "{{x = 2, y = 3}, {x = 3, y = 2}}"),
        ("Løs({y = x^2, y = 2x + 3})", "{{x = -1, y = 1}, {x = 3, y = 9}}"),
        ("Løs(x + y = 5 and x - y = 1)", "{{x = 3, y = 2}}"),
    ]);
}

#[test]
fn solve_inequalities() {
    check(&[
        ("Løs(2x > 4)", "{x > 2}"),
        ("Løs(-x >= 3)", "{x <= -3}"),
        ("Løs(x^2 - 4 < 0)", "{-2 < x and x < 2}"),
        ("Løs(x^2 - 4 >= 0)", "{x <= -2, x >= 2}"),
        ("Løs(x^2 + 1 > 0)", "{x = x}"),
        ("Løs(x^2 + 1 < 0)", "{}"),
        ("Løs(x^2 <= 0)", "{x = 0}"),
        ("Løs((x - 1)/(x + 2) > 0)", "{x < -2, x > 1}"),
        ("Løs((x - 1)/(x + 2) <= 0)", "{-2 < x and x <= 1}"),
        ("Løs(1/x < 1)", "{x < 0, x > 1}"),
        ("Løs((x - 1)^2*(x + 1) > 0)", "{-1 < x and x < 1, x > 1}"),
        ("Løs(x != 2)", "{x < 2, x > 2}"),
        ("Løs(1 < 2x + 1 < 5)", "{0 < x and x < 2}"),
        ("Løs(x < -1 or x > 1)", "{x < -1, x > 1}"),
        ("Løs(e^x > 2)", "{x > ln(2)}"),
        ("Løs(ln(x) <= 0)", "{0 < x and x <= 1}"),
        ("Løs(sqrt(x) < 2)", "{0 <= x and x < 4}"),
    ]);
}

#[test]
fn solve_complex_and_numeric() {
    check(&[
        ("KLøs(x^2 + 1 = 0)", "{x = -i, x = i}"),
        ("KLøs(x^2 - 2x + 5 = 0)", "{x = 1 - 2*i, x = 1 + 2*i}"),
        ("NLøs(x^2 = 2)", "{x = -1.41421356237, x = 1.41421356237}"),
        ("NLøs(cos(x) = x)", "{x = 0.739085133215}"),
        ("NLøs(x^2 = 4; x)", "{x = -2, x = 2}"),
        ("NLøs(x^2 = 4, 0 <= x <= 5; x)", "{x = 2}"),
        ("NLøs(sin(x) = 0, 1 <= x <= 4; x)", "{x = 3.14159265359}"),
        ("Løs(cos(x) = x)", "{x = 0.739085133215}"),
        ("Løs(x^5 - x - 1 = 0)", "{x = 1.16730397826}"),
    ]);
}

#[test]
fn derivatives() {
    check(&[
        ("Deriver(x^2)", "2*x"),
        ("Deriver(x^3 - 4x + 7)", "3*x^2 - 4"),
        ("Deriver(5)", "0"),
        ("Deriver(a*x^2; x)", "2*a*x"),
        ("Deriver(sqrt(x))", "1/(2*sqrt(x))"),
        ("Deriver(1/x)", "-1/x^2"),
        ("Deriver(e^x)", "e^x"),
        ("Deriver(e^(2x))", "2*e^(2*x)"),
        ("Deriver(2^x)", "2^x*ln(2)"),
        ("Deriver(ln(x))", "1/x"),
        ("Deriver(lg(x))", "1/(x*ln(10))"),
        ("Deriver(ln(x^2 + 1))", "2*x/(x^2 + 1)"),
        ("Deriver(sin(x))", "cos(x)"),
        ("Deriver(cos(2x))", "-2*sin(2*x)"),
        ("Deriver(sin(x^2))", "2*x*cos(x^2)"),
        ("Deriver(x*ln(x))", "ln(x) + 1"),
        ("Deriver(atan(x))", "1/(x^2 + 1)"),
        ("Deriver(x/(x + 1))", "1/(x + 1)^2"),
        ("Deriver(x^4; x, 2)", "12*x^2"),
        ("Deriver(sin(x); 4)", "sin(x)"),
        ("Deriver((2x + 1)^5)", "10*(2*x + 1)^4"),
    ]);
}

#[test]
fn integrals() {
    check(&[
        ("Integral(x^2)", "x^3/3"),
        ("Integral(2x + 1)", "x^2 + x"),
        ("Integral(5; x)", "5*x"),
        ("Integral(1/x)", "ln(abs(x))"),
        ("Integral(e^x)", "e^x"),
        ("Integral(e^(2x))", "e^(2*x)/2"),
        ("Integral(sin(x))", "-cos(x)"),
        ("Integral(cos(3x))", "sin(3*x)/3"),
        ("Integral(sqrt(x))", "2*x^(3/2)/3"),
        ("Integral(1/x^2)", "-1/x"),
        ("Integral((2x + 1)^3)", "(2*x + 1)^4/8"),
        ("Integral(1/(x^2 + 1))", "atan(x)"),
        ("Integral(2x*e^(x^2))", "e^x^2"),
        ("Integral(2x/(x^2 + 1))", "ln(x^2 + 1)"),
        ("Integral(ln(x))", "x*ln(x) - x"),
        ("Integral(a*x; x)", "a*x^2/2"),
    ]);
}

#[test]
fn definite_integrals() {
    check(&[
        ("Integral(x^2; 0, 3)", "9"),
        ("Integral(x^2; x, 0, 3)", "9"),
        ("Integral(2x; 1, 2)", "3"),
        ("Integral(sin(x); 0, π)", "2"),
        ("Integral(e^x; 0, 1)", "e - 1"),
        ("Integral(1/x; 1, e)", "1"),
        ("Integral(1/x; 1, 2)", "ln(2)"),
        ("Integral(x; 3, 0)", "-9/2"),
        ("Integral(1/sqrt(x); 0, 4)", "4"),
        ("Integral(1/x^2; 1, ∞)", "1"),
        ("Integral(e^(-x); 0, ∞)", "1"),
        ("Integral(x*e^x; 0, 1)", "1"),
        ("Integral(a*x; x, 0, 2)", "2*a"),
    ]);
}

#[test]
fn substitution_roots_and_analysis() {
    check(&[
        ("Substituer(x^2 + 1; x = 3)", "10"),
        ("Substituer(x^2 + y; x, 2)", "y + 4"),
        ("Substituer(x + y; {x = y, y = 1})", "y + 1"),
        ("Substituer(sin(x); x = π/2)", "1"),
        ("Nullpunkt(x^2 - 4)", "{x = -2, x = 2}"),
        ("Nullpunkt(sin(x), 1, 7)", "{x = π, x = 2*π}"),
        ("Ekstremalpunkt(x^2 - 4x + 3)", "{Bunnpunkt = (2, -1)}"),
        ("Ekstremalpunkt(x^3 - 3x)", "{Toppunkt = (-1, 2), Bunnpunkt = (1, -2)}"),
        ("Ekstremalpunkt(x^3)", "{}"),
        ("Ekstremalpunkt(x*e^(-x))", "{Toppunkt = (1, 1/e)}"),
        ("Vendepunkt(x^3 - 3x^2)", "{(1, -2)}"),
        ("Vendepunkt(x^4)", "{}"),
        ("Tangent(1, x^2)", "y = 2*x - 1"),
        ("Tangent(x^2, 3)", "y = 6*x - 9"),
        ("Tangent((0, 1), e^x)", "y = x + 1"),
    ]);
}

#[test]
fn limits() {
    check(&[
        ("Grense(x^2 + 1; 2)", "5"),
        ("Grense((x^2 - 1)/(x - 1); 1)", "2"),
        ("Grense(sin(x)/x; 0)", "1"),
        ("Grense((e^x - 1)/x; 0)", "1"),
        ("Grense(1/x; ∞)", "0"),
        ("Grense((2x^2 + 1)/(x^2 - 3); ∞)", "2"),
        ("Grense(x^3; -∞)", "-∞"),
        ("Grense(e^(-x); ∞)", "0"),
    ]);
}

#[test]
fn nested_commands_and_aliases() {
    check(&[
        ("Faktoriser(Deriver(x^3 - 3x))", "3*(x - 1)*(x + 1)"),
        ("Løs(Deriver(x^2 - 4x) = 0)", "{x = 2}"),
        ("Simplify(x + x)", "2*x"),
        ("Factor(x^2 - 1)", "(x - 1)*(x + 1)"),
        ("Expand((x + 1)^2)", "x^2 + 2*x + 1"),
        ("Solve(x + 1 = 0)", "{x = -1}"),
        ("Derivative(x^2)", "2*x"),
    ]);
}

#[test]
fn numeric_mode() {
    let cases = [
        ("Forenkle(1/3)", "0.333333"),
        ("Forenkle(sqrt(2))", "1.41421"),
        ("Løs(x^2 = 2)", "{x = -1.41421, x = 1.41421}"),
        ("Forenkle(2π*r)", "6.28319*r"),
        ("Forenkle(x^2/3)", "x^2/3"),
        ("Integral(x; 0, 1)", "0.5"),
    ];
    for (input, expected) in cases {
        let got = run_mode(input, Mode::Numeric { digits: 6 }).unwrap();
        assert_eq!(got, expected, "{input}");
    }
    check(&[("Numerisk(π; 4)", "3.142"), ("Numerisk(1/8)", "0.125")]);
}

#[test]
fn errors() {
    for input in [
        "Forenkle(1/0)",
        "Forenkle(tan(π/2))",
        "Integral(1/x; -1, 1)",
        "Integral(1/x^2; -1, 1)",
        "Integral(e^(x^2))",
        "Løs(a + b = 0)",
        "Forenkle()",
        "Deriver(f(x); x)",
        "Forenkle((x + y + z + 1)^100 + 1/x)",
    ] {
        let result = match parse(input) {
            Ok(Expr::Call { name, args }) => eval_command(&name, &args, Mode::Exact),
            other => panic!("{input}: {other:?}"),
        };
        // Det siste uttrykket er for stort til å utvides, men skal ikke feile hardt.
        if input.contains("^100") {
            continue;
        }
        assert!(result.is_err(), "{input} ga {:?}", result.map(|e| to_text(&e)));
    }
    assert!(matches!(eval_command("Tull", &[], Mode::Exact), Err(CasError::UnknownCommand(_))));
    assert!(CasError::Undefined.to_string().contains("ikke definert"));
}

/// Tilfeller der en for enkel metode gir feil svar uten å si fra.
#[test]
fn subtle_cases() {
    check(&[
        ("Løs(sqrt(x + 2) <= x)", "{x >= 2}"),
        ("Løs(sqrt(x + 2) >= x)", "{-2 <= x and x <= 2}"),
        ("Løs(sqrt(x) - x >= 0)", "{0 <= x and x <= 1}"),
        ("Løs(abs(x - 1) <= abs(x + 1))", "{x >= 0}"),
        ("Løs(ln(x - 1) + ln(x + 1) > 0)", "{x > sqrt(2)}"),
        ("Løs((x^2 - 1)/(x - 1) >= 2)", "{x > 1}"),
        ("Løs(4^x - 3*2^x + 2 > 0)", "{x < 0, x > 1}"),
        (
            "Løs({x*y = 0, x^2 + y^2 = 1})",
            "{{x = -1, y = 0}, {x = 0, y = -1}, {x = 0, y = 1}, {x = 1, y = 0}}",
        ),
        (
            "Løs({x*y = 6, x^2 + y^2 = 13})",
            "{{x = -3, y = -2}, {x = -2, y = -3}, {x = 2, y = 3}, {x = 3, y = 2}}",
        ),
        ("Løs({x^2 - y^2 = 0, x + 2y = 3})", "{{x = -3, y = 3}, {x = 1, y = 1}}"),
        ("Forenkle(sqrt(2)*sqrt(3) - sqrt(6))", "0"),
        ("Forenkle((sqrt(2) + sqrt(3))^2 - 5 - 2sqrt(6))", "0"),
        ("Faktoriser(sqrt(2)*x + sqrt(2))", "sqrt(2)*(x + 1)"),
    ]);
    // En periodisk familie med unntak (x = 0) har uendelig mange løsninger: verken tom mengde
    // eller en avkortet liste er et riktig svar. Unntaket skrives som grense på `k`.
    assert_eq!(run("Løs(sin(x)/x = 0)").unwrap(), "{Når(x = π*k, k != 0, Heltall(k))}");
    for input in ["Løs(sin(x) + x/100 > 0)", "Grense(floor(x); 2)", "Grense(sign(x); 0)"] {
        assert!(run(input).is_err(), "{input}: {:?}", run(input));
    }
}

#[test]
fn matrices() {
    check(&[
        ("Determinant([[1, 2], [3, 4]])", "-2"),
        ("Invers([[1, 2], [3, 4]])", "[[-2, 1], [3/2, -1/2]]"),
        ("Transpose([[1, 2, 3]])", "[[1], [2], [3]]"),
        ("Rank([[1, 2], [2, 4]])", "1"),
        ("ReducedRowEchelon([[1, 1, 3], [1, -1, 1]])", "[[1, 0, 2], [0, 1, 1]]"),
        ("Identity(2)", "[[1, 0], [0, 1]]"),
        ("Forenkle([[1, 2], [3, 4]]^2 - 5 [[1, 2], [3, 4]])", "[[2, 0], [0, 2]]"),
        ("Løs([[1, 1, 3], [1, -1, 1]])", "{{x = 2, y = 1}}"),
        ("Løs([[1, 1, 1, 6], [0, 1, 1, 5]])", "{{x = 1, y = -z + 5}}"),
        ("Løs([[1, 1, 3], [1, 1, 4]])", "{}"),
        ("Løs(x [[1, 2], [3, 4]] = [[5, 6]]; x)", "{x = [[-1, 2]]}"),
    ]);
    let error = run("Invers([[1, 2], [2, 4]])").unwrap_err().to_string();
    assert_eq!(error, "Matrisen er singulær (determinanten er 0) og har ingen invers.");
    let error = run("Forenkle([[1, 2]] [[3, 4]])").unwrap_err().to_string();
    assert!(error.starts_with("Kan ikke gange en 1×2-matrise med en 1×2-matrise"), "{error}");
}

#[test]
fn school_commands() {
    check(&[
        ("Prosent(20, 500)", "100"),
        ("Vekstfaktor(-15)", "0.85"),
        ("GrowthFactor(3.5)", "1.035"),
        ("PercentFromFactor(0.85)", "-15"),
        ("PercentChange(80, 100)", "25"),
        ("Prosentendring(3, 4)", "100/3"),
        ("AritmetiskLedd(2, 3, 10)", "29"),
        ("AritmetiskSum(1, 1, n)", "n*(n + 1)/2"),
        ("GeometriskLedd(3, 2, 5)", "48"),
        ("GeometriskSum(1, 2, 10)", "1023"),
        ("Taylor(sin(x); x, 0, 5)", "x - x^3/6 + x^5/120"),
        ("Taylor(ln(x); 1, 3)", "x - 1 - (x - 1)^2/2 + (x - 1)^3/3"),
        ("Rekke(3 (1/4)^k; k, 0, inf)", "4"),
    ]);
}

#[test]
fn periodic_and_interval_display() {
    for (input, want) in [
        ("Løs(sin(x) = 1/2)", "x = π/6 + k·2π ∨ x = 5*π/6 + k·2π (k ∈ ℤ)"),
        ("Løs(sin(x) = 0)", "x = k·π (k ∈ ℤ)"),
        ("Løs(sin(k x) = 0; x)", "x = n·π/k når k ≠ 0 (n ∈ ℤ)"),
        ("Løs(sin(x) = 0, 0 <= x <= 2π; x)", "{x = 0, x = π, x = 2*π}"),
        ("Løs(sin(x) = 0, 0 <= x < 2π; x)", "{x = 0, x = π}"),
        ("Løs(sin(x) > 1/2, 0 <= x <= 2π; x)", "{π/6 < x and x < 5*π/6}"),
        ("Løs(sin(x) >= 1, 0 <= x <= 2π; x)", "{x = π/2}"),
        ("Rekke(r^k; k, 0, inf)", "-1/(r - 1) når |r| < 1"),
        (
            "Løs(K = K0 (1 + r/100)^n; r)",
            "{r = 100*(K/K0)^(1/n) - 100 når K/K0 > 0 og n ≠ 0 og K0 ≠ 0}",
        ),
        ("Substituer(Løs(sin(x) = 1/2); k = 1)", "{x = 13*π/6, x = 17*π/6}"),
    ] {
        let expr = parse(input).unwrap();
        let Expr::Call { name, args } = expr else { panic!("{input}") };
        let got = eval_command(&name, &args, Mode::Exact).unwrap();
        assert_eq!(skolecas_cas::display_text(&got), want, "{input}");
        // Den lagrede formen kan leses tilbake.
        assert_eq!(to_text(&parse(&to_text(&got)).unwrap()), to_text(&got), "{input}");
    }
}
