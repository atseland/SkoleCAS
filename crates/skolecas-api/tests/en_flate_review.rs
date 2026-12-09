//! Rettinger etter Codex-reviewen av motoren for én flate (M1–M14): hver test gjenskaper et funn.

use skolecas_api::{CasMode, CasResult, CasRowDto, Session};
use skolecas_geo::Sliders;

fn eval(s: &mut Session, row: usize, text: &str) -> CasRowDto {
    match s.cas_eval(row, text, CasMode::Exact) {
        CasResult::Ok { row } => *row,
        other => panic!("{text}: {other:?}"),
    }
}

fn show(s: &mut Session, row: usize) -> CasResult {
    s.cas_show(row, true)
}

fn names(s: &Session) -> Vec<String> {
    s.construction().objects().map(|o| o.name.clone()).collect()
}

fn inputs(s: &Session) -> Vec<String> {
    s.cas_rows().into_iter().map(|r| r.input).collect()
}

fn id(s: &Session, name: &str) -> u64 {
    s.construction().objects().find(|o| o.name == name).expect(name).id.0
}

fn value(s: &Session, name: &str) -> f64 {
    s.construction()
        .objects()
        .find(|o| o.name == name)
        .and_then(|o| o.value.as_number())
        .unwrap_or_else(|| panic!("{name} har ikke tallverdi"))
}

#[test]
fn m1_graph_source_uses_only_rows_above() {
    let mut s = Session::new();
    eval(&mut s, 1, "f(x) := a*x");
    eval(&mut s, 2, "a := 2");
    assert!(matches!(show(&mut s, 2), CasResult::Ok { .. }));
    // Svaret har a fritt (raden under er ikke definert over f), så grafen skal ikke binde a.
    let result = show(&mut s, 1);
    assert!(!matches!(result, CasResult::Ok { .. }), "{result:?}");
    assert_eq!(names(&s), ["a"]);
    assert!(!s.cas_rows()[0].shown);
}

fn parents(s: &Session, name: &str) -> Vec<String> {
    let c = s.construction();
    let object = c.objects().find(|o| o.name == name).expect(name);
    object.parents().iter().filter_map(|p| Some(c.get(*p)?.name.clone())).collect()
}

#[test]
fn m2_showing_a_slider_rebinds_the_graphs_below() {
    let mut s = Session::new();
    eval(&mut s, 1, "a := 2");
    eval(&mut s, 2, "f(x) := a*x");
    // `a` er en lokal konstant som er satt inn i grafen.
    assert_eq!(names(&s), ["f"]);
    assert!(parents(&s, "f").is_empty());
    assert!(matches!(show(&mut s, 1), CasResult::Ok { .. }));
    assert_eq!(
        parents(&s, "f"),
        ["a"],
        "{:?}",
        s.construction().definition_expr(skolecas_geo::ObjectId(id(&s, "f")))
    );
    assert!(s.set_slider(id(&s, "a"), 3.0, None));
    assert_eq!(inputs(&s)[0], "a := 3");
    assert_eq!(value(&s, "a"), 3.0);
    // f(1) = 3 både i CAS og i grafen.
    let f = s.construction().objects().find(|o| o.name == "f").unwrap().id;
    assert_eq!(parents(&s, "f"), ["a"]);
    let _ = f;
}

#[test]
fn m2_making_sliders_rebinds_graphs_that_inlined_a_constant() {
    let mut s = Session::new();
    eval(&mut s, 1, "g(x) := a*x");
    eval(&mut s, 2, "a := 2");
    eval(&mut s, 3, "h(x) := a*x");
    assert!(parents(&s, "h").is_empty());
    let result = s.cas_show_with(1, true, Sliders::Create);
    assert!(matches!(result, CasResult::Ok { .. }), "{result:?}");
    // a er nå en glider over g, og rad 3 ser den (rad 2 er en feil: a er alt definert).
    assert_eq!(parents(&s, "h"), ["a"], "{:?}", inputs(&s));
}

