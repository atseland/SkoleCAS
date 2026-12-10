//! A8: ett navn, én betydning. `Sum`, `Produkt`, `Min`, `Maks`, `Snitt`, `Median`, `Standardavvik`,
//! `Varians`, `Antall` og kvartilene gir samme svar i CAS-raden, algebrafeltet og kalkulatoren,
//! enten leddene står som argumenter, i en liste eller i et navn, og uansett store og små
//! bokstaver.

use skolecas_api::{CalcResult, CasMode, CasResult, InputResult, Session};
use skolecas_expr::{EmptyEnv, eval_f64, parse};

/// Navnet, og svaret for leddene 4, 2, 9.
fn expected() -> Vec<(&'static str, f64)> {
    let var = 13.0;
    let var_p = 26.0 / 3.0;
    vec![
        ("Sum", 15.0),
        ("Produkt", 72.0),
        ("Min", 2.0),
        ("Maks", 9.0),
        ("Snitt", 5.0),
        ("Median", 4.0),
        ("Standardavvik", f64::sqrt(var)),
        ("StandardavvikP", f64::sqrt(var_p)),
        ("Varians", var),
        ("VariansP", var_p),
        ("Antall", 3.0),
        ("Kvartil1", 2.0),
        ("Kvartil3", 9.0),
        // Engelske og små skrivemåter.
        ("sum", 15.0),
        ("product", 72.0),
        ("Product", 72.0),
        ("min", 2.0),
        ("max", 9.0),
        ("Max", 9.0),
        ("mean", 5.0),
        ("Mean", 5.0),
        ("median", 4.0),
        ("Stdev", f64::sqrt(var)),
        ("Variance", var),
        ("Count", 3.0),
        ("Quartile1", 2.0),
        ("Quartile3", 9.0),
    ]
}

fn number(text: &str) -> f64 {
    let expr = parse(text).unwrap_or_else(|e| panic!("«{text}»: {e:?}"));
    eval_f64(&expr, &EmptyEnv).unwrap_or_else(|e| panic!("«{text}»: {e:?}"))
}

fn cas(s: &mut Session, line: &str) -> String {
    match s.cas_eval(1, line, CasMode::Exact) {
        CasResult::Ok { row } => match (row.output, row.error) {
            (Some(o), _) => o.text,
            (None, e) => format!("FEIL {}", e.map(|e| e.code).unwrap_or_default()),
        },
        other => format!("FEIL {other:?}"),
    }
}

fn algebra(s: &mut Session, line: &str) -> String {
    match s.eval_input(&format!("r = {line}")) {
        InputResult::Ok { object } => match (object.exact_value, object.decimal_value) {
            (Some(v), _) | (None, Some(v)) => v.text,
            _ => format!("FEIL uten verdi: {}", object.text),
        },
        InputResult::Error { error, .. } => format!("FEIL {}", error.code),
    }
}

fn calculator(s: &Session, line: &str) -> String {
    match s.calculate(line, &[]) {
        CalcResult::Ok { answer } => answer.exact.text,
        CalcResult::Error { error, .. } => format!("FEIL {}", error.code),
    }
}

/// Svaret fra alle tre flatene som tall; panikk med forklaring hvis en av dem ikke svarer.
fn on_all_surfaces(line: &str) -> [f64; 3] {
    let mut s = Session::new();
    let answers = [cas(&mut s, line), algebra(&mut s, line), calculator(&s, line)];
    let mut out = [0.0; 3];
    for (i, text) in answers.iter().enumerate() {
        assert!(!text.starts_with("FEIL"), "{line}: flate {i} ga {text} (alle: {answers:?})");
        out[i] = number(text);
    }
    out
}

#[test]
fn a_name_means_the_same_in_the_cas_row_the_algebra_field_and_the_calculator() {
    for (name, want) in expected() {
        for call in [
            format!("{name}(4, 2, 9)"),
            format!("{name}({{4, 2, 9}})"),
            format!("{}(4, 2, 9)", name.to_lowercase()),
            format!("{}({{4, 2, 9}})", name.to_lowercase()),
        ]
        .into_iter()
        // Navn med siffer (`Kvartil1`) kjennes bare slik de er registrert: `kvartil1` er et eget
        // navn, som `r2`.
        .filter(|call| call.starts_with(name) || !name.ends_with(char::is_numeric))
        {
            for (surface, got) in on_all_surfaces(&call).into_iter().enumerate() {
                assert!(
                    (got - want).abs() < 1e-9,
                    "{call}: flate {surface} ga {got}, ventet {want}"
                );
            }
        }
    }
}

