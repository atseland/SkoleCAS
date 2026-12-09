//! `==` er den boolske sjekken i en CAS-rad; `=` svarer aldri sann eller usann (Q13, brukerens
//! valg 2026-12-09, med orkestratorens tolkning for rader uten nytt navn).

use skolecas_api::{CasMode, CasResult, CasRowDto, Session};

fn put(s: &mut Session, row: usize, text: &str) -> CasRowDto {
    match s.cas_eval(row, text, CasMode::Exact) {
        CasResult::Ok { row } => *row,
        CasResult::Error { error, .. } => panic!("{text}: {error:?}"),
    }
}

fn after(before: &[&str], text: &str) -> CasRowDto {
    let mut s = Session::new();
    for (i, line) in before.iter().enumerate() {
        put(&mut s, i + 1, line);
    }
    put(&mut s, before.len() + 1, text)
}

fn code(row: &CasRowDto) -> Option<&str> {
    row.error.as_ref().map(|e| e.code.as_str())
}

fn text(row: &CasRowDto) -> &str {
    match &row.output {
        Some(o) => &o.text,
        None => panic!("{}: {:?}", row.input, row.error),
    }
}

/// Raden er nektet: teksten står, men den gir ikke svar, definerer ingenting og tegnes ikke.
fn assert_refused(row: &CasRowDto, why: &str) {
    assert_eq!(code(row), Some(why), "{}", row.input);
    assert!(row.output.is_none() && row.result.is_empty(), "{}: ingen svar", row.input);
    assert_eq!(row.boolean, None, "{}", row.input);
    assert!(row.defines.is_none() && !row.shown && row.object.is_none(), "{}", row.input);
    assert!(!row.equation, "{}: lappen «Likning» står ikke på en nektet rad", row.input);
    assert!(row.can_check, "{}: knappen «Sjekk i stedet om …»", row.input);
}

#[test]
fn double_equals_checks_and_answers_true_or_false() {
    for above in ["a := 5", "a = 5"] {
        let no = after(&[above], "a == 3");
        assert_eq!((no.boolean, text(&no)), (Some(false), "false"), "{above}");
        assert!(no.error.is_none() && no.note.is_none(), "{above}");
        assert_eq!((no.defined_in, no.can_check), (None, false), "{above}");
        assert!(!no.equation, "{above}: en avgjort sjekk har ikke lappen «Likning»");
        let yes = after(&[above], "a == 5");
        assert_eq!((yes.boolean, text(&yes)), (Some(true), "true"), "{above}");
    }
    assert_eq!(after(&[], "1/3 + 1/4 == 7/12").boolean, Some(true));
    assert_eq!(after(&[], "2 == 3").boolean, Some(false));
}

#[test]
fn double_equals_never_asks_or_defines() {
    let row = after(&[], "x == 3");
    assert!(row.interpretation.is_none() && row.defines.is_none(), "{row:?}");
    let row = after(&[], "a == 3");
    assert!(row.interpretation.is_none() && row.defines.is_none(), "{row:?}");
}

#[test]
fn double_equals_is_shown_with_a_question_mark_over_the_sign() {
    let row = after(&["a := 5"], "a == 3");
    assert_eq!(row.input_latex, "a ≟ 3");
    assert!(!row.input_latex.contains('='), "{}", row.input_latex);
    // Sjekken vises som formel over svaret; en vanlig likning vises bare i tekstfeltet.
    assert_eq!(row.input_display.as_deref(), Some(row.input_latex.as_str()));
    let plain = after(&[], "x^2 = 4");
    assert!(!plain.input_latex.contains('≟'), "{}", plain.input_latex);
    assert_eq!(plain.input_display, None);
}

#[test]
fn a_name_that_is_defined_above_cannot_be_defined_again_with_equals() {
    for above in ["a = 5", "a := 5"] {
        let row = after(&[above], "a = 3");
        assert_refused(&row, "cas.nameTaken");
        assert_eq!(row.defined_in, Some(1), "{above}");
        assert_eq!(row.input, "a = 3", "teksten blir stående");
    }
    // Radene under ser ikke den nektede raden: a er fortsatt 5.
    let mut s = Session::new();
    put(&mut s, 1, "a := 5");
    put(&mut s, 2, "a = 3");
    assert_eq!(text(&put(&mut s, 3, "a + 1")), "6");
}

#[test]
fn equals_never_gives_true_or_false_also_without_a_new_name() {
    for (above, typed) in [
        (vec!["a := 5"], "2a = 10"),
        (vec![], "1/3 + 1/4 = 7/12"),
        (vec![], "2 + 2 = 5"),
        (vec!["a := 5"], "a + 1 = 6"),
    ] {
        let row = after(&above, typed);
        assert_refused(&row, "cas.equalsIsNotACheck");
        assert_eq!(row.defined_in, None, "{typed}");
    }
}

