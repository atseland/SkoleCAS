//! Hvert planverktøy brukt i CAS (docs/en-flate.md): én handling gir én rad uten feil, og raden
//! lager det samme som om eleven skrev den inn selv. Raden leses inn igjen til de samme objektene
//! i en ny økt (V3/V4), en ny utregning av raden flytter ingenting (V6), og ett angresteg fjerner
//! hele handlingen. Unntakene står i `DIFFERENT`, med grunnen.

use skolecas_api::{CasMode, CasResult, Session, ToolClick, ToolResult, ToolStatus};
use skolecas_geo::Definition;
use std::collections::BTreeMap;

type P = (f64, f64);
/// Navn -> (type, verdi).
type Objects = BTreeMap<String, (String, String)>;
type Step = (&'static str, &'static [P], Option<&'static str>);

fn click(s: &mut Session, tool: &str, (x, y): P) -> ToolResult {
    s.tool_click(&ToolClick {
        app: "cas".into(),
        tool: tool.into(),
        view: "graphics".into(),
        x,
        y,
        units_per_px: 0.02,
        object: None,
        x_range: Some([-10.0, 10.0]),
    })
}

/// Ett verktøy brukt til endes: klikkene, og tallet det spør etter.
fn act(s: &mut Session, (tool, at, value): Step) -> ToolResult {
    let mut last = None;
    for &p in at {
        last = Some(click(s, tool, p));
    }
    let mut last = last.expect("minst ett klikk");
    if let Some(v) = value
        && last.status == ToolStatus::NeedsValue
    {
        last = s.tool_value(v);
    }
    last
}

struct Case {
    setup: Vec<Step>,
    step: Step,
}

fn case(tool: &'static str, clicks: &'static [P]) -> Case {
    Case { setup: vec![], step: (tool, clicks, None) }
}

fn valued(tool: &'static str, clicks: &'static [P], value: &'static str) -> Case {
    Case { setup: vec![], step: (tool, clicks, Some(value)) }
}

const CIRCLE: Step = ("circle", &[(0.0, 0.0), (4.0, 0.0)], None);
const LINE_X: Step = ("line", &[(-5.0, 0.0), (5.0, 0.0)], None);
const TRI: Step = ("polygon", &[(1.0, 1.0), (3.0, 1.0), (2.0, 3.0), (1.0, 1.0)], None);
const TRIANGLE: &[P] = &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0)];
const TWO: &[P] = &[(0.0, 0.0), (4.0, 2.0)];
const RIGHT: &[P] = &[(4.0, 0.0), (0.0, 0.0), (0.0, 4.0)];
const ARC: &[P] = &[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)];

fn cases() -> Vec<Case> {
    vec![
        case("point", &[(1.5, 2.5)]),
        Case { setup: vec![CIRCLE], ..case("pointOnObject", &[(0.0, 4.0)]) },
        Case {
            setup: vec![CIRCLE, ("line", &[(-5.0, 1.0), (5.0, 1.0)], None)],
            ..case("intersect", &[(0.0, -4.0), (-2.0, 1.0)])
        },
        Case {
            setup: vec![CIRCLE, ("line", &[(-5.0, 1.0), (5.0, 1.0)], None)],
            ..case("intersect", &[(3.872983346207417, 1.0)])
        },
        case("midpoint", TWO),
        case("line", TWO),
        case("segment", TWO),
        valued("segmentFixed", &[(0.0, 0.0)], "3"),
        case("ray", TWO),
        case("vector", TWO),
        Case { setup: vec![LINE_X], ..case("parallel", &[(2.0, 0.0), (1.0, 3.0)]) },
        Case { setup: vec![LINE_X], ..case("perpendicular", &[(2.0, 0.0), (1.0, 3.0)]) },
        case("perpBisector", TWO),
        case("angleBisector", RIGHT),
        Case { setup: vec![CIRCLE], ..case("tangents", &[(0.0, -4.0), (8.0, 0.0)]) },
        case("polygon", &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (0.0, 0.0)]),
        valued("regularPolygon", &[(0.0, 0.0), (2.0, 0.0)], "5"),
        case("circle", &[(0.0, 0.0), (4.0, 0.0)]),
        valued("circleRadius", &[(0.0, 0.0)], "3"),
        case("circle3", TRIANGLE),
        case("angle", RIGHT),
        case("distance", &[(0.0, 0.0), (3.0, 4.0)]),
        Case { setup: vec![TRI], ..case("area", &[(2.0, 1.5)]) },
        Case {
            setup: vec![("line", &[(0.0, 0.0), (4.0, 2.0)], None)],
            ..case("slope", &[(2.0, 1.0)])
        },
        Case { setup: vec![TRI, LINE_X], ..case("reflect", &[(2.0, 1.5), (0.0, 0.0)]) },
        Case { setup: vec![TRI], step: ("rotate", &[(2.0, 1.5), (0.0, 0.0)], Some("90°")) },
        Case {
            setup: vec![TRI, ("vector", &[(0.0, -3.0), (2.0, -3.0)], None)],
            ..case("translate", &[(2.0, 1.5), (1.0, -3.0)])
        },
        Case { setup: vec![TRI], step: ("dilate", &[(2.0, 1.5), (0.0, 0.0)], Some("2")) },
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
        case("median", TRIANGLE),
        case("centroid", TRIANGLE),
        case("circumcenter", TRIANGLE),
        case("incenter", TRIANGLE),
        case("incircle", TRIANGLE),
        case("arc", ARC),
        case("arc3", TRIANGLE),
        case("sector", ARC),
        case("sector3", TRIANGLE),
        case("semicircle", &[(0.0, 0.0), (4.0, 0.0)]),
        case("compass", &[(0.0, 0.0), (3.0, 0.0), (5.0, 5.0)]),
        valued("text", &[(1.0, 1.0)], "Hei"),
    ]
}

