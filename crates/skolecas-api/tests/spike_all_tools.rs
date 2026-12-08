//! SPIKE (flettes ikke): hva skjer når hvert av de 46 planverktøyene brukes i CAS-delappen?
//! Kjøres med `cargo nextest run -p skolecas-api --test spike_all_tools --no-capture`.
//! Testen feiler aldri; den skriver en rapport per verktøy.

use skolecas_api::{CasMode, CasResult, Session, ToolClick, ToolResult, ToolStatus};
use skolecas_geo::Definition;
use std::collections::BTreeMap;

type P = (f64, f64);
type Objects = BTreeMap<String, (String, String, String)>;

fn click(s: &mut Session, app: &str, tool: &str, (x, y): P) -> ToolResult {
    s.tool_click(&ToolClick {
        app: app.into(),
        tool: tool.into(),
        view: "graphics".into(),
        x,
        y,
        units_per_px: 0.02,
        object: None,
        x_range: Some([-10.0, 10.0]),
    })
}

/// Oppsett med CAS-verktøy (slik eleven ville laget det i CAS-fanen).
fn setup(s: &mut Session, app: &str, steps: &[(&str, &[P], Option<&str>)]) {
    for (tool, at, value) in steps {
        let mut last = None;
        for &p in *at {
            last = Some(click(s, app, tool, p));
        }
        if let (Some(v), Some(r)) = (value, &last)
            && r.status == ToolStatus::NeedsValue
        {
            last = Some(s.tool_value(v));
        }
        let r = last.unwrap();
        assert_eq!(r.status, ToolStatus::Created, "oppsett {tool}: {r:?}");
    }
}

