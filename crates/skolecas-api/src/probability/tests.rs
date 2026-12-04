use serde_json::json;

use super::{BoundKey, Computed, Mode, Settings};
use crate::hypothesis::TestSettings;
use crate::{CasMode, CasResult, InputResult, Session};

fn settings(distribution: &str, params: &[(&str, &str)], mode: Mode, a: &str, b: &str) -> Settings {
    let params = params.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
    Settings {
        distribution: distribution.to_owned(),
        params: [(distribution.to_owned(), params)].into(),
        mode,
        a: a.to_owned(),
        b: b.to_owned(),
        ..Settings::default()
    }
}

fn probability(computed: &Computed) -> f64 {
    assert_eq!(computed.error, None);
    computed.result.as_ref().expect("et resultat").probability
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} != {b}");
}

#[test]
fn discrete_intervals() {
    let session = Session::new();
    let s = settings("binomial", &[("n", "10"), ("p", "0.5")], Mode::Left, "", "3");
    let r = session.probability(&s, None);
    near(probability(&r), 0.171875, 1e-14);
    let outcome = r.result.unwrap();
    assert_eq!(outcome.expression, "P(X ≤ 3)");
    assert_eq!(outcome.probability_text, "0.171875");
    assert_eq!(outcome.chart.bars.len(), 11);
    assert_eq!(outcome.chart.bars.iter().filter(|b| b.selected).count(), 4);
    near(outcome.chart.bars[3].c, 0.171875, 1e-14);
    let moments = r.moments.unwrap();
    assert_eq!((moments.mean.as_str(), moments.variance.as_str()), ("5", "2.5"));

    let s = settings("binomial", &[], Mode::Right, "7", "");
    near(probability(&session.probability(&s, None)), 0.171875, 1e-14);
    let s = settings("binomial", &[], Mode::Between, "2.5", "7.9");
    let r = session.probability(&s, None);
    near(probability(&r), (1024.0 - 2.0 * 56.0) / 1024.0, 1e-13);
    assert_eq!(r.result.unwrap().expression, "P(3 ≤ X ≤ 7)");
}

#[test]
fn exact_ties_round_up() {
    let session = Session::new();
    for (b, expected) in [("7", "0.945313"), ("3", "0.171875")] {
        let s = settings("binomial", &[], Mode::Left, "", b);
        assert_eq!(session.probability(&s, None).result.unwrap().probability_text, expected);
    }
    assert_eq!(super::probability_text(120.0 / 1024.0), "0.117188");
    assert_eq!(super::probability_text(1.0), "1");
}

#[test]
fn wrong_arity_is_reported_as_such() {
    let mut session = Session::new();
    for input in ["Binomial(10, 0.5)", "InversNormal(0, 1)", "a = 1 + Poisson(3)"] {
        let InputResult::Error { error, .. } = session.eval_input(input) else {
            panic!("{input} skulle avvises");
        };
        assert_eq!(error.code, "arity", "{input}");
    }
    assert!(session.objects().is_empty());
}

#[test]
fn normal_both_ways() {
    let session = Session::new();
    let s = settings("normal", &[], Mode::Between, "-1.96", "1.96");
    near(probability(&session.probability(&s, None)), 0.950_004_209_703_559, 1e-12);
    let r = session.probability(&settings("normal", &[], Mode::Left, "", ""), Some("0.975"));
    let outcome = r.result.unwrap();
    assert_eq!(outcome.b.text, "1.959964");
    assert!(outcome.solved && !outcome.inexact);
    let r = session.probability(&settings("normal", &[], Mode::Between, "", ""), Some("95 %"));
    let outcome = r.result.unwrap();
    assert_eq!((outcome.a.text.as_str(), outcome.b.text.as_str()), ("-1.959964", "1.959964"));
    let r = session.probability(&settings("normal", &[], Mode::Right, "", ""), Some("0.025"));
    assert_eq!(r.result.unwrap().a.text, "1.959964");
}