/// Verktøy der CAS bevisst gir noe annet, med grunnen.
const DIFFERENT: &[(&str, &str)] = &[];

fn objects(s: &Session) -> Objects {
    s.construction()
        .objects()
        .map(|o| (o.name.clone(), (format!("{:?}", o.kind), format!("{:?}", o.value))))
        .collect()
}

/// Bygg alt på nytt fra radtekstene i en ny økt; frie punkter uten egen rad skrives først.
fn replay(s: &Session) -> Result<Objects, String> {
    let rows = s.cas_rows();
    let defined: Vec<String> = rows.iter().filter_map(|r| r.defines.clone()).collect();
    let mut t = Session::new();
    let mut texts = Vec::new();
    for o in s.construction().objects() {
        if let Definition::FreePoint { x, y } = o.definition
            && !defined.contains(&o.name)
        {
            texts.push(format!("{} := ({x}, {y})", o.name));
        }
    }
    texts.extend(rows.iter().map(|r| r.input.clone()));
    for (i, text) in texts.iter().enumerate() {
        let n = i + 1;
        if let CasResult::Error { error, .. } = t.cas_eval(n, text, CasMode::Exact) {
            return Err(format!("`{text}` gir feil {}", error.code));
        }
        if !t.cas_rows()[n - 1].shown
            && let CasResult::Error { error, .. } = t.cas_show(n, true)
        {
            return Err(format!("`{text}` kan ikke vises: {}", error.code));
        }
        if let Some(e) = &t.cas_rows()[n - 1].error {
            return Err(format!("`{text}` radfeil {}", e.code));
        }
    }
    Ok(objects(&t))
}

/// Det som er galt med verktøyet i CAS; tomt når alt stemmer.
fn check(c: &Case) -> Vec<String> {
    let mut s = Session::new();
    for &step in &c.setup {
        let r = act(&mut s, step);
        assert_eq!(r.status, ToolStatus::Created, "oppsett {}: {r:?}", step.0);
    }
    let (rows_before, objects_before) = (s.cas_rows().len(), objects(&s));
    let mut wrong = Vec::new();
    let r = act(&mut s, c.step);
    if r.status != ToolStatus::Created {
        return vec![format!("lager ingenting: {r:?}")];
    }
    let rows = s.cas_rows();
    let new: Vec<_> = rows.iter().skip(rows_before).collect();
    if new.len() != 1 {
        let texts: Vec<_> = new.iter().map(|r| r.input.as_str()).collect();
        wrong.push(format!("{} nye rader {texts:?}", new.len()));
    }
    for row in &new {
        if let Some(e) = &row.error {
            wrong.push(format!("`{}` har feil {}", row.input, e.code));
        }
    }
    let after = objects(&s);
    match replay(&s) {
        Err(e) => wrong.push(format!("rundtur: {e}")),
        Ok(again) if again != after => {
            for name in after.keys().chain(again.keys()).collect::<std::collections::BTreeSet<_>>()
            {
                if after.get(name) != again.get(name) {
                    wrong.push(format!(
                        "rundtur {name}: før {:?}, etter {:?}",
                        after.get(name),
                        again.get(name)
                    ));
                }
            }
        }
        Ok(_) => {}
    }
    // Ett angresteg fjerner hele handlingen, og gjør om gir den tilbake.
    if !s.undo() || objects(&s) != objects_before || s.cas_rows().len() != rows_before {
        wrong.push("ett angresteg fjerner ikke hele handlingen".into());
    }
    if !s.redo() || objects(&s) != after {
        wrong.push("gjør om gir ikke handlingen tilbake".into());
    }
    // En ny utregning av raden, slik den står, flytter ingenting.
    if let Some(row) = new.last() {
        let (n, input) = (row.row, row.input.clone());
        match s.cas_eval(n, &input, CasMode::Exact) {
            CasResult::Error { error, .. } => wrong.push(format!("ny utregning: {}", error.code)),
            CasResult::Ok { .. } if objects(&s) != after => {
                wrong.push("ny utregning endret objektene".into());
            }
            CasResult::Ok { .. } => {}
        }
        // Å slette raden fjerner alt handlingen laget: hjørner, de andre skjæringspunktene og
        // punktene som ble klikket fram.
        if !s.cas_delete(n) {
            wrong.push("raden kan ikke slettes".into());
        } else if objects(&s) != objects_before {
            let left: Vec<_> =
                objects(&s).into_keys().filter(|k| !objects_before.contains_key(k)).collect();
            wrong.push(format!("etter sletting står {left:?} igjen"));
        }
    }
    wrong
}

#[test]
fn every_tool_gives_one_row_that_makes_the_same_when_written() {
    let mut wrong = Vec::new();
    for c in cases() {
        if DIFFERENT.iter().any(|(tool, _)| *tool == c.step.0) {
            continue;
        }
        let problems = check(&c);
        if !problems.is_empty() {
            wrong.push(format!("{}:\n    {}", c.step.0, problems.join("\n    ")));
        }
    }
    assert!(wrong.is_empty(), "{} verktøy:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_slider_from_the_tool_stays_a_slider() {
    let mut s = Session::new();
    click(&mut s, "slider", (2.0, 2.0));
    assert!(s.construction().objects().next().unwrap().slider.is_some());
    s.cas_eval(2, "1 + 1", CasMode::Exact);
    assert!(s.construction().objects().next().unwrap().slider.is_some());
}
