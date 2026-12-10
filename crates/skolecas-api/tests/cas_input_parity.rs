//! Én flate (docs/en-flate.md): det eleven skriver i en CAS-rad, skal gi det samme i grafikken
//! som det Utforsk ga. Hver inndata kjøres begge veier i hver sin ferske økt: raden skal stå uten
//! feil, tegne like mange objekter i 2D og 3D, og følge med når glidere og frie punkter flyttes.
//! Utforsk er fasiten så lenge den finnes; tilfellene som bevisst er ulike, står i `DIFFERENT`.

use serde_json::{Value, json};
use skolecas_api::{
    CasMode, CasResult, CasStatus, Host, InputResult, Session, SurfaceKind, Viewport, rpc,
};
use skolecas_geo::Sliders;

const VP: Viewport =
    Viewport { xmin: -10.0, xmax: 10.0, ymin: -7.5, ymax: 7.5, width_px: 800.0, height_px: 600.0 };

/// (forarbeid, inndata). Forarbeidet skrives samme vei som inndataen.
const CASES: &[(&[&str], &str)] = &[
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
    (&["f(x) = x^3 - x"], "Nullpunkt(f)"),
    (&["f(x) = x^3 - 3x"], "Ekstremalpunkt(f)"),
    (&[], "Løs(x^2 = 4)"),
    (&["F = (-2, 0)", "G = (2, 0)", "P = (0, 2)"], "k = Ellipse(F, G, P)"),
    (
        &["A = (0, 0, 1)", "B = (1, 0, 1)", "C = (0, 1, 1)", "D = (2, 3, 0)", "E = (2, 3, 4)"],
        "S = Skjæring(Plan(A, B, C), Linje(D, E))",
    ),
    (&[], "p = NLøsODE(y' = a y; 0, 1, 2)"),
    (&["a = 1"], "p = NLøsODE(y' = a y; 0, 1, 2)"),
    (&[], "A = [[1, 2], [3, 4]]"),
    (&["A = [[1, 2], [3, 4]]"], "d = Determinant(A)"),
    (&["A = [[1, 2], [3, 4]]"], "B = A^(-1)"),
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
    (&[], "fart := 2"),
    (&["fart := 2"], "g(x) = fart x"),
    (&["A = (1, 1)"], "f(x) = x(A)*x"),
    (&["A = (1, 1)", "B = (3, 1)"], "s_1 = Linjestykke(A, B)"),
    (&["a = 3"], "L = {(1, 1), (2, a)}"),
    (&["M = (1, 0, 0)"], "k = Kule(M, 2)"),
    (&["P = (1, 1, 0)"], "g = Linje(P, (0, 0, 1))"),
    (&[], "z = sin(x) + cos(y)"),
    (&[], "Binomial(10, 0.5, 3, true)"),
    (&[], "q = InversNormal(0, 1, 0.975)"),
    (&[], "f(x) = Normal(0, 1, x, false)"),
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
    (&[], "a = 1000*1.03^10"),
    (&[], "b = sin(30)"),
];

/// Inndata der CAS bevisst gir noe annet enn Utforsk, med grunnen.
const DIFFERENT: &[(&str, &str)] = &[
    ("a = 2", "rene tall blir ikke objekter (en-flate.md)"),
    ("fart := 2", "rene tall blir ikke objekter (en-flate.md)"),
    ("r = Forklaringsgrad(f)", "rene tall blir ikke objekter; raden regner tallet"),
    (
        "Nullpunkt(f)",
        "forslag fra 0M, ikke vedtatt: en CAS-kommando svarer med løsningene og tegner ikke punkter",
    ),
    (
        "Ekstremalpunkt(f)",
        "forslag fra 0M, ikke vedtatt: en CAS-kommando svarer med løsningene og tegner ikke punkter",
    ),
];

/// Inndata som venter på valget om glidere ved Enter (Å4): en kommando motoren ikke regner, med
/// et navn som ikke er definert, står som feil til glideren finnes.
const AWAITS_SLIDERS: &[(&[&str], &str)] = &[(&[], "p = NLøsODE(y' = a y; 0, 1, 2)")];

