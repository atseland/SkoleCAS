//! Betingede løsninger og de nye CAS-kommandoene gjennom [`Session`].

use skolecas_api::{CasMode, CasResult, Engines, Session};

fn row(s: &mut Session, number: usize, input: &str) -> Result<(String, String), String> {
    match s.cas_eval(number, input, CasMode::Exact) {
        CasResult::Ok { row } => match (row.output, row.error) {
            (Some(o), _) => Ok((o.text, o.latex)),
            (None, error) => Err(error.map(|e| e.message).unwrap_or_default()),
        },
        CasResult::Error { message, .. } => Err(message),
    }
}

#[test]
fn rows_show_conditions_and_new_commands() {
    let mut s = Session::with_engines(Engines::symbolic());
    let (text, latex) = row(&mut s, 1, "Løs(v = sqrt(2 g h), h)").unwrap();
    assert_eq!(text, "{h = v^2/(2*g) når v ≥ 0 og g ≠ 0}");
    assert_eq!(
        latex,
        r"\left\{h = \frac{v^{2}}{2 g} \text{ når } v \geq 0 \text{ og } g \neq 0\right\}"
    );
    // En senere rad får med betingelsene.
    assert_eq!(row(&mut s, 2, "$1").unwrap().0, text);
    let cases = [
        ("Løs(v = sqrt(2 g h), h, v > 0)", "{h = v^2/(2*g) når g ≠ 0}"),
        ("Sum(k^2, k, 1, n)", "n*(2*n + 1)*(n + 1)/6"),
        ("Sum(k, k, 1, 5000)", "12502500"),
        ("Summer(k, k, 1, 10)", "55"),
        ("Produkt(k, k, 1, 5)", "120"),
        ("factorial(5)", "120"),
        ("Delbrøk(1/(x^2 - 1))", "-1/(2*(x + 1)) + 1/(2*(x - 1))"),
    ];
    for (i, (input, want)) in cases.iter().enumerate() {
        assert_eq!(row(&mut s, 3 + i, input).unwrap().0, *want, "{input}");
    }
    let message = row(&mut s, 3 + cases.len(), "NLøs(e^x = 2x, x, 0, 5)").unwrap_err();
    assert!(message.starts_with("Fant ingen løsning i intervallet [0, 5]"), "{message}");
}
