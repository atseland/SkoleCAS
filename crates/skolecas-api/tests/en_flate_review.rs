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
