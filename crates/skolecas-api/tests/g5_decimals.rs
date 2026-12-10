//! G5: logistiske modeller med store tall og desimaler. En rad med desimaltall (direkte eller via
//! en definisjon) svarer med desimaler (brukerens valg 2026-12-07); rader uten regnes eksakt.

use serde_json::to_value;
use skolecas_api::{CasMode, CasResult, Session};

/// Radene kjørt i rekkefølge i én økt; svaret på den siste som tekst, eller feilkoden.
fn run(rows: &[&str]) -> String {
    let mut session = Session::new();
    let mut last = String::new();
    for (i, text) in rows.iter().enumerate() {
        let started = std::time::Instant::now();
        let CasResult::Ok { row } = session.cas_eval(i + 1, text, CasMode::Exact) else {
            panic!("{text}: kunne ikke leses")
        };
        let row = to_value(row).unwrap();
        last = match row["error"]["code"].as_str() {
            Some(code) => format!("ERR {code}"),
            None => row["output"]["text"].as_str().unwrap_or("").to_owned(),
        };
        assert!(started.elapsed().as_secs() < 3, "{text} tok for lang tid");
    }
    last
}

#[test]
fn logistic_models_with_decimals_give_decimal_answers() {
    let table: [(&[&str], &str); 5] = [
        (&["f(t) := 500.5/(1 + 0.3 e^(-0.4t))", "Sum(f(t); t, 1, 40)"], "19746.50471"),
        (&["S(t) := 2500000/(1 + 2500 e^(-0.08 t))", "S'(52)"], "4872.757274"),
        (
            &["E(t) := 87.9847/(1 + 7.4095 e^(-0.1384 t))", "Ekstremalpunkt(Deriver(E(t); t))"],
            "{Toppunkt = (14.47083064, 3.04427062)}",
        ),
        (&["Vendepunkt(1.6*10^6/(69600 e^(-0.368 t) + 1))"], "{(30.30032567, 800000)}"),
        (&["Deriver(0.5x^2; x)"], "x"),
    ];
    for (rows, expected) in table {
        assert_eq!(run(rows), expected, "{rows:?}");
    }
}

#[test]
fn a_definition_with_decimals_is_stored_with_decimals() {
    assert_eq!(
        run(&["S(t) := 2500000/(1 + 2500 e^(-0.08 t))"]),
        "S(t) = 2500000/(2500*e^(-0.08*t) + 1)"
    );
}

#[test]
fn rows_without_decimals_stay_exact() {
    let table: [(&[&str], &str); 4] = [
        (&["Løs(1500000/(1 + 2999 e^(-60 k)) = 750000; k)"], "k = ln(2999)/60"),
        (&["Løs(2000000/(1 + 1999 e^(-40 k)) = 1000000; k)"], "k = ln(1999)/40"),
        (&["Deriver(x^2/3; x)"], "2*x/3"),
        (&["1/3 + 1/6"], "1/2"),
    ];
    for (rows, expected) in table {
        assert_eq!(run(rows), expected, "{rows:?}");
    }
}

/// Regnet motoren en del numerisk (integral uten elementær antiderivert), vises hele svaret som
/// desimaltall; en desimalbrøk ganger π står aldri. Rent eksakte integraler står eksakte.
#[test]
fn a_numeric_fallback_makes_the_whole_answer_decimal() {
    let table: [(&[&str], &str); 5] = [
        (&["Integral(sin(x^2); x, 0, 1)"], "0.310268301723"),
        (&["pi Integral(sin(x^2); x, 0, 1)"], "0.9747366173"),
        (&["2 Integral(sin(x^2); x, 0, 1)"], "0.6205366034"),
        // Funksjonen får navnet «f» i grafikken, og raden sier det.
        (&["x Integral(sin(x^2); x, 0, 1)"], "f(x) = 0.3102683017*x"),
        (&["pi Integral(sqrt(1 - x^2); x, -1, 1)"], "π^2/2"),
    ];
    for (rows, expected) in table {
        assert_eq!(run(rows), expected, "{rows:?}");
    }
    // Merket følger også et svar som huskes.
    let same = "Integral(sin(x^2); x, 0, 1)";
    assert_eq!(run(&[same, same]), "0.310268301723");
}