/// Tilstanden etter en vei.
#[derive(Debug, PartialEq)]
struct Snap {
    /// Raden eller inndataen sto uten feil.
    ok: bool,
    error: String,
    d2: usize,
    d3: usize,
    /// Objekter fra forarbeidet som fikk annen farge eller ble skjult.
    old: Vec<String>,
    /// De nye objektene endret seg da glidere og frie punkter ble flyttet; `None` når det ikke
    /// var noe å flytte eller ingenting nytt.
    follows: Option<bool>,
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

fn draw3(host: &mut Host, fresh: &[u64]) -> usize {
    let scene = rpc::call(
        host,
        "scene3",
        json!({ "view": { "min": [-5, -5, -5], "max": [5, 5, 5] }, "quality": "coarse" }),
    )
    .unwrap();
    scene["items"]
        .as_array()
        .map(|a| a.iter().filter(|i| object_of(i).is_some_and(|id| fresh.contains(&id))).count())
        .unwrap_or_default()
}

fn values(s: &Session, fresh: &[u64]) -> Vec<String> {
    s.objects()
        .iter()
        .filter(|o| fresh.contains(&o.id))
        .map(|o| format!("{} {:?} {:?}", o.text, o.exact_value, o.decimal_value))
        .collect()
}

fn snap(host: &mut Host, before: &[u64], ok: bool, error: String) -> Snap {
    let s = &host.session;
    let fresh: Vec<u64> = ids(s).into_iter().filter(|id| !before.contains(id)).collect();
    let old = s
        .objects()
        .iter()
        .filter(|o| before.contains(&o.id) && (!o.visible || o.color.starts_with('#')))
        .map(|o| format!("{}: {} {}", o.name.clone().unwrap_or_default(), o.color, o.visible))
        .collect();
    let d2 = draw2(s, &fresh);
    let d3 = draw3(host, &fresh);
    let shown = values(&host.session, &fresh);
    let s = &mut host.session;
    let mut moved = false;
    for o in s.objects() {
        if let Some(slider) = &o.slider {
            moved |= s.set_slider(o.id, slider.value + 1.5, None);
        } else if before.contains(&o.id)
            && o.kind == skolecas_api::ObjectKind::Point
            && s.move_point(o.id, 2.5, -1.0, 0.02, Some(7))
        {
            s.release_gesture(Some(7));
            moved = true;
        }
    }
    let follows =
        (moved && !fresh.is_empty()).then(|| values(s, &fresh) != shown || draw2(s, &fresh) != d2);
    Snap { ok, error, d2: d2.len(), d3, old, follows }
}

/// En ferdig økt på flaten inndataen hører til: 3D-flaten når 2D-flaten avviser raden eller
/// forarbeidet som et romuttrykk, ellers 2D-flaten.
fn host_for(text: &str, setup: &[&str]) -> Host {
    let mut probe = Session::new();
    let in_space = setup.iter().copied().chain([text]).any(|t| {
        matches!(
            probe.eval_input_with(t, Sliders::Create),
            InputResult::Error { error, .. } if error.code.starts_with("plane.space")
        )
    });
    let mut host = Host::new(None);
    if in_space {
        host.session.set_surface(SurfaceKind::Space);
    }
    host
}

/// Utforsk; avvises inndataen for navn som ikke er definert, trykkes «Lag glider».
fn explore(text: &str, setup: &[&str]) -> (Snap, bool) {
    let mut host = host_for(text, setup);
    let s = &mut host.session;
    for t in setup {
        assert!(matches!(s.eval_input(t), InputResult::Ok { .. }), "forarbeid {t}");
    }
    let before = ids(s);
    let mut sliders = false;
    let mut result = s.eval_input_with(text, Sliders::Reject);
    if let InputResult::Error { error, .. } = &result
        && error.code.starts_with("geo.undefinedName")
    {
        result = s.eval_input_with(text, Sliders::Create);
        sliders = true;
    }
    let (ok, error) = match &result {
        InputResult::Ok { .. } => (true, String::new()),
        InputResult::Error { error, .. } => (false, error.code.clone()),
    };
    (snap(&mut host, &before, ok, error), sliders)
}

/// CAS: Enter. Trengte Utforsk glidere, trykkes øyet med «Lag glider» etterpå, siden glidere
/// ved Enter (Å4) venter på et valg.
fn cas(text: &str, setup: &[&str], sliders: bool) -> Snap {
    let mut host = host_for(text, setup);
    for (i, t) in setup.iter().enumerate() {
        let s = &mut host.session;
        assert!(
            matches!(s.cas_eval(i + 1, t, CasMode::Exact), CasResult::Ok { .. }),
            "forarbeid {t}"
        );
        if !s.cas_rows()[i].shown {
            let _ = s.cas_show_with(i + 1, true, Sliders::Create);
        }
    }
    let n = setup.len() + 1;
    let before = ids(&host.session);
    let s = &mut host.session;
    let (ok, error) = match s.cas_eval(n, text, CasMode::Exact) {
        CasResult::Ok { row } => {
            (row.status == CasStatus::Ok, row.error.map(|e| e.code).unwrap_or_default())
        }
        CasResult::Error { error, .. } => (false, error.code),
    };
    if sliders && ok && !s.cas_rows()[n - 1].shown {
        let _ = s.cas_show_with(n, true, Sliders::Create);
    }
    snap(&mut host, &before, ok, error)
}

#[test]
fn a_cas_row_draws_what_explore_drew() {
    let mut wrong = Vec::new();
    for (setup, text) in CASES {
        if DIFFERENT.iter().any(|(t, _)| t == text)
            || AWAITS_SLIDERS.iter().any(|(s, t)| (s, t) == (setup, text))
        {
            continue;
        }
        let (u, sliders) = explore(text, setup);
        let c = cas(text, setup, sliders);
        // En inndata Utforsk avviste, skal ikke regnes i CAS for å gi samme feil.
        let ok = c.ok || !u.ok;
        let same = (c.d2, c.d3, &c.old, c.follows) == (u.d2, u.d3, &u.old, u.follows);
        if !ok || !same {
            wrong.push(format!("{text} {setup:?}\n    Utforsk {u:?}\n    CAS     {c:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} ulike:\n{}", wrong.len(), wrong.join("\n"));
}