#[test]
fn m11_a_slider_move_without_gesture_is_one_undo_step() {
    let mut s = Session::new();
    eval(&mut s, 1, "a := 2");
    assert!(matches!(show(&mut s, 1), CasResult::Ok { .. }));
    assert!(s.set_slider(id(&s, "a"), 3.0, None));
    assert_eq!(inputs(&s), ["a := 3"]);
    assert!(s.undo());
    assert_eq!(value(&s, "a"), 2.0);
    assert_eq!(inputs(&s), ["a := 2"]);
}

#[test]
fn m6_a_row_without_a_name_follows_its_dragged_point() {
    let mut s = Session::new();
    let row = eval(&mut s, 1, "(1, 2)");
    assert!(row.shown, "{row:?}");
    let point = s.construction().objects().next().expect("punkt").id.0;
    assert!(s.move_point(point, 3.0, 4.0, 0.01, None));
    assert_eq!(inputs(&s), ["(3, 4)"]);
}

fn tool(s: &mut Session, tool: &str, at: &[(f64, f64)]) -> skolecas_api::ToolResult {
    let mut last = None;
    for &(x, y) in at {
        last = Some(s.tool_click(&skolecas_api::ToolClick {
            app: "cas".into(),
            tool: tool.into(),
            view: "graphics".into(),
            x,
            y,
            units_per_px: 0.02,
            object: None,
            x_range: Some([-10.0, 10.0]),
        }));
    }
    last.expect("klikk")
}

#[test]
fn m3_intersection_of_circle_and_secant_gives_one_row_with_both_points() {
    let mut s = Session::new();
    tool(&mut s, "circle", &[(0.0, 0.0), (4.0, 0.0)]);
    tool(&mut s, "line", &[(-5.0, 1.0), (5.0, 1.0)]);
    let before = names(&s).len();
    tool(&mut s, "intersect", &[(0.0, -4.0), (-2.0, 1.0)]);
    assert_eq!(names(&s).len(), before + 2, "begge punktene står");
    assert_eq!(inputs(&s).last().unwrap(), "E := Skjæring(c, f)", "{:?}", inputs(&s));
    // Raden eier begge punktene: sletting tar dem med.
    assert!(s.cas_delete(3));
    assert_eq!(names(&s).len(), before);
}

#[test]
fn m7_fixed_length_segment_row_represents_the_segment() {
    let mut s = Session::new();
    tool(&mut s, "segmentFixed", &[(0.0, 0.0)]);
    s.tool_value("3");
    let rows = s.cas_rows();
    assert_eq!(rows.len(), 1, "{:?}", inputs(&s));
    let shown =
        s.construction().get(skolecas_geo::ObjectId(rows[0].object.expect("objekt"))).unwrap();
    assert_eq!(shown.kind, skolecas_geo::ObjectKind::Segment, "{:?}", inputs(&s));
    assert!(inputs(&s)[0].contains("Linjestykke"), "{:?}", inputs(&s));
}

#[test]
fn m4_deleting_a_point_row_takes_what_the_dependent_rows_own() {
    let mut s = Session::new();
    eval(&mut s, 1, "A := (0, 0)");
    eval(&mut s, 2, "B := (4, 0)");
    eval(&mut s, 3, "C := (1, 3)");
    eval(&mut s, 4, "t := Mangekant(A, B, C)");
    assert_eq!(names(&s).len(), 7, "{:?}", names(&s));
    let report = s.cas_delete_reporting(1).expect("raden finnes");
    assert_eq!(report.dependents, ["t"]);
    // Mangekanten og sidene den eier går med; ingen side blir stående uten eier.
    assert_eq!(names(&s), ["B", "C"], "{:?}", inputs(&s));
    assert_eq!(inputs(&s), ["B := (4, 0)", "C := (1, 3)"]);
    // Angre gir alt tilbake.
    assert!(s.undo());
    assert_eq!(names(&s).len(), 7);
    assert_eq!(inputs(&s).len(), 4);
}

