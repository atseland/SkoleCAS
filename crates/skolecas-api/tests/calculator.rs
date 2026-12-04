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
