//! Vinkler av tallpar og retningsvinkler i Kalkulator og CAS, i begge vinkelenheter.

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};

fn call(host: &mut Host, command: &str, args: Value) -> Value {
    rpc::call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
}

fn first_line(lines: &Value) -> String {
    let line = &lines[0];
    let shown = || panic!("ingen resultatlinje: {lines}");
    let sign = line["sign"].as_str().unwrap_or_else(shown);
    format!("{sign} {}", line["value"]["text"].as_str().unwrap_or_else(shown))
}

fn calculated(host: &mut Host, text: &str) -> String {
    let reply = call(host, "calculate", json!({ "text": text }));
    assert_eq!(reply["status"], "ok", "{text}: {reply}");
    first_line(&reply["answer"]["result"])
}

fn row(host: &mut Host, at: usize, text: &str) -> String {
    let reply = call(host, "cas_eval", json!({ "row": at, "text": text, "mode": "exact" }));
    first_line(&reply["row"]["result"])
}

#[test]
fn angles_of_written_pairs_and_atan2_are_exact_in_both_units() {
    for (unit, right, half, three) in
        [("radians", "π/2", "π/4", "3*π/2"), ("degrees", "90", "45", "270")]
    {
        let mut host = Host::new(None);
        let mut settings = call(&mut host, "view_state", json!({}))["settings"].clone();
        settings["angleUnit"] = json!(unit);
        call(&mut host, "set_settings", json!({ "settings": settings }));
        for (at, (text, expected)) in [
            ("Vinkel((1, 0), (0, 1))", right),
            ("atan2(1, 1)", half),
            ("Vinkel((0, 1), (0, 0), (1, 0))", three),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(calculated(&mut host, text), format!("equals {expected}"), "{unit} {text}");
            assert_eq!(row(&mut host, at + 1, text), format!("equals {expected}"), "{unit} {text}");
        }
    }
}
