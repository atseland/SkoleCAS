//! SPIKE (skal ikke flettes): kjører hver inndata gjennom Utforsk (`eval_input`) og CAS
//! (`cas_eval` + vis i grafikken) i hver sin ferske økt og skriver hva som skjedde.
//! Kjør: `cargo test -p skolecas-api --test spike_input_parity -- --nocapture`

use serde_json::{Value, json};
use skolecas_api::{CasMode, CasResult, CasStatus, Host, InputResult, Session, Viewport, rpc};
use skolecas_geo::Sliders;

const VP: Viewport =
    Viewport { xmin: -10.0, xmax: 10.0, ymin: -7.5, ymax: 7.5, width_px: 800.0, height_px: 600.0 };

/// (forarbeid, inndata). Forarbeidet skrives samme vei som inndataen.
const CASES: &[(&[&str], &str)] = &[
    // Typiske klasser
    (&[], "A = (1, 2)"),
    (&[], "(3, 4)"),
    (&[], "v = Vektor((1, 2))"),
    (&[], "u = (1, 2) - (0, 0)"),
    (&[], "y = 2x + 1"),
    (&[], "g: y = 2x + 1"),
    (&[], "x^2 + y^2 = 4"),
    (&[], "x^2/9 + y^2/4 = 1"),
    (&[], "y > x^2"),
    (&[], "x + y <= 3"),
    (&[], "Kurve(3cos(t), sin(t), t, 0, 2π)"),
    (&[], "l = {1, 5, 2, 8}"),
    (&[], "L = Følge((k, k^2/4); -2 <= k <= 2)"),
    (&[], "a = 2"),
    (&[], "f(x) = x^2 - 2"),
    (&[], "f(x) = a x^2"),
    (&[], "f(x) = a x + b"),
    (&[], "f(x) = If(x < 0, -x, x^2)"),
    (&[], "f(x) = Hvis(x < 1, x, 2 - x)"),
    (&[], "t = \"Hei\""),
    (&[], "Tekst(\"Hei\")"),
    (&[], "t2 = Tekst(\"Hei\")"),
    (&[], "z = x^2 + y^2"),
    (&[], "k = Kule((0, 0, 0), 3)"),
    (&["A = (1, 0, 0)", "B = (0, 2, 0)", "C = (0, 0, 3)"], "p = Plan(A, B, C)"),
    (&[], "z = a x^2"),
    (&[], "P = (1, 2, 3)"),
    (&[], "u = Vektor(1, 2, 3)"),
    (&[], "2 + 3"),
    (&[], "sin(30)"),
    // Kommandoer som lager flere objekter
    (&["f(x) = x^3 - x"], "Nullpunkt(f)"),
    (&["f(x) = x^3 - 3x"], "Ekstremalpunkt(f)"),
    (&[], "Løs(x^2 = 4)"),
    // conics
    (&["F = (-2, 0)", "G = (2, 0)", "P = (0, 2)"], "k = Ellipse(F, G, P)"),
    (
        &["A = (0, 0, 1)", "B = (1, 0, 1)", "C = (0, 1, 1)", "D = (2, 3, 0)", "E = (2, 3, 4)"],
        "S = Skjæring(Plan(A, B, C), Linje(D, E))",
    ),
    // ode
    (&[], "p = NLøsODE(y' = a y; 0, 1, 2)"),
    (&[], "A = [[1, 2], [3, 4]]"),
    (&["A = [[1, 2], [3, 4]]"], "d = Determinant(A)"),
    (&["A = [[1, 2], [3, 4]]"], "B = A^(-1)"),
    // lists-vectors
    (&["A = (0, 0)", "B = (1, 1)", "C = (2, 2)", "D = (3, 3)"], "f = RegLin({A, B, C, D})"),
    (
        &["A = (0, 0)", "B = (1, 1)", "C = (2, 2)", "D = (3, 3)", "f = RegLin({A, B, C, D})"],
        "r = Forklaringsgrad(f)",
    ),
    (&["l = {4, 9, 1}"], "s = Sorter(l)"),
    (&["A = (1, 2)"], "u = Vektor(A, (3, 3))"),
    (&["u = Vektor((1, 2))", "v = Vektor((2, -1))"], "s = Skalarprodukt(u, v)"),
    (&["u = Vektor((1, 2))", "v = Vektor((2, -1))"], "w = u + v"),
    (&["u = Vektor((1, 2))", "v = Vektor((2, -1))"], "p = ErVinkelrett(u, v)"),
    (&["l = {1, 5, 2, 8}"], "h = Filtrer(l, x > 3)"),
    (&["A = (0, 0)", "B = (4, 2)", "g = Linje(A, B)", "C = (1, 3)"], "h = Normal(g, C)"),
    (&[], "p = Normal(0, 1, 0)"),
    (&[], "q = Normalfordeling(0, 1, 0)"),
    // sheet / app
    (&[], "fart := 2"),
    (&["fart := 2"], "g(x) = fart x"),
    (&["A = (1, 1)"], "f(x) = x(A)*x"),
    (&["A = (1, 1)", "B = (3, 1)"], "s_1 = Linjestykke(A, B)"),
    (&["a = 3"], "L = {(1, 1), (2, a)}"),
    // space
    (&["M = (1, 0, 0)"], "k = Kule(M, 2)"),
    (&["P = (1, 1, 0)"], "g = Linje(P, (0, 0, 1))"),
    (&[], "z = sin(x) + cos(y)"),
    // probability
    (&[], "Binomial(10, 0.5, 3, true)"),
    (&[], "q = InversNormal(0, 1, 0.975)"),
    (&[], "f(x) = Normal(0, 1, x, false)"),
    // geometry-dynamics
    (&["O = (0, 0)"], "c = Sirkel(O, 2)"),
    (&["O = (0, 0)", "c = Sirkel(O, 2)"], "A = PunktPå(c, 1.5708)"),
    (&["A = (-2, 0)", "B = (2, 0)"], "M = Midtpunkt(A, B)"),
    (&["A = (-2, 0)", "B = (2, 0)"], "g = Linje(A, B)"),
    (
        &[
            "O = (0, 0)",
            "c = Sirkel(O, 2)",
            "A = PunktPå(c, 1.5708)",
            "B = (4, 0)",
            "M = Midtpunkt(A, B)",
        ],
        "s = GeometriskSted(M, A)",
    ),
    (&["a = 0", "P = (1, 1)"], "Farge(P, a/5, 0, 1 - a/5)"),
    (&["P = (1, 1)"], "Skjul(P)"),
    (&[], "Polygon((0, 0), (4, 0), (0, 3))"),
    // numbers
    (&[], "a = 1000*1.03^10"),
    (&[], "b = sin(30)"),
];

