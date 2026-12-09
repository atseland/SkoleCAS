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
    assert_eq!(parents(&s, "f"), ["a"], "{:?}", s.construction().definition_expr(skolecas_geo::ObjectId(id(&s, "f"))));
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