#[test]
fn the_rule_holds_in_the_numeric_mode_and_for_names_defined_by_expressions() {
    // Ctrl/⌘+Enter (`Numeric`) er en vanlig inntasting, ikke en kommando.
    let mut s = Session::new();
    put(&mut s, 1, "a := 5");
    for (text, why) in [("a = 3", "cas.nameTaken"), ("1/3 + 1/4 = 7/12", "cas.equalsIsNotACheck")] {
        let CasResult::Ok { row } = s.cas_eval(2, text, CasMode::Numeric) else { panic!() };
        assert_refused(&row, why);
    }
    let CasResult::Ok { row } = s.cas_eval(2, "a == 3", CasMode::Numeric) else { panic!() };
    assert_eq!((row.boolean, row.can_check), (Some(false), false));
    // Et navn som er definert med et uttrykk (`a := b + 1`), kan heller ikke defineres på nytt.
    let row = after(&["b := 2", "a := b + 1"], "a = 3");
    assert_refused(&row, "cas.nameTaken");
}

#[test]
fn equals_inside_commands_and_in_ordinary_equations_is_unchanged() {
    // `Løs(x = 2)` og en likning med frie symboler gir svar som før.
    assert_eq!(text(&after(&[], "Løs(x = 2)")), "x = 2");
    assert_eq!(text(&after(&[], "Løs(x^2 = 4)")), "x = -2 ∨ x = 2");
    let equation = after(&[], "x^2 = 4");
    assert!(equation.error.is_none() && equation.equation, "{equation:?}");
    // `=` inne i en betingelse betyr det samme som før.
    let cond = after(&["a := 5"], "Hvis(a = 5, 1, 2)");
    assert_eq!(text(&cond), "1");
    // Og `==` der inne er det samme som `=`.
    assert_eq!(text(&after(&["a := 5"], "Hvis(a == 5, 1, 2)")), "1");
}

#[test]
fn double_equals_with_free_symbols_is_answered_like_the_equation_is_today() {
    for typed in ["x^2 == 4", "(x+1)^2 == x^2 + 2x + 1"] {
        let row = after(&[], typed);
        let single = after(&[], &typed.replace("==", "="));
        assert!(row.error.is_none(), "{typed}: {row:?}");
        // Tidligere ble også `=` svart slik (frie symboler gir ikke en påstand).
        assert_eq!(code(&single), None, "{typed}");
        assert_eq!(row.output, single.output, "{typed}");
    }
}

#[test]
fn the_check_button_turns_the_row_into_a_check_in_one_undo_step() {
    let mut s = Session::new();
    put(&mut s, 1, "a = 5");
    put(&mut s, 2, "a = 3");
    assert!(s.cas_rows()[1].can_check);
    let CasResult::Ok { row } = s.cas_check(2, "a = 3") else { panic!("sjekken feilet") };
    assert_eq!((row.input.as_str(), row.boolean), ("a == 3", Some(false)));
    assert!(!row.can_check && row.error.is_none());
    assert_eq!(s.cas_rows().len(), 2);
    // Ett angresteg gir `a = 3` tilbake, nektet.
    assert!(s.undo());
    assert_eq!(s.cas_rows()[1].input, "a = 3");
    assert_eq!(code(&s.cas_rows()[1]), Some("cas.nameTaken"));
    assert_eq!(s.cas_rows()[0].input, "a = 5");
    // Rader uten nytt navn: `1/3 + 1/4 = 7/12` blir en sjekk som svarer sann.
    let mut s = Session::new();
    put(&mut s, 1, "1/3 + 1/4 = 7/12");
    let CasResult::Ok { row } = s.cas_check(1, "1/3 + 1/4 = 7/12") else {
        panic!("sjekken feilet")
    };
    assert_eq!((row.input.as_str(), row.boolean), ("1/3 + 1/4 == 7/12", Some(true)));
}

#[test]
fn the_check_button_answers_true_or_false_whatever_the_mode_the_row_was_written_in() {
    // R2: `a = 3` skrevet i modusen Behold beholdt modusen og viste bare uttrykket med ≟.
    for mode in [CasMode::Keep, CasMode::Numeric] {
        let mut s = Session::new();
        put(&mut s, 1, "a := 5");
        let CasResult::Ok { row } = s.cas_eval(2, "a = 3", mode) else { panic!() };
        assert_refused(&row, "cas.nameTaken");
        let CasResult::Ok { row } = s.cas_check(2, "a = 3") else { panic!("sjekken feilet") };
        assert_eq!((row.input.as_str(), row.boolean), ("a == 3", Some(false)), "{mode:?}");
        assert_eq!(row.mode, CasMode::Exact, "{mode:?}");
        assert_eq!(text(&row), "false", "{mode:?}");
    }
}

