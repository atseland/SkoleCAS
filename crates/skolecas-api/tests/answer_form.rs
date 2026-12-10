//! Svarform i CAS-radene: motoren regner eksakt, dokumentets valg og bytte per rad bestemmer
//! bare hvilken form som vises.

use skolecas_api::{CasMode, CasRowDto, DocSettings, ResultSign, Session};
use skolecas_doc::{AnswerForm, Rounding, RoundingMode};

fn session(form: AnswerForm) -> Session {
    let mut s = Session::new();
    let mut settings = s.settings();
    settings.answer_form = form;
    settings.rounding = Rounding { mode: RoundingMode::Decimals, digits: 3 };
    s.set_settings(settings);
    s
}

fn row(s: &mut Session, n: usize, text: &str) -> CasRowDto {
    s.cas_eval(n, text, CasMode::Exact);
    s.cas_rows().swap_remove(n - 1)
}

fn shown_of(r: &CasRowDto) -> Vec<(ResultSign, String)> {
    r.result.iter().map(|l| (l.sign, l.value.text.clone())).collect()
}

#[test]
fn exact_is_the_default_and_decimal_is_one_flip_away() {
    let mut s = session(AnswerForm::Exact);
    assert_eq!(DocSettings::default().answer_form, AnswerForm::Exact);
    let r = row(&mut s, 1, "4 + 2*sqrt(13)");
    assert!(r.alternate);
    assert_eq!(r.result[0].sign, ResultSign::Equals);
    assert!(r.result[0].value.text.contains("sqrt(13)"));
    s.cas_flip(1);
    let r = s.cas_rows().swap_remove(0);
    assert_eq!(shown_of(&r), [(ResultSign::Approx, "11.211".to_owned())]);
    assert!(r.alternate);
    // Ett angresteg tilbake til eksakt.
    s.undo();
    assert!(s.cas_rows()[0].result[0].value.text.contains("sqrt(13)"));
}

#[test]
fn decimal_form_rounds_numbers_and_keeps_expressions() {
    let mut s = session(AnswerForm::Decimal);
    let r = row(&mut s, 1, "4 + 2*sqrt(13)");
    assert_eq!(shown_of(&r), [(ResultSign::Approx, "11.211".to_owned())]);
    let r = row(&mut s, 2, "1/3 + 1/4");
    assert_eq!(shown_of(&r), [(ResultSign::Approx, "0.583".to_owned())]);
    // Løsninger: tegnet står i svaret, fordi linjen er en påstand.
    let r = row(&mut s, 3, "Løs(x^2 = 2)");
    assert_eq!(shown_of(&r), [(ResultSign::Gives, "x ≈ -1.414 ∨ x ≈ 1.414".to_owned())]);
    assert!(r.alternate);
    // Uttrykk med variabler og definisjoner står som før, uten knapp.
    for (n, text) in [(4, "f(x) = x^2 + sqrt(2)"), (5, "Derivative(x^3)"), (6, "x^2 + y^2 = 2")] {
        let r = row(&mut s, n, text);
        assert!(!r.alternate, "{text}: {r:?}");
        assert!(r.result.iter().all(|l| l.sign != ResultSign::Approx), "{text}: {r:?}");
    }
    // Det som er likt i begge former, står likt med `=`.
    for (n, text) in [(7, "6"), (8, "0.5")] {
        let r = row(&mut s, n, text);
        assert!(!r.alternate, "{text}");
        assert_eq!(r.result.len(), 1);
        assert_eq!(r.result[0].sign, ResultSign::Equals, "{text}");
    }
}

