//! Hvert objekt har en rad (docs/en-flate.md, spor 0R): det Python, regnearket, statistikken,
//! dupliser, forslagene og «Lag glidere» lager, får en figurrad i samme angresteg. Raden eier
//! objektet med id, leses inn igjen til det samme, og ingenting eleven har laget slettes.

use serde_json::{Value, json};
use skolecas_api::rpc::call;
use skolecas_api::{CasMode, CasResult, CasRowDto, Host};

fn rows(host: &Host) -> Vec<CasRowDto> {
    host.session.cas_rows()
}

fn ids(host: &Host) -> Vec<u64> {
    let mut ids: Vec<u64> = host.session.construction().objects().map(|o| o.id.0).collect();
    ids.sort_unstable();
    ids
}

/// Objektene ingen rad viser eller eier via teksten: tomt når regelen holder.
fn without_row(host: &Host) -> Vec<String> {
    let c = host.session.construction();
    let shown: Vec<u64> = rows(host).iter().filter_map(|r| r.object).collect();
    c.objects()
        .filter(|o| !shown.contains(&o.id.0))
        // Et punkt et vist objekt er laget av, eller det teksten lager i tillegg, står under raden.
        .filter(|o| !c.objects().any(|p| shown.contains(&p.id.0) && p.parents().contains(&o.id)))
        .filter(|o| !o.parents().iter().any(|p| shown.contains(&p.0)))
        .map(|o| o.name.clone())
        .collect()
}

fn eval(host: &mut Host, text: &str) -> CasRowDto {
    let next = rows(host).len() + 1;
    match host.session.cas_eval(next, text, CasMode::Exact) {
        CasResult::Ok { row } => *row,
        other => panic!("{text}: {other:?}"),
    }
}

/// Radene skrevet inn i en ny økt gir de samme objektene, med samme type og verdi.
fn reads_back(host: &Host) {
    let mut fresh = Host::new(None);
    for row in rows(host) {
        let next = rows(&fresh).len() + 1;
        let r = fresh.session.cas_eval(next, &row.input, row.mode);
        assert!(matches!(r, CasResult::Ok { .. }), "{}: {r:?}", row.input);
    }
    let describe = |h: &Host| {
        let c = h.session.construction();
        let mut all: Vec<String> =
            c.objects().map(|o| format!("{} {:?} {:?}", o.name, o.kind, o.value)).collect();
        all.sort();
        all
    };
    assert_eq!(describe(&fresh), describe(host));
}

fn points(n: usize) -> Value {
    (0..n).map(|i| json!([i as f64 / 7.0, (i as f64 / 3.0).sin()])).collect()
}

#[test]
fn python_point_list_and_polyline_get_one_row_each_in_one_undo_step() {
    let mut host = Host::new(None);
    let sent = json!({ "series": [
        { "name": "data", "kind": "points", "points": [[1.5, 2.25], [0.1, 0.3], [0.5, 2.0]] },
        { "name": "kurve", "kind": "line", "points": [[0.0, 0.0], [1.0, 1.0]] },
    ]});
    call(&mut host, "python_to_graphics", sent).unwrap();
    let all = rows(&host);
    let inputs: Vec<&str> = all.iter().map(|r| r.input.as_str()).collect();
    assert_eq!(
        inputs,
        [
            "data := {(1.5, 2.25), (0.1, 0.3), (0.5, 2)}",
            "kurve := {(0, 0), (1, 1)}",
            "kurveLinje := Polylinje(kurve)"
        ]
    );
    assert!(all.iter().all(|r| r.object.is_some() && r.error.is_none()), "{all:#?}");
    assert!(without_row(&host).is_empty(), "{:?}", without_row(&host));
    reads_back(&host);
    // Ett angresteg tar objektene og radene, og gjør om gir begge tilbake.
    assert!(host.session.undo());
    assert!(rows(&host).is_empty() && ids(&host).is_empty());
    assert!(host.session.redo());
    assert_eq!(rows(&host).len(), 3);
    assert_eq!(ids(&host).len(), 3);
}

#[test]
fn python_sending_the_same_series_again_rewrites_its_row() {
    let mut host = Host::new(None);
    let send = |host: &mut Host, y: f64| {
        let sent = json!({ "series": [{ "name": "data", "kind": "points", "points": [[1.0, y]] }]});
        call(host, "python_to_graphics", sent).unwrap();
    };
    send(&mut host, 2.0);
    send(&mut host, 5.0);
    let inputs: Vec<String> = rows(&host).into_iter().map(|r| r.input).collect();
    assert_eq!(inputs, ["data := {(1, 5)}"]);
    reads_back(&host);
}