#[test]
fn the_check_button_only_rewrites_the_row_the_student_saw() {
    // R3: en rad over ble slettet før visningen ble oppdatert; klikket treffer nå en annen rad.
    let mut s = Session::new();
    put(&mut s, 1, "a := 5");
    put(&mut s, 2, "a = 3");
    put(&mut s, 3, "b = 4");
    assert!(s.cas_delete(2));
    // Rad 2 er nå `b = 4`, ikke den nektede `a = 3` eleven så.
    let CasResult::Ok { row } = s.cas_check(2, "a = 3") else { panic!() };
    assert_eq!((row.input.as_str(), row.boolean), ("b = 4", None));
    assert_eq!(s.cas_rows()[1].input, "b = 4");
    assert_eq!(s.cas_rows().len(), 2);
    // Samme tekst, men raden er ikke nektet lenger (`a` er ikke definert over): ingen omskriving.
    let mut s = Session::new();
    put(&mut s, 1, "a := 5");
    put(&mut s, 2, "a = 3");
    put(&mut s, 1, "c := 5");
    let before = s.cas_rows()[1].clone();
    assert!(!before.can_check);
    let CasResult::Ok { row } = s.cas_check(2, "a = 3") else { panic!() };
    assert_eq!(row.input, "a = 3");
    assert_eq!(s.cas_rows()[1], before);
}

#[test]
fn the_check_button_keeps_references_and_the_rest_of_the_text() {
    let mut s = Session::new();
    put(&mut s, 1, "a := 5");
    put(&mut s, 2, "a + 1");
    let CasResult::Ok { row } = s.cas_eval(3, "$2 = 6", CasMode::Exact) else { panic!() };
    assert_refused(&row, "cas.equalsIsNotACheck");
    let CasResult::Ok { row } = s.cas_check(3, "$2 = 6") else { panic!("sjekken feilet") };
    assert_eq!((row.input.as_str(), row.boolean), ("$2 == 6", Some(true)));
}

#[test]
fn a_file_with_old_statement_rows_opens_and_shows_the_new_message() {
    let mut s = Session::new();
    put(&mut s, 1, "a := 5");
    put(&mut s, 2, "a = 3");
    let document = s.to_document().unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&document).unwrap();
    assert_eq!(code(&loaded.cas_rows()[1]), Some("cas.nameTaken"));
    assert_eq!(loaded.cas_rows()[1].input, "a = 3");
}

fn objects(s: &Session) -> Vec<String> {
    s.objects().into_iter().map(|o| o.text).collect()
}

#[test]
fn a_refused_row_is_not_drawn() {
    // R1: `a = y + 1` etter `a := 5` er nektet; grafikken tegner den ikke heller.
    let mut s = Session::new();
    put(&mut s, 1, "a := 5");
    assert_refused(&put(&mut s, 2, "a = y + 1"), "cas.nameTaken");
    let before = objects(&s);
    let shown = s.cas_show(2, true);
    assert!(matches!(shown, CasResult::Error { .. }), "{shown:?}");
    assert_eq!(objects(&s), before, "ingen linje tegnet");
    assert_refused(&s.cas_rows()[1], "cas.nameTaken");
}

#[test]
fn a_stored_object_of_a_refused_row_is_not_kept() {
    // R1: raden ble vist før en rad over tok navnet; da skal objektet ikke bli stående.
    let mut s = Session::new();
    put(&mut s, 1, "c := 1");
    put(&mut s, 2, "a = x + 1");
    assert!(s.cas_rows()[1].shown, "uten navnet a over er raden en linje som tegnes");
    let with_line = objects(&s);
    put(&mut s, 1, "a := 5");
    let row = &s.cas_rows()[1];
    assert_eq!(code(row), Some("cas.nameTaken"), "{row:?}");
    assert!(!row.shown && row.object.is_none(), "{row:?}");
    assert!(objects(&s).len() < with_line.len(), "{:?}", objects(&s));
    // Og etter lagring og åpning.
    let document = s.to_document().unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&document).unwrap();
    assert!(!loaded.cas_rows()[1].shown, "{:?}", loaded.cas_rows()[1]);
    assert_eq!(objects(&loaded), objects(&s));
}
