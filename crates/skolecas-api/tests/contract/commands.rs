//! Kommandolistene mot motoren: hver kommando finnes, og de som regnes som lesing, endrer ingenting.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};
use skolecas_api::contract::{
    READ_COMMANDS, SHELL_COMMANDS, SUPERSEDABLE_COMMANDS, SUPERSEDABLE_READS, WRITE_COMMANDS,
};
use skolecas_api::rpc::{FILE_COMMANDS, FileChooser, call, call_file};
use skolecas_api::{ErrorDto, Host};

struct Cancel;

impl FileChooser for Cancel {
    fn open_path(&self) -> Option<PathBuf> {
        None
    }
    fn save_path(&self, _: &str) -> Option<PathBuf> {
        None
    }
}

fn unknown(reply: &Result<Value, ErrorDto>) -> bool {
    matches!(reply, Err(e) if e.code == "rpc.unknownCommand" || e.code == "rpc.unknownFileCommand")
}

fn host() -> Host {
    Host::new(None)
}

#[test]
fn every_command_is_listed_once() {
    let all = [READ_COMMANDS, WRITE_COMMANDS, SHELL_COMMANDS, &FILE_COMMANDS[..]].concat();
    let unique: BTreeSet<&str> = all.iter().copied().collect();
    assert_eq!(unique.len(), all.len(), "en kommando står i flere lister");
    for command in SUPERSEDABLE_COMMANDS {
        assert!(WRITE_COMMANDS.contains(command), "{command} endrer noe og må stå som skriving");
    }
    for command in SUPERSEDABLE_READS {
        assert!(READ_COMMANDS.contains(command), "{command} må bare lese");
    }
}

#[test]
fn the_engine_knows_every_command() {
    for command in READ_COMMANDS.iter().chain(WRITE_COMMANDS) {
        let reply = call(&mut host(), command, json!({}));
        assert!(!unknown(&reply), "{command}: {reply:?}");
    }
    for command in FILE_COMMANDS {
        let host = Mutex::new(host());
        let reply = call_file(&host, command, json!({}), &Cancel);
        assert!(!unknown(&reply), "{command}: {reply:?}");
    }
}

/// Kommandoer motoren har bare for testene.
const TEST_COMMANDS: &[&str] = &["autosave", "sheet_cell", "test_panic"];

/// Navnene i `match`-grenene til rutingfunksjonene (`rpc`, `call`, `dispatch` og filvariantene)
/// i `source`.
fn routed(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    // Slutten på rutingfunksjonen vi står i: en klamme med samme innrykk som `fn`.
    let mut end: Option<String> = None;
    for line in source.lines() {
        let text = line.trim_start();
        match &end {
            Some(close) if line == close => end = None,
            Some(_) => {
                let pattern = text.strip_prefix("| ").unwrap_or(text);
                if pattern.starts_with('"') && (text.contains("=>") || text.ends_with('"')) {
                    let before = pattern.split("=>").next().unwrap_or_default();
                    let before = before.split(" if ").next().unwrap_or_default();
                    found.extend(before.split('"').skip(1).step_by(2).map(str::to_owned));
                }
            }
            None if [
                "fn rpc(",
                "fn call(",
                "fn dispatch(",
                "fn call_file(",
                "fn dispatch_file(",
            ]
            .iter()
            .any(|f| text.contains(f))
                && !text.starts_with("//") =>
            {
                end = Some(format!("{}}}", &line[..line.len() - text.len()]));
            }
            None => {}
        }
    }
    found
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("kildemappen").flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        if path.is_dir() {
            if name != "tests" {
                sources(&path, found);
            }
        // `speech.rs` har en `call` som leser matematiske funksjoner, ikke kommandoer.
        } else if name != "tests.rs" && name != "speech.rs" {
            found.push(path);
        }
    }
}

/// Den andre veien: en ny gren i motoren skal føres i en av listene.
#[test]
fn every_routed_command_is_listed() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let routed: BTreeSet<String> =
        files.iter().flat_map(|f| routed(&std::fs::read_to_string(f).expect("kildefil"))).collect();
    assert!(routed.len() > 90, "fant bare {} grener; leses kilden riktig?", routed.len());
    let listed = [READ_COMMANDS, WRITE_COMMANDS, SHELL_COMMANDS, &FILE_COMMANDS[..]].concat();
    let missing: Vec<&String> = routed
        .iter()
        .filter(|c| !listed.contains(&c.as_str()) && !TEST_COMMANDS.contains(&c.as_str()))
        .collect();
    assert!(missing.is_empty(), "ikke ført i skolecas_api::contract: {missing:?}");
}

