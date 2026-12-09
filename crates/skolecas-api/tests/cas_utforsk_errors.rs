//! CAS-raden forklarer det Utforsk forklarte: en konstruksjonskommando med argumenter figuren ikke
//! kan bruke, gir forklaringen fra figuren, ikke motorens uklare feil eller et uregnet kall, og et
//! ja/nei-spørsmål til figuren svarer sann eller usann (spor C, C1–C4).

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};

fn row(host: &mut Host, line: usize, text: &str) -> Value {
    rpc::call(host, "cas_eval", json!({ "row": line, "text": text, "mode": "exact" }))
        .unwrap_or_else(|e| panic!("{text}: {e}"))["row"]
        .clone()
}

fn error_code(host: &mut Host, line: usize, text: &str) -> String {
    let r = row(host, line, text);
    r["error"]["code"].as_str().unwrap_or_else(|| panic!("{text} ga ingen feil: {r}")).to_owned()
}

#[test]
fn construction_commands_explain_their_arguments() {
    let mut host = Host::new(None);
    row(&mut host, 1, "A = (0, 0)");
    assert_eq!(error_code(&mut host, 2, "Midtpunkt(A, 3, 4)"), "geo.arguments");
    row(&mut host, 3, "a = 3");
    assert_eq!(error_code(&mut host, 4, "Skjæring(a, y = x)"), "geo.arguments");
    assert_eq!(error_code(&mut host, 5, "Normal(1, 2)"), "geo.normalHint");
}

#[test]
fn a_shown_number_is_named_in_the_explanation() {
    let mut host = Host::new(None);
    row(&mut host, 1, "a = 3");
    rpc::call(&mut host, "cas_show", json!({ "row": 1, "shown": true })).unwrap();
    let r = row(&mut host, 2, "Skjæring(a, y = x)");
    assert_eq!(r["error"]["code"], json!("geo.arguments"), "{r}");
    let found = &r["error"]["params"]["found"];
    assert_eq!(found["code"], json!("found.named"), "{r}");
    assert_eq!(found["params"]["name"], json!("a"), "{r}");
}

#[test]
fn accepted_commands_are_unchanged() {
    let mut host = Host::new(None);
    row(&mut host, 1, "A = (0, 0)");
    row(&mut host, 2, "B = (4, 0)");
    let r = row(&mut host, 3, "Midtpunkt(A, B)");
    assert!(r["error"].is_null(), "{r}");
    let r = row(&mut host, 4, "Normal(0, 1, 0)");
    assert!(r["error"].is_null(), "{r}");
}

#[test]
fn a_yes_no_question_is_true_or_false() {
    let mut host = Host::new(None);
    row(&mut host, 1, "u = Vektor((2, 1))");
    row(&mut host, 2, "v = Vektor((1, 2))");
    assert_eq!(row(&mut host, 3, "p = ErVinkelrett(u, v)")["boolean"], json!(false));
    // Vist med øyet, som i e2e: raden svarer fortsatt usann.
    let shown = rpc::call(&mut host, "cas_show", json!({ "row": 3, "shown": true })).unwrap();
    assert_eq!(shown["row"]["shown"], json!(true), "{shown}");
    assert_eq!(shown["row"]["boolean"], json!(false), "{shown}");
    row(&mut host, 4, "w = Vektor((-1, 2))");
    assert_eq!(row(&mut host, 5, "ErVinkelrett(u, w)")["boolean"], json!(true));
}