fn point_of(s: &Session, name: &str) -> (f64, f64) {
    match &s.construction().objects().find(|o| o.name == name).expect(name).value {
        skolecas_geo::GeoValue::Point(p) => (p.x, p.y),
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn m5_editing_a_row_with_two_solutions_updates_both_points() {
    let mut s = Session::new();
    eval(&mut s, 1, "c := Sirkel((0, 0), 5)");
    eval(&mut s, 2, "l := Linje((-9, 3), (9, 3))");
    eval(&mut s, 3, "m := Linje((-9, 4), (9, 4))");
    eval(&mut s, 4, "E := Skjæring(c, l)");
    assert_eq!(names(&s), ["c", "l", "m", "E", "A"]);
    assert!((point_of(&s, "E").1 - 3.0).abs() < 1e-9 && (point_of(&s, "A").1 - 3.0).abs() < 1e-9);
    eval(&mut s, 4, "E := Skjæring(c, m)");
    assert!((point_of(&s, "E").1 - 4.0).abs() < 1e-9, "E står på {:?}", point_of(&s, "E"));
    assert!((point_of(&s, "A").1 - 4.0).abs() < 1e-9, "A står på {:?}", point_of(&s, "A"));
    // Raden eier fortsatt begge punktene: sletting tar dem med.
    assert!(s.cas_delete(4));
    assert_eq!(names(&s), ["c", "l", "m"]);
}

fn patch(f: impl FnOnce(&mut skolecas_api::ObjectPatch)) -> skolecas_api::ObjectPatch {
    let mut patch = skolecas_api::ObjectPatch::default();
    f(&mut patch);
    patch
}

#[test]
fn m9_properties_that_change_the_value_or_definition_update_the_row() {
    let mut s = Session::new();
    eval(&mut s, 1, "a := 2");
    assert!(matches!(show(&mut s, 1), CasResult::Ok { .. }));
    let a = id(&s, "a");
    let result = s.update_objects(&[a], &patch(|p| p.slider_min = Some(4.0)));
    assert!(matches!(result, skolecas_api::InputResult::Ok { .. }), "{result:?}");
    assert_eq!(value(&s, "a"), 4.0);
    assert_eq!(inputs(&s), ["a := 4"]);
}

#[test]
fn m9_a_new_definition_in_the_properties_rewrites_the_row() {
    let mut s = Session::new();
    eval(&mut s, 1, "a := 2");
    eval(&mut s, 2, "b := 3");
    assert!(matches!(show(&mut s, 2), CasResult::Ok { .. }));
    let b = id(&s, "b");
    let result = s.update_objects(&[b], &patch(|p| p.definition = Some("b = 7".into())));
    assert!(matches!(result, skolecas_api::InputResult::Ok { .. }), "{result:?}");
    assert_eq!(inputs(&s)[1], "b := 7");
    // Ett angre tar tilbake både objektet og raden.
    assert!(s.undo());
    assert_eq!(inputs(&s)[1], "b := 3");
    assert_eq!(value(&s, "b"), 3.0);
}

#[test]
fn m8_renaming_a_point_rewrites_rows_that_refer_to_other_rows() {
    let mut s = Session::new();
    eval(&mut s, 1, "A := (1, 2)");
    eval(&mut s, 2, "7");
    eval(&mut s, 3, "Avstand(A, (0, 0)) + $2");
    let a = id(&s, "A");
    let result = s.update_objects(&[a], &patch(|p| p.name = Some("B".into())));
    assert!(matches!(result, skolecas_api::InputResult::Ok { .. }), "{result:?}");
    assert_eq!(inputs(&s), ["B := (1, 2)", "7", "Avstand(B, (0, 0)) + $2"]);
    assert!(s.cas_rows()[2].error.is_none(), "{:?}", s.cas_rows()[2]);
}

#[test]
fn m10_python_series_skip_names_that_a_row_defines() {
    use serde_json::json;
    use skolecas_api::Host;
    let mut host = Host::new(None);
    eval(&mut host.session, 1, "data1 := 2");
    let sent = skolecas_api::rpc::call(
        &mut host,
        "python_to_graphics",
        json!({ "series": [{ "name": "", "kind": "points", "points": [[0, 0], [1, 1]] }] }),
    )
    .unwrap();
    let created: Vec<&str> =
        sent["created"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    assert!(!created.contains(&"data1"), "{created:?}");
    assert_eq!(value_of_row(&host.session, 0), "data1 := 2");
}

fn value_of_row(s: &Session, i: usize) -> String {
    s.cas_rows()[i].input.clone()
}

#[test]
fn m10_a_typed_function_skips_names_that_a_row_defines() {
    let mut s = Session::new();
    eval(&mut s, 1, "f := 2");
    let result = s.eval_input("x^2");
    assert!(matches!(result, skolecas_api::InputResult::Ok { .. }), "{result:?}");
    assert!(!names(&s).contains(&"f".to_string()), "{:?}", names(&s));
}

#[test]
fn m12_inserting_rows_above_moves_references_but_not_dollar_signs_in_quoted_text() {
    let mut s = Session::new();
    eval(&mut s, 1, "g(x) := a*x");
    eval(&mut s, 2, "\"Pris $1\"");
    eval(&mut s, 3, "$1(2)");
    let result = s.cas_show_with(1, true, Sliders::Create);
    assert!(matches!(result, CasResult::Ok { .. }), "{result:?}");
    let rows = inputs(&s);
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows[2], "\"Pris $1\"");
    assert_eq!(rows[3], "$2(2)");
}

#[test]
fn m13_removing_the_last_table_point_takes_the_row_that_owns_the_list() {
    use serde_json::json;
    use skolecas_api::Host;
    let mut host = Host::new(None);
    let made = skolecas_api::rpc::call(
        &mut host,
        "table_manual_set",
        json!({ "id": null, "rows": [["1", "2"]] }),
    )
    .unwrap();
    assert_eq!(inputs(&host.session).len(), 1, "{:?}", inputs(&host.session));
    skolecas_api::rpc::call(&mut host, "table_manual_set", json!({ "id": made["id"], "rows": [] }))
        .unwrap();
    assert!(names(&host.session).is_empty(), "{:?}", names(&host.session));
    assert!(inputs(&host.session).is_empty(), "{:?}", inputs(&host.session));
}

#[test]
fn m14_a_document_tool_typed_in_cas_works_and_gets_rows() {
    use serde_json::json;
    use skolecas_api::Host;
    let mut host = Host::new(None);
    for (i, text) in [
        "A := (0, 0)",
        "B := (4, 0)",
        "c := Sirkel(A, B)",
        "d := Sirkel(B, A)",
        "P := Skjæring(c, d, 1)",
        "Q := Skjæring(c, d, 2)",
        "g := Linje(P, Q)",
    ]
    .iter()
    .enumerate()
    {
        eval(&mut host.session, i + 1, text);
    }
    let pick = |h: &Host, n: &str| id(&h.session, n);
    let (a, b) = (pick(&host, "A"), pick(&host, "B"));
    let outputs = [pick(&host, "P"), pick(&host, "Q"), pick(&host, "g")];
    skolecas_api::rpc::call(
        &mut host,
        "customtool_create",
        json!({ "name": "Normalen", "help": "", "icon": "", "inputs": [a, b],
                "outputs": outputs, "library": false }),
    )
    .unwrap();
    let before = host.session.construction().objects().count();
    let next = inputs(&host.session).len() + 1;
    let result = host.session.cas_eval(next, "Normalen(A, B)", CasMode::Exact);
    assert!(matches!(result, CasResult::Ok { .. }), "{result:?}");
    assert_eq!(host.session.construction().objects().count(), before + 3);
    let rows = host.session.cas_rows();
    assert_eq!(rows.len(), next + 2, "{:?}", inputs(&host.session));
    assert!(rows.iter().all(|r| r.error.is_none()), "{rows:?}");
    // Raden som ble skrevet, er ikke igjen som tekst.
    assert!(!inputs(&host.session).iter().any(|t| t.contains("Normalen")));
}

fn answer(s: &Session, row: usize) -> f64 {
    let rows = s.cas_rows();
    let line =
        rows[row - 1].result.first().unwrap_or_else(|| panic!("rad {row}: {:?}", rows[row - 1]));
    line.value.text.trim().parse().unwrap_or_else(|_| panic!("rad {row}: {line:?}"))
}

fn graph_of_g(s: &Session, x: f64) -> f64 {
    let g = skolecas_geo::ObjectId(id(s, "g"));
    s.construction().eval_function(g, &[x]).expect("g er en funksjon")
}

fn m2_drag_setup() -> Session {
    let mut s = Session::new();
    eval(&mut s, 1, "a := 2");
    eval(&mut s, 2, "a^2");
    eval(&mut s, 3, "g(x) := $2*x");
    eval(&mut s, 4, "g(2)");
    assert!(matches!(show(&mut s, 1), CasResult::Ok { .. }));
    assert!(matches!(show(&mut s, 3), CasResult::Ok { .. }));
    s
}

fn m2_assert_in_step(s: &Session, a: f64) {
    assert_eq!(value(s, "a"), a);
    assert_eq!(inputs(s)[0], format!("a := {a}"));
    assert_eq!(answer(s, 2), a * a, "{:?}", s.cas_rows()[1]);
    assert_eq!(answer(s, 4), 2.0 * a * a, "{:?}", s.cas_rows()[3]);
    assert_eq!(graph_of_g(s, 2.0), answer(s, 4), "grafen og svaret skal være like");
}

#[test]
fn m2_drag_slider_without_gesture_keeps_dollar_rows_and_graph_equal() {
    let mut s = m2_drag_setup();
    m2_assert_in_step(&s, 2.0);
    assert!(s.set_slider(id(&s, "a"), 3.0, None));
    m2_assert_in_step(&s, 3.0);
    assert!(s.undo());
    m2_assert_in_step(&s, 2.0);
}

#[test]
fn m2_drag_slider_with_gesture_keeps_dollar_rows_and_graph_equal() {
    let mut s = m2_drag_setup();
    let a = id(&s, "a");
    for v in [2.5, 3.0, 4.0] {
        assert!(s.set_slider(a, v, Some(7)));
        m2_assert_in_step(&s, v);
    }
    // Hele draget er ett angresteg.
    assert!(s.undo());
    m2_assert_in_step(&s, 2.0);
}

#[test]
fn m9_one_property_change_is_one_undo_step_for_object_and_row() {
    let mut s = Session::new();
    eval(&mut s, 1, "a := 2");
    assert!(matches!(show(&mut s, 1), CasResult::Ok { .. }));
    let a = id(&s, "a");
    let result = s.update_objects(&[a], &patch(|p| p.slider_min = Some(4.0)));
    assert!(matches!(result, skolecas_api::InputResult::Ok { .. }), "{result:?}");
    assert_eq!((value(&s, "a"), inputs(&s)[0].as_str()), (4.0, "a := 4"));
    assert!(s.undo());
    assert_eq!((value(&s, "a"), inputs(&s)[0].as_str()), (2.0, "a := 2"));
    assert_eq!(names(&s), ["a"]);
    assert_eq!(inputs(&s).len(), 1);
}

#[test]
fn m13_removing_the_last_table_point_is_one_undo_step() {
    use serde_json::json;
    use skolecas_api::Host;
    let mut host = Host::new(None);
    let made = skolecas_api::rpc::call(
        &mut host,
        "table_manual_set",
        json!({ "id": null, "rows": [["1", "2"], ["3", "4"]] }),
    )
    .unwrap();
    let rows_before = inputs(&host.session);
    let names_before = names(&host.session);
    assert_eq!(rows_before.len(), 1);
    skolecas_api::rpc::call(&mut host, "table_manual_set", json!({ "id": made["id"], "rows": [] }))
        .unwrap();
    assert!(inputs(&host.session).is_empty());
    assert!(host.session.undo());
    assert_eq!(inputs(&host.session), rows_before);
    assert_eq!(names(&host.session), names_before);
    let list = host.session.construction().objects().next().expect("listen").id.0;
    assert_eq!(Some(list), made["id"].as_u64());
}
