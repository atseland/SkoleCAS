//! Bildebudsjettet under draing og glidere: `cargo run --release -p skolecas-api --example
//! bench_interaktiv [a|b|c|d|e|f|g]`. Se docs/ytelse.md.

mod bench_felles;

use std::fmt::Write as _;

use bench_felles::{Step, call, host, id_of, input, release, step, viewport};
use serde_json::json;
use skolecas_api::Host;

const STEPS: usize = 120;

/// Glidertrinn `i`: alltid en ny verdi, så ingen hukommelse treffer av seg selv.
fn value(i: usize) -> f64 {
    let t = (i as f64 * 0.6180339887498949).fract();
    // Nær forrige verdi, slik som under draing, men aldri den samme.
    0.5 + 2.0 * (i as f64 / STEPS as f64) + 0.001 * t
}

fn slider(host: &mut Host, name: &str) -> u64 {
    let id = input(host, &format!("{name} = 1"));
    let patch = json!({ "id": id, "patch": { "sliderStep": 0.0001 } });
    call(host, "update_object", patch);
    assert!(host.session.object(id).is_some_and(|o| o.slider.is_some()), "{name} har ingen glider");
    id
}

/// To drag over de samme verdiene: første gang er alt nytt, andre gang er verdiene sett før.
fn slide(host: &mut Host, id: u64, draw: (&str, serde_json::Value), title: &str) {
    for (gesture, label) in [(1, "nye verdier"), (2, "verdiene sett før")] {
        let mut out = Step::default();
        for i in 0..STEPS {
            let args = json!({ "id": id, "value": value(i), "gesture": gesture });
            step(host, &mut out, ("set_slider", args), (draw.0, draw.1.clone()));
        }
        release(host, &mut out, (draw.0, draw.1.clone()));
        out.print(&format!("{title} – {label}"));
    }
}

fn scenario_a() {
    let mut h = host();
    let a = slider(&mut h, "a");
    for text in [
        "f(x) = a*x^3 - 3x",
        "g(x) = Deriver(f)",
        "I = Integral(f, 0, a)",
        "L = Løs(f(x) = a)",
        "N = Nullpunkt(f)",
        "P = (1, f(1))",
        "t = Tangent(P, f)",
    ] {
        input(&mut h, text);
    }
    for name in ["g", "I", "L", "t"] {
        let o = h.session.object(id_of(&h, name)).expect("objektet");
        assert!(o.error.is_none(), "{name}: {:?}", o.error);
        println!("{}", o.text);
    }
    let draw = ("draw_list", json!({ "view": "graphics", "viewport": viewport() }));
    slide(&mut h, a, draw, "(a) glider a: f, Deriver, Integral, Løs, Nullpunkt, tangent");
}

/// Omtrent 200 objekter: grupper med omsirkler, mangekanter, midtpunkter, normaler og skjæringer.
/// Alle gruppene deler punktet `H`; punktet `Q` hører bare til den første.
fn geometry(h: &mut Host) -> (u64, u64) {
    let hub = input(h, "H = (0.3, 0.2)");
    let mut local = 0;
    for g in 0..15 {
        let (cx, cy) = (f64::from(g % 5) * 4.0 - 8.0, f64::from(g / 5) * 4.0 - 4.0);
        let mut text = String::new();
        let mut add = |h: &mut Host, def: &str| {
            text.clear();
            let _ = write!(text, "{def}");
            input(h, &text)
        };
        let p = add(h, &format!("P_{{{g}}} = ({}, {})", cx + 1.0, cy));
        add(h, &format!("Q_{{{g}}} = ({}, {})", cx - 1.0, cy + 0.5));
        add(h, &format!("R_{{{g}}} = ({}, {})", cx, cy + 1.6));
        if g == 0 {
            local = p;
        }
        add(h, &format!("c_{{{g}}} = Sirkel(P_{{{g}}}, Q_{{{g}}}, R_{{{g}}})"));
        add(h, &format!("v_{{{g}}} = Mangekant(P_{{{g}}}, Q_{{{g}}}, R_{{{g}}}, H)"));
        add(h, &format!("M_{{{g}}} = Midtpunkt(P_{{{g}}}, H)"));
        add(h, &format!("l_{{{g}}} = Linje(H, R_{{{g}}})"));
        add(h, &format!("m_{{{g}}} = Midtnormal(P_{{{g}}}, Q_{{{g}}})"));
        add(h, &format!("S_{{{g}}} = Skjæring(c_{{{g}}}, l_{{{g}}}, 1)"));
        add(h, &format!("T_{{{g}}} = Skjæring(l_{{{g}}}, m_{{{g}}})"));
        add(h, &format!("s_{{{g}}} = Linjestykke(M_{{{g}}}, T_{{{g}}})"));
        add(h, &format!("d_{{{g}}} = Avstand(M_{{{g}}}, T_{{{g}}})"));
        add(h, &format!("o_{{{g}}} = Sirkel(M_{{{g}}}, Q_{{{g}}})"));
    }
    println!("geometri: {} objekter", h.session.construction().len());
    (hub, local)
}

