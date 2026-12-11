//! CAS-radene slik grensesnittet får dem, låst for dokumenter med følgeobjekter (sider i en
//! mangekant, hjørner, flere løsninger av samme kall), deloppgavemerker, R-a, avviste omskrivinger
//! og et flyttet utsnitt. Fasiten ble skrevet før rettingen av `cas_rows` (ytelse, 11. desember
//! 2026) og skal ikke endres av en ytelsesretting.
//!
//! Skriv fasiten på nytt (bare når atferden skal endres): `UPDATE_GOLDEN=1 cargo test -p
//! skolecas-api --test cas_rows_unchanged`.

use std::collections::BTreeMap;

use skolecas_api::{CasMode, ObjectPatch, Session, Sliders, SurfaceKind, ViewUpdate};
use skolecas_doc::ViewportBounds;

enum Step {
    /// Skriv rad (eller legg til en ny etter siste) på den valgte flaten.
    Cas(usize, &'static str),
    /// Inntasting i grafikken, glidere lages.
    Input(&'static str),
    /// Vis eller skjul rad (fra 1) i grafikken.
    Show(usize, bool),
    /// Slett rad (fra 1).
    Delete(usize),
    /// Flytt utsnittet i grafikken så venstre kant er `xmin`.
    Pan(f64),
    Surface(SurfaceKind),
    /// Lagre dokumentet og last det inn igjen: objekter uten rad får rader ved lasting.
    Reload,
    /// Dra punktet med navnet til (x, y). Radene etterpå logges.
    Move(&'static str, f64, f64),
    /// Sett glideren med navnet. Radene etterpå logges.
    Slide(&'static str, f64),
    /// Angre eller gjør om (`true`). Radene etterpå logges.
    Undo(bool),
    /// Endre objektet med navnet (`ObjectPatch` som JSON). Radene etterpå logges.
    Patch(&'static str, &'static str),
    /// Skriv i en celle i regnearket. Radene etterpå logges.
    Cell(&'static str, &'static str),
    /// Logg radene slik de er nå.
    Rows,
}

use Step::{Cas, Cell, Delete, Input, Move, Pan, Patch, Reload, Rows, Show, Slide, Surface, Undo};

/// `Cas(0, …)` legger raden til sist.
const LAST: usize = 0;

fn scenarios() -> Vec<(&'static str, Vec<Step>)> {
    vec![
        (
            "mangekanter",
            vec![
                Cas(LAST, "A := (0, 0)"),
                Cas(LAST, "B := (4, 0)"),
                Cas(LAST, "Mangekant(A, B, (2, 3))"),
                Cas(LAST, "RegulærMangekant(A, B, 5)"),
                Cas(LAST, "Hjørne(Mangekant((5, 5), (6, 5), (5, 6)), 1)"),
                Cas(LAST, "Mangekant((0, 0), (1, 0), (0, 1))"),
            ],
        ),
        (
            "skjæringer",
            vec![
                Cas(LAST, "c: x^2 + y^2 = 4"),
                Cas(LAST, "l: y = x"),
                Cas(LAST, "Skjæring(c, l)"),
                Cas(LAST, "Skjæring(c, l, 1)"),
                Cas(LAST, "Skjæring(Sirkel((0, 0), 2), Linje((0, 0), (1, 0)))"),
                Cas(LAST, "Skjæring(x^2 - 1, y = 0)"),
            ],
        ),
        (
            "to like kall",
            vec![
                Cas(LAST, "f(x) := x^2 - 1"),
                Cas(LAST, "Nullpunkt(f)"),
                Cas(LAST, "Nullpunkt(f)"),
                Show(2, false),
                Show(3, true),
                Cas(LAST, "Ekstremalpunkt(f)"),
            ],
        ),
        (
            "merker og R-a",
            vec![
                Cas(LAST, "a := 3"),
                Cas(LAST, "(1, 2)"),
                Cas(LAST, "a := 4"),
                Cas(2, "b)"),
                Cas(LAST, "a + 1"),
                Cas(LAST, "c)"),
                Cas(LAST, "a = 3"),
            ],
        ),
        (
            "avvist omskriving",
            vec![
                Cas(LAST, "x^2"),
                Cas(1, "g(x) := a x^2"),
                Cas(LAST, "f(x) := x"),
                Cas(LAST, "Nullpunkt(f)"),
                Cas(4, "Ekstremalpunkt(f)"),
            ],
        ),
        (
            "flyttet utsnitt",
            vec![
                Cas(LAST, "f(x) := sin(x)"),
                Cas(LAST, "Nullpunkt(f)"),
                Cas(LAST, "l: y = 0"),
                Cas(LAST, "Skjæring(f, l)"),
                Pan(20.0),
            ],
        ),
        (
            "grafikk og rader",
            vec![
                Input("A = (1, 2)"),
                Input("B = (3, 1)"),
                Input("s = Linjestykke(A, B)"),
                Input("M = Midtpunkt(A, B)"),
                Input("c = Sirkel(A, B)"),
                Input("n = 2.5"),
                Input("Mangekant(A, B, M)"),
                Input("Skjæring(c, Linje(A, M))"),
                Cas(LAST, "f(x) := x^2 - n"),
                Cas(LAST, "Ekstremalpunkt(f)"),
                Cas(LAST, "Tangent(1, f)"),
                Cas(LAST, "Integral(f, 0, 1)"),
                Cas(LAST, "(a, 3)"),
                Cas(LAST, "Avstand(A, B)"),
                Delete(3),
            ],
        ),
        (
            "lastet fil",
            vec![
                Input("A = (1, 2)"),
                Input("B = (3, 1)"),
                Input("s = Linjestykke(A, B)"),
                Input("M = Midtpunkt(A, B)"),
                Input("c = Sirkel(A, B)"),
                Input("n = 2.5"),
                Input("Mangekant(A, B, M)"),
                Input("RegulærMangekant(A, M, 4)"),
                Input("Skjæring(c, Linje(A, M))"),
                Input("f(x) = x^2 - 1"),
                Input("Nullpunkt(f)"),
                Input("Ekstremalpunkt(f)"),
                Reload,
                Cas(LAST, "Avstand(A, M)"),
                Cas(LAST, "Nullpunkt(f)"),
            ],
        ),
        (
            "referanser",
            vec![
                Cas(LAST, "a := 2"),
                Cas(LAST, "b := a + 1"),
                Cas(LAST, "$2 * 2"),
                Cas(LAST, "h(x) := a x + b"),
                Cas(LAST, "h(2)"),
                Cas(LAST, "Nullpunkt(h)"),
                Cas(LAST, "#3 + 1"),
                Cas(LAST, "x + y = 3"),
                Cas(LAST, "Løs($8, x)"),
                Cas(LAST, "(1, 2) + (3, 4)"),
                Cas(LAST, "Vektor((1, 2))"),
                Cas(LAST, "Kurve(t, t^2, t, 0, 1)"),
            ],
        ),
        (
            "rommet",
            vec![
                Surface(SurfaceKind::Space),
                Cas(LAST, "(1, 2, 3)"),
                Cas(LAST, "Midtpunkt((0, 0, 0), (2, 2, 2))"),
                Cas(LAST, "x + y + z = 3"),
                Cas(LAST, "Kule((0, 0, 0), 2)"),
                Cas(LAST, "Plan((1, 0, 0), (0, 1, 0), (0, 0, 1))"),
                Cas(LAST, "Linje((0, 0, 0), (1, 1, 1))"),
            ],
        ),
        // Tilfellene under endrer innholdet uten å legge til eller ta bort rader, og logger radene
        // etter hvert steg: da regnes bare radene som kan være berørt, ut på nytt (rader etter en
        // endring, 11. desember 2026). Fasiten er skrevet med koden før den rettingen.
        (
            "flytte og glider",
            vec![
                Input("A = (1, 2)"),
                Input("B = (3, 1)"),
                Input("s = Linjestykke(A, B)"),
                Input("M = Midtpunkt(A, B)"),
                Input("c = Sirkel(A, B)"),
                Input("a = 2"),
                Cas(LAST, "f(x) := a x^2"),
                Cas(LAST, "f(1)"),
                Cas(LAST, "$2 + 1"),
                Cas(LAST, "g(x) := f(x) + Avstand(A, B)"),
                Cas(LAST, "g(0)"),
                Cas(LAST, "Avstand(A, M)"),
                Cas(LAST, "x(M) + 1"),
                Cas(LAST, "Nullpunkt(f - 2)"),
                Cas(LAST, "Skjæring(c, Linje(A, M))"),
                Move("A", 2.0, 2.0),
                Slide("a", 3.0),
                Move("B", -1.0, 0.5),
                Move("A", 2.0, 2.0),
                Undo(false),
                Undo(true),
                Undo(false),
                Undo(false),
                Undo(true),
            ],
        ),
        (
            "endret rad",
            vec![
                Cas(LAST, "b := 2"),
                Cas(LAST, "h(x) := b x"),
                Cas(LAST, "h(3)"),
                Cas(LAST, "$3 * 2"),
                Cas(LAST, "k := h(1) + 1"),
                Cas(LAST, "k + b"),
                Cas(LAST, "(k, b)"),
                Cas(1, "b := 5"),
                Cas(2, "h(x) := b x + 1"),
                Cas(3, "h(4)"),
                Cas(5, "k := h(2)"),
                Cas(1, "b := 5"),
                Undo(false),
                Undo(false),
                Undo(true),
            ],
        ),
        (
            "skjult og omdøpt",
            vec![
                Input("A = (1, 2)"),
                Input("B = (3, 1)"),
                Cas(LAST, "Avstand(A, B)"),
                Cas(LAST, "Midtpunkt(A, B)"),
                Cas(LAST, "Linjestykke(A, B)"),
                Cas(LAST, "Linjestykke((0, 0), (1, 1))"),
                Cas(LAST, "Mangekant((5, 5), (6, 5), (5, 6))"),
                Patch("A", r#"{"visible": false}"#),
                Patch("A", r#"{"visible": true}"#),
                Move("A", 0.0, 0.0),
                Patch("B", r#"{"name": "Q"}"#),
                Move("Q", 1.0, 1.0),
                Undo(false),
                Undo(false),
                Move("B", 2.0, 3.0),
            ],
        ),
        (
            "utsnitt og flytting",
            vec![
                Input("P = (1, 1)"),
                Cas(LAST, "f(x) := sin(x)"),
                Cas(LAST, "Nullpunkt(f)"),
                Cas(LAST, "l: y = 0"),
                Cas(LAST, "Skjæring(f, l)"),
                Cas(LAST, "Ekstremalpunkt(f)"),
                Cas(LAST, "x(P) + 1"),
                Show(2, true),
                Pan(20.0),
                Move("P", 2.0, 2.0),
                Pan(-10.0),
                Move("P", 3.0, 1.0),
                Show(5, true),
                Pan(30.0),
                Move("P", 1.0, 1.0),
            ],
        ),
        // Codex F1: en rad med feil leste navn motoren slo opp før den ga opp.
        (
            "feil som blir svar",
            vec![
                Cas(LAST, "a"),
                Cas(LAST, "a := 2"),
                Cas(LAST, "1 / ($1 - 2)"),
                Cas(2, "a := 3"),
                Rows,
                Undo(false),
                Input("k = 2"),
                Cas(LAST, "k"),
                Cas(LAST, "1 / ($4 - 2)"),
                Cas(LAST, "h(x) := 1 / (x - k)"),
                Cas(LAST, "h(2)"),
                Slide("k", 3.0),
                Slide("k", 2.0),
            ],
        ),
        // Codex F2: objekter som leser celler, med samme definisjon og verdi.
        (
            "celler gjennom objekter",
            vec![
                Cell("A1", "1"),
                Input("f(x) = A1 x"),
                Cas(LAST, "Normal(0, 1, f(1), false)"),
                Cas(LAST, "f(2)"),
                Input("P = (1, 2)"),
                Cell("B1", "=x(P)"),
                Input("g(x) = B1 x"),
                Cas(LAST, "Normal(0, 1, g(1), false)"),
                Cell("A1", "2"),
                Move("P", 2.0, 2.0),
                Undo(false),
                Cell("A1", "3"),
            ],
        ),
        // Codex F3: tilbudet om å flytte til rommet avhenger av radene under.
        (
            "flyttetilbud",
            vec![
                Cas(LAST, "u := (1, 2, 3)"),
                Cas(LAST, "\"au\""),
                Cas(2, "au"),
                Rows,
                Cas(2, "\"au\""),
                Rows,
                Undo(false),
            ],
        ),
        // Objektene har rader (lastet fil): raden til et flyttet punkt får ny tekst.
        (
            "flytte i lastet fil",
            vec![
                Input("A = (1, 2)"),
                Input("B = (3, 1)"),
                Input("M = Midtpunkt(A, B)"),
                Input("a = 2"),
                Input("f(x) = a x + x(A)"),
                Reload,
                Cas(LAST, "Avstand(A, B)"),
                Cas(LAST, "f(1)"),
                Cas(LAST, "$7 + x(M)"),
                Cas(LAST, "1 / (x(A) - 2)"),
                Rows,
                Move("A", 2.5, 2.0),
                Move("A", 2.0, 2.0),
                Move("A", -1.0, 2.0),
                Move("B", 4.0, 1.0),
                Slide("a", 3.0),
                Undo(false),
                Undo(true),
            ],
        ),
        // Codex F4: et navn som ble slått opp uten verdi, får en, også gjennom `$n` og en
        // definisjon.
        (
            "navn som får verdi",
            vec![
                Input("k = 2"),
                Cas(LAST, "a"),
                Cas(LAST, "a := 1 / (k - 2)"),
                Cas(LAST, "$1 + 1"),
                Cas(LAST, "f(x) := c x"),
                Cas(LAST, "c := 1 / (k - 2)"),
                Cas(LAST, "f(1)"),
                Slide("k", 3.0),
                Slide("k", 2.0),
                Cas(LAST, "P := (2, 2)"),
                Cas(LAST, "d"),
                Cas(LAST, "d := 1 / (x(P) - 2)"),
                Cas(LAST, "$9 + 1"),
                Cas(8, "P := (3, 2)"),
                Rows,
                Move("P", 2.0, 2.0),
            ],
        ),
        // Codex F5: bare tallene i raden til et flyttet punkt kan være andre uten full
        // utregning; navn, indekser og eksponenter er ikke tall.
        (
            "tall i punktrad",
            vec![
                Cas(LAST, "A_{1} := (1, 2)"),
                Cas(LAST, "A_{2} := (2, 1)"),
                Cas(LAST, "x(A_{1}) + x(A_{2})"),
                Cas(LAST, "P := (1, 2)"),
                Cas(LAST, "1 / (x(P) - 2)"),
                Move("A_1", 3.0, 2.0),
                Cas(4, "P := (2, 2)"),
                Rows,
                Cas(4, "P := (2^2, 2)"),
                Rows,
                Cas(1, "A_{1} := (2, 2)"),
                Rows,
                Undo(false),
                Undo(false),
            ],
        ),
        (
            "celler og følger",
            vec![
                Cell("A1", "3"),
                Input("P = (A1, 2)"),
                Cas(LAST, "x(P) + 1"),
                Cas(LAST, "A1 + 1"),
                Cas(LAST, "u(1) := 2"),
                Cas(LAST, "u(n) := u(n - 1) + 3"),
                Cas(LAST, "u(5)"),
                Cell("A1", "5"),
                Cas(3, "u(1) := 4"),
                Cell("A1", "7"),
                Move("P", 1.0, 1.0),
            ],
        ),
    ]
}

/// Radene på den valgte flaten etter et steg som endrer innholdet.
fn rows_after(s: &Session, changed: bool) -> serde_json::Value {
    serde_json::json!({ "endret": changed, "rader": s.cas_rows() })
}

fn id(s: &Session, name: &str) -> Option<u64> {
    s.construction().find(name).map(|id| id.0)
}

fn run(steps: &[Step]) -> serde_json::Value {
    let mut s = Session::new();
    s.set_surface(SurfaceKind::Plane);
    let mut log = Vec::new();
    for step in steps {
        match step {
            Cas(row, text) => {
                let row = if *row == LAST { s.cas_rows().len() + 1 } else { *row };
                let result = s.cas_eval(row, text, CasMode::Exact);
                log.push(serde_json::to_value(result).expect("JSON"));
            }
            Input(text) => {
                let result = s.eval_input_with(text, Sliders::Create);
                log.push(serde_json::to_value(result).expect("JSON"));
            }
            Show(row, on) => {
                let result = s.cas_show_with(*row, *on, Sliders::Create);
                log.push(serde_json::to_value(result).expect("JSON"));
            }
            Delete(row) => log.push(serde_json::json!(s.cas_delete(*row))),
            Pan(xmin) => {
                let generation = s.view_state().generation;
                let bounds =
                    ViewportBounds { xmin: *xmin, xmax: xmin + 8.0, ymin: -3.0, ymax: 3.0 };
                let update =
                    ViewUpdate { generation, graphics: Some(bounds), ..Default::default() };
                log.push(serde_json::json!(s.set_view_state(update).accepted));
            }
            Surface(kind) => log.push(serde_json::json!(s.set_surface(*kind))),
            Reload => {
                let document = s.to_document().expect("dokument");
                let mut fresh = Session::new();
                fresh.load_document(&document).expect("lasting");
                s = fresh;
            }
            Move(name, x, y) => {
                let moved = id(&s, name).is_some_and(|id| s.move_point(id, *x, *y, 0.01, None));
                log.push(rows_after(&s, moved));
            }
            Slide(name, value) => {
                let moved = id(&s, name).is_some_and(|id| s.set_slider(id, *value, None));
                log.push(rows_after(&s, moved));
            }
            Undo(redo) => {
                let changed = if *redo { s.redo() } else { s.undo() };
                log.push(rows_after(&s, changed));
            }
            Patch(name, patch) => {
                let patch: ObjectPatch = serde_json::from_str(patch).expect("endring");
                let changed = id(&s, name).map(|id| s.update_objects(&[id], &patch));
                let changed = serde_json::to_value(changed).expect("JSON");
                log.push(serde_json::json!({ "svar": changed, "rader": s.cas_rows() }));
            }
            Rows => log.push(s.cas_rows().into_iter().map(|r| serde_json::json!(r)).collect()),
            Cell(cell, text) => {
                let changed = s.sheet_set(cell, text).is_ok();
                log.push(rows_after(&s, changed));
            }
        }
    }
    serde_json::json!({
        "svar": log,
        "plan": s.cas_rows_of(SurfaceKind::Plane),
        "rom": s.cas_rows_of(SurfaceKind::Space),
    })
}

#[test]
fn the_rows_are_the_same_as_before_the_speedup() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/cas_rows_golden.json");
    let now: BTreeMap<&str, serde_json::Value> =
        scenarios().iter().map(|(name, steps)| (*name, run(steps))).collect();
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        let text = serde_json::to_string_pretty(&now).expect("JSON");
        std::fs::write(&path, text + "\n").expect("fasit");
        return;
    }
    let golden: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("fasit")).expect("JSON");
    assert_eq!(golden.len(), now.len(), "scenarier");
    for (name, value) in &now {
        assert_eq!(Some(value), golden.get(*name), "scenario «{name}»");
    }
}