#[test]
fn a_long_python_list_is_one_figure_row_without_an_answer() {
    let mut host = Host::new(None);
    let sent = json!({ "series": [{ "name": "stor", "kind": "line", "points": points(2_000) }]});
    call(&mut host, "python_to_graphics", sent).unwrap();
    let all = rows(&host);
    assert_eq!(all.len(), 2);
    assert!(all[0].figure && all[0].error.is_none(), "{:?}", all[0].error);
    reads_back(&host);
}

/// Grensen: 5000 punkter med full presisjon er lenger enn en rad kan være (200 000 tegn). Raden
/// står med feilen, men eier fortsatt listen, og ingenting er slettet.
#[test]
fn the_largest_python_list_keeps_its_object_when_the_row_is_too_long() {
    let mut host = Host::new(None);
    let sent = json!({ "series": [{ "name": "stor", "kind": "points", "points": points(5_000) }]});
    call(&mut host, "python_to_graphics", sent).unwrap();
    let all = rows(&host);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].error.as_ref().map(|e| e.code.as_str()), Some("parse.tooLong"));
    assert!(all[0].object.is_some());
    assert!(host.session.cas_delete(1));
    assert!(ids(&host).is_empty());
}

#[test]
fn duplicate_and_suggestions_get_rows_and_roots_are_one_row() {
    let mut host = Host::new(None);
    let f = eval(&mut host, "f(x) := x^3 - 4x").object.expect("f vises");
    call(&mut host, "apply_suggestion", json!({ "id": f, "key": "roots" })).unwrap();
    // Tre nullpunkter fra ett forslag er én rad; de to andre går med den.
    assert_eq!(rows(&host).len(), 2, "{:#?}", rows(&host));
    let a = eval(&mut host, "P := (1, 2)").object.unwrap();
    call(&mut host, "duplicate_object", json!({ "id": a })).unwrap();
    let all = rows(&host);
    assert_eq!(all.len(), 4, "{all:#?}");
    assert!(without_row(&host).is_empty(), "{:?}", without_row(&host));
    reads_back(&host);
    // Slett raden med nullpunktene: alle tre går.
    let before = ids(&host).len();
    assert!(host.session.cas_delete(2));
    assert_eq!(ids(&host).len(), before - 3);
}

#[test]
fn sheet_list_and_regression_get_rows() {
    let mut host = Host::new(None);
    host.session.sheet_paste("A1", "1\t3\n2\t5\n3\t7").unwrap();
    let made = call(&mut host, "sheet_make_list", json!({ "range": "A1:B3", "points": true }));
    made.unwrap();
    call(&mut host, "stats_to_graphics", json!({ "range": "A1:B3", "model": "linear" })).unwrap();
    let inputs: Vec<String> = rows(&host).into_iter().map(|r| r.input).collect();
    assert_eq!(inputs.len(), 3, "{inputs:?}");
    assert!(without_row(&host).is_empty(), "{:?}", without_row(&host));
}

#[test]
fn make_sliders_gives_each_slider_a_row_that_the_function_row_uses() {
    let mut host = Host::new(None);
    eval(&mut host, "f(x) := a x^2 + b");
    let r = call(&mut host, "cas_show", json!({ "row": 1, "shown": true, "createSliders": true }));
    r.unwrap();
    let all = rows(&host);
    let inputs: Vec<&str> = all.iter().map(|r| r.input.as_str()).collect();
    // Gliderne står over raden som spurte (Q10, H1).
    assert_eq!(inputs, ["a := 1", "b := 1", "f(x) := a x^2 + b"]);
    assert_eq!(all[2].sliders, [all[0].object.unwrap(), all[1].object.unwrap()]);
    assert!(all[0].sliders.is_empty());
    assert!(without_row(&host).is_empty(), "{:?}", without_row(&host));
}

#[test]
fn a_shown_row_without_a_name_has_its_object_id() {
    let mut host = Host::new(None);
    let row = eval(&mut host, "x^2 + y^2 = 9");
    let id = row.object.expect("vist");
    assert!(host.session.object(id).is_some());
}

fn point_names(host: &Host) -> Vec<String> {
    let c = host.session.construction();
    c.objects()
        .filter(|o| o.kind == skolecas_geo::ObjectKind::Point)
        .map(|o| o.name.clone())
        .collect()
}

