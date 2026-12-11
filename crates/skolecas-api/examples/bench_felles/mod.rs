//! Felles for ytelsesmålingene i `examples/bench_*.rs`. Måler gjennom `rpc::call`, altså samme vei
//! som appen (kommandotolk, serialisering til JSON), så filene virker uendret før og etter
//! optimaliseringer.

#![allow(
    dead_code,
    reason = "delt mellom flere eksempler, og hvert bruker bare en del av hjelperne"
)]

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use skolecas_api::rpc;
use skolecas_api::{Host, InputResult};

/// Utsnittet målingene bruker: 1200×800 piksler.
pub fn viewport() -> Value {
    json!({ "xmin": -12.0, "xmax": 12.0, "ymin": -8.0, "ymax": 8.0,
            "widthPx": 1200.0, "heightPx": 800.0 })
}

pub fn host() -> Host {
    Host::new(None)
}

/// Legg inn og krev at det lyktes; en feilvei ville målt som «rask». Gir id-en. Parametre som
/// ikke er definert, blir glidere.
pub fn input(host: &mut Host, text: &str) -> u64 {
    match host.session.eval_input_with(text, skolecas_geo::Sliders::Create) {
        InputResult::Ok { object } => {
            assert!(object.error.is_none(), "«{text}»: {:?}", object.error);
            object.id
        }
        other => panic!("«{text}» feilet: {other:?}"),
    }
}

pub fn id_of(host: &Host, name: &str) -> u64 {
    host.session
        .construction()
        .find(name)
        .unwrap_or_else(|| panic!("objektet «{name}» finnes ikke"))
        .0
}

/// Ett kall slik skallet gjør det: tolk, utfør, serialiser til tekst og oppdater tittelen.
/// Gir tid og antall byte i svaret.
pub fn call(host: &mut Host, command: &str, args: Value) -> (Duration, usize, Value) {
    let start = Instant::now();
    let reply = rpc::call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e}"));
    let text = serde_json::to_string(&reply).expect("JSON");
    // Tauri-skallet henter tittelen etter hver kommando.
    std::hint::black_box(host.title());
    (start.elapsed(), text.len(), reply)
}

#[derive(Default)]
pub struct Samples(Vec<f64>);

impl Samples {
    pub fn add(&mut self, d: Duration) {
        self.0.push(d.as_secs_f64() * 1e3);
    }

    pub fn at(&self, q: f64) -> f64 {
        let mut v = self.0.clone();
        v.sort_by(f64::total_cmp);
        if v.is_empty() {
            return f64::NAN;
        }
        v[((v.len() - 1) as f64 * q).round() as usize]
    }

    pub fn report(&self) -> String {
        format!("{:>9.2} {:>9.2} {:>9.2}", self.at(0.5), self.at(0.95), self.at(1.0))
    }
}

/// Målingene for ett drasteg, delt opp.
#[derive(Default)]
pub struct Step {
    /// Selve endringen.
    pub change: Samples,
    /// Tegnelisten (eller scenen / regnearkutsnittet).
    pub draw: Samples,
    /// `change` + `draw`: motorsteget i bildebudsjettet.
    pub engine: Samples,
    /// Alt grensesnittet henter etter en endring: endring, objekter, CAS-rader,
    /// dokumenttilstand og tegning.
    pub round: Samples,
    /// Etter at bevegelsen slippes (utsatte utregninger, hvis motoren har noen).
    pub release: Samples,
    pub draw_bytes: usize,
    pub objects_bytes: usize,
}

impl Step {
    pub fn print(&self, title: &str) {
        println!("\n## {title}");
        println!("{:<28} {:>9} {:>9} {:>9}", "ms", "median", "p95", "maks");
        for (name, s) in [
            ("endring", &self.change),
            ("tegning", &self.draw),
            ("motorsteg (endring+tegn)", &self.engine),
            ("hele UI-runden", &self.round),
            ("slipp", &self.release),
        ] {
            if !s.0.is_empty() {
                println!("{name:<28} {}", s.report());
            }
        }
        println!("byte: tegning {}, objekter {}", self.draw_bytes, self.objects_bytes);
    }
}

/// Utfør ett steg: `change`, så det grensesnittet henter, med tegningen `draw`.
pub fn step(host: &mut Host, out: &mut Step, change: (&str, Value), draw: (&str, Value)) -> Value {
    let (changed, _, reply) = call(host, change.0, change.1);
    assert_ne!(reply, Value::Bool(false), "{} ble avvist", change.0);
    let (objects, objects_bytes, _) = call(host, "objects", json!({}));
    let (rows, ..) = call(host, "cas_rows", json!({}));
    let (state, ..) = call(host, "document_state", json!({}));
    let (drawn, draw_bytes, picture) = call(host, draw.0, draw.1);
    out.change.add(changed);
    out.draw.add(drawn);
    out.engine.add(changed + drawn);
    out.round.add(changed + objects + rows + state + drawn);
    out.draw_bytes = draw_bytes;
    out.objects_bytes = objects_bytes;
    picture
}

/// Avslutt bevegelsen slik grensesnittet gjør det, hvis motoren har kommandoen.
pub fn release(host: &mut Host, out: &mut Step, draw: (&str, Value)) {
    let start = Instant::now();
    if rpc::call(host, "end_gesture", json!({})).is_ok() {
        std::hint::black_box(rpc::call(host, "objects", json!({})).ok());
        std::hint::black_box(rpc::call(host, draw.0, draw.1).ok());
        out.release.add(start.elapsed());
    }
}
