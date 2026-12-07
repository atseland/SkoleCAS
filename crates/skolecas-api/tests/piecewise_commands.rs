//! Delt forskrift i bølge 1: `f(a)` velger biten, og alle kommandoene gir enten riktig svar eller
//! en tydelig melding («støttes ikke ennå»), aldri et stille eller feil svar.

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};
use skolecas_expr::commands::COMMANDS;

const F: &str = "f(x) := x^2 - 1, x < -1; 1 - x^2, -1 <= x < 1; x^2 - 1, x >= 1";

fn row(host: &mut Host, n: usize, text: &str) -> Value {
    let args = json!({ "row": n, "text": text, "mode": "exact" });
    let reply = rpc::call(host, "cas_eval", args).unwrap_or_else(|e| panic!("{text}: {e}"));
    // Feil som stopper raden, kommer som svaret selv med `code` og `message`.
    if reply["row"].is_null() { reply } else { reply["row"].clone() }
}

#[test]
fn the_piece_is_picked_by_the_argument() {
    let mut host = Host::new(None);
    assert_eq!(row(&mut host, 1, F)["status"], "ok");
    for (text, expected) in [("f(-2)", "3"), ("f(0)", "1"), ("f(3)", "8")] {
        let r = row(&mut host, 2, text);
        assert_eq!(r["status"], "ok", "{text}: {r}");
        assert_eq!(r["output"]["text"], expected, "{text}");
    }
}

#[test]
fn every_command_on_a_piecewise_function_answers_or_says_it_is_unsupported() {
    let mut silent = Vec::new();
    for command in COMMANDS {
        let name = command.names[0].text;
        for call in [
            format!("{name}(f)"),
            format!("{name}(f, x)"),
            format!("{name}(f; x)"),
            format!("{name}(f, 0, 1)"),
            format!("{name}(f(x))"),
            format!("{name}(f(x) = 0)"),
        ] {
            let mut host = Host::new(None);
            assert_eq!(row(&mut host, 1, F)["status"], "ok");
            let r = row(&mut host, 2, &call);
            let answered =
                r["status"] == "ok" && r["output"]["text"].as_str().is_some_and(|t| !t.is_empty());
            let error = if r["error"].is_null() { &r } else { &r["error"] };
            let explained = r["status"] == "error"
                && error["code"].as_str().is_some_and(|c| !c.is_empty())
                && error["message"].as_str().is_some_and(|m| !m.is_empty());
            if !answered && !explained {
                silent.push(format!("{call}: {r}"));
            }
        }
    }
    assert!(silent.is_empty(), "{} stille svar:\n{}", silent.len(), silent.join("\n"));
}