/// R6: CAS-kommandoene som svarer med løsninger, tegner også, ved Enter. Svaret er motorens, og
/// punktene følger funksjonen og går med raden.
#[test]
fn roots_extrema_and_tangent_answer_and_are_drawn_on_enter() {
    let mut host = Host::new(None);
    eval(&mut host, "f(x) := x^2 - 1");
    let answers: Vec<(String, bool)> = ["Nullpunkt(f)", "Ekstremalpunkt(f)", "Tangent(1, f)"]
        .into_iter()
        .map(|t| {
            let r = eval(&mut host, t);
            assert!(r.error.is_none() && !r.figure, "{t}: {r:?}");
            (r.output.map(|o| o.text).unwrap_or_default(), r.shown)
        })
        .collect();
    assert_eq!(answers[0], ("x = -1 ∨ x = 1".to_owned(), true));
    assert!(answers[1].1 && answers[1].0.contains("(0, -1)"), "{answers:?}");
    assert_eq!(answers[2], ("g: y = 2*x - 2".to_owned(), true));
    assert_eq!(point_names(&host).len(), 3);
    assert!(without_row(&host).is_empty(), "{:?}", without_row(&host));
    // Ny funksjon: punktene flytter seg.
    host.session.cas_eval(1, "f(x) := x^2 - 4", CasMode::Exact);
    let c = host.session.construction();
    let a = c.get(c.find("A").unwrap()).unwrap();
    assert_eq!(format!("{:?}", a.value), "Point(Point2 { x: -2.0, y: 0.0 })");
    reads_back(&host);
    // Slett raden med nullpunktene: begge punktene går.
    assert!(host.session.cas_delete(2));
    assert_eq!(point_names(&host).len(), 1);
}

#[test]
fn intersections_from_the_analysis_menu_are_one_row_like_typed() {
    let mut host = Host::new(None);
    let f = eval(&mut host, "f(x) := x^2 - 1").object.unwrap();
    eval(&mut host, "g(x) := x + 1");
    call(&mut host, "apply_suggestion", json!({ "id": f, "key": "intersections" })).unwrap();
    let inputs: Vec<String> = rows(&host).into_iter().map(|r| r.input).collect();
    assert_eq!(inputs.last().map(String::as_str), Some("Skjæring(f, g)"), "{inputs:?}");
    assert_eq!(point_names(&host).len(), 2);
    reads_back(&host);
}

/// R2 (A9/B3): et verktøy brukt med tastaturet i CAS gir samme rad som et klikk.
#[test]
fn a_keyboard_pick_in_cas_gives_the_same_row_as_a_click() {
    let mut host = Host::new(None);
    let a = eval(&mut host, "A := (0, 0)").object.unwrap();
    let b = eval(&mut host, "B := (3, 4)").object.unwrap();
    let viewport =
        json!({ "xmin": -6, "xmax": 6, "ymin": -4, "ymax": 4, "widthPx": 600, "heightPx": 400 });
    for id in [a, b] {
        let pick = json!({ "app": "cas", "tool": "segment", "id": id, "viewport": viewport });
        call(&mut host, "a11y_tool_pick", pick).unwrap();
    }
    let all = rows(&host);
    assert_eq!(all.len(), 3, "{all:#?}");
    assert_eq!(all[2].input, "a := Linjestykke(A, B)");
    assert!(all[2].object.is_some());
    // Ett angresteg tar raden og linjestykket.
    assert!(host.session.undo());
    assert_eq!(rows(&host).len(), 2);
    assert_eq!(ids(&host).len(), 2);
}

/// R4: et objekt som får nytt navn (1R F2), tar radene som bruker det med seg. En parameter med
/// samme navn er ikke objektet.
#[test]
fn renaming_an_object_rewrites_the_rows_that_use_it() {
    let mut host = Host::new(None);
    let f = eval(&mut host, "f(x) := x^2").object.unwrap();
    eval(&mut host, "g(x) := f(x) + 1");
    eval(&mut host, "f(3)");
    eval(&mut host, "k(f) := f + 1");
    let patch = json!({ "ids": [f], "patch": { "name": "p" } });
    call(&mut host, "update_object", patch).unwrap();
    let all = rows(&host);
    let inputs: Vec<&str> = all.iter().map(|r| r.input.as_str()).collect();
    assert_eq!(inputs, ["p(x) := x^2", "g(x) := p(x) + 1", "p(3)", "k(f) := f + 1"]);
    assert!(all.iter().all(|r| r.error.is_none()), "{all:#?}");
    reads_back(&host);
}

