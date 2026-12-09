//! V4: en sammenligning mellom tall i en CAS-rad er sann eller usann. Likninger med ukjente og
//! kommandoer som `Løs` er som før.

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};

fn row(host: &mut Host, line: usize, text: &str) -> Value {
    rpc::call(host, "cas_eval", json!({ "row": line, "text": text, "mode": "exact" }))
        .unwrap_or_else(|e| panic!("{text}: {e}"))["row"]
        .clone()
}

#[test]
fn closed_comparisons_get_a_truth_value() {
    let mut host = Host::new(None);
    for (line, (text, expected)) in [
        ("2^40 > 3^25", true),
        ("2^40 < 3^25", false),
        // Q13 (2026-12-09): likhet er `==`; `1/3 = 2/6` er nektet (tests/cas_check.rs).
        ("1/3 == 2/6", true),
        ("1/3 ≠ 1/4", true),
        ("0.1 + 0.2 == 0.3", true),
    ]
    .into_iter()
    .enumerate()
    {
        let r = row(&mut host, line + 1, text);
        assert_eq!(r["boolean"], json!(expected), "{text}: {r}");
    }
}

#[test]
fn equations_and_commands_are_unchanged() {
    let mut host = Host::new(None);
    for (line, (text, shown)) in [
        ("x = 2", "x = 2"),
        ("x > 2", "x > 2"),
        ("Løs(x^2 = 4; x)", "x = -2 ∨ x = 2"),
        ("Løs({x > 0, x^2 = 4}; x)", "x = 2"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = row(&mut host, line + 1, text);
        assert!(r.get("boolean").is_none(), "{text}: {r}");
        assert_eq!(r["output"]["text"], json!(shown), "{text}");
    }
}

#[test]
fn a_definition_makes_the_comparison_decidable() {
    let mut host = Host::new(None);
    row(&mut host, 1, "a := 3");
    assert_eq!(row(&mut host, 2, "a > 2")["boolean"], json!(true));
}
