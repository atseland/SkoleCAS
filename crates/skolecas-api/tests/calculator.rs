//! `ans` i Kalkulator: svaret sendes tilbake slik det ble lest, også når det har vilkår.

use skolecas_api::{CalcDto, CalcResult, Session};
use skolecas_doc::{AngleUnit, Language};

fn answer(s: &Session, input: &str, earlier: &[String]) -> CalcDto {
    match s.calculate(input, earlier) {
        CalcResult::Ok { answer } => *answer,
        CalcResult::Error { error, .. } => panic!("{input}: {}", error.message),
    }
}

fn refused(s: &Session, input: &str, earlier: &[String]) -> (String, String) {
    match s.calculate(input, earlier) {
        CalcResult::Error { error, .. } => (error.code, error.message),
        CalcResult::Ok { answer } => panic!("{input}: {:?}", answer.exact.text),
    }
}

/// Svar med vilkår, periodiske løsninger og vanlige svar.
const ASKED: &[&str] = &[
    "Løs(sqrt(x) = a)",
    "Løs(a x = 1, x)",
    "Løs(x^2 = a, x)",
    "Løs(sin(x) = 1/2)",
    "Løs(cos(x) = 0)",
    "Sum(a^k, k, 0, inf)",
    "Løs(x^2 = 4)",
    "Løs(x^2 < 4)",
    "Løs(x^2 = -1)",
    "Integrer(x^n, x)",
    "sqrt(a^2)",
    "x^2 = 4",
    "2 > 1",
    "(1, 2)",
    "2/3",
];

fn ans_repeats_the_answer(degrees: bool, language: Language) {
    let mut s = Session::new();
    if degrees {
        let mut settings = s.settings();
        settings.angle_unit = AngleUnit::Degrees;
        s.set_settings(settings);
    }
    s.set_language(language);
    for input in ASKED {
        let first = answer(&s, input, &[]);
        let earlier = [first.reuse.clone()];
        for again in ["ans", "ans1"] {
            let second = answer(&s, again, &earlier);
            assert_eq!(second.exact, first.exact, "{input} {again} {degrees} {language:?}");
            assert_eq!(second.reuse, first.reuse, "{input} {again}");
            assert_eq!(second.result, first.result, "{input} {again}");
        }
    }
}

#[test]
fn ans_repeats_conditional_answers() {
    ans_repeats_the_answer(false, Language::Nb);
    ans_repeats_the_answer(true, Language::Nb);
    ans_repeats_the_answer(false, Language::En);
}

/// Vilkåret skal aldri bli til regning: «når» ble før lest som `n·å·r`.
#[test]
fn the_condition_is_not_read_as_a_product() {
    let s = Session::new();
    let sum = answer(&s, "Sum(a^k, k, 0, inf)", &[]);
    assert_eq!(sum.exact.text, "-1/(a - 1) når |a| < 1");
    let again = answer(&s, "ans", std::slice::from_ref(&sum.reuse));
    assert_eq!(again.exact.text, "-1/(a - 1) når |a| < 1");
}

#[test]
fn calculating_with_a_conditional_answer_explains_why_not() {
    let s = Session::new();
    for input in ["Løs(sqrt(x) = a)", "Løs(sin(x) = 1/2)", "Sum(a^k, k, 0, inf)"] {
        let first = answer(&s, input, &[]);
        let earlier = [first.reuse, "7".to_owned()];
        for again in ["ans1 + 1", "2 ans1"] {
            let (code, message) = refused(&s, again, &earlier);
            assert_eq!(code, "calc.conditionalAnswer", "{input} {again}: {message}");
            assert!(message.contains("ans1"), "{message}");
        }
        // Det andre svaret har ikke noe vilkår.
        assert_eq!(answer(&s, "ans + 1", &earlier).exact.text, "8");
    }
}

/// Et vilkår kan stå ved svaret selv og ledd i en liste. Andre steder ville den interne formen
/// vist seg, så utregningen avslås.
#[test]
fn a_condition_never_shows_in_its_internal_form() {
    let s = Session::new();
    for input in ["Løs(a x = 1, x)", "Løs(sin(x) = 1/2)", "Sum(a^k, k, 0, inf)"] {
        let first = answer(&s, input, &[]);
        let earlier = [first.reuse];
        for again in ["(ans, 1)", "f(x) = ans"] {
            let (code, message) = refused(&s, again, &earlier);
            assert_eq!(code, "calc.conditionalAnswer", "{input} {again}: {message}");
        }
        let listed = answer(&s, "{ans}", &earlier);
        assert_eq!(listed.exact.text, format!("{{{}}}", first.exact.text), "{input}");
    }
    // Uten vilkår kan svaret stå hvor som helst.
    assert_eq!(answer(&s, "(ans, 1)", &["2".to_owned()]).exact.text, "(2, 1)");
}