/// Tilstanden etter en vei: hva som ble godtatt, hva som finnes, hva som tegnes, og om de nye
/// objektene følger med når glidere og frie punkter fra forarbeidet endres.
struct Snap {
    accepted: String,
    answer: String,
    /// `navn:type = definisjon [→ eksakt] [≈ desimal]` for nye objekter.
    fresh: Vec<String>,
    /// Hva som skjedde med objekter fra forarbeidet (farge, skjult).
    old: Vec<String>,
    d2: usize,
    d3: usize,
    dynamic: String,
}

fn describe(o: &skolecas_api::ObjectDto) -> String {
    let mut t =
        format!("{}:{:?} = {}", o.name.clone().unwrap_or_else(|| "-".into()), o.kind, o.text);
    if let Some(v) = &o.exact_value {
        t += &format!(" → {}", v.text);
    }
    if let Some(v) = &o.decimal_value {
        t += &format!(" ≈ {}", v.text);
    }
    if o.slider.is_some() {
        t += " (glider)";
    }
    if !o.visible {
        t += " (skjult)";
    }
    if let Some(e) = &o.error {
        t += &format!(" [feil {}]", e.code);
    }
    t
}

fn ids(s: &Session) -> Vec<u64> {
    s.objects().into_iter().map(|o| o.id).collect()
}

fn object_of(item: &Value) -> Option<u64> {
    item.get("object").and_then(Value::as_u64)
}

fn draw2(s: &Session, fresh: &[u64]) -> Vec<Value> {
    let list = serde_json::to_value(s.draw_list("graphics", &VP)).unwrap();
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| object_of(i).is_some_and(|id| fresh.contains(&id)))
        .cloned()
        .collect()
}