#[test]
fn a_name_given_a_named_list_agrees_with_the_listed_terms() {
    for (name, want) in expected() {
        let mut s = Session::new();
        assert!(matches!(s.eval_input("l = {4, 2, 9}"), InputResult::Ok { .. }));
        let call = format!("{name}(l)");
        // Kalkulatoren kjenner ikke listene i dokumentet.
        for text in [cas(&mut s, &call), algebra(&mut s, &call)] {
            assert!(!text.starts_with("FEIL"), "{call}: {text}");
            assert!((number(&text) - want).abs() < 1e-9, "{call}: {text}");
        }
    }
}

#[test]
fn series_keep_their_form_and_sums_of_terms_are_exact() {
    let mut s = Session::new();
    assert_eq!(cas(&mut s, "Sum(k^2; k, 1, 10)"), "385");
    assert_eq!(calculator(&s, "Sum(k^2; k, 1, 10)"), "385");
    assert_eq!(algebra(&mut s, "Sum(k^2; k, 1, 10)"), "385");
    let closed = cas(&mut s, "Sum(k; k, 1, n)");
    assert_eq!(closed, "n*(n + 1)/2");
    assert_eq!(calculator(&s, "Sum(k; k, 1, n)"), closed);
    assert_eq!(cas(&mut s, "Produkt(k; k, 1, 5)"), "120");
    // Eksakte svar der leddene er eksakte.
    assert_eq!(cas(&mut s, "Snitt(1, 2, 4)"), "7/3");
    assert_eq!(calculator(&s, "Snitt(1, 2, 4)"), "7/3");
    assert_eq!(cas(&mut s, "Standardavvik(1, 2, 3, 4)"), "sqrt(15)/3");
    // Små bokstaver og symboler: funksjonen `max` står uregnet når leddene ikke er tall.
    assert_eq!(cas(&mut s, "max(x, 1)"), "f(x) = max(x, 1)");
    // Raden skrives om til noe grafikken ikke tegner: `f` fra raden før står igjen og hører ikke
    // til denne raden, så svaret får ikke navnet.
    assert_eq!(cas(&mut s, "Sum(a, b, c)"), "a + b + c");
}

#[test]
fn the_wrong_form_is_an_error_with_the_right_spelling() {
    for name in ["Maks", "Min", "Snitt", "Median", "Kvartil1", "Standardavvik"] {
        for line in [format!("{name}(x^2, x, 0, 2)")] {
            let mut s = Session::new();
            for text in [cas(&mut s, &line), algebra(&mut s, &line), calculator(&s, &line)] {
                assert_eq!(text, "FEIL list.summaryForm", "{line}");
            }
        }
        let line = format!("{name}()");
        let mut s = Session::new();
        for text in [cas(&mut s, &line), algebra(&mut s, &line), calculator(&s, &line)] {
            assert_eq!(text, "FEIL list.summaryEmpty", "{line}");
        }
    }
}

#[test]
fn length_is_geometric_and_the_count_of_a_list_is_count() {
    let mut s = Session::new();
    for (written, count) in [("Antall({4, 2, 9})", "3"), ("Count({4, 2, 9})", "3")] {
        assert_eq!(cas(&mut s, written), count);
    }
    assert!(matches!(s.eval_input("A = (0, 0)"), InputResult::Ok { .. }));
    assert!(matches!(s.eval_input("B = (3, 4)"), InputResult::Ok { .. }));
    assert_eq!(algebra(&mut s, "Lengde(Vektor(A, B))"), "5");
    assert!(algebra(&mut s, "Lengde({4, 2, 9})").starts_with("FEIL"));
}

#[test]
fn the_median_of_a_triangle_is_not_the_median_of_numbers() {
    let mut s = Session::new();
    for p in ["A = (0, 0)", "B = (4, 0)", "C = (1, 3)"] {
        assert!(matches!(s.eval_input(p), InputResult::Ok { .. }));
    }
    assert!(matches!(s.eval_input("m = Medianlinje(A, B, C)"), InputResult::Ok { .. }));
    assert!(matches!(s.eval_input("n = Median(A, B, C)"), InputResult::Error { .. }));
}