#[test]
fn missing_answers_are_named() {
    let s = Session::new();
    assert_eq!(refused(&s, "ans + 1", &[]).0, "noAnswer");
    assert_eq!(refused(&s, "ans1", &[]).0, "noAnswer");
    // Før ble `ans5` med to svar lest som `ans·5`.
    let earlier = ["2".to_owned(), "3".to_owned()];
    let (code, message) = refused(&s, "ans5 + 1", &earlier);
    assert_eq!(code, "calc.noSuchAnswer", "{message}");
    assert!(message.contains("ans5"), "{message}");
}

#[test]
fn an_answer_that_cannot_be_read_says_so() {
    let s = Session::new();
    let (code, message) = refused(&s, "ans", &["(1 +".to_owned()]);
    assert_eq!(code, "calc.unreadAnswer", "{message}");
}

// Kalkulatoren er frakoblet: den ser ikke objektene i figuren.

/// Et dokument med funksjonen `f(x) = a x^2 + b` og tallene `a = 1`, `b = 1`.
fn figure() -> skolecas_api::Host {
    let mut host = skolecas_api::Host::new(None);
    for line in ["a = 1", "b = 1", "f(x) = a x^2 + b"] {
        host.session.eval_input(line);
    }
    host
}

/// Det Kalkulatoren svarer: eksakt tekst, eller feilkoden.
fn reply(host: &mut skolecas_api::Host, text: &str) -> String {
    match host.calc_run(text) {
        skolecas_api::CalcRun::Ok { answer, .. } => answer.exact.text,
        skolecas_api::CalcRun::Error { error, .. } => format!("feil: {}", error.code),
    }
}

#[test]
fn the_calculator_does_not_read_names_from_the_figure() {
    let mut with = figure();
    let mut without = skolecas_api::Host::new(None);
    // Navn fra figuren er navn uten verdi, som når figuren er tom. Særlig gir ikke `a + b` 2.
    for text in ["a + b", "f(2)", "q + 1", "a x^2 + b", "If(a > 0, a, -a)"] {
        let (found, empty) = (reply(&mut with, text), reply(&mut without, text));
        assert_eq!(found, empty, "{text}");
        assert!(found != "2" && found != "5", "{text}: {found}");
    }
    assert_eq!(reply(&mut with, "a + b"), "a + b");
    assert_eq!(reply(&mut with, "f(2)"), "f(2)");
    // Det gjelder uansett hvordan navnet er definert, også for en funksjon som `f(2)` står i.
    assert_eq!(reply(&mut with, "f(2) + 1"), "1 + f(2)");
}

#[test]
fn answers_constants_and_functions_still_work_beside_a_figure() {
    let mut host = figure();
    // Et objekt i figuren som heter `ans`, er ikke svaret: uten tidligere svar er det en feil.
    host.session.eval_input("ans = 7");
    assert_eq!(reply(&mut host, "ans + 1"), "feil: noAnswer");
    assert_eq!(reply(&mut host, "2 + 3"), "5");
    assert_eq!(reply(&mut host, "ans * 2"), "10");
    assert_eq!(reply(&mut host, "ans1 + ans2"), "15");
    assert_eq!(reply(&mut host, "π"), "π");
    assert_eq!(reply(&mut host, "2 e"), "2*e");
    assert_eq!(reply(&mut host, "sqrt(8) + sin(π/2)"), "1 + 2*sqrt(2)");
    // Vinkelenheten er dokumentets.
    let mut settings = host.session.settings();
    settings.angle_unit = AngleUnit::Degrees;
    host.session.set_settings(settings);
    assert_eq!(reply(&mut host, "sin(30)"), "1/2");
}

#[test]
fn the_history_is_not_touched_when_the_figure_changes() {
    let mut host = figure();
    host.session.eval_input("s = Slider(0, 10)");
    assert_eq!(reply(&mut host, "3 + 4"), "7");
    assert_eq!(reply(&mut host, "a + b"), "a + b");
    let before = host.calc_history();
    // Nye navn og endrede verdier i figuren rører ikke ved historikken.
    host.session.eval_input("a = 5");
    host.session.eval_input("b = 9");
    host.session.eval_input("f(x) = 2 x");
    assert_eq!(host.calc_history(), before);
    // Heller ikke de neste utregningene, som bruker `ans` fra historikken.
    assert_eq!(reply(&mut host, "ans1 + ans1"), "14");
    assert_eq!(reply(&mut host, "a + b"), "a + b");
    assert_eq!(host.calc_history()[..before.len()], before[..]);
}