/// En vist rad eleven skriver om, beholder teksten eleven skrev; bare en endring utenfra skriver
/// raden ut fra objektet.
#[test]
fn a_shown_row_keeps_the_text_the_student_wrote() {
    let mut host = Host::new(None);
    eval(&mut host, "x^2 + 1");
    for text in ["x^2 + 3", "Substituer(x^2 + 1; x = 3)"] {
        let r = host.session.cas_eval(1, text, CasMode::Exact);
        assert!(matches!(r, CasResult::Ok { .. }), "{text}: {r:?}");
        assert_eq!(rows(&host)[0].input, text);
    }
}

/// R7 (S1): en rad med navn som ikke er definert, står uvist og gir navnene «Lag glidere» skal
/// lage. Etter knappen er raden vist, og navnene er borte.
#[test]
fn a_row_with_undefined_names_asks_for_sliders() {
    let mut host = Host::new(None);
    let row = eval(&mut host, "k(x) := q x^2 + s");
    assert!(!row.shown);
    assert_eq!(row.undefined_names, ["q", "s"]);
    assert!(eval(&mut host, "P := (1, 2)").undefined_names.is_empty());
    host.session.cas_show_with(1, true, skolecas_api::Sliders::Create);
    let first = &rows(&host)[0];
    assert!(first.shown && first.undefined_names.is_empty(), "{first:?}");
}

/// R7: et punkt fra figuren får `≈` bare når siffer er falt bort, som andre svar.
#[test]
fn a_figure_point_is_approximate_only_when_rounded() {
    use skolecas_api::ResultSign;
    let mut host = Host::new(None);
    for text in ["A := (0, 0)", "B := (4, 1)", "C := (1, 0)"] {
        eval(&mut host, text);
    }
    let sign = |row: &CasRowDto| row.result.first().map(|l| l.sign);
    let exact = eval(&mut host, "M := Midtpunkt(A, B)");
    assert_eq!(exact.result[0].value.text, "(2, 0.5)");
    assert_eq!(sign(&exact), Some(ResultSign::Gives));
    let rounded = eval(&mut host, "N := Midtpunkt(B, (0, 0.2) + C)");
    assert_eq!(sign(&rounded), Some(ResultSign::Gives), "{rounded:?}");
    let third = eval(&mut host, "T := Tyngdepunkt(Mangekant(A, B, C))");
    assert_eq!(sign(&third), Some(ResultSign::Approx), "{third:?}");
}

/// R4: en rad uten navn får navnet foran når objektet den viser, får nytt navn.
#[test]
fn renaming_an_unnamed_rows_object_puts_the_name_in_front() {
    let mut host = Host::new(None);
    for text in ["A := (0, 0)", "B := (4, 0)", "C := (0, 3)"] {
        eval(&mut host, text);
    }
    let polygon = eval(&mut host, "Mangekant(A, B, C)").object.unwrap();
    let patch = json!({ "ids": [polygon], "patch": { "name": "T" } });
    call(&mut host, "update_object", patch).unwrap();
    assert_eq!(rows(&host)[3].input, "T := Mangekant(A, B, C)");
    assert!(without_row(&host).is_empty(), "{:?}", without_row(&host));
    reads_back(&host);
}

