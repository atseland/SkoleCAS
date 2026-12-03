use std::sync::{Arc, Mutex};

use super::*;
use crate::{Cas, CasStatus, Definitions, DrawItem, Storage};

fn ok(session: &mut Session, input: &str) -> ObjectDto {
    match session.eval_input(input) {
        InputResult::Ok { object } => *object,
        error => panic!("{input}: {error:?}"),
    }
}

fn named(session: &Session, name: &str) -> ObjectDto {
    session
        .objects()
        .into_iter()
        .find(|o| o.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("mangler {name}"))
}

fn value(session: &Session, name: &str) -> String {
    named(session, name).decimal_value.expect("har verdi").text
}

fn texts(session: &Session) -> Vec<String> {
    session.objects().into_iter().map(|o| o.text).collect()
}

fn viewport() -> Viewport {
    Viewport { xmin: -5.0, xmax: 5.0, ymin: -5.0, ymax: 5.0, width_px: 500.0, height_px: 500.0 }
}

fn drawn(session: &Session, id: u64) -> Vec<DrawItem> {
    session
        .draw_list("graphics", &viewport())
        .items
        .into_iter()
        .filter(|i| {
            matches!(i, DrawItem::Polyline { object, .. } | DrawItem::Point { object, .. }
                if *object == Some(id))
        })
        .collect()
}

fn height_at_end(session: &Session, id: u64) -> f64 {
    match drawn(session, id).last() {
        Some(DrawItem::Polyline { points, .. }) => points.last().unwrap()[1],
        other => panic!("{other:?}"),
    }
}

#[test]
fn eval_gives_canonical_text_and_latex() {
    let mut s = Session::new();
    let o = ok(&mut s, "f(x)=2x^2");
    assert_eq!(o.name.as_deref(), Some("f"));
    assert_eq!(o.text, "f(x) = 2*x^2");
    assert_eq!(o.latex, r"f\left(x\right) = 2 x^{2}");
    assert_eq!(s.objects(), vec![o]);
}

#[test]
fn redefinition_replaces_and_defines_names() {
    let mut s = Session::new();
    let first = ok(&mut s, "areal := 5");
    assert_eq!(ok(&mut s, "2areal").text, "2*areal");
    let second = ok(&mut s, "areal = 7");
    assert_eq!(second.id, first.id);
    assert_eq!(s.objects().len(), 2);
    ok(&mut s, "a(x) = x");
    assert_eq!(ok(&mut s, "a(2)").text, "a(2)");
}

#[test]
fn error_positions_are_utf16() {
    let mut s = Session::new();
    let result = s.eval_input("π·# ");
    assert!(matches!(result, InputResult::Error { start: 2, end: 3, .. }), "{result:?}");
    assert!(s.objects().is_empty());
    assert!(!s.document_state().dirty);
}

#[test]
fn json_shape_matches_the_frontend() {
    let mut s = Session::new();
    let json = serde_json::to_value(s.eval_input("a = 1")).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["object"]["text"], "a = 1");
    assert_eq!(json["object"]["kind"], "number");
    assert_eq!(json["object"]["slider"]["max"], 5.0);
    assert!(json["object"]["lineWidth"].is_number());
    let vp: Viewport = serde_json::from_str(
        r#"{"xmin":-1,"xmax":1,"ymin":-1,"ymax":1,"widthPx":100,"heightPx":100}"#,
    )
    .unwrap();
    let list = serde_json::to_value(s.draw_list("graphics", &vp)).unwrap();
    assert_eq!(list["items"][0]["type"], "polyline");
    assert!(list["items"][0]["style"]["fillOpacity"].is_number());
    assert!(s.draw_list("cas", &vp).items.is_empty());
    let patch: ObjectPatch = serde_json::from_str(r#"{"sliderMax":9}"#).unwrap();
    assert_eq!(patch.slider_max, Some(9.0));
}

