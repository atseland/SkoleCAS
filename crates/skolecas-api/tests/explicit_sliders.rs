//! Glidere lages bare når det er bedt om, og filer som alt har dem åpnes som før.

use std::path::PathBuf;

use skolecas_api::{CasMode, CasResult, Host, InputResult, Session};
use skolecas_geo::Sliders;

fn names(s: &Session) -> Vec<String> {
    s.objects().into_iter().filter_map(|o| o.name).collect()
}

fn texts(s: &Session) -> Vec<String> {
    s.objects().into_iter().map(|o| o.text).collect()
}

/// Filen er lagret av versjonen som laget glidere uten å spørre: `f(x)=a x^2+b` og
/// `P = (a, f(a))` med gliderne `a` og `b`.
fn old_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/auto_sliders.skcas")
}

#[test]
fn a_saved_file_with_automatic_sliders_opens_as_before() {
    let mut host = Host::new(None);
    host.open(old_file()).unwrap();
    let s = &mut host.session;
    assert_eq!(texts(s), ["f(x) = a*x^2 + b", "a = 1", "b = 1", "P = (a, f(a))"]);
    let a = s.objects().into_iter().find(|o| o.name.as_deref() == Some("a")).unwrap();
    let slider = a.slider.expect("a er fortsatt en glider");
    assert_eq!((slider.min, slider.max, slider.step), (-5.0, 5.0, 0.1));
    // Gliderne driver fortsatt funksjonen og punktet.
    assert!(s.set_slider(a.id, 2.0, None));
    let p = s.objects().into_iter().find(|o| o.name.as_deref() == Some("P")).unwrap();
    assert_eq!(p.decimal_value.expect("har verdi").text, "(2, 9)");
    // En ny inntasting som bruker navnene, trenger ikke noe valg.
    assert!(matches!(s.eval_input("g(x) = a x + b"), InputResult::Ok { .. }));
}

fn casted(result: CasResult) -> String {
    match result {
        CasResult::Ok { row } => row.output.map(|o| o.text).unwrap_or_default(),
        CasResult::Error { error, .. } => panic!("{error:?}"),
    }
}

#[test]
fn showing_a_cas_row_asks_before_it_makes_sliders() {
    let mut s = Session::new();
    casted(s.cas_eval(1, "f(x) = a x^2 + b", CasMode::Keep));
    let refused = s.cas_show(1, true);
    let CasResult::Error { error, .. } = refused else { panic!("ikke avvist") };
    assert_eq!(error.code, "geo.undefinedNames");
    assert!(s.objects().is_empty());
    // Knappen sender det samme med valget.
    assert!(matches!(s.cas_show_with(1, true, Sliders::Create), CasResult::Ok { .. }));
    assert_eq!(names(&s), ["f", "a", "b"]);
    assert!(s.undo());
    assert!(s.objects().is_empty());
}

#[test]
fn a_shown_row_edited_to_need_sliders_keeps_its_object() {
    let mut s = Session::new();
    casted(s.cas_eval(1, "f(x) = x^2", CasMode::Keep));
    assert!(matches!(s.cas_show(1, true), CasResult::Ok { .. }));
    assert_eq!(texts(&s), ["f(x) = x^2"]);
    // Raden endres til å trenge en glider; objektet i grafikken står som det var, uten glider.
    casted(s.cas_eval(1, "f(x) = a x^2", CasMode::Keep));
    assert_eq!(texts(&s), ["f(x) = x^2"]);
}