struct Case {
    tool: &'static str,
    setup: Vec<(&'static str, &'static [P], Option<&'static str>)>,
    clicks: Vec<P>,
    value: Option<&'static str>,
}

fn case(tool: &'static str, clicks: &[P]) -> Case {
    Case { tool, setup: vec![], clicks: clicks.to_vec(), value: None }
}

const CIRCLE: (&str, &[P], Option<&str>) = ("circle", &[(0.0, 0.0), (4.0, 0.0)], None);
const LINE_X: (&str, &[P], Option<&str>) = ("line", &[(-5.0, 0.0), (5.0, 0.0)], None);
const TRI: (&str, &[P], Option<&str>) =
    ("polygon", &[(1.0, 1.0), (3.0, 1.0), (2.0, 3.0), (1.0, 1.0)], None);

fn cases() -> Vec<Case> {
    let tri = [(0.0, 0.0), (4.0, 0.0), (1.0, 3.0)];
    let mut v = vec![
        Case { setup: vec![("point", &[(1.0, 1.0)], None)], ..case("move", &[(1.0, 1.0)]) },
        case("point", &[(1.5, 2.5)]),
        Case { setup: vec![CIRCLE], ..case("pointOnObject", &[(0.0, 4.0)]) },
        Case {
            setup: vec![CIRCLE, ("line", &[(-5.0, 1.0), (5.0, 1.0)], None)],
            ..case("intersect", &[(0.0, -4.0), (-2.0, 1.0)])
        },
        case("midpoint", &[(0.0, 0.0), (4.0, 2.0)]),
        case("line", &[(0.0, 0.0), (4.0, 2.0)]),
        case("segment", &[(0.0, 0.0), (4.0, 2.0)]),
        Case { value: Some("3"), ..case("segmentFixed", &[(0.0, 0.0)]) },
        case("ray", &[(0.0, 0.0), (4.0, 2.0)]),
        case("vector", &[(0.0, 0.0), (4.0, 2.0)]),
        Case { setup: vec![LINE_X], ..case("parallel", &[(2.0, 0.0), (1.0, 3.0)]) },
        Case { setup: vec![LINE_X], ..case("perpendicular", &[(2.0, 0.0), (1.0, 3.0)]) },
        case("perpBisector", &[(0.0, 0.0), (4.0, 2.0)]),
        case("angleBisector", &[(4.0, 0.0), (0.0, 0.0), (0.0, 4.0)]),
        Case { setup: vec![CIRCLE], ..case("tangents", &[(0.0, -4.0), (8.0, 0.0)]) },
        case("polygon", &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (0.0, 0.0)]),
        Case { value: Some("5"), ..case("regularPolygon", &[(0.0, 0.0), (2.0, 0.0)]) },
        case("circle", &[(0.0, 0.0), (4.0, 0.0)]),
        Case { value: Some("3"), ..case("circleRadius", &[(0.0, 0.0)]) },
        case("circle3", &tri),
        case("angle", &[(4.0, 0.0), (0.0, 0.0), (0.0, 4.0)]),
        case("distance", &[(0.0, 0.0), (3.0, 4.0)]),
        Case { setup: vec![TRI], ..case("area", &[(2.0, 1.5)]) },
        Case {
            setup: vec![("line", &[(0.0, 0.0), (4.0, 2.0)], None)],
            ..case("slope", &[(2.0, 1.0)])
        },
        Case { setup: vec![TRI, LINE_X], ..case("reflect", &[(2.0, 1.5), (0.0, 0.0)]) },
        Case { setup: vec![TRI], value: Some("90°"), ..case("rotate", &[(2.0, 1.5), (0.0, 0.0)]) },
        Case {
            setup: vec![TRI, ("vector", &[(0.0, -3.0), (2.0, -3.0)], None)],
            ..case("translate", &[(2.0, 1.5), (1.0, -3.0)])
        },
        Case { setup: vec![TRI], value: Some("2"), ..case("dilate", &[(2.0, 1.5), (0.0, 0.0)]) },
        case("slider", &[(2.0, 2.0)]),
        case("ellipse", &[(-2.0, 0.0), (2.0, 0.0), (0.0, 3.0)]),
        case("hyperbola", &[(-2.0, 0.0), (2.0, 0.0), (3.0, 1.0)]),
        Case {
            setup: vec![("line", &[(-5.0, -1.0), (5.0, -1.0)], None)],
            ..case("parabola", &[(0.0, -1.0), (0.0, 1.0)])
        },
        case("conic5", &[(0.0, 2.0), (2.0, 0.0), (0.0, -2.0), (-2.0, 0.0), (1.0, 1.7)]),
        Case {
            setup: vec![
                CIRCLE,
                ("pointOnObject", &[(0.0, 4.0)], None),
                ("midpoint", &[(0.0, 4.0), (8.0, 0.0)], None),
            ],
            ..case("locus", &[(4.0, 2.0), (0.0, 4.0)])
        },
        case("median", &tri),
        case("centroid", &tri),
        case("circumcenter", &tri),
        case("incenter", &tri),
        case("incircle", &tri),
        case("arc", &[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)]),
        case("arc3", &tri),
        case("sector", &[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)]),
        case("sector3", &tri),
        case("semicircle", &[(0.0, 0.0), (4.0, 0.0)]),
        case("compass", &[(0.0, 0.0), (3.0, 0.0), (5.0, 5.0)]),
        Case { value: Some("Hei"), ..case("text", &[(1.0, 1.0)]) },
    ];
    // Variant: ett klikk rett i krysset.
    v.push(Case {
        setup: vec![CIRCLE, ("line", &[(-5.0, 1.0), (5.0, 1.0)], None)],
        ..case("intersect", &[(15f64.sqrt(), 1.0)])
    });
    v
}

/// Objektene som navn -> (type, definisjon, verdi).
fn objects(s: &Session) -> Objects {
    let c = s.construction();
    c.objects()
        .map(|o| {
            let def = c
                .definition_expr(o.id)
                .map(|e| skolecas_expr::to_text(&e))
                .unwrap_or_else(|e| format!("<{e:?}>"));
            (o.name.clone(), (format!("{:?}", o.kind), def, short(&format!("{:?}", o.value))))
        })
        .collect()
}

fn short(s: &str) -> String {
    let s: String = s.chars().take(160).collect();
    s
}

fn status(r: &ToolResult) -> String {
    let mut t = format!("{:?}", r.status);
    if let Some(e) = &r.error {
        t += &format!("({e:?})");
    }
    t
}