#[test]
fn undefined_parameters_become_sliders() {
    let mut s = Session::new();
    let f = ok(&mut s, "f(x)=a x^2+b");
    assert!(f.error.is_none());
    assert_eq!(texts(&s), ["f(x) = a*x^2 + b", "a = 1", "b = 1"]);
    let a = named(&s, "a").slider.unwrap();
    assert_eq!((a.value, a.min, a.max, a.step), (1.0, -5.0, 5.0, 0.1));
    // Ett angresteg fjerner funksjonen og gliderne den laget.
    assert!(s.undo());
    assert!(s.objects().is_empty());
    assert!(s.redo());
    assert_eq!(s.objects().len(), 3);
}

#[test]
fn coordinates_and_defined_names_get_no_sliders() {
    let mut s = Session::new();
    ok(&mut s, "k = 2");
    ok(&mut s, "y = k x + 1");
    assert_eq!(s.objects().len(), 2);
    ok(&mut s, "g(t) = t^2");
    assert_eq!(s.objects().len(), 3);
}

#[test]
fn defined_names_are_read_as_whole_words() {
    let mut s = Session::new();
    ok(&mut s, "xy := 3");
    assert_eq!(ok(&mut s, "2xy").text, "2*xy");
    let mut fresh = Session::new();
    assert_eq!(ok(&mut fresh, "b = 2xy").text, "b(x) = 2*x*y");
}

#[test]
fn dependents_follow_sliders() {
    let mut s = Session::new();
    let f = ok(&mut s, "f(x) = a x");
    ok(&mut s, "c = f(2) + 1");
    ok(&mut s, "P = (a, f(a))");
    assert_eq!(value(&s, "c"), "3");
    assert_eq!(height_at_end(&s, f.id), 5.0);
    let a = named(&s, "a");
    assert!(s.set_slider(a.id, 0.5, None));
    assert_eq!(value(&s, "c"), "2");
    assert_eq!(value(&s, "P"), "(0.5, 0.25)");
    assert_eq!(height_at_end(&s, f.id), 2.5);
    // Verdien holder seg på steget og i intervallet.
    s.set_slider(a.id, 0.30000000000000004, None);
    assert_eq!(named(&s, "a").text, "a = 0.3");
    s.set_slider(a.id, 100.0, None);
    assert_eq!(named(&s, "a").text, "a = 5");
}

#[test]
fn a_gesture_is_one_undo_step() {
    let mut s = Session::new();
    let a = ok(&mut s, "a = 1");
    for i in 0..50 {
        s.set_slider(a.id, f64::from(i) / 20.0, Some(7));
    }
    s.set_slider(a.id, -2.0, Some(8));
    assert!(s.undo());
    assert_eq!(named(&s, "a").text, "a = 2.5");
    assert!(s.undo());
    assert_eq!(named(&s, "a").text, "a = 1");
}

#[test]
fn undo_tracks_unsaved_changes() {
    let mut s = Session::new();
    assert!(!s.document_state().dirty && !s.document_state().can_undo);
    ok(&mut s, "a = 1");
    assert!(s.document_state().dirty);
    s.undo();
    assert!(!s.document_state().dirty && s.document_state().can_redo);
    ok(&mut s, "b = 1");
    assert!(!s.document_state().can_redo);
    // Uten lagring blir dokumentet fortsatt ulagret.
    assert!(s.save(None).is_err());
    assert!(s.document_state().dirty);
}

#[test]
fn circular_definitions_are_rejected() {
    let mut s = Session::new();
    assert!(matches!(s.eval_input("f(x) = f(x)"), InputResult::Error { .. }));
    assert!(matches!(s.eval_input("a = a + 1"), InputResult::Error { .. }));
    ok(&mut s, "a = b");
    let result = s.eval_input("b = a");
    assert!(matches!(result, InputResult::Error { ref code, .. } if code == "circular"));
    assert_eq!(value(&s, "a"), "1");
}

#[test]
fn deep_chains_do_not_hang() {
    let mut s = Session::new();
    ok(&mut s, "a_0 = 1");
    for i in 1..40 {
        ok(&mut s, &format!("a_{i} = a_{} + a_{}", i - 1, i - 1));
    }
    assert!(named(&s, "a_39").error.is_some());
}

