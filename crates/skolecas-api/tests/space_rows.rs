//! 3D med CAS-loggen (docs/en-flate.md, bølge 3): hvert romverktøy gir én rad uten feil, raden
//! lager det samme når den skrives inn i en ny økt, ett angresteg fjerner hele handlingen, og å
//! slette raden fjerner alt handlingen laget. Skrevne 3D-objekter vises ved Enter, og en rad som
//! viser et fritt punkt i rommet, følger punktet når det dras.

use skolecas_api::{
    CasMode, CasResult, InputResult, Session, SpaceToolClick, SurfaceKind, ToolResult, ToolStatus,
};
use skolecas_geo::{GeoValue, SpaceValue};
use std::collections::BTreeMap;

/// Navn -> (type, verdi).
type Objects = BTreeMap<String, (String, String)>;

#[derive(Clone, Copy)]
enum At {
    Ground(f64, f64),
    Object(&'static str),
}

struct Case {
    /// Rader som skrives først.
    setup: &'static [&'static str],
    tool: &'static str,
    clicks: &'static [At],
    value: Option<&'static str>,
}

const fn case(tool: &'static str, clicks: &'static [At]) -> Case {
    Case { setup: &[], tool, clicks, value: None }
}

use At::{Ground as G, Object as O};

const CASES: &[Case] = &[
    case("point", &[G(1.234, -2.0)]),
    case("line", &[G(0.0, 0.0), G(2.0, 1.0)]),
    case("plane", &[G(0.0, 0.0), G(2.0, 0.0), G(0.0, 2.0)]),
    case("sphere", &[G(0.0, 0.0), G(2.0, 0.0)]),
    Case {
        value: Some("2"),
        ..case("prism", &[G(0.0, 0.0), G(2.0, 0.0), G(0.0, 2.0), G(0.0, 0.0)])
    },
    Case {
        value: Some("3"),
        ..case("pyramid", &[G(0.0, 0.0), G(2.0, 0.0), G(2.0, 2.0), G(0.0, 2.0), G(0.0, 0.0)])
    },
    Case {
        setup: &["p := Plan((0, 0, 1), (1, 0, 1), (0, 1, 1))", "K := Kule((0, 0, 0), 2)"],
        ..case("intersect", &[O("p"), O("K")])
    },
    Case { setup: &["A := (0, 0, 0)", "B := (1, 2, 2)"], ..case("distance", &[O("A"), O("B")]) },
    Case { setup: &["K := Kule((0, 0, 0), 2)"], ..case("volume", &[O("K")]) },
];

/// En økt på 3D-flaten: romobjekter hører dit, og 2D-flaten nekter dem.
fn space_session() -> Session {
    let mut s = Session::new();
    s.set_surface(SurfaceKind::Space);
    s
}

fn id(s: &Session, name: &str) -> u64 {
    s.construction().objects().find(|o| o.name == name).expect(name).id.0
}

fn click(s: &mut Session, tool: &str, at: At) -> ToolResult {
    let (object, ground) = match at {
        At::Ground(x, y) => (None, Some([x, y])),
        At::Object(name) => (Some(id(s, name)), None),
    };
    s.space_tool_click(&SpaceToolClick { tool: tool.into(), object, ground, units_per_px: 0.01 })
}

