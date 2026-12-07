//! G1: `Løs` med likning og grenser på den ukjente (mengdeform og dobbel ulikhet) gir riktig svar,
//! en betingelse eller en feilkode, aldri en falsk tom mengde.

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

#[test]
fn periodic_members_in_the_interval() {
    let table = [
        ("Løs({cos(x) = 1/2, x > 0, x < 2pi}; x)", "{x = π/3, x = 5*π/3}"),
        ("Løs({2 sin(x) = 1, x > 0, x < pi}; x)", "{x = π/6, x = 5*π/6}"),
        ("Løs({cos(x) = 1/2, 0 < x < 2pi}; x)", "{x = π/3, x = 5*π/3}"),
        ("Løs(cos(x) = 1/2, 0 < x < pi; x)", "{x = π/3}"),
        ("Løs(cos(x) = 1/2, 0 <= x <= 2pi)", "{x = π/3, x = 5*π/3}"),
    ];
    for (input, expected) in table {
        assert_eq!(shown(input), expected, "{input}");
    }
}

#[test]
fn strict_and_closed_bounds() {
    assert_eq!(shown("Løs({cos(x) = 1, x >= 0, x < 2pi}; x)"), "{x = 0}");
    assert_eq!(shown("Løs({cos(x) = 1, x > 0, x <= 2pi}; x)"), "{x = 2*π}");
    assert_eq!(shown("Løs({cos(x) = 1, x > 0, x < 2pi}; x)"), "{}");
    assert_eq!(shown("Løs({sin(x) = 0, x > 0, x < pi}; x)"), "{}");
    assert_eq!(shown("Løs({cos(x) = 1/2, x > 7, x < 6}; x)"), "{}");
}

#[test]
fn polynomials_still_work() {
    assert_eq!(shown("Løs({x^2=4, x>0}; x)"), "{x = 2}");
    assert_eq!(shown("Løs({x^2=4, x>=2}; x)"), "{x = 2}");
    assert_eq!(shown("Løs({x^2=4, x>2}; x)"), "{}");
    assert_eq!(shown("Løs(x^2=4, x>0; x)"), "{x = 2}");
    assert_eq!(shown("Løs(x^2=4, -3 < x < 1; x)"), "{x = -2}");
}

#[test]
fn symbolic_roots_are_filtered_by_the_bound() {
    let got = shown("Løs({ln(x)^2 - ln(x) = y, x >= sqrt(e)}; x)");
    assert!(got.starts_with("{x = e^"), "{got}");
    assert_eq!(got.matches("x =").count(), 1, "{got}");
    assert!(got.contains('+'), "{got}");
}

#[test]
fn never_a_false_empty_set() {
    for input in [
        "Løs({cos(x) = 1/2, x > 0}; x)",
        "Løs({cos(x) = a, x > 0, x < pi}; x)",
        "Løs({x^2 = a, x > 0}; x)",
        "Løs({x^2 = a, x > 1}; x)",
    ] {
        let got = shown(input);
        assert!(got.starts_with("FEIL") || got != "{}", "{input} => {got}");
    }
}