#[test]
fn missing_dependencies_are_reported_inline() {
    let mut s = Session::new();
    let g = ok(&mut s, "g(x) = h(x) + 1");
    assert_eq!(g.error.unwrap().code, "unknownFunction");
    ok(&mut s, "h(x) = k x");
    assert!(named(&s, "g").error.is_none());
    let k = named(&s, "k");
    assert!(s.delete_object(k.id));
    let error = named(&s, "g").error.unwrap();
    assert_eq!((error.code.as_str(), error.name.as_deref()), ("unknownName", Some("k")));
    assert!(drawn(&s, g.id).is_empty());
}

#[test]
fn unnamed_input_gets_names() {
    let mut s = Session::new();
    assert_eq!(ok(&mut s, "x^2").text, "f(x) = x^2");
    assert_eq!(ok(&mut s, "x + 1").text, "g(x) = x + 1");
    assert_eq!(ok(&mut s, "(1, 2)").text, "A = (1, 2)");
    let sum = ok(&mut s, "2 + 3");
    assert_eq!((sum.name, sum.decimal_value.unwrap().text.as_str()), (None, "5"));
}

#[test]
fn editing_keeps_identity() {
    let mut s = Session::new();
    let f = ok(&mut s, "x^2");
    ok(&mut s, "g(x) = x");
    let patch = |text: &str| ObjectPatch { text: Some(text.to_owned()), ..Default::default() };
    match s.update_object(f.id, patch("m x^3")) {
        InputResult::Ok { object } => assert_eq!(object.text, "f(x) = m*x^3"),
        other => panic!("{other:?}"),
    }
    assert_eq!(named(&s, "m").slider.unwrap().value, 1.0);
    let taken = s.update_object(f.id, patch("g(x) = 1"));
    assert!(matches!(taken, InputResult::Error { ref code, .. } if code == "nameTaken"));
    assert_eq!(named(&s, "f").text, "f(x) = m*x^3");
}

#[test]
fn visibility_range_and_duplicate() {
    let mut s = Session::new();
    let f = ok(&mut s, "f(x) = x");
    s.update_object(f.id, ObjectPatch { visible: Some(false), ..Default::default() });
    assert!(drawn(&s, f.id).is_empty());
    let a = ok(&mut s, "a = 4");
    s.update_object(a.id, ObjectPatch { slider_max: Some(2.0), ..Default::default() });
    assert_eq!(named(&s, "a").slider.unwrap().value, 2.0);
    let bad = ObjectPatch { slider_step: Some(0.0), ..Default::default() };
    assert!(matches!(s.update_object(a.id, bad), InputResult::Error { .. }));
    match s.duplicate_object(f.id) {
        InputResult::Ok { object } => assert_eq!(object.text, "g(x) = x"),
        other => panic!("{other:?}"),
    }
    assert_eq!(s.objects().len(), 3);
}

#[test]
fn free_points_can_be_dragged() {
    let mut s = Session::new();
    let a = ok(&mut s, "A = (1, 2)");
    ok(&mut s, "B = (2*1, 0)");
    assert!(s.move_point(a.id, -1.2345, 3.0, 0.02, Some(1)));
    assert!(s.move_point(a.id, -1.5, 3.456, 0.02, Some(1)));
    assert_eq!(named(&s, "A").text, "A = (-1.5, 3.46)");
    let b = named(&s, "B");
    assert!(!s.move_point(b.id, 0.0, 0.0, 0.02, None));
    assert!(matches!(drawn(&s, b.id)[..], [DrawItem::Point { draggable: false, .. }]));
    s.undo();
    assert_eq!(named(&s, "A").text, "A = (1, 2)");
}

#[test]
fn lists_vertical_lines_and_text() {
    let mut s = Session::new();
    let l = ok(&mut s, "L = {(1, 1), (2, 4)}");
    assert_eq!(drawn(&s, l.id).len(), 2);
    let v = ok(&mut s, "x = 2");
    assert_eq!(drawn(&s, v.id).len(), 1);
    assert_eq!(ok(&mut s, "\"hei\"").kind, ObjectKind::Text);
    let numbers = ok(&mut s, "M = {1, 1/4}");
    assert_eq!(numbers.decimal_value.unwrap().text, "{1, 0.25}");
}