#[test]
fn bounds_keep_precision_for_narrow_distributions() {
    let session = Session::new();
    let s = settings("normal", &[("mu", "1000000"), ("sigma", "1")], Mode::Left, "", "");
    let outcome = session.probability(&s, Some("0.975")).result.unwrap();
    assert_eq!(outcome.b.text, "1000001.96");
    near(outcome.probability, 0.975, 1e-4);
    let s = settings("normal", &[("mu", "1000000"), ("sigma", "1")], Mode::Between, "", "");
    let outcome = session.probability(&s, None).result.unwrap();
    assert_eq!((outcome.a.text.as_str(), outcome.b.text.as_str()), ("999999", "1000001"));
}

#[test]
fn discrete_inverse() {
    let session = Session::new();
    let solve = |mode, p| {
        let r = session.probability(&settings("binomial", &[], mode, "", ""), Some(p));
        r.result.expect("et resultat")
    };
    assert_eq!(solve(Mode::Left, "0.171875").b.text, "3");
    assert!(!solve(Mode::Left, "0.171875").inexact);
    assert_eq!(solve(Mode::Right, "0.171875").a.text, "7");
    let between = solve(Mode::Between, "0.95");
    assert_eq!((between.a.text.as_str(), between.b.text.as_str()), ("2", "8"));
    assert!(between.inexact && between.probability >= 0.95);
}

#[test]
fn errors_name_the_field() {
    let session = Session::new();
    let field = |s: &Settings, target| session.probability(s, target).error.unwrap().field;
    assert_eq!(field(&settings("binomial", &[("p", "2")], Mode::Left, "", ""), None), "p");
    assert_eq!(field(&settings("binomial", &[("n", "2.5")], Mode::Left, "", ""), None), "n");
    assert_eq!(field(&settings("normal", &[("sigma", "0")], Mode::Left, "", ""), None), "sigma");
    assert_eq!(field(&settings("normal", &[], Mode::Between, "2", "1"), None), "b");
    assert_eq!(field(&settings("normal", &[], Mode::Left, "", "x+"), None), "b");
    assert_eq!(field(&settings("normal", &[], Mode::Left, "", ""), Some("1,2")), "probability");
}

#[test]
fn every_distribution_gives_finite_json() {
    let session = Session::new();
    for family in super::FAMILIES {
        for mode in [Mode::Left, Mode::Between, Mode::Right] {
            let mut s = settings(family.kind.id(), &[], mode, "", "");
            s.normal_approximation = true;
            let r = session.probability(&s, None);
            let p = probability(&r);
            assert!((0.0..=1.0).contains(&p), "{}", family.kind.id());
            let json = serde_json::to_string(&r).unwrap();
            // `null` i grafen betyr at et tall ikke var endelig.
            let chart = serde_json::to_string(&r.result.unwrap().chart).unwrap();
            assert!(!chart.contains("null"), "{}: {json}", family.kind.id());
        }
    }
    // Ytterpunkter: tetthet som går mot uendelig, momenter som ikke finnes, uendelige grenser
    // og veldig brede fordelinger.
    for (id, params, b) in [
        ("chiSquared", vec![("df", "1")], "1"),
        ("studentT", vec![("df", "1")], "inf"),
        ("binomial", vec![("n", "1000000000")], "500000000"),
        ("poisson", vec![("lambda", "1000000000")], "inf"),
    ] {
        let r = session.probability(&settings(id, &params, Mode::Left, "", b), None);
        probability(&r);
        let chart = &r.result.as_ref().unwrap().chart;
        assert!(chart.bars.len() <= 600);
        assert!(!serde_json::to_string(chart).unwrap().contains("null"), "{id}");
    }
}

#[test]
fn parameters_can_use_objects() {
    let mut session = Session::new();
    session.eval_input("q = 0.5");
    let s = settings("binomial", &[("p", "q")], Mode::Left, "", "3");
    near(probability(&session.probability(&s, None)), 0.171875, 1e-14);
}