fn eval(s: &mut Session, text: &str) -> CasResult {
    let n = s.cas_rows().len() + 1;
    s.cas_eval(n, text, CasMode::Exact)
}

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
    let mut t = space_session();
    let mut texts = Vec::new();
    for o in s.construction().objects() {
        if let GeoValue::Space(SpaceValue::Point(p)) = &o.value
            && s.construction().is_free_point3(o.id)
            && !defined.contains(&o.name)
        {
            texts.push(format!("{} := ({}, {}, {})", o.name, p.x, p.y, p.z));
        }
    }
    texts.extend(rows.iter().map(|r| r.input.clone()));
    for text in &texts {
        if let CasResult::Error { error, .. } = eval(&mut t, text) {
            return Err(format!("`{text}` gir feil {}", error.code));
        }
        let n = t.cas_rows().len();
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

/// Det som er galt med verktøyet; tomt når alt stemmer.
fn check(c: &Case) -> Vec<String> {
    let mut s = space_session();
    for text in c.setup {
        assert!(matches!(eval(&mut s, text), CasResult::Ok { .. }), "oppsett {text}");
    }
    let (rows_before, objects_before) = (s.cas_rows().len(), objects(&s));
    let mut wrong = Vec::new();
    let mut last = None;
    for (i, &at) in c.clicks.iter().enumerate() {
        let r = click(&mut s, c.tool, at);
        // Et påbegynt verktøy lager ingen rad før det er ferdig.
        if i + 1 < c.clicks.len() && s.cas_rows().len() != rows_before {
            wrong.push(format!("klikk {} ga en rad før verktøyet var ferdig", i + 1));
        }
        last = Some(r);
    }
    let mut r = last.expect("minst ett klikk");
    if let Some(v) = c.value {
        if r.status != ToolStatus::NeedsValue {
            return vec![format!("spør ikke etter tall: {r:?}")];
        }
        r = s.tool_value(v);
    }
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
        if !row.shown {
            wrong.push(format!("`{}` vises ikke", row.input));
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
    if !s.undo() || objects(&s) != objects_before || s.cas_rows().len() != rows_before {
        wrong.push("ett angresteg fjerner ikke hele handlingen".into());
    }
    if !s.redo() || objects(&s) != after {
        wrong.push("gjør om gir ikke handlingen tilbake".into());
    }
    // Lagret og åpnet igjen: de samme radene, ingen nye (objekter uten rad får rad ved åpning).
    let dir = std::env::temp_dir().join(format!("skolecas-space-rows-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{}.skcas", c.tool));
    skolecas_doc::save(&s.to_document().unwrap(), &path).unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&skolecas_doc::load(&path).unwrap()).unwrap();
    loaded.set_surface(SurfaceKind::Space);
    let inputs = |s: &Session| s.cas_rows().into_iter().map(|r| r.input).collect::<Vec<_>>();
    if inputs(&loaded) != inputs(&s) {
        wrong.push(format!("åpnet igjen: {:?}, før {:?}", inputs(&loaded), inputs(&s)));
    }
    if objects(&loaded) != after {
        wrong.push("åpnet igjen: objektene er ikke de samme".into());
    }
    if let Some(row) = new.last() {
        let (n, input) = (row.row, row.input.clone());
        match s.cas_eval(n, &input, CasMode::Exact) {
            CasResult::Error { error, .. } => wrong.push(format!("ny utregning: {}", error.code)),
            CasResult::Ok { .. } if objects(&s) != after => {
                wrong.push("ny utregning endret objektene".into());
            }
            CasResult::Ok { .. } => {}
        }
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
fn every_space_tool_gives_one_row_that_makes_the_same_when_written() {
    let mut wrong = Vec::new();
    for c in CASES {
        let problems = check(c);
        if !problems.is_empty() {
            wrong.push(format!("{}:\n    {}", c.tool, problems.join("\n    ")));
        }
    }
    assert!(wrong.is_empty(), "{} verktøy:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_point_tool_in_space_gives_a_row_with_rounded_coordinates() {
    let mut s = space_session();
    click(&mut s, "point", At::Ground(1.23456, -0.0004));
    let rows: Vec<_> = s.cas_rows().into_iter().map(|r| r.input).collect();
    assert_eq!(rows, ["A := (1.23, 0, 0)"]);
}

#[test]
fn written_space_objects_are_shown_on_enter() {
    let mut s = space_session();
    for text in [
        "A := (1, 2, 3)",
        "K := Kule((0, 0, 0), 2)",
        "p := Plan((0, 0, 0), (1, 0, 0), (0, 1, 0))",
        "(4, 5, 6)",
        "Kule((1, 1, 1), 1)",
        "x + y + z = 4",
    ] {
        assert!(matches!(eval(&mut s, text), CasResult::Ok { .. }), "{text}");
    }
    for row in s.cas_rows() {
        assert!(row.shown && row.error.is_none(), "{row:?}");
    }
}

#[test]
fn spheres_and_planes_answer_with_their_equation() {
    // R3: som en sirkel i planet svarer med likningen sin.
    let mut s = space_session();
    let answer = |s: &mut Session, text: &str| match eval(s, text) {
        CasResult::Ok { row } => {
            let line = &row.result[0];
            (line.sign, row.output.unwrap().text)
        }
        other => panic!("{text}: {other:?}"),
    };
    use skolecas_api::ResultSign::{Approx, Gives};
    assert_eq!(answer(&mut s, "K := Kule((0, 0, 0), 2)"), (Gives, "x^2 + y^2 + z^2 = 4".into()));
    assert_eq!(
        answer(&mut s, "Kule((1, -2, 0), 1)"),
        // Kula får navnet «kule1» i grafikken, og raden sier det.
        (Gives, "kule1: (x - 1)^2 + (y + 2)^2 + z^2 = 1".into())
    );
    assert_eq!(
        answer(&mut s, "p := Plan((0, 0, 1), (1, 0, 1), (0, 1, 1))"),
        (Gives, "z = 1".into())
    );
    assert_eq!(answer(&mut s, "Kule((0, 0, 0), 1/3)").0, Approx);
}

#[test]
fn a_row_follows_a_dragged_point_in_space() {
    let mut s = space_session();
    eval(&mut s, "A := (1, 2, 3)");
    let value = |s: &Session| {
        format!("{:?}", s.construction().get(skolecas_geo::ObjectId(id(s, "A"))).unwrap().value)
    };
    assert!(s.move_point3(id(&s, "A"), [2.0, 2.0, 4.0], 0.01, None));
    assert_eq!(s.cas_rows()[0].input, "A := (2, 2, 4)");
    // En ny utregning av raden flytter ikke punktet tilbake.
    let moved = value(&s);
    let input = s.cas_rows()[0].input.clone();
    s.cas_eval(1, &input, CasMode::Exact);
    assert_eq!(value(&s), moved);
}

#[test]
fn the_row_follows_a_point_turned_into_a_vector_and_back() {
    let mut s = space_session();
    eval(&mut s, "Q := (1, 1, 1)");
    let kind = |s: &Session| {
        format!("{:?}", s.construction().get(skolecas_geo::ObjectId(id(s, "Q"))).unwrap().kind)
    };
    let point = kind(&s);
    assert!(matches!(s.set_vector_form(id(&s, "Q"), true), InputResult::Ok { .. }));
    assert_eq!(s.cas_rows()[0].input, "Q := Vektor(1, 1, 1)");
    let vector = kind(&s);
    assert_ne!(vector, point);
    // Ett angresteg gir punktet og raden tilbake.
    assert!(s.undo());
    assert_eq!((s.cas_rows()[0].input.as_str(), kind(&s)), ("Q := (1, 1, 1)", point.clone()));
    assert!(s.redo());
    // Raden er kilden: regnes den ut på nytt, blir Q stående som vektor.
    s.cas_eval(1, "Q := Vektor(1, 1, 1)", CasMode::Exact);
    assert_eq!(kind(&s), vector);
    assert!(matches!(s.set_vector_form(id(&s, "Q"), false), InputResult::Ok { .. }));
    assert_eq!((s.cas_rows()[0].input.as_str(), kind(&s)), ("Q := (1, 1, 1)", point));
}