#[test]
fn suggestions_are_keys() {
    let mut s = Session::new();
    let f = ok(&mut s, "x^2");
    let keys: Vec<_> = s.suggestions(f.id).into_iter().map(|s| s.key).collect();
    assert_eq!(keys, ["roots", "extrema", "yIntercept"]);
    let a = ok(&mut s, "a = 1");
    assert!(s.suggestions(a.id).is_empty());
}

fn row(result: CasResult) -> CasRowDto {
    match result {
        CasResult::Ok { row } => *row,
        other => panic!("{other:?}"),
    }
}

#[test]
fn cas_rows_reference_each_other() {
    let mut s = Session::new();
    ok(&mut s, "a = 3");
    let first = row(s.cas_eval(1, "a + 1", CasMode::Numeric));
    assert_eq!(first.output.unwrap().text, "4");
    let second = row(s.cas_eval(2, "2$1", CasMode::Numeric));
    assert_eq!(second.output.unwrap().text, "8");
    assert!(second.input_latex.contains(r"\$ 1"), "{}", second.input_latex);
    // Uten CAS-motor gjentas uttrykket.
    let third = row(s.cas_eval(3, "x^2 = $2", CasMode::Solve));
    assert_eq!((third.status, third.output.unwrap().text.as_str()), (CasStatus::Echo, "x^2 = 8"));
    // Radene regnes på nytt når dokumentet endres.
    let a = named(&s, "a");
    s.set_slider(a.id, 4.0, None);
    assert_eq!(s.cas_rows()[1].output.as_ref().unwrap().text, "10");
    assert!(matches!(s.cas_eval(1, "$1", CasMode::Exact), CasResult::Error { .. }));
    assert!(matches!(s.cas_eval(9, "(", CasMode::Exact), CasResult::Error { .. }));
    assert!(s.cas_delete(1));
    assert_eq!(s.cas_rows()[0].status, CasStatus::Error);
}

#[test]
fn calculator_changes_nothing() {
    let s = Session::new();
    assert_eq!(row(s.calculate("sqrt(16) + 1")).output.unwrap().text, "5");
    assert!(!s.document_state().dirty);
}

struct Doubler;

impl Cas for Doubler {
    fn simplify(&self, _expr: &Expr) -> Option<Expr> {
        None
    }

    fn eval_command(
        &self,
        mode: CasMode,
        expr: &Expr,
        _definitions: &Definitions,
    ) -> Option<Result<Expr, String>> {
        (mode == CasMode::Expand).then(|| Ok(Expr::Tuple(vec![expr.clone(), expr.clone()])))
    }
}

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<SavedDocument>>);

impl Storage for Memory {
    fn save(&self, _path: &Path, document: &SavedDocument) -> Result<(), String> {
        *self.0.lock().unwrap() = document.clone();
        Ok(())
    }

    fn load(&self, _path: &Path) -> Result<SavedDocument, String> {
        Ok(self.0.lock().unwrap().clone())
    }
}

#[test]
fn engines_can_be_replaced() {
    let memory = Memory::default();
    let engines =
        Engines { cas: Box::new(Doubler), storage: Box::new(memory.clone()), ..Engines::default() };
    let mut s = Session::with_engines(engines);
    assert_eq!(row(s.cas_eval(1, "1", CasMode::Expand)).output.unwrap().text, "(1, 1)");
    ok(&mut s, "g(x) = areal x");
    ok(&mut s, "h(x) = x");
    ok(&mut s, "areal := 2");
    let before = texts(&s);
    s.save(Some("prove.skcas".into())).unwrap();
    assert_eq!(s.document_state().name.as_deref(), Some("prove"));
    assert!(!s.document_state().dirty);
    s.open("prove.skcas".into()).unwrap();
    assert_eq!(texts(&s), before);
}