fn run(app: &str, c: &Case) -> (Session, Vec<String>, Objects) {
    let mut s = Session::new();
    setup(&mut s, app, &c.setup);
    let before = objects(&s);
    let mut log = Vec::new();
    let mut last = None;
    for &p in &c.clicks {
        let r = click(&mut s, app, c.tool, p);
        log.push(status(&r));
        last = Some(r);
    }
    if let (Some(v), Some(r)) = (c.value, &last)
        && r.status == ToolStatus::NeedsValue
    {
        let r = s.tool_value(v);
        log.push(format!("tool_value({v}) -> {}", status(&r)));
    }
    (s, log, before)
}

fn main_report(c: &Case) {
    println!("\n=== {} ===", c.tool);
    // Uten CAS: hva verktøyet lager før adopt.
    let (g, glog, gbefore) = run("geometry", c);
    let gafter = objects(&g);
    let made: Vec<String> = gafter
        .iter()
        .filter(|(n, _)| !gbefore.contains_key(*n))
        .map(|(n, (k, d, _))| format!("{n}:{k} [{d}]"))
        .collect();
    println!("geometri-klikk: {}", glog.join(" | "));
    println!("lager {} objekt(er): {}", made.len(), made.join("; "));

    let (mut s, log, before) = run("cas", c);
    let rows_before = c.setup.len();
    println!("cas-klikk: {}", log.join(" | "));
    let after = objects(&s);
    let kept: Vec<String> = after
        .iter()
        .filter(|(n, _)| !before.contains_key(*n))
        .map(|(n, (k, _, _))| format!("{n}:{k}"))
        .collect();
    println!("igjen i CAS: {}", kept.join(", "));
    let lost: Vec<String> = gafter
        .iter()
        .filter(|(n, _)| !gbefore.contains_key(*n) && !after.contains_key(*n))
        .map(|(n, (k, _, _))| format!("{n}:{k}"))
        .collect();
    if !lost.is_empty() {
        println!("SLETTET av adopt (navn fra geometri-kjøringen): {}", lost.join(", "));
    }
    let rows = s.cas_rows();
    let new_rows: Vec<_> = rows.iter().skip(rows_before).collect();
    if new_rows.is_empty() {
        println!("INGEN ny CAS-rad");
    }
    for r in &new_rows {
        println!(
            "rad {}: input=`{}` output={:?} error={:?} shown={} figure={} nye={:?}",
            r.row,
            r.input,
            r.output.as_ref().map(|o| o.text.clone()),
            r.error.as_ref().map(|e| e.code.clone()),
            r.shown,
            r.figure,
            r.new_points.as_ref().map(|m| m.message.clone())
        );
    }
    // Rundtur: bygg alt på nytt fra radtekstene i en ny økt, med frie punkter uten egen rad først.
    let all_rows: Vec<String> = rows.iter().map(|r| r.input.clone()).collect();
    let defined: Vec<String> = rows.iter().filter_map(|r| r.graphics_name()).collect();
    let mut t = Session::new();
    let mut n = 1;
    for o in s.construction().objects() {
        if let Definition::FreePoint { x, y } = o.definition
            && !defined.contains(&o.name)
        {
            t.cas_eval(n, &format!("{} = ({x}, {y})", o.name), CasMode::Exact);
            t.cas_show(n, true);
            n += 1;
        }
    }
    for text in &all_rows {
        if let CasResult::Error { error, .. } = t.cas_eval(n, text, CasMode::Exact) {
            println!("rundtur: `{text}` gir feil {}", error.code);
        } else if let CasResult::Error { error, .. } = t.cas_show(n, true) {
            println!("rundtur: `{text}` kan ikke vises: {}", error.code);
        } else if let Some(e) = t.cas_rows()[n - 1].error.clone() {
            println!("rundtur: `{text}` radfeil {}", e.code);
        }
        n += 1;
    }
    let replay = objects(&t);
    for (name, (k, d, val)) in &after {
        match replay.get(name) {
            None => println!("rundtur: {name} ({k}) MANGLER"),
            Some((k2, _, v2)) if k2 != k || v2 != val => {
                println!("rundtur: {name} ULIK\n  før:  {k} [{d}] {val}\n  etter: {k2} {v2}")
            }
            Some(_) => {}
        }
    }
    // Les raden inn igjen i samme økt.
    if let Some(r) = new_rows.last() {
        let input = r.input.clone();
        let row = r.row;
        match s.cas_eval(row, &input, CasMode::Exact) {
            CasResult::Ok { row } => {
                if row.error.is_some() {
                    println!("samme økt, ny utregning: feil {:?}", row.error.map(|e| e.code));
                }
            }
            CasResult::Error { error, .. } => {
                println!("samme økt, ny utregning: FEIL {}", error.code)
            }
        }
        let again = objects(&s);
        for (name, (_, _, val)) in &after {
            if let Some((_, _, v2)) = again.get(name)
                && v2 != val
            {
                println!("samme økt: {name} endret verdi");
            }
        }
    }
}

