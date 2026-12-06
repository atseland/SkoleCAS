//! Kjører saker fra en gap-analyse gjennom CAS-radene, slik appen gjør.
//!
//! Inn (stdin, én JSON per linje): `{"id": "...", "rows": [{"input": "...", "mode": "exact"}], "degrees": false}`.
//! `mode` er valgfri (standard `exact`). Ut (stdout, én JSON per linje): sakens id, hver rad slik
//! `cas_eval` ga den, tid og eventuelt `timeout` eller `panic`. Hver sak får en ny økt.
//!
//! `cargo run -p skolecas-api --example gap_runner < saker.jsonl > svar.jsonl`

use std::io::{BufRead, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use skolecas_api::{CasMode, CasResult, Session};
use skolecas_doc::AngleUnit;

#[derive(Deserialize)]
struct Case {
    id: String,
    rows: Vec<Row>,
    #[serde(default)]
    degrees: bool,
}

#[derive(Deserialize)]
struct Row {
    input: String,
    #[serde(default = "exact")]
    mode: CasMode,
}

fn exact() -> CasMode {
    CasMode::Exact
}

const LIMIT: Duration = Duration::from_secs(10);

fn run(case: &Case) -> Vec<Value> {
    let mut session = Session::new();
    let mut settings = session.settings();
    settings.angle_unit = if case.degrees { AngleUnit::Degrees } else { AngleUnit::Radians };
    session.set_settings(settings);
    case.rows
        .iter()
        .enumerate()
        .map(|(i, row)| match session.cas_eval(i + 1, &row.input, row.mode) {
            CasResult::Ok { row } => serde_json::to_value(row).unwrap_or(Value::Null),
            other => json!({ "parseError": serde_json::to_value(other).unwrap_or(Value::Null) }),
        })
        .collect()
}

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let case: Case = match serde_json::from_str(&line) {
            Ok(c) => c,
            Err(e) => {
                let _ = writeln!(out, "{}", json!({ "badInput": e.to_string(), "line": line }));
                continue;
            }
        };
        let id = case.id.clone();
        let started = Instant::now();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| run(&case));
            let _ = tx.send(result);
        });
        let ms = || started.elapsed().as_millis();
        let record = match rx.recv_timeout(LIMIT) {
            Ok(Ok(rows)) => json!({ "id": id, "rows": rows, "ms": ms() }),
            Ok(Err(_)) => json!({ "id": id, "panic": true, "ms": ms() }),
            Err(_) => json!({ "id": id, "timeout": true, "ms": ms() }),
        };
        let _ = writeln!(out, "{record}");
        let _ = out.flush();
    }
    // Tråder som gikk over tiden, får ikke holde prosessen i live.
    std::process::exit(0);
}