/// R5: en mangekantrad som skrives om, tar sidene med seg, og sidene blir med gjennom lagring.
#[test]
fn a_rewritten_polygon_row_replaces_its_sides_and_survives_saving() {
    let mut host = Host::new(None);
    for text in ["A := (0, 0)", "B := (4, 0)", "C := (0, 3)", "D := (4, 3)"] {
        eval(&mut host, text);
    }
    eval(&mut host, "Mangekant(A, B, C)");
    let r = host.session.cas_eval(5, "Mangekant(A, B, D)", CasMode::Exact);
    assert!(matches!(r, CasResult::Ok { .. }), "{r:?}");
    let sides = |h: &Host| {
        let c = h.session.construction();
        let mut all: Vec<String> = c
            .objects()
            .filter(|o| o.parents().len() == 2)
            .map(|o| {
                o.parents().iter().map(|p| c.get(*p).unwrap().name.clone()).collect::<String>()
            })
            .collect();
        all.sort();
        all
    };
    assert_eq!(sides(&host), ["AB", "AD", "BD"]);
    assert!(without_row(&host).is_empty(), "{:?}", without_row(&host));
    let dir = std::env::temp_dir().join(format!("skolecas-test-{}-sides", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sider.skcas");
    host.session.save_to(path.clone()).unwrap();
    let mut loaded = Host::new(None);
    loaded.session.open(path).unwrap();
    assert_eq!(sides(&loaded), ["AB", "AD", "BD"]);
    assert!(loaded.session.cas_delete(5));
    assert_eq!(ids(&loaded).len(), 4, "ingen sider blir igjen");
    std::fs::remove_dir_all(dir).ok();
}

/// R1: et eget verktøy med flere utdata brukt i CAS gir rader for alt, og ingenting slettes.
#[test]
fn a_custom_tool_with_several_outputs_gets_rows_in_cas() {
    let mut host = Host::new(None);
    for text in [
        "A := (0, 0)",
        "B := (4, 0)",
        "c := Sirkel(A, B)",
        "d := Sirkel(B, A)",
        "P := Skjæring(c, d, 1)",
        "Q := Skjæring(c, d, 2)",
        "g := Linje(P, Q)",
    ] {
        eval(&mut host, text);
    }
    let id = |h: &Host, n: &str| h.session.construction().find(n).unwrap().0;
    let (a, b) = (id(&host, "A"), id(&host, "B"));
    let outputs = [id(&host, "P"), id(&host, "Q"), id(&host, "g")];
    call(
        &mut host,
        "customtool_create",
        json!({ "name": "Normalen", "help": "", "icon": "", "inputs": [a, b],
                "outputs": outputs, "library": false }),
    )
    .unwrap();
    let before = ids(&host).len();
    let viewport =
        json!({ "xmin": -6, "xmax": 6, "ymin": -4, "ymax": 4, "widthPx": 600, "heightPx": 400 });
    for point in [a, b] {
        let pick =
            json!({ "app": "cas", "tool": "custom:Normalen", "id": point, "viewport": viewport });
        call(&mut host, "a11y_tool_pick", pick).unwrap();
    }
    assert_eq!(ids(&host).len(), before + 3, "{:#?}", rows(&host));
    assert!(without_row(&host).is_empty(), "{:?}", without_row(&host));
    assert!(rows(&host).iter().all(|r| r.error.is_none()), "{:#?}", rows(&host));
    reads_back(&host);
}

/// R4 og R6: et punkt fra `Nullpunkt(f)` som får nytt navn, lar raden stå; den svarer fortsatt
/// med begge løsningene og eier begge punktene.
#[test]
fn renaming_a_root_keeps_the_row_that_makes_all_roots() {
    let mut host = Host::new(None);
    eval(&mut host, "f(x) := x^2 - 1");
    let root = eval(&mut host, "Nullpunkt(f)").object.unwrap();
    call(&mut host, "update_object", json!({ "ids": [root], "patch": { "name": "N" } })).unwrap();
    let row = &rows(&host)[1];
    assert_eq!(row.input, "Nullpunkt(f)");
    assert_eq!(row.output.as_ref().map(|o| o.text.as_str()), Some("x = -1 ∨ x = 1"));
    assert!(host.session.cas_delete(2));
    assert!(point_names(&host).is_empty(), "{:?}", point_names(&host));
}

/// R4: en vist rad uten navn i en annen modus får navnet foran og beholder modusen.
#[test]
fn renaming_an_unnamed_numeric_row_keeps_its_mode() {
    let mut host = Host::new(None);
    let next = rows(&host).len() + 1;
    let r = host.session.cas_eval(next, "Linje((0, 0), (1, 2))", CasMode::Numeric);
    let CasResult::Ok { row } = r else { panic!("{r:?}") };
    let line = row.object.unwrap();
    call(&mut host, "update_object", json!({ "ids": [line], "patch": { "name": "l" } })).unwrap();
    let row = &rows(&host)[0];
    assert!(row.input.starts_with("l := ") || row.input.starts_with("l: "), "{row:?}");
    assert_eq!(row.mode, CasMode::Numeric);
    assert!(row.error.is_none(), "{row:?}");
}

/// E4: raden oppgir alt den eier (objektet og sidene), så utskriften ikke lister dem to ganger.
/// Punktene eies også av sine egne rader.
#[test]
fn a_row_lists_what_it_owns() {
    let mut host = Host::new(None);
    for text in ["A := (0, 0)", "B := (4, 0)", "C := (0, 3)"] {
        eval(&mut host, text);
    }
    let row = eval(&mut host, "Mangekant(A, B, C)");
    let polygon = row.object.unwrap();
    // Mangekanten, de tre sidene og de frie punktene den bygger på.
    let mut owns = rows(&host)[3].owns.clone();
    assert!(owns.contains(&polygon), "{owns:?}");
    owns.sort_unstable();
    assert_eq!(owns, ids(&host));
    let a = rows(&host)[0].object.unwrap();
    assert_eq!(rows(&host)[0].owns, vec![a]);
    let every: std::collections::BTreeSet<u64> =
        rows(&host).iter().flat_map(|r| r.owns.clone()).collect();
    assert_eq!(every.into_iter().collect::<Vec<_>>(), ids(&host));
}
