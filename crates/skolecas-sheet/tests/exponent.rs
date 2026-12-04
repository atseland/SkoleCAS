//! Tall med E i formler. En celle leser `1E3` som tusen, men formler har ikke den skrivemåten, og
//! `E3` er en celle. Satt rett etter et tall er det derfor en feil som sier hva en kan skrive.

use skolecas_expr::{EmptyEnv, Env};
use skolecas_sheet::{CellError, CellRef, Sheet, Value};

fn at(s: &str) -> CellRef {
    s.parse().unwrap()
}

/// `formula` i B1 i et ark der D3 er 5 og E3 er 7.
fn sheet(formula: &str) -> Sheet {
    let mut s = Sheet::new();
    s.set(at("D3"), "5", &EmptyEnv);
    s.set(at("E3"), "7", &EmptyEnv);
    s.set(at("B1"), formula, &EmptyEnv);
    s
}

/// Forslagene i feilen formelen gir: det skrevne, produktet og tallet.
fn refused(s: &Sheet, cell: &str) -> [String; 3] {
    let Value::Error(error @ CellError::Syntax(message)) = s.value(at(cell)) else {
        panic!("{}: {:?}", s.input(at(cell)), s.value(at(cell)));
    };
    assert_eq!(error.code(), "#SYNTAKS");
    assert!(message.is("cell.exponent"), "{}: {message}", s.input(at(cell)));
    ["written", "product", "number"].map(|p| message.text_param(p).unwrap().to_owned())
}

fn number(formula: &str) -> f64 {
    let s = sheet(formula);
    s.value(at("B1")).number().unwrap_or_else(|| panic!("{formula}: {:?}", s.value(at("B1"))))
}

#[test]
fn a_number_glued_to_an_e_cell_is_ambiguous() {
    for (formula, written, product, plain) in [
        ("=1E3", "1E3", "1*E3", "1000"),
        ("=1e3", "1e3", "1*E3", "1000"),
        ("=2.5E3", "2.5E3", "2.5*E3", "2500"),
        ("=.5E3", ".5E3", ".5*E3", "500"),
        ("=2E3^2", "2E3", "2*E3", "2000"),
        ("=A1 + 1E10", "1E10", "1*E10", "10000000000"),
        ("=Sum(D3; 1E3)", "1E3", "1*E3", "1000"),
        ("=Sum((2E3))", "2E3", "2*E3", "2000"),
        ("=1E300", "1E300", "1*E300", "1*10^300"),
        ("=2e-1", "2e-1", "2*e - 1", "0.2"),
        ("=2e−1", "2e−1", "2*e - 1", "0.2"),
        ("=2e+1", "2e+1", "2*e + 1", "20"),
    ] {
        assert_eq!(refused(&sheet(formula), "B1"), [written, product, plain], "{formula}");
    }
}

/// Det meldingen ber en skrive, må selv være en formel arket regner ut.
#[test]
fn every_suggestion_is_a_formula_that_works() {
    for formula in [
        "=1E3", "=1e3", "=2.5E3", "=.5E3", "=1E300", "=1E+3", "=1E-3", "=2e+1", "=2e-1", "=2e−1",
        "=1E-400", "=1E03", "=1E0", "=1E9999", "=1E10000", "=0E5",
    ] {
        let s = sheet(formula);
        let Value::Error(CellError::Syntax(message)) = s.value(at("B1")) else {
            panic!("{formula}: {:?}", s.value(at("B1")))
        };
        let suggestions: Vec<&str> =
            ["product", "number"].iter().filter_map(|p| message.text_param(p)).collect();
        assert!(!suggestions.is_empty(), "{formula}: {message}");
        for suggestion in suggestions {
            let value = sheet(&format!("={suggestion}")).value(at("B1")).clone();
            // Et tall som er for stort for arket, sier fra om det; formelen er likevel forstått.
            assert!(
                matches!(value, Value::Number(_) | Value::Error(CellError::Num)),
                "{formula} → {suggestion}: {value:?}"
            );
        }
    }
}

/// Uten en celle eller `e` å mene, er det bare tallet å foreslå.
#[test]
fn only_the_number_is_offered_when_there_is_no_product_to_mean() {
    for (formula, plain) in [
        ("=1E+3", "1000"),
        ("=1E-3", "0.001"),
        ("=1E-400", "1*10^-400"),
        ("=1E0", "1"),
        ("=1E10000", "1*10^10000"),
    ] {
        let s = sheet(formula);
        let Value::Error(CellError::Syntax(message)) = s.value(at("B1")) else {
            panic!("{formula}")
        };
        assert!(message.is("cell.exponentNumber"), "{formula}: {message}");
        assert_eq!(message.text_param("number"), Some(plain), "{formula}");
        assert_eq!(message.text_param("product"), None, "{formula}");
    }
}

