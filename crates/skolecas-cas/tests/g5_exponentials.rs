//! G5: eksponentialfunksjoner med store eksponenttall (`e^(-0.368 t)`, `e^(-60 k)`) gir ikke
//! polynomer av høy grad, og regnes uten at budsjettet går tomt.

use skolecas_cas::{CasError, Mode, eval_command};
use skolecas_expr::{Expr, parse, to_text};

fn run(input: &str) -> Result<String, CasError> {
    let expr = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let Expr::Call { name, args } = expr else { panic!("ikke en kommando: {input}") };
    eval_command(&name, &args, Mode::Exact).map(|e| to_text(&e))
}

#[test]
fn large_exponent_numbers_stay_one_generator() {
    let table = [
        ("Løs(1500000/(1 + 2999 e^(-60 k)) = 750000; k)", "{k = ln(2999)/60}"),
        ("Vendepunkt(1.6*10^6/(69600 e^(-0.368 t) + 1))", "{(125*ln(69600)/46, 800000)}"),
        (
            "Ekstremalpunkt(Deriver(87.9847/(1 + 7.4095 e^(-0.1384 t)); t))",
            "{Toppunkt = (1250*ln(14819/2000)/173, 152213531/50000000)}",
        ),
        ("Vendepunkt(50000/(1 + 300 e^(-0.09 t)))", "{(100*ln(300)/9, 25000)}"),
    ];
    for (input, expected) in table {
        assert_eq!(run(input).unwrap(), expected, "{input}");
    }
}

#[test]
fn small_exponent_numbers_still_factor() {
    assert_eq!(run("Faktoriser(e^(2x) - 1)").unwrap(), "(e^x - 1)*(e^x + 1)");
}

#[test]
fn a_constant_power_of_e_with_a_large_exponent_simplifies() {
    let answer = run("Forenkle(2500000/(2500*e^(-104/25) + 1))").unwrap();
    assert_eq!(answer, "2500000/(1 + 2500/e^(104/25))");
}
