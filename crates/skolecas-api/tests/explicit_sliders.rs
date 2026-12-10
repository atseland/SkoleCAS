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

/// Filen har innholdet fra versjonen som laget glidere uten å spørre: `f(x)=a x^2+b` og
/// `P = (a, f(a))` med gliderne `a` og `b`. Den er flyttet til filformat 2.0 (flaten `plane`),
/// siden eldre filer ikke leses lenger.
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
    let CasResult::Ok { row } = s.cas_eval(1, "f(x) = a x^2", CasMode::Keep) else { panic!() };
    assert_eq!(texts(&s), ["f(x) = x^2"]);
    // Raden spør med «Lag glider a» (S1), og knappen gjør objektet til det raden sier.
    assert_eq!(row.undefined_names, ["a"]);
    assert!(matches!(s.cas_show_with(1, true, Sliders::Create), CasResult::Ok { .. }));
    assert_eq!(texts(&s), ["f(x) = a*x^2", "a = 1"]);
    assert!(s.cas_rows()[0].undefined_names.is_empty());
    // Ett angresteg tar tilbake objektet og fjerner glideren.
    assert!(s.undo());
    assert_eq!(texts(&s), ["f(x) = x^2"]);
}

/// En avvist inntasting er ingen endring: ikke i innholdet, ikke i «ulagret» og ikke i
/// angre/gjør om, selv om den er prøvd ut og rullet tilbake inne i motoren.
#[test]
fn a_refused_input_changes_nothing_at_all() {
    let mut s = Session::new();
    assert!(matches!(s.eval_input("k = 2"), InputResult::Ok { .. }));
    assert!(matches!(s.eval_input("f(x) = k x"), InputResult::Ok { .. }));
    assert!(s.undo());
    let before = s.document_state();
    assert!(before.can_redo && before.can_undo);
    let objects = texts(&s);
    for text in ["g(x) = a x^2 + b", "k = c + 1", "h(x) = k x + m"] {
        assert!(matches!(s.eval_input(text), InputResult::Error { .. }), "{text}");
        let after = s.document_state();
        assert_eq!(after.revision, before.revision, "{text}");
        assert_eq!(after.dirty, before.dirty, "{text}");
        assert!(after.can_redo, "{text}: gjør om er tapt");
        assert_eq!(texts(&s), objects, "{text}");
    }
    // Gjør om virker fortsatt.
    assert!(s.redo());
    assert_eq!(texts(&s), ["k = 2", "f(x) = k*x"]);
}

#[test]
fn a_row_reaches_the_sliders_through_a_figure_function() {
    use skolecas_api::CasMode;
    let mut s = Session::new();
    s.eval_input_with("f(x) = a x^2 + b", Sliders::Create);
    let CasResult::Ok { row } = s.cas_eval(1, "f(2)", CasMode::Exact) else { panic!() };
    assert_eq!(row.output.unwrap().text, "5");
    let mark = |s: &Session| s.cas_rows()[0].from_figure.clone().unwrap().message;
    // Funksjonen med definisjon, og gliderne den bygger på med verdi.
    assert_eq!(mark(&s), "Fra figuren: a = 1, b = 1, f(x) = a*x^2 + b");
    let a = s.objects().into_iter().find(|o| o.name.as_deref() == Some("a")).unwrap().id;
    assert!(s.set_slider(a, 2.0, None));
    assert_eq!(s.cas_rows()[0].output.clone().unwrap().text, "9");
    assert_eq!(mark(&s), "Fra figuren: a = 2, b = 1, f(x) = a*x^2 + b");
}