/// Det avgjøres av formelen alene, ikke av hva som står i cellen.
#[test]
fn the_answer_does_not_depend_on_the_cell() {
    let mut s = sheet("=1E3");
    refused(&s, "B1");
    s.set(at("E3"), "", &EmptyEnv);
    refused(&s, "B1");
}

#[test]
fn what_is_not_a_number_with_an_exponent_is_read_as_before() {
    assert_eq!(number("=1*E3"), 7.0);
    assert_eq!(number("=1 E3"), 7.0);
    assert_eq!(number("=E3"), 7.0);
    assert_eq!(number("=2D3"), 10.0);
    assert_eq!(number("=1$E$3"), 7.0);
    assert_eq!(number("=1E$3"), 7.0);
    assert_eq!(number("=2*e - 1"), 2.0 * std::f64::consts::E - 1.0);
    assert_eq!(number("=2e - 1"), 2.0 * std::f64::consts::E - 1.0);
    assert_eq!(sheet("=\"1E3\"").value(at("B1")), &Value::Text("1E3".into()));
    // En vanlig celle leser skrivemåten som et tall.
    assert_eq!(sheet("1E3").value(at("B1")), &Value::Number(1000.0));
    // Navn med indeks i klammer er ett navn.
    struct Named;
    impl Env for Named {
        fn var(&self, name: &str) -> Option<f64> {
            (name == "a_2e3").then_some(4.0)
        }
    }
    let mut s = Sheet::new();
    s.set(at("B1"), "=a_{2e3}", &Named);
    assert_eq!(s.value(at("B1")), &Value::Number(4.0));
}

/// Feil som alt hadde en forklaring, beholder den.
#[test]
fn other_mistakes_keep_their_own_message() {
    for (formula, code) in [
        ("=A1E3", "cell.multiply"),
        ("=1E3x", "unknownName"),
        ("=sum(1E3:E4)", "cell.rangeOutsideFunction"),
        ("=2,5E3", "parse.decimalComma"),
    ] {
        let s = sheet(formula);
        let Value::Error(error) = s.value(at("B1")) else { panic!("{formula}") };
        let message = error.message();
        let comma = code == "parse.decimalComma" && message.decimal_comma().is_some();
        assert!(message.is(code) || comma, "{formula}: {message}");
    }
}

/// Flyttes en referanse til kolonne E rett etter et tall, skrives gangetegnet ut, så formelen
/// betyr det samme som før.
#[test]
fn moved_references_do_not_become_ambiguous() {
    let mut s = sheet("=2C3 + 1");
    s.set(at("C3"), "3", &EmptyEnv);
    s.copy_paste(
        skolecas_sheet::CellRange::single(at("B1")),
        skolecas_sheet::CellRange::single(at("D1")),
        &EmptyEnv,
    )
    .unwrap();
    assert_eq!(s.input(at("D1")), "=2*E3 + 1");
    assert_eq!(s.value(at("D1")), &Value::Number(15.0));

    let mut s = sheet("=2D3");
    s.fill_right(skolecas_sheet::CellRange::single(at("B1")), 2, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("C1")), "=2*E3");
    assert_eq!(s.value(at("C1")), &Value::Number(14.0));
    assert_eq!(s.input(at("D1")), "=2F3");

    // Ned en rad står den i kolonne D, og teksten røres ikke.
    let mut s = sheet("=2D3");
    s.insert_rows(1, 1, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("B1")), "=2D4");
    s.insert_cols(2, 1, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("B1")), "=2*E4");
    assert_eq!(s.value(at("B1")), &Value::Number(10.0));
}

/// En formel som er tvetydig, står urørt til brukeren retter den.
#[test]
fn an_ambiguous_formula_is_not_rewritten() {
    let mut s = sheet("=1E3 + D3");
    s.fill_down(skolecas_sheet::CellRange::single(at("B1")), 1, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("B2")), "=1E3 + D4");
    refused(&s, "B2");
    s.insert_cols(2, 1, &EmptyEnv).unwrap();
    assert_eq!(s.input(at("B1")), "=1E3 + E3");
}

#[test]
fn stored_sheets_show_the_error_and_keep_the_text() {
    let json = serde_json::to_string(&sheet("=2E3")).unwrap();
    let loaded: Sheet = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.input(at("B1")), "=2E3");
    assert_eq!(refused(&loaded, "B1"), ["2E3", "2*E3", "2000"]);
}