#[test]
fn the_sign_is_approx_only_when_digits_are_lost() {
    let mut s = session(AnswerForm::Decimal);
    // Nøyaktig: brøken er akkurat desimaltallet.
    for (n, text, shown) in [(1, "1/4", "0.25"), (2, "3/8", "0.375")] {
        let r = row(&mut s, n, text);
        assert_eq!(shown_of(&r), [(ResultSign::Equals, shown.to_owned())], "{text}");
        assert!(r.alternate, "{text}");
    }
    // Avrundet.
    let r = row(&mut s, 3, "1/3");
    assert_eq!(shown_of(&r), [(ResultSign::Approx, "0.333".to_owned())]);
    // Heltall og eksakte desimaltall er like i begge former: ingen knapp.
    for (n, text) in [(4, "Faktoriser(12)"), (5, "0.5")] {
        let r = row(&mut s, n, text);
        assert!(!r.alternate, "{text}");
        assert_eq!(r.result[0].sign, ResultSign::Equals, "{text}");
    }
    // Rader med desimaltall og ukjente eller lister har alltid hatt `≈`.
    for (n, text) in [(6, "x/3 + 0.5"), (7, "(1/3, 0.5)")] {
        let r = row(&mut s, n, text);
        assert_eq!(r.result[0].sign, ResultSign::Approx, "{text}: {r:?}");
        assert!(!r.alternate, "{text}");
    }
    // Opplesing og eksport følger formen raden står i.
    let r = row(&mut s, 8, "4 + 2*sqrt(13)");
    assert_eq!(r.output.unwrap().text, "11.211");
}

#[test]
fn later_rows_still_use_the_exact_value() {
    let mut s = session(AnswerForm::Decimal);
    row(&mut s, 1, "sqrt(2)");
    row(&mut s, 2, "a := sqrt(2)");
    let r = row(&mut s, 3, "$1^2");
    assert_eq!(shown_of(&r), [(ResultSign::Equals, "2".to_owned())]);
    let r = row(&mut s, 4, "a^2");
    assert_eq!(shown_of(&r), [(ResultSign::Equals, "2".to_owned())]);
}

#[test]
fn flipping_goes_both_ways_and_is_one_undo_step() {
    let mut s = session(AnswerForm::Decimal);
    row(&mut s, 1, "sqrt(2)");
    s.cas_flip(1);
    let r = s.cas_rows().swap_remove(0);
    assert_eq!(r.result[0].value.text, "sqrt(2)");
    s.cas_flip(1);
    assert_eq!(s.cas_rows()[0].result[0].value.text, "1.414");
    s.cas_flip(1);
    s.undo();
    assert_eq!(s.cas_rows()[0].result[0].value.text, "1.414");
    // En rad uten annen form har ingen knapp, men valget kan lagres.
    assert!(!row(&mut s, 2, "6").alternate);
    assert!(matches!(s.cas_flip(9), skolecas_api::CasResult::Error { .. }));
}

#[test]
fn a_number_only_row_has_nothing_to_show() {
    let mut s = session(AnswerForm::Exact);
    assert!(row(&mut s, 1, "sqrt(2) + 1").number_only);
    assert!(!row(&mut s, 2, "a := 3").number_only);
    assert!(!row(&mut s, 3, "x + 1").number_only);
    assert!(!row(&mut s, 4, "f(x) = x^2").number_only);
    assert!(!row(&mut s, 5, "(1, 2)").number_only);
}

#[test]
fn the_form_and_flipped_rows_survive_a_file() {
    let mut s = session(AnswerForm::Decimal);
    row(&mut s, 1, "sqrt(2)");
    row(&mut s, 2, "1/3");
    s.cas_flip(2);
    let dir = std::env::temp_dir().join(format!("skolecas-answer-form-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("svar.skcas");
    skolecas_doc::save(&s.to_document().unwrap(), &path).unwrap();
    let mut t = Session::new();
    t.load_document(&skolecas_doc::load(&path).unwrap()).unwrap();
    assert_eq!(t.settings().answer_form, AnswerForm::Decimal);
    let rows = t.cas_rows();
    assert_eq!(rows[0].result[0].value.text, "1.414");
    assert_eq!(rows[1].result[0].value.text, "1/3");
    std::fs::remove_dir_all(dir).ok();
}