#[test]
fn state_is_saved_with_the_document() {
    let mut session = Session::new();
    assert_eq!(session.set_probability_settings(&Settings::default()), Ok(false));
    assert!(!session.dirty());
    let mut s = settings("normal", &[("mu", "100"), ("sigma", "15")], Mode::Right, "130", "");
    s.test.fields.insert("mu0".to_owned(), "50".to_owned());
    assert_eq!(session.set_probability_settings(&s), Ok(true));
    assert!(session.dirty());

    let document = session.to_document().unwrap();
    let bytes = skolecas_doc::to_bytes(&document).unwrap();
    let mut other = Session::new();
    other.load_document(&skolecas_doc::from_bytes(&bytes).unwrap()).unwrap();
    assert_eq!(other.probability_settings(), s);
    assert!(!other.dirty() && !other.document_state().can_undo);
    assert_eq!(other.set_probability_settings(&s), Ok(false));
    assert!(!other.dirty());

    assert!(session.undo());
    assert_eq!(session.probability_settings(), Settings::default());
    session.new_document();
    assert_eq!(session.probability_settings(), Settings::default());
}

#[test]
fn commands_in_algebra_and_cas() {
    let mut session = Session::new();
    let InputResult::Ok { object } = session.eval_input("Binomial(10, 0.5, 3, true)") else {
        panic!("kommandoen skulle gi et tall");
    };
    assert_eq!(object.decimal_value.unwrap().text, "0.171875");
    assert_eq!(session.objects().len(), 1);
    for mode in [CasMode::Exact, CasMode::Numeric] {
        let CasResult::Ok { row } = session.cas_eval(1, "Binomisk(10, 0.5, 3, sann)", mode) else {
            panic!("CAS-raden skulle regnes ut");
        };
        assert_eq!(row.output.unwrap().text, "0.171875", "{mode:?}");
    }
    let crate::CalcResult::Ok { answer } = session.calculate("InversNormal(0, 1, 0.975)", &[])
    else {
        panic!("kalkulatoren skulle regne ut");
    };
    assert!(answer.decimal.text.starts_with("1.95996"), "{:?}", answer.decimal);
}

#[test]
fn hypothesis_tests() {
    let session = Session::new();
    let test = |kind: &str, fields: serde_json::Value, alternative: &str| {
        let settings: TestSettings = serde_json::from_value(
            json!({ "kind": kind, "fields": fields, "alternative": alternative }),
        )
        .unwrap();
        session.hypothesis_test(&settings)
    };
    // t = 1 med én frihetsgrad gir p = 0.5.
    let r = test("tMean", json!({ "data": "0 2", "mu0": "0" }), "two").result.unwrap();
    near(r.statistic, 1.0, 1e-14);
    near(r.p_value, 0.5, 1e-12);
    assert!(!r.reject);
    assert_eq!(r.hypotheses.unwrap().alternative, "μ ≠ 0");
    let summary =
        json!({ "mean": "2.228138851986", "s": "3.3166247903554", "n": "11", "mu0": "0" });
    near(test("tMean", summary, "two").result.unwrap().p_value, 0.05, 1e-9);

    let r =
        test("zMean", json!({ "mean": "52", "sigma": "10", "n": "25", "mu0": "50" }), "greater");
    near(r.result.unwrap().p_value, 0.158_655_253_931_457_05, 1e-12);
    let r = test("proportion", json!({ "successes": "60", "n": "100", "p0": "0.5" }), "two");
    assert!(r.result.unwrap().reject);
    let r = test("welch", json!({ "data1": "1; 2; 3", "data2": "1, 2, 3" }), "two");
    near(r.result.unwrap().p_value, 1.0, 1e-12);
    let r = test("chiFit", json!({ "observed": "10 20 30" }), "two").result.unwrap();
    near(r.p_value, (-5.0f64).exp(), 1e-12);
    let r = test("chiIndependence", json!({ "table": "10 20\n20 10" }), "two").result.unwrap();
    assert_eq!(r.df.as_deref(), Some("1"));
    assert_eq!(r.expected.unwrap()[0], ["15", "15"]);

    let field = |kind, fields| test(kind, fields, "two").error.unwrap().field;
    assert_eq!(field("tMean", json!({ "data": "1", "mu0": "0" })), "data");
    assert_eq!(field("tMean", json!({ "data": "1,5 2", "mu0": "0" })), "data");
    assert_eq!(
        field("proportion", json!({ "successes": "5", "n": "4", "p0": "0.5" })),
        "successes"
    );
    assert_eq!(field("chiIndependence", json!({ "table": "1 2\n3" })), "table");
}

