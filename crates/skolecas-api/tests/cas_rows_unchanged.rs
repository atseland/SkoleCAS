//! CAS-radene slik grensesnittet får dem, låst for dokumenter med følgeobjekter (sider i en
//! mangekant, hjørner, flere løsninger av samme kall), deloppgavemerker, R-a, avviste omskrivinger
//! og et flyttet utsnitt. Fasiten ble skrevet før rettingen av `cas_rows` (ytelse, 11. desember
//! 2026) og skal ikke endres av en ytelsesretting.
//!
//! Skriv fasiten på nytt (bare når atferden skal endres): `UPDATE_GOLDEN=1 cargo test -p
//! skolecas-api --test cas_rows_unchanged`.

use std::collections::BTreeMap;

use skolecas_api::{CasMode, Session, Sliders, SurfaceKind, ViewUpdate};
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
}

use Step::{Cas, Delete, Input, Pan, Reload, Show, Surface};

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
    ]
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