fn scenario_b() {
    let mut h = host();
    let (hub, local) = geometry(&mut h);
    let draw = ("draw_list", json!({ "view": "graphics", "viewport": viewport() }));
    for (gesture, id, from, label) in
        [(1, hub, (0.3, 0.2), "punkt alt bygger på"), (2, local, (-7.0, -4.0), "punkt i én gruppe")]
    {
        let mut out = Step::default();
        for i in 0..STEPS {
            let t = i as f64 * 0.01;
            let args = json!({ "id": id, "x": from.0 + t, "y": from.1 + t * 0.5,
                               "unitsPerPx": 0.02, "gesture": gesture });
            step(&mut h, &mut out, ("move_point", args), (draw.0, draw.1.clone()));
        }
        release(&mut h, &mut out, (draw.0, draw.1.clone()));
        out.print(&format!("(b) draing i 200-objekters konstruksjon – {label}"));
    }
}

/// 10 000 celler som bygger på glideren: 1000 rader × 10 kolonner.
fn sheet(h: &mut Host) {
    let mut text = String::new();
    for r in 1..=1000 {
        let _ = write!(text, "{r}");
        let _ = write!(text, "\t=A{r}*a");
        let _ = write!(text, "\t=B{r}^2");
        let _ = write!(text, "\t=C{r}+A{r}");
        if r == 1 {
            let _ = write!(text, "\t=D1");
        } else {
            let _ = write!(text, "\t=E{}+B{r}", r - 1);
        }
        for col in ["E", "F", "G", "H", "I"] {
            let _ = write!(text, "\t={col}{r}+a");
        }
        text.push('\n');
    }
    h.session.sheet_paste("A1", &text).expect("innliming");
    assert_eq!(h.session.construction().export_sheet().len(), 10_000);
}

fn scenario_c() {
    let mut h = host();
    let a = slider(&mut h, "a");
    sheet(&mut h);
    // Utsnittet regnearkpanelet henter.
    let draw = ("sheet_view", json!({ "row": 0, "rows": 40, "col": 0, "cols": 12 }));
    slide(&mut h, a, draw, "(c) 10 000 celler som bruker glideren");
}

fn scenario_d() {
    let mut h = host();
    let a = slider(&mut h, "a");
    input(&mut h, "s(x, y) = a*sin(x)*cos(y)");
    input(&mut h, "k = Kurve(a*cos(t), sin(t), t, 0, 6)");
    let draw =
        ("scene3", json!({ "view": skolecas_space::ViewBox::default(), "quality": "coarse" }));
    let (.., scene) = call(&mut h, draw.0, draw.1.clone());
    assert!(scene["items"].as_array().is_some_and(|i| i.iter().any(|i| i["type"] == "mesh")));
    slide(&mut h, a, draw, "(d) 3D-flate med glider, grov kvalitet");
}

/// Tyngre symbolske kommandoer enn i (a): likninger uten formel og integraler uten antiderivert.
fn scenario_e() {
    let mut h = host();
    let a = slider(&mut h, "a");
    for text in [
        "f(x) = sin(x) + a*x/5",
        "L = NLøs(f(x) = 0.3, x)",
        "I = Integral(sin(x^2), 0, a)",
        "K = Løs(x^5 - x = a)",
        "h(x) = Deriver(x^3*sin(a*x)*e^x, x, 4)",
        "J = Integral(x^4*e^(a*x), x)",
        "F = Faktoriser(x^6 - a*x^2)",
        "N = Ekstremalpunkt(f)",
    ] {
        match h.session.eval_input(text) {
            skolecas_api::InputResult::Ok { object } => {
                println!("{} {:?}", object.text, object.error)
            }
            other => println!("{text}: utelatt ({other:?})"),
        }
    }
    let draw = ("draw_list", json!({ "view": "graphics", "viewport": viewport() }));
    slide(&mut h, a, draw, "(e) tunge symbolske kommandoer");
}

