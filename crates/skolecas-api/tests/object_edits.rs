//! Objekter endres på én måte, `update_object`: reglene er de samme om endringen kommer fra
//! algebrafeltet, egenskapsdialogen eller protokollen.

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};

fn call(host: &mut Host, command: &str, args: Value) -> Value {
    rpc::call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
}

fn input(host: &mut Host, text: &str) -> u64 {
    let reply = call(host, "eval_input", json!({ "text": text }));
    reply["object"]["id"].as_u64().unwrap_or_else(|| panic!("{text}: {reply}"))
}

/// `id` følger med ved siden av `ids`, så testen også kan kjøres mot den gamle kommandoen.
fn update(host: &mut Host, ids: &[u64], patch: Value) -> Value {
    call(host, "update_object", json!({ "id": ids[0], "ids": ids, "patch": patch }))
}

/// Koden som sier hva som var galt, også når den står som begrunnelse i en annen melding.
fn reason(reply: &Value) -> &str {
    let inner = &reply["params"]["reason"]["code"];
    inner.as_str().or_else(|| reply["code"].as_str()).unwrap_or_default()
}

fn props(host: &mut Host, id: u64) -> Value {
    call(host, "object_props", json!({ "ids": [id] }))[0].clone()
}

#[test]
fn a_colour_follows_the_same_rules_wherever_it_is_set() {
    let mut host = Host::new(None);
    let a = input(&mut host, "A = (1, 1)");
    let own = update(&mut host, &[a], json!({ "color": "#123456" }));
    assert_eq!(
        (own["status"].as_str(), own["object"]["color"].as_str()),
        (Some("ok"), Some("#123456"))
    );
    let word = update(&mut host, &[a], json!({ "color": "red" }));
    assert_eq!(reason(&word), "prop.colorForm", "{word}");
    assert_eq!(props(&mut host, a)["color"], "#123456");

    // En valgt farge erstatter den dynamiske, ellers ville valget ikke synes.
    update(&mut host, &[a], json!({ "colorRule": ["x(A)", "0", "0"] }));
    assert_eq!(props(&mut host, a)["colorRule"].as_array().unwrap().len(), 3);
    update(&mut host, &[a], json!({ "color": "--obj-3" }));
    assert_eq!(props(&mut host, a)["colorRule"], json!([]));
}

#[test]
fn one_edit_is_one_undo_step_and_goes_through_whole_or_not_at_all() {
    let mut host = Host::new(None);
    let a = input(&mut host, "a = 4");
    let before = props(&mut host, a);
    let range =
        update(&mut host, &[a], json!({ "sliderMin": 0, "sliderMax": 2, "color": "#123456" }));
    assert_eq!(range["object"]["slider"]["max"], 2.0, "{range}");
    assert_eq!(range["object"]["slider"]["value"], 2.0, "{range}");
    call(&mut host, "undo", json!({}));
    assert_eq!(props(&mut host, a), before);

    let f = input(&mut host, "f(x) = x");
    let before = props(&mut host, f);
    for (patch, code) in [
        (json!({ "definition": "f(x) = 2x", "color": "red" }), "prop.colorForm"),
        (json!({ "definition": "f(x) = 2x", "sliderMax": 3 }), "invalidRange"),
        (json!({ "visible": false, "condition": "ukjent_1 > 0" }), ""),
    ] {
        let reply = update(&mut host, &[f], patch);
        assert_eq!(reply["status"], "error", "{reply}");
        assert!(code.is_empty() || reason(&reply) == code, "{reply}");
        assert_eq!(props(&mut host, f), before, "{reply}");
    }
    let empty = update(&mut host, &[a], json!({ "sliderStep": 0 }));
    assert_eq!(empty["code"], "invalidRange", "{empty}");
}

#[test]
fn a_definition_that_does_not_parse_is_marked_in_the_text() {
    let mut host = Host::new(None);
    let f = input(&mut host, "f(x) = x");
    let reply = update(&mut host, &[f], json!({ "definition": "f(x) = (x" }));
    assert_eq!(reply["status"], "error", "{reply}");
    assert!(reply["end"].as_u64().unwrap() > 0, "{reply}");
}

#[test]
fn several_objects_change_together_and_an_unknown_one_stops_it() {
    let mut host = Host::new(None);
    let a = input(&mut host, "A = (1, 1)");
    let b = input(&mut host, "B = (2, 1)");
    update(&mut host, &[a, b], json!({ "visible": false, "exact": false }));
    assert_eq!(
        (props(&mut host, a)["visible"].clone(), props(&mut host, b)["visible"].clone()),
        (json!(false), json!(false))
    );
    let missing = update(&mut host, &[a, 9999], json!({ "visible": true }));
    assert_eq!(missing["code"], "notFound", "{missing}");
    assert_eq!(props(&mut host, a)["visible"], json!(false));
}