#[test]
fn the_left_interval_comes_with_its_command() {
    let session = Session::new();
    let s = settings("binomial", &[("n", "10"), ("p", "1/2")], Mode::Left, "", "3");
    let outcome = session.probability(&s, None).result.unwrap();
    assert_eq!(outcome.command.as_deref(), Some("Binomisk(10, 1/2, 3, sann)"));
    for mode in [Mode::Between, Mode::Right] {
        let s = settings("normal", &[], mode, "", "");
        assert_eq!(session.probability(&s, None).result.unwrap().command, None);
    }
}

#[test]
fn every_family_command_gives_the_panel_value() {
    for family in skolecas_num::DistributionFamily::ALL {
        let mut session = Session::new();
        let s = settings(family.id(), &[], Mode::Left, "", "");
        let computed = session.probability(&s, None);
        assert_eq!(computed.distribution, family.id());
        let outcome = computed.result.unwrap();
        let command = outcome.command.unwrap();
        let InputResult::Ok { object, .. } = session.eval_input(&command) else {
            panic!("{command} ble avvist");
        };
        let value: f64 = object.decimal_value.expect("en verdi").text.parse().unwrap();
        near(value, outcome.probability, 1e-6);
    }
}

#[test]
fn arrow_steps_move_one_bound_and_write_down_the_other() {
    let session = Session::new();
    let bounds = |s: &Settings| (s.a.clone(), s.b.clone());
    let s = settings("binomial", &[], Mode::Between, "", "");
    let next = session.probability_nudge(&s, BoundKey::B, true).unwrap();
    assert_eq!(bounds(&next), ("3".to_owned(), "8".to_owned()));
    // Grensene krysser ikke hverandre.
    let s = settings("binomial", &[], Mode::Between, "4", "4");
    assert_eq!(bounds(&session.probability_nudge(&s, BoundKey::A, true).unwrap()).0, "4");
    assert_eq!(bounds(&session.probability_nudge(&s, BoundKey::B, false).unwrap()).1, "4");
    // Bare grensen modusen bruker, skrives.
    let s = settings("normal", &[], Mode::Left, "", "");
    let next = session.probability_nudge(&s, BoundKey::B, true).unwrap();
    assert_eq!(bounds(&next), (String::new(), "1.1".to_owned()));
    // Små steg gir ingen avrundingsrester, og -0 skrives 0.
    let s = settings("normal", &[], Mode::Right, "0.1", "");
    assert_eq!(session.probability_nudge(&s, BoundKey::A, false).unwrap().a, "0");
    let s = settings("normal", &[], Mode::Right, "0.2", "");
    assert_eq!(session.probability_nudge(&s, BoundKey::A, true).unwrap().a, "0.3");
    // Uttrykk regnes ut; uleselig tekst og ugyldige parametre gir ingenting.
    let s = settings("binomial", &[], Mode::Left, "", "2 + 3");
    assert_eq!(session.probability_nudge(&s, BoundKey::B, true).unwrap().b, "6");
    let s = settings("binomial", &[], Mode::Left, "", "abc");
    assert_eq!(session.probability_nudge(&s, BoundKey::B, true), None);
    let s = settings("binomial", &[("p", "2")], Mode::Left, "", "3");
    assert_eq!(session.probability_nudge(&s, BoundKey::B, true), None);
}