trait GraphicsName {
    fn graphics_name(&self) -> Option<String>;
}
impl GraphicsName for skolecas_api::CasRowDto {
    fn graphics_name(&self) -> Option<String> {
        self.defines.clone()
    }
}

#[test]
fn spike_all_tools() {
    for c in cases() {
        main_report(&c);
    }
}

/// Tilleggssjekker: `:=` i stedet for `=`, og om en glider er en glider etter adopt.
#[test]
fn spike_details() {
    let show = |rows: &[&str]| {
        let mut t = Session::new();
        for (i, text) in rows.iter().enumerate() {
            let e = t.cas_eval(i + 1, text, CasMode::Exact);
            let s = t.cas_show(i + 1, true);
            let row = &t.cas_rows()[i];
            println!(
                "`{text}`: eval_err={} show_err={} row_err={:?} out={:?}",
                matches!(e, CasResult::Error { .. }),
                match &s {
                    CasResult::Error { error, .. } => error.code.clone(),
                    _ => "-".into(),
                },
                row.error.as_ref().map(|e| e.code.clone()),
                row.output.as_ref().map(|o| o.text.clone())
            );
        }
        let names: Vec<String> =
            t.construction().objects().map(|o| format!("{}:{:?}", o.name, o.kind)).collect();
        println!("  objekter: {}", names.join(", "));
    };
    let pts = ["A = (0, 0)", "B = (4, 0)", "C = (1, 3)"];
    for extra in [
        "t = Mangekant(A, B, C)",
        "t := Mangekant(A, B, C)",
        "s := Sektor(A, B, C)",
        "D = Midtpunkt(A, B)",
        "D := Midtpunkt(A, B)",
        "v = Vinkel(B, A, C)",
        "trekant1 = Mangekant(A, B, C)",
        "trekant1 := Mangekant(A, B, C)",
        "trekant = Mangekant(A, B, C)",
    ] {
        let mut rows = pts.to_vec();
        rows.push(extra);
        show(&rows);
    }
    show(&["A = (0, 0)", "B = (4, 0)", "t := Mangekant(A, B, C)", "C = (1, 3)"]);
    show(&[
        "A = (0, 0)",
        "B = (4, 0)",
        "C = (1, 3)",
        "t := Mangekant(A, B, C)",
        "f = Linje(A, B)",
        "u := Speil(t, f)",
    ]);
    // Glideren.
    let mut s = Session::new();
    click(&mut s, "cas", "slider", (2.0, 2.0));
    let o = s.construction().objects().next().unwrap();
    println!("glider etter adopt: slider={:?}", o.slider.is_some());
    s.cas_eval(2, "1 + 1", CasMode::Exact);
    let o = s.construction().objects().next().unwrap();
    println!("glider etter ny rad: slider={:?} def={:?}", o.slider.is_some(), o.definition);
    // Verdispørsmål i CAS: ingen rad, men angrer ett steg begge?
    let mut s = Session::new();
    click(&mut s, "cas", "circleRadius", (0.0, 0.0));
    s.tool_value("3");
    println!(
        "sirkel med radius: rader={} objekter={}",
        s.cas_rows().len(),
        s.construction().objects().count()
    );
    s.undo();
    println!("  etter angre: objekter={}", s.construction().objects().count());
}