/// Mange kurver som ikke avhenger av det som dras.
fn scenario_f() {
    let mut h = host();
    let a = slider(&mut h, "a");
    for k in 1..=4 {
        input(&mut h, &format!("x^4 + y^4 - {k}*x^2 - y^2 + sin(x*y) = {k}"));
    }
    for k in 1..=12 {
        input(&mut h, &format!("f_{k}(x) = sin({k}*x) + x/{k}"));
    }
    input(&mut h, "P = (a, 1)");
    let draw = ("draw_list", json!({ "view": "graphics", "viewport": viewport() }));
    slide(&mut h, a, draw, "(f) glider ved siden av 4 implisitte kurver og 12 grafer");
}

// --- locus ---
/// Drar `id` i 120 steg fra `from`, `step` per steg.
fn drag(h: &mut Host, gesture: u64, id: u64, from: (f64, f64), step_by: (f64, f64), title: &str) {
    let draw = ("draw_list", json!({ "view": "graphics", "viewport": viewport() }));
    let mut out = Step::default();
    for i in 0..STEPS {
        let t = i as f64;
        let args = json!({ "id": id, "x": from.0 + t * step_by.0, "y": from.1 + t * step_by.1,
                           "unitsPerPx": 0.02, "gesture": gesture });
        step(h, &mut out, ("move_point", args), (draw.0, draw.1.clone()));
    }
    release(h, &mut out, (draw.0, draw.1.clone()));
    out.print(title);
}

/// Geometriske steder: et enkelt, et med en lengre kjede, og noen i en stor konstruksjon.
fn scenario_g() {
    let mut h = host();
    let a = slider(&mut h, "a");
    for text in [
        "O = (0, 0)",
        "c = Sirkel(O, 2 + a/4)",
        "A = PunktPå(c, 1)",
        "B = (5, 0)",
        "M = Midtpunkt(A, B)",
        "s = GeometriskSted(M, A)",
        // En lengre kjede: normalen til AB gjennom midtpunktet møter radien gjennom A.
        "r = Linje(O, A)",
        "m = Midtnormal(A, B)",
        "S = Skjæring(r, m)",
        "k = GeometriskSted(S, A)",
    ] {
        input(&mut h, text);
    }
    let draw = ("draw_list", json!({ "view": "graphics", "viewport": viewport() }));
    let b = id_of(&h, "B");
    drag(
        &mut h,
        11,
        b,
        (5.0, 0.0),
        (0.01, 0.005),
        "(g) to steder, draing av et punkt de bygger på",
    );
    let driver = id_of(&h, "A");
    drag(&mut h, 12, driver, (2.0, 0.5), (-0.02, 0.01), "(g) to steder, draing av driveren");
    slide(&mut h, a, draw, "(g) to steder, glider som endrer sirkelen");

    let mut h = host();
    let (hub, _) = geometry(&mut h);
    for text in [
        "A = PunktPå(c_{0}, 1)",
        "N = Midtpunkt(A, H)",
        "s = GeometriskSted(N, A)",
        "L = Linje(A, H)",
        "T = Skjæring(L, m_{0})",
        "t = GeometriskSted(T, A)",
    ] {
        input(&mut h, text);
    }
    drag(&mut h, 13, hub, (0.3, 0.2), (0.01, 0.005), "(g) to steder i 196-objekters konstruksjon");

    // Verste slaget: et numerisk grafsøk for hver verdi av driveren.
    let mut h = host();
    let a = slider(&mut h, "a");
    for text in [
        "b = 1",
        "f(x) = x^3 - 3*b*x + a",
        "E = Ekstremalpunkt(f, 1, -20, 20)",
        "s = GeometriskSted(E, b)",
    ] {
        input(&mut h, text);
    }
    let draw = ("draw_list", json!({ "view": "graphics", "viewport": viewport() }));
    slide(&mut h, a, draw, "(g) sted gjennom et numerisk ekstremalpunktsøk");
}
// --- /locus ---

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let run = |name: &str| wanted.is_empty() || wanted.iter().any(|w| w == name);
    println!("{STEPS} steg per bevegelse, 1200×800");
    if run("a") {
        scenario_a();
    }
    if run("b") {
        scenario_b();
    }
    if run("c") {
        scenario_c();
    }
    if run("d") {
        scenario_d();
    }
    if run("e") {
        scenario_e();
    }
    if run("f") {
        scenario_f();
    }
    // --- locus ---
    if run("g") {
        scenario_g();
    }
}