fn draw3(host: &mut Host, fresh: &[u64]) -> Vec<Value> {
    let scene = rpc::call(
        host,
        "scene3",
        json!({ "view": { "min": [-5, -5, -5], "max": [5, 5, 5] }, "quality": "coarse" }),
    )
    .unwrap();
    scene["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|i| object_of(i).is_some_and(|id| fresh.contains(&id)))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn snap(host: &mut Host, before: &[u64], accepted: String, answer: String) -> Snap {
    let s = &host.session;
    let now = ids(s);
    let fresh: Vec<u64> = now.iter().copied().filter(|id| !before.contains(id)).collect();
    let objs = s.objects();
    let fresh_text: Vec<String> =
        objs.iter().filter(|o| fresh.contains(&o.id)).map(describe).collect();
    let old: Vec<String> = objs
        .iter()
        .filter(|o| before.contains(&o.id) && (!o.visible || o.color.starts_with('#')))
        .map(|o| {
            format!(
                "{}: {}{}",
                o.name.clone().unwrap_or_default(),
                o.color,
                if o.visible { "" } else { " skjult" }
            )
        })
        .collect();
    let d2 = draw2(s, &fresh);
    let d3 = draw3(host, &fresh);
    // Dynamisk prøve: flytt glidere og frie 2D-punkter som ikke er nye, og se om de nye
    // objektene endrer seg.
    let s = &mut host.session;
    let mut moved = Vec::new();
    for o in s.objects() {
        if let Some(slider) = &o.slider {
            let v = slider.value;
            if s.set_slider(o.id, v + 1.5, None) {
                moved.push(o.name.clone().unwrap_or_default());
            }
        } else if before.contains(&o.id)
            && o.kind == skolecas_api::ObjectKind::Point
            && s.move_point(o.id, 2.5, -1.0, 0.02, Some(7))
        {
            s.release_gesture(Some(7));
            moved.push(o.name.clone().unwrap_or_default());
        }
    }
    let dynamic = if moved.is_empty() || fresh.is_empty() {
        "-".to_string()
    } else {
        let after: Vec<String> =
            s.objects().iter().filter(|o| fresh.contains(&o.id)).map(describe).collect();
        let changed = after != fresh_text || draw2(s, &fresh) != d2;
        format!("{} ved {}", if changed { "følger" } else { "FROSSET" }, moved.join(","))
    };
    Snap { accepted, answer, fresh: fresh_text, old, d2: d2.len(), d3: d3.len(), dynamic }
}

/// Utforsk: som `type()` i e2e; avvises den for udefinerte navn, trykkes «Lag glider».
fn explore(text: &str, setup: &[&str]) -> Snap {
    let mut host = Host::new(None);
    let s = &mut host.session;
    for t in setup {
        assert!(matches!(s.eval_input(t), InputResult::Ok { .. }), "forarbeid {t}");
    }
    let before = ids(s);
    let mut result = s.eval_input_with(text, Sliders::Reject);
    let mut accepted = "ja".to_string();
    if let InputResult::Error { error, .. } = &result
        && error.code.starts_with("geo.undefinedName")
    {
        result = s.eval_input_with(text, Sliders::Create);
        accepted = "ja (glider-knapp)".into();
    }
    let answer = match &result {
        InputResult::Ok { object } => describe(object),
        InputResult::Error { error, .. } => {
            accepted = format!("NEI {}", error.code);
            String::new()
        }
    };
    snap(&mut host, &before, accepted, answer)
}

fn row_text(row: &skolecas_api::CasRowDto) -> String {
    let mut a = row.output.as_ref().map(|o| o.text.clone()).unwrap_or_default();
    if let Some(e) = &row.error {
        a += &format!(" [feil {}]", e.code);
    }
    if row.number_only {
        a += " [numberOnly]";
    }
    if row.equation {
        a += " [likning]";
    }
    if row.figure {
        a += " [figur]";
    }
    a
}

/// Øyet vises i UI bare når raden er `ok` eller alt vist, og ikke `numberOnly`
/// (`ui/src/components/CasPanel.tsx:338`).
fn eye_in_ui(row: &skolecas_api::CasRowDto) -> bool {
    (row.status == CasStatus::Ok || row.shown) && !row.number_only
}

/// CAS: Enter (modus `exact`), så øyet (med «Lag glider» om det trengs). Gir tilstanden etter
/// Enter, etter øyet, og om forarbeidet eller øyet trengte en vei UI-et ikke har.
fn cas(text: &str, setup: &[&str]) -> (Snap, Snap, Vec<String>) {
    let mut host = Host::new(None);
    let mut forced = Vec::new();
    for (i, t) in setup.iter().enumerate() {
        let s = &mut host.session;
        assert!(
            matches!(s.cas_eval(i + 1, t, CasMode::Exact), CasResult::Ok { .. }),
            "forarbeid {t}"
        );
        let row = s.cas_rows()[i].clone();
        if !row.shown {
            if !eye_in_ui(&row) {
                forced.push(t.to_string());
            }
            let _ = s.cas_show_with(i + 1, true, Sliders::Create);
        }
    }
    let n = setup.len() + 1;
    let before = ids(&host.session);
    let result = host.session.cas_eval(n, text, CasMode::Exact);
    let (accepted, answer) = match &result {
        CasResult::Ok { row } => {
            let mut acc = if row.status == CasStatus::Ok { "ja" } else { "rad-feil" }.to_string();
            if row.shown {
                acc += " (vist)";
            }
            (acc, row_text(row))
        }
        CasResult::Error { error, .. } => (format!("NEI {}", error.code), String::new()),
    };
    let enter = snap(&mut host, &before, accepted, answer);
    // `snap` kan ha flyttet glidere/punkter; ta øyet i en ny, lik økt.
    let mut host = Host::new(None);
    for (i, t) in setup.iter().enumerate() {
        let s = &mut host.session;
        s.cas_eval(i + 1, t, CasMode::Exact);
        if !s.cas_rows()[i].shown {
            let _ = s.cas_show_with(i + 1, true, Sliders::Create);
        }
    }
    let before = ids(&host.session);
    let s = &mut host.session;
    let eye = match s.cas_eval(n, text, CasMode::Exact) {
        CasResult::Error { .. } => "-".to_string(),
        CasResult::Ok { row } if row.shown => "allerede vist".into(),
        CasResult::Ok { row } => {
            let ui = if eye_in_ui(&row) { "" } else { " [UI: intet øye]" };
            let r = match s.cas_show(n, true) {
                CasResult::Ok { .. } => "ja".to_string(),
                CasResult::Error { error, .. } if error.code.starts_with("geo.undefinedName") => {
                    match s.cas_show_with(n, true, Sliders::Create) {
                        CasResult::Ok { .. } => "ja (glider-knapp)".into(),
                        CasResult::Error { error, .. } => format!("NEI {}", error.code),
                    }
                }
                CasResult::Error { error, .. } => format!("NEI {}", error.code),
            };
            format!("{r}{ui}")
        }
    };
    let row = s.cas_rows().get(n - 1).map(row_text).unwrap_or_default();
    let shown = snap(&mut host, &before, eye, row);
    (enter, shown, forced)
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

#[test]
fn spike_input_parity() {
    let mut lines = vec![
        "| inndata | forarbeid | U godtatt | U nye objekter | U 2D/3D | U dynamikk | U andre | C Enter | C svar | C nye etter Enter | C 2D/3D etter Enter | C øye | C rad etter øye | C nye etter øye | C 2D/3D etter øye | C dynamikk | C andre | forarbeid uten UI-vei |".to_string(),
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|".to_string(),
    ];
    for (setup, text) in CASES {
        let u = explore(text, setup);
        let (e, o, forced) = cas(text, setup);
        let row = [
            format!("`{}`", cell(text)),
            cell(&setup.join("; ")),
            u.accepted,
            cell(&u.fresh.join("; ")),
            format!("{}/{}", u.d2, u.d3),
            u.dynamic,
            cell(&u.old.join("; ")),
            e.accepted,
            cell(&e.answer),
            cell(&e.fresh.join("; ")),
            format!("{}/{}", e.d2, e.d3),
            o.accepted,
            cell(&o.answer),
            cell(&o.fresh.join("; ")),
            format!("{}/{}", o.d2, o.d3),
            o.dynamic,
            cell(&o.old.join("; ")),
            cell(&forced.join("; ")),
        ];
        let _ = &u.answer;
        lines.push(format!("| {} |", row.join(" | ")));
    }
    let table = lines.join("\n");
    println!("{table}");
    if let Ok(path) = std::env::var("SPIKE_OUT") {
        std::fs::write(path, &table).unwrap();
    }
}