/// Argumenter som får lesekommandoen til å gjøre arbeidet sitt.
fn arguments(command: &str, ids: &[u64]) -> Value {
    let viewport = json!({
        "xmin": -8.0, "xmax": 8.0, "ymin": -6.0, "ymax": 6.0, "widthPx": 960.0, "heightPx": 720.0
    });
    let first = ids[0];
    match command {
        "a11y_describe" => json!({ "ids": ids, "language": "nb" }),
        "a11y_speech" => json!({ "texts": ["x^2"], "language": "nb" }),
        "a11y_view" => json!({ "view": "graphics", "viewport": viewport, "language": "nb" }),
        "anim_objects" => json!({ "viewport": viewport }),
        "answer_figure" => json!({ "letter": null, "widthPx": 264.0, "heightPx": 208.0 }),
        "cas_substitution" => {
            json!({ "row": 1, "text": "x^2", "variable": "x", "value": "3" })
        }
        "customtool_candidates" => json!({ "outputs": [ids[2]] }),
        "draw_list" => json!({ "view": "graphics", "viewport": viewport }),
        "help_command" => json!({ "name": "Linje", "language": "nb" }),
        "help_command_at" => json!({ "text": "Linje(", "caret": 6 }),
        "help_complete" => json!({
            "text": "Lin", "caret": 3,
            "context": { "field": "algebra", "language": "nb", "recent": [], "force": false }
        }),
        "help_list" => json!({ "query": "", "category": null, "language": "nb" }),
        "number_fields" => json!({ "texts": ["1.5"] }),
        "object_props" => json!({ "ids": ids }),
        "pick" => json!({ "x": 0.0, "y": 0.0, "unitsPerPx": 0.02 }),
        "probability_compute" => json!({ "settings": {}, "target": null }),
        "probability_nudge" => json!({ "settings": {}, "bound": "b", "up": true }),
        "probability_test" => json!({ "test": {} }),
        "regression_models" => {
            json!({ "id": first, "options": { "degree": 2, "natural": false, "custom": "" } })
        }
        "regression_overlay" => json!({
            "id": first, "model": "linear", "selected": 0, "viewport": viewport,
            "options": { "degree": 2, "natural": false, "custom": "" }
        }),
        "render_svg" => json!({ "view": "graphics", "viewport": viewport }),
        "scene3" => json!({
            "view": { "min": [-5.0, -5.0, -5.0], "max": [5.0, 5.0, 5.0] }, "quality": "coarse"
        }),
        "sheet_address" => json!({ "text": "A1:B2" }),
        "sheet_copy" => json!({ "range": "A1:B2", "inputs": true }),
        "sheet_view" => json!({ "row": 0, "rows": 20, "col": 0, "cols": 5 }),
        "stats_columns" | "stats_one" => json!({ "range": "A1:A3" }),
        "stats_regression" => json!({ "range": "A1:B3", "model": "linear" }),
        "suggestions" => json!({ "id": first }),
        "table_values" => json!({ "ids": [ids[2]], "start": "0", "end": "2", "step": "1" }),
        "tool_preview" => {
            json!({ "tool": "line", "viewport": viewport, "x": 0.0, "y": 0.0 })
        }
        _ => json!({}),
    }
}

#[test]
fn reading_commands_change_nothing() {
    let mut host = host();
    let ids: Vec<u64> = ["A = (1, 2)", "a = 2", "f(x) = a x^2"]
        .iter()
        .map(|text| {
            let reply = call(&mut host, "eval_input", json!({ "text": text })).expect("inndata");
            reply["object"]["id"].as_u64().expect("et objekt")
        })
        .collect();
    for (cell, text) in [("A1", "1"), ("A2", "2"), ("A3", "3"), ("B1", "2"), ("B2", "4")] {
        call(&mut host, "sheet_set", json!({ "cell": cell, "text": text })).expect("celle");
    }
    // Det som kan angres og gjøres om, skal begge stå urørt.
    call(&mut host, "eval_input", json!({ "text": "b = 1" })).expect("inndata");
    call(&mut host, "undo", json!({})).expect("angre");
    let state = |host: &mut Host| {
        ["document_state", "objects", "cas_rows"]
            .map(|c| call(host, c, json!({})).expect("tilstanden"))
    };
    let before = state(&mut host);
    for command in READ_COMMANDS {
        let reply = call(&mut host, command, arguments(command, &ids));
        assert!(reply.is_ok(), "{command}: {reply:?}");
        assert_eq!(state(&mut host), before, "{command} endret noe");
    }
}
