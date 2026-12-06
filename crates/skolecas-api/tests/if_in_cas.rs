//! `If`/`Hvis` i Kalkulator og CAS: grenen velges når vilkåret kan avgjøres, ellers sies det.

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};

fn call(host: &mut Host, command: &str, args: Value) -> Value {
    rpc::call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
}

fn calculate(host: &mut Host, text: &str) -> Value {
    call(host, "calc_run", json!({ "text": text }))
}

fn row(host: &mut Host, text: &str) -> Value {
    call(host, "cas_eval", json!({ "row": 1, "text": text, "mode": "exact" }))["row"].clone()
}

#[test]
fn the_branch_is_chosen_when_the_condition_can_be_decided() {
    for (text, expected) in [
        ("If(1 > 0, 2, 3)", "2"),
        ("Hvis(1 > 0, 2, 3)", "2"),
        ("if(1 < 0, 2, 3)", "3"),
        ("1 + If(1 > 0, 2, 3)", "3"),
        // Vilkåret regnes eksakt.
        ("If(0.1 + 0.2 > 0.3, 1, 2)", "2"),
        ("If(0.1 + 0.2 >= 0.3, 1, 2)", "1"),
        ("If(sqrt(2)*sqrt(2) != 2, 1, 2)", "2"),
        ("If(1 > 2, 1, 2 > 1, 5, 7)", "5"),
        ("If(1 < 0 or 2 > 1 and 3 > 2, 1, 2)", "1"),
        ("If(not (1 < 0), 1, 2)", "1"),
        // Grenen som ikke velges, regnes ikke ut.
        ("If(1 > 0, 2, 1/0)", "2"),
    ] {
        let mut host = Host::new(None);
        let reply = calculate(&mut host, text);
        assert_eq!(reply["status"], "ok", "{text}: {reply}");
        assert_eq!(reply["answer"]["exact"]["text"], expected, "{text}");
        assert_eq!(row(&mut host, text)["output"]["text"], expected, "{text} i CAS");
    }
}

#[test]
fn definitions_in_the_document_decide_the_condition_in_cas_but_not_in_the_calculator() {
    let mut host = Host::new(None);
    call(&mut host, "eval_input", json!({ "text": "a = -4" }));
    call(&mut host, "eval_input", json!({ "text": "f(x) = If(x > 0, x, -x)" }));
    for (text, expected) in [("If(a > 0, a, -a)", "4"), ("f(-3) + f(2)", "5"), ("f(a)", "4")] {
        assert_eq!(row(&mut host, text)["output"]["text"], expected, "{text} i CAS");
    }
    // Kalkulatoren ser ikke figuren: `a` er et navn uten verdi, så vilkåret kan ikke avgjøres.
    let reply = calculate(&mut host, "If(a > 0, a, -a)");
    assert_eq!(reply["code"], "cas.ifUndecided", "{reply}");
    let reply = calculate(&mut host, "f(a)");
    assert_eq!(reply["answer"]["exact"]["text"], "f(a)", "{reply}");
}

#[test]
fn an_undecided_condition_gives_a_message_that_says_why() {
    let mut host = Host::new(None);
    for text in ["If(x > 0, x, -x)", "Hvis(x > 0, x, -x)", "Deriver(If(x > 0, x, -x))"] {
        let reply = calculate(&mut host, text);
        assert_eq!(reply["code"], "cas.ifUndecided", "{text}: {reply}");
        assert_eq!(row(&mut host, text)["error"]["code"], "cas.ifUndecided", "{text} i CAS");
    }
}

#[test]
fn without_a_branch_that_applies_there_is_no_value() {
    let mut host = Host::new(None);
    let reply = calculate(&mut host, "If(1 < 0, 2)");
    assert_eq!(reply["code"], "cas.undefined", "{reply}");
}
