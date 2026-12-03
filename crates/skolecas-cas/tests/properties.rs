//! Kontroll mot numerikk: deriverte, antideriverte og løsninger må stemme i stikkprøver, og alle
//! svar må kunne skrives ut og leses inn igjen.

use skolecas_cas::{
    CasError, Mode, Solution, derivative, eval_command, expand, factor, integrate, is_equal,
    nsolve_interval, nsolve_near, numeric, simplify, solve, substitute,
};
use skolecas_expr::{BindVar, EmptyEnv, Expr, eval_f64, parse, to_text};

fn p(s: &str) -> Expr {
    parse(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

fn at(e: &Expr, x: f64) -> f64 {
    eval_f64(e, &BindVar { name: "x", value: x, parent: &EmptyEnv }).unwrap()
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * a.abs().max(1.0)
}

fn roundtrip(e: &Expr) {
    let text = to_text(e);
    assert_eq!(&p(&text), e, "rundtur: {text}");
}

const POINTS: [f64; 5] = [0.23, 0.61, 1.37, 2.19, -0.83];

const FUNCTIONS: &[&str] = &[
    "x^2",
    "x^3 - 4x^2 + 2x - 7",
    "x^2*e^(-x)",
    "ln(x^2 + 1)",
    "sqrt(x^2 + 4)",
    "x/(x^2 + 1)",
    "(x^2 + 1)/(x - 3)",
    "sin(x)*cos(2x)",
    "tan(x/2)",
    "e^(x^2)",
    "2^x",
    "x^x",
    "ln(x)/x",
    "lg(x + 3)",
    "log(2, x + 3)",
    "atan(2x)",
    "asin(x/3)",
    "acos(x/3)",
    "sinh(x) + cosh(2x) - tanh(x)",
    "sqrt(x + 2)*x",
    "cbrt(x + 5)",
    "1/(x^2 + 2x + 5)",
    "e^(2x)*sin(3x)",
    "(2x + 1)^7",
    "x*ln(x)",
    "cos(x)^3",
    "1/sqrt(x + 4)",
    "3^(2x - 1)",
    "(x - 1)^2*(x + 2)^3",
    "x^(3/2)",
];

#[test]
fn derivatives_match_finite_differences() {
    for source in FUNCTIONS {
        let f = p(source);
        let d = derivative(&f, "x", 1).unwrap_or_else(|e| panic!("{source}: {e}"));
        roundtrip(&d);
        let mut tested = 0;
        for x in POINTS {
            let h = 1e-6;
            let expected = (at(&f, x + h) - at(&f, x - h)) / (2.0 * h);
            if !expected.is_finite() {
                continue;
            }
            tested += 1;
            let got = at(&d, x);
            assert!(
                close(got, expected, 1e-5),
                "{source} i {x}: {got} ≠ {expected} ({})",
                to_text(&d)
            );
        }
        assert!(tested >= 3, "{source}");
    }
}

#[test]
fn simplify_expand_factor_preserve_value() {
    let extra = [
        "(x^2 - 1)/(x + 1) + 1/(x - 7)",
        "1/(x - 5) - 1/(x + 5)",
        "(sqrt(x + 3) + 1)^2",
        "sin(x)^2 + cos(x)^2 + x",
        "(x^3 - 27)/(x^2 + 3x + 9)",
        "1/(sqrt(5) - x - 9)",
        "x^4 + x^2 + 1",
        "(e^x + 1)^3 - e^(3x)",
        "ln(8x^0) + ln(2)",
        "abs(-3x) + sqrt(9x^2)",
    ];
    for source in FUNCTIONS.iter().chain(&extra) {
        let f = p(source);
        for (name, g) in
            [("simplify", simplify(&f)), ("expand", expand(&f)), ("factor", factor(&f))]
        {
            let g = g.unwrap_or_else(|e| panic!("{name}({source}): {e}"));
            roundtrip(&g);
            for x in POINTS {
                let (a, b) = (at(&f, x), at(&g, x));
                if a.is_finite() {
                    assert!(
                        close(a, b, 1e-8),
                        "{name}({source}) i {x}: {a} ≠ {b} ({})",
                        to_text(&g)
                    );
                }
            }
        }
    }
}

const INTEGRANDS: &[&str] = &[
    "x^4 - 3x + 2",
    "1/x",
    "1/x^3",
    "sqrt(x)",
    "x^(2/3)",
    "(3x - 2)^5",
    "1/(3x + 4)",
    "e^(3x - 1)",
    "2^x",
    "sin(2x + 1)",
    "cos(x/3)",
    "tan(x/3)",
    "ln(2x + 3)",
    "lg(x + 3)",
    "sin(x)^2",
    "cos(3x)^2",
    "tan(x/3)^2",
    "1/cos(x/3)^2",
    "1/(x^2 + 9)",
    "1/(x^2 - 9)",
    "1/(x^2 + 4x + 13)",
    "(2x + 3)/(x^2 + 3x + 10)",
    "x^3/(x^2 + 1)",
    "(x + 5)/(x^2 + x - 12)",
    "1/(x*(x + 3)^2)",
    "(x^2 + 1)/((x + 4)*(x^2 + 2))",
    "1/(x^2 - 2x - 1)",
    "x*e^(x^2)",
    "x/sqrt(x^2 + 1)",
    "x^2*(x^3 + 4)^4",
    "sin(x)*cos(x)",
    "sin(x)^3",
    "sin(x)^2*cos(x)^3",
    "e^x/(e^x + 1)",
    "ln(x + 3)/(x + 3)",
    "cos(sqrt(x + 4))/sqrt(x + 4)",
    "x*sin(x)",
    "x^2*cos(2x)",
    "x^3*e^x",
    "x^2*ln(x + 3)",
    "ln(x + 3)^2",
    "x*2^x",
    "e^(2x)*cos(3x)",
    "e^(-x)*sin(x)",
    "1/sqrt(16 - x^2)",
    "1/sqrt(x^2 + 3)",
    "atan(x)",
    "asin(x/4)",
    "(x + 1)^2*sqrt(x + 3)",
    "x*sqrt(x + 3)",
];

#[test]
fn antiderivatives_differentiate_back() {
    let mut failures = Vec::new();
    for source in INTEGRANDS {
        let f = p(source);
        let primitive = match integrate(&f, "x") {
            Ok(v) => v,
            Err(e) => {
                failures.push(format!("{source}: {e}"));
                continue;
            }
        };
        roundtrip(&primitive);
        let mut tested = 0;
        for x in POINTS {
            let h = 1e-6;
            let got = (at(&primitive, x + h) - at(&primitive, x - h)) / (2.0 * h);
            let expected = at(&f, x);
            if !expected.is_finite() || !got.is_finite() {
                continue;
            }
            tested += 1;
            if !close(expected, got, 1e-4) {
                failures
                    .push(format!("{source} i {x}: {got} ≠ {expected} ({})", to_text(&primitive)));
                break;
            }
        }
        if tested < 3 {
            failures.push(format!("{source}: for få punkter ({})", to_text(&primitive)));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// (likning, antall reelle løsninger)
const EQUATIONS: &[(&str, usize)] = &[
    ("3x + 7 = 1", 1),
    ("x^2 - 7x + 10 = 0", 2),
    ("3x^2 - 5x - 4 = 0", 2),
    ("x^2 - 6x + 9 = 0", 1),
    ("x^3 - x^2 - 2x = 0", 3),
    ("x^3 - 3x + 1 = 0", 3),
    ("x^4 - 3x^2 - 4 = 0", 2),
    ("x^4 - 2x^2 - 1 = 0", 2),
    ("x^5 = -32", 1),
    ("(x + 1)/(x - 2) = 3", 1),
    ("1/x + 1/(x + 1) = 1", 2),
    ("x/(x - 3) = 3/(x - 3)", 0),
    ("sqrt(3x + 1) = x - 1", 1),
    ("sqrt(x + 1) = sqrt(2x - 3)", 1),
    ("x - sqrt(x) = 2", 1),
    ("2^x = 10", 1),
    ("e^(3x - 1) = 4", 1),
    ("5*0.8^x = 1", 1),
    ("9^x - 4*3^x + 3 = 0", 2),
    ("2^(2x) - 2^x - 2 = 0", 1),
    ("e^x - 6e^(-x) = 1", 1),
    ("ln(x - 1) = 3", 1),
    ("ln(x) + ln(x + 2) = ln(3)", 1),
    ("lg(2x) - lg(x - 1) = 1", 1),
    ("ln(x)^2 - 3ln(x) + 2 = 0", 2),
    ("abs(2x + 1) = 5", 2),
    ("abs(x) = x + 2", 1),
    ("x^2*e^x - 4e^x = 0", 2),
    ("x - cos(x) = 0", 1),
    ("e^x = x + 2", 2),
    ("x^7 + x - 1 = 0", 1),
];

#[test]
fn solutions_satisfy_the_equation() {
    for (source, count) in EQUATIONS {
        let equation = p(source);
        let found = solve(&equation, &[]).unwrap_or_else(|e| panic!("{source}: {e}"));
        let shown: Vec<String> = found.iter().map(|s| to_text(&s.to_expr())).collect();
        assert_eq!(found.len(), *count, "{source}: {shown:?}");
        let Expr::Equation { lhs, rhs } = &equation else { panic!("{source}") };
        for s in &found {
            let Solution::Values { values, .. } = s else { panic!("{source}: {s:?}") };
            roundtrip(&values[0].1);
            let x = eval_f64(&values[0].1, &EmptyEnv).unwrap();
            let (a, b) = (at(lhs, x), at(rhs, x));
            assert!(close(a, b, 1e-6), "{source}: x = {x} gir {a} ≠ {b}");
        }
    }
}

#[test]
fn public_functions() {
    let e = p("x^2 + y");
    assert_eq!(to_text(&substitute(&e, "x", &p("a + 1")).unwrap()), "a^2 + 2*a + y + 1");
    assert_eq!(to_text(&numeric(&p("sqrt(2)"), 4).unwrap()), "1.414");
    for (a, b, equal) in [
        ("(x + 1)^2", "x^2 + 2x + 1", true),
        ("sin(2x)", "2sin(x)cos(x)", true),
        ("sqrt(3 + 2sqrt(2))", "1 + sqrt(2)", true),
        ("(x^2 - 1)/(x - 1)", "x + 1", true),
        ("ln(x^3)", "3ln(x)", true),
        ("x^2", "2x", false),
        ("sqrt(x^2)", "x", false),
        ("1/3", "0.333", false),
        ("2x = 4", "x = 2", true),
        ("x = 2", "x = 3", false),
    ] {
        // `x = 2` leses som likning når begge sider er likninger.
        assert_eq!(is_equal(&equation(a), &equation(b)).unwrap(), equal, "{a} og {b}");
    }
    let near = nsolve_near(&p("x^2 = 10"), "x", -3.0).unwrap();
    assert_eq!(to_text(&near[0].to_expr()), "x = -3.16227766017");
    assert_eq!(nsolve_interval(&p("sin(x) = 0"), "x", 1.0, 10.0).unwrap().len(), 3);
    assert!(nsolve_interval(&p("x = 0"), "x", 1.0, 0.0).is_err());
}

fn equation(s: &str) -> Expr {
    match p(s) {
        Expr::Assign { name, params: None, value } => Expr::equation(Expr::symbol(name), *value),
        other => other,
    }
}

#[test]
fn function_definitions_as_arguments() {
    for (input, expected) in [
        ("Deriver(f(x) = x^2 + 1)", "2*x"),
        ("Nullpunkt(f(t) = t^2 - 9)", "{t = -3, t = 3}"),
        ("Tangent(1, f(x) = x^2)", "y = 2*x - 1"),
        ("Integral(g(x) = 3x^2, 1, 2)", "7"),
        ("Deriver(y = x^3)", "3*x^2"),
        ("Integral(ln(x), 0, 1)", "-1"),
        ("Integral(x*ln(x), 0, 1)", "-1/4"),
        ("Løs(3^(2x) = 27)", "{x = 3/2}"),
        ("Løs({x^2 = 4, x > 0})", "{x = 2}"),
        ("Faktoriser(sin(x)^2 - 1)", "(sin(x) - 1)*(sin(x) + 1)"),
    ] {
        let Expr::Call { name, args } = p(input) else { panic!("{input}") };
        let got = eval_command(&name, &args, Mode::Exact).unwrap();
        assert_eq!(to_text(&got), expected, "{input}");
    }
}

/// Uvanlige og store inndata skal gi svar eller feilmelding, aldri krasj.
#[test]
fn hostile_input_never_panics() {
    let inputs = [
        "0^0",
        "10^10^10",
        "2^100000000",
        "1000000!",
        "(-1)!",
        "sqrt(10^40 + 1)",
        "(x + 1)^100000",
        "(a + b + c + d + f + g)^50",
        "x^1000000 - x",
        "1/(x - x)",
        "∞ - ∞",
        "0*∞",
        "1/0",
        "(-8)^(1/4)",
        "ln(-1)",
        "ln(0)",
        "log(1, 5)",
        "asin(2)",
        "i^i",
        "x^(1/0)",
        "(x^99 - 1)/(x^98 - 1)",
        "{1, 2, 3}",
        "(1, 2)",
        "[[1, 2], [3, 4]]",
        "sin(x) > 0",
        "x and y",
        "not x",
        "100000000000000000000 + 0.00000000000000000001",
        "f(x) + g(1, 2)",
        "min() + max(x)",
        "root(2, 0)",
        "mod(5, 0)",
        "nCr(-1, 2)",
    ];
    let commands = [
        "Forenkle",
        "Utvid",
        "Faktoriser",
        "Løs",
        "NLøs",
        "KLøs",
        "Deriver",
        "Integral",
        "Nullpunkt",
        "Ekstremalpunkt",
        "Vendepunkt",
        "Numerisk",
    ];
    for input in inputs {
        let e = p(input);
        for command in commands {
            let _: Result<Expr, CasError> =
                eval_command(command, std::slice::from_ref(&e), Mode::Exact);
        }
        let _ = eval_command("Integral", &[e.clone(), Expr::int(0), Expr::int(1)], Mode::Exact);
        let _ = eval_command("Grense", &[e.clone(), Expr::int(0)], Mode::Exact);
        let _ = eval_command("Tangent", &[Expr::int(0), e], Mode::Exact);
    }
}
