//! Økten med den symbolske motoren koblet til.

use super::*;
use crate::{CalcDto, ErrorDto, Host};
use skolecas_expr::Param;

fn session() -> Session {
    Session::new()
}

fn eval(s: &mut Session, line: usize, text: &str, mode: CasMode) -> CasRowDto {
    row(s.cas_eval(line, text, mode))
}

fn output(row: &CasRowDto) -> &str {
    match &row.output {
        Some(o) => &o.text,
        None => panic!("{}: {:?}", row.input, row.error),
    }
}

fn outputs(s: &Session) -> Vec<String> {
    s.cas_rows().iter().map(|r| output(r).to_owned()).collect()
}

fn next(s: &mut Session, text: &str, mode: CasMode) -> String {
    let line = s.cas_rows().len() + 1;
    output(&eval(s, line, text, mode)).to_owned()
}

#[test]
fn exact_values_in_the_algebra_panel() {
    let mut s = session();
    let root = ok(&mut s, "√8");
    assert_eq!(root.exact_value.unwrap().text, "2*sqrt(2)");
    assert_eq!(root.decimal_value.unwrap().text, "2.828427125");
    assert_eq!(ok(&mut s, "1/3 + 1/4").exact_value.unwrap().text, "7/12");
    assert!(ok(&mut s, "k = 0.5").exact_value.is_none());
    ok(&mut s, "f(x) = x^3");
    let d = ok(&mut s, "Derivative(f)");
    assert_eq!((d.kind, d.text.as_str()), (ObjectKind::Function, "f'(x) = Derivative(f)"));
    assert_eq!(d.exact_value.unwrap().text, "3*x^2");
    let area = ok(&mut s, "Integral(f; 0, 2)");
    assert_eq!((area.kind, area.decimal_value.unwrap().text.as_str()), (ObjectKind::Number, "4"));
    let solutions = ok(&mut s, "Løs(x^2 = 4)");
    assert_eq!(solutions.kind, ObjectKind::List);
    assert_eq!(solutions.exact_value.unwrap().text, "x = -2 ∨ x = 2");
    let rejected = s.eval_input("Integral(x^x)");
    assert!(
        matches!(rejected, InputResult::Error { ref error, .. } if error.code.starts_with("cas.")),
        "{rejected:?}"
    );
}

#[test]
fn rows_have_a_local_scope() {
    let mut s = session();
    assert_eq!(next(&mut s, "a := 3", CasMode::Exact), "a = 3");
    assert_eq!(next(&mut s, "f(x) := a x^2", CasMode::Exact), "f(x) = 3*x^2");
    assert_eq!(next(&mut s, "f(2)", CasMode::Exact), "12");
    assert_eq!(next(&mut s, "$3 + 1/3", CasMode::Exact), "37/3");
    assert_eq!(next(&mut s, "f", CasMode::Derivative), "6*x");
    assert_eq!(next(&mut s, "x^2 = $3", CasMode::Solve), "x = -2*sqrt(3) ∨ x = 2*sqrt(3)");
    assert_eq!(next(&mut s, "x^2 = 2", CasMode::NSolve), "x = -1.41421356237 ∨ x = 1.41421356237");
    assert_eq!(next(&mut s, "x^2 - a^2", CasMode::Factor), "(x - 3)*(x + 3)");
    assert_eq!(next(&mut s, "(x + 1)^2", CasMode::Expand), "x^2 + 2*x + 1");
    assert_eq!(next(&mut s, "x^2", CasMode::Integral), "x^3/3");
    assert_eq!(next(&mut s, "$4", CasMode::Numeric), "12.33333333");
    assert_eq!(next(&mut s, "1 + 1", CasMode::Keep), "1 + 1");
    assert_eq!(next(&mut s, "Substituer(x^2 + a; x = 2)", CasMode::Exact), "7");
    assert_eq!(next(&mut s, "sum(i^2; i, 1, 3)", CasMode::Exact), "14");
    assert_eq!(next(&mut s, "Produkt(e; e, 1, 4)", CasMode::Exact), "24");
    // Det statiske nummeret kopierer svaret; `$` følger det.
    let line = s.cas_rows().len() + 1;
    let copy = eval(&mut s, line, "#4 + $4", CasMode::Exact);
    assert_eq!((copy.input.as_str(), output(&copy)), ("(37/3) + $4", "74/3"));

    eval(&mut s, 1, "a := 6", CasMode::Exact);
    let now = outputs(&s);
    assert_eq!(now[2], "24");
    assert_eq!(now[3], "73/3");
    assert_eq!(now[line - 1], "110/3");
    // Bare funksjonen vises i grafikken; ingen av de andre radene lager objekter.
    let names: Vec<_> = s.objects().iter().filter_map(|o| o.name.clone()).collect();
    assert_eq!(names, ["f"]);
    assert!(s.undo());
    assert_eq!(outputs(&s)[2], "12");
}

#[test]
fn equations_in_a_function_are_not_new_definitions() {
    let mut s = session();
    next(&mut s, "f(x) := x^2 - 5x + 6", CasMode::Exact);
    assert_eq!(next(&mut s, "f(x) = 0", CasMode::Solve), "x = 2 ∨ x = 3");
    assert_eq!(next(&mut s, "f(x) = 2", CasMode::Exact), "x^2 - 5*x + 6 = 2");
    assert_eq!(next(&mut s, "f(1)", CasMode::Exact), "2");
    assert_eq!(next(&mut s, "p(x) = x + 1", CasMode::Exact), "p(x) = x + 1");
    ok(&mut s, "g(x) = 2x - 4");
    assert_eq!(next(&mut s, "g(x) = 0", CasMode::Solve), "x = 2");
}

#[test]
fn rows_report_errors_in_norwegian() {
    let mut s = session();
    let bad = eval(&mut s, 1, "x^x", CasMode::Integral);
    assert_eq!(bad.status, CasStatus::Error);
    assert!(bad.error.unwrap().message.contains("antiderivert"));
    let circular = eval(&mut s, 2, "q := q + 1", CasMode::Exact);
    assert_eq!(circular.error.unwrap().code, "circular");
}

#[test]
fn rows_see_the_construction() {
    let mut s = session();
    ok(&mut s, "A = (3, 4)");
    let k = ok(&mut s, "k = 2");
    ok(&mut s, "g(x) = k x");
    assert_eq!(next(&mut s, "g(3) + x(A)", CasMode::Exact), "9");
    assert_eq!(next(&mut s, "g", CasMode::Derivative), "2");
    s.set_slider(k.id, 4.0, None);
    assert_eq!(outputs(&s), ["15", "4"]);
}

#[test]
fn rows_shown_in_graphics_follow_edits_as_one_undo_step() {
    let mut s = session();
    next(&mut s, "a := 3", CasMode::Exact);
    next(&mut s, "p(x) := a x^2", CasMode::Exact);
    next(&mut s, "p", CasMode::Derivative);
    // Funksjoner vises automatisk når raden lagres.
    assert!(s.cas_rows()[1].shown);
    assert!(row(s.cas_show(3, true)).shown);
    let p = named(&s, "p");
    assert_eq!((p.kind, p.text.as_str()), (ObjectKind::Function, "p(x) = 3*x^2"));
    assert_eq!(s.objects().len(), 2);
    let derivative = s.objects().pop().unwrap();
    assert_eq!(derivative.exact_value.unwrap().text, "6*x");

    eval(&mut s, 1, "a := 5", CasMode::Exact);
    assert_eq!(named(&s, "p").text, "p(x) = 5*x^2");
    assert_eq!(s.objects()[1].exact_value.as_ref().unwrap().text, "10*x");
    assert!(s.undo());
    assert_eq!(named(&s, "p").text, "p(x) = 3*x^2");
    assert_eq!(outputs(&s)[0], "a = 3");

    assert!(!row(s.cas_show(3, false)).shown);
    assert_eq!(s.objects().len(), 1);
    assert!(s.cas_delete(2));
    assert!(s.objects().is_empty());
    assert!(s.undo());
    assert_eq!(s.objects().len(), 1);

    // Ett navn har én definisjon (R-a): en ny rad med navnet gir feil og tar ikke over objektet.
    s.with_rows(|s| ok(s, "h(x) = x"));
    let at = s.cas_rows().len();
    let second = eval(&mut s, at + 1, "h(x) := x^2", CasMode::Exact);
    assert_eq!(second.error.as_ref().map(|e| e.code.as_str()), Some("cas.alreadyDefined"));
    assert_eq!((second.defined_in, second.shown), (Some(at), false));
    let taken = s.cas_show(at + 1, true);
    assert!(
        matches!(taken, CasResult::Error { ref error, .. } if error.code == "cas.alreadyDefined"),
        "{taken:?}"
    );
    assert_eq!(named(&s, "h").text, "h(x) = x");
}

#[test]
fn a_second_definition_is_an_error_on_the_row() {
    // R-a: f er definert i rad 1; rad 3 gir feil, og rad 1 beholder objektet.
    let mut s = session();
    next(&mut s, "f(x) := x", CasMode::Exact);
    next(&mut s, "g(x) := f(x) + 1", CasMode::Exact);
    let (f, g) = (named(&s, "f").id, named(&s, "g").id);
    let third = eval(&mut s, 3, "f(x) := x^2", CasMode::Exact);
    assert_eq!(third.error.as_ref().map(|e| e.code.as_str()), Some("cas.alreadyDefined"));
    assert_eq!(
        (third.defined_in, third.shown, third.object, third.defines),
        (Some(1), false, None, None)
    );
    let rows = s.cas_rows();
    assert_eq!((rows[0].shown, rows[0].object, rows[0].defined_in), (true, Some(f), None));
    assert_eq!(named(&s, "f").text, "f(x) = x");
    let g_at_3 = |s: &Session| s.construction().eval_function(ObjectId(g), &[3.0]);
    assert_eq!(g_at_3(&s), Some(4.0));
    // Raden som feiler, definerer ikke noe: rader under bruker rad 1.
    assert_eq!(next(&mut s, "f(2)", CasMode::Exact), "2");
    // Vil eleven endre f, redigerer hen rad 1, og det som bygger på f, regnes ut på nytt (R-c).
    eval(&mut s, 1, "f(x) := x^2", CasMode::Exact);
    assert_eq!(g_at_3(&s), Some(10.0));
    assert_eq!(outputs_or_errors(&s).last().unwrap(), "4");
    // Den fornyede raden er fortsatt den ene definisjonen; rad 3 feiler fortsatt.
    assert_eq!(s.cas_rows()[2].defined_in, Some(1));
    // Angre gir den gamle f tilbake.
    assert!(s.undo());
    assert_eq!(named(&s, "f").text, "f(x) = x");
    assert_eq!(g_at_3(&s), Some(4.0));
    // Slettes rad 3, er det ingen feil igjen.
    assert!(s.cas_delete(3));
    assert!(s.cas_rows().iter().all(|r| r.error.is_none()));

    // Skrives en tidligere rad om til et navn en senere rad eier, gir den senere raden feil og
    // gir fra seg objektet; den tidligere raden får det.
    let mut s = session();
    next(&mut s, "1 + 1", CasMode::Exact);
    next(&mut s, "h(x) := x", CasMode::Exact);
    eval(&mut s, 1, "h(x) := x^3", CasMode::Exact);
    let rows = s.cas_rows();
    assert_eq!((rows[0].shown, rows[1].shown), (true, false));
    assert_eq!(rows[1].error.as_ref().map(|e| e.code.as_str()), Some("cas.alreadyDefined"));
    assert_eq!(named(&s, "h").text, "h(x) = x^3");
}

#[test]
fn rows_and_symbolic_objects_survive_saving() {
    let mut s = session();
    ok(&mut s, "f(x) = x^3");
    ok(&mut s, "Derivative(f)");
    next(&mut s, "x^2 = 2", CasMode::NSolve);
    next(&mut s, "1 + 1", CasMode::Keep);
    next(&mut s, "q(x) := x + 1", CasMode::Exact);
    row(s.cas_show(3, true));
    let document = s.to_document().unwrap();
    let mut loaded = session();
    loaded.load_document(&document).unwrap();
    // Filen har navnet; id-en regnes ut på nytt ved åpning.
    let without_ids = |s: &Session| {
        let mut rows = s.cas_rows();
        rows.iter_mut().for_each(|r| {
            r.object = r.object.map(|_| 0);
            r.owns.iter_mut().for_each(|id| *id = 0);
        });
        rows
    };
    // f og f' er laget utenfor loggen (som i Utforsk i en eldre fil), og får hver sin rad ved
    // åpning, etter radene filen hadde.
    let mut kept = without_ids(&loaded);
    let given = kept.split_off(s.cas_rows().len());
    assert_eq!(kept, without_ids(&s));
    let given: Vec<_> = given.iter().map(|r| (r.input.as_str(), r.shown)).collect();
    assert_eq!(given, [("f(x) = x^3", true), ("f'(x) = Derivative(f)", true)]);
    let texts =
        |s: &Session| s.objects().into_iter().map(|o| (o.text, o.exact_value)).collect::<Vec<_>>();
    assert_eq!(texts(&loaded), texts(&s));
    eval(&mut loaded, 3, "q(x) := x + 2", CasMode::Exact);
    assert_eq!(named(&loaded, "q").text, "q(x) = x + 2");
}

fn calc(s: &Session, text: &str, answers: &[&str]) -> CalcDto {
    let answers: Vec<String> = answers.iter().map(|a| (*a).to_owned()).collect();
    match s.calculate(text, &answers) {
        CalcResult::Ok { answer } => *answer,
        error => panic!("{text}: {error:?}"),
    }
}

#[test]
fn calculator_is_exact_with_decimals_beside() {
    let s = session();
    let sum = calc(&s, "1/3 + 1/4", &[]);
    assert_eq!((sum.exact.text.as_str(), sum.decimal.text.as_str()), ("7/12", "0.5833333333"));
    assert_eq!(calc(&s, "√8", &[]).exact.text, "2*sqrt(2)");
    assert_eq!(calc(&s, "nCr(5, 2) + nPr(5, 2) + 4!", &[]).exact.text, "54");
    assert_eq!(calc(&s, "asin(1/2)", &[]).exact.text, "π/6");
    let mut turned = session();
    let mut settings = turned.settings();
    settings.angle_unit = skolecas_doc::AngleUnit::Degrees;
    turned.set_settings(settings);
    assert_eq!(calc(&turned, "sin(30)", &[]).exact.text, "1/2");
    assert_eq!(calc(&turned, "sin(30°)", &[]).exact.text, "1/2");
    assert_eq!(calc(&turned, "asin(1/2)", &[]).exact.text, "30");
    assert_eq!(calc(&s, "2ans + ans1", &["7/12", "-1/2"]).exact.text, "-5/12");
    for text in ["1/0", "ans", "(1 +"] {
        assert!(matches!(s.calculate(text, &[]), CalcResult::Error { .. }), "{text}");
    }
    assert!(!s.document_state().dirty);
}

#[test]
fn measurements_inside_definitions_reach_rows_but_not_the_calculator() {
    let mut s = session();
    let a = ok(&mut s, "A = (3, 4)");
    ok(&mut s, "f(x) = x(A)*x");
    ok(&mut s, "k = y(A) + 1");
    assert_eq!(next(&mut s, "f(2)", CasMode::Exact), "6");
    assert_eq!(next(&mut s, "f", CasMode::Derivative), "3");
    assert_eq!(next(&mut s, "k + f(1)", CasMode::Exact), "8");
    // Kalkulatoren ser ikke figuren: `f` og `k` er navn uten verdi.
    assert_eq!(calc(&s, "f(2) + k", &[]).exact.text, "k + f(2)");
    let d = ok(&mut s, "Derivative(f)");
    assert_eq!(d.exact_value.unwrap().text, "3");
    assert!(s.move_point(a.id, 5.0, 4.0, 0.01, None));
    assert_eq!(outputs(&s), ["10", "5", "10"]);
}

fn code(note: &Option<ErrorDto>) -> Option<&str> {
    note.as_ref().map(|n| n.code.as_str())
}

/// De komplekse løsningene i beskjeden, som tekst og LaTeX.
fn math(note: &Option<ErrorDto>) -> (String, String) {
    let found = note.as_ref().and_then(|n| match n.params.get("solutions") {
        Some(Param::Message(value)) if value.is("math.value") => {
            Some((value.text_param("text")?.to_owned(), value.text_param("latex")?.to_owned()))
        }
        _ => None,
    });
    found.unwrap_or_else(|| panic!("{note:?}"))
}

#[test]
fn complex_solutions_in_the_hint_are_set_like_the_answer_they_stand_for() {
    let mut s = session();
    let solved = calc(&s, "KLøs(x^2 = -4)", &[]).exact;
    assert!(solved.latex.contains("2 i") && !solved.latex.contains('*'), "{}", solved.latex);
    let notes = [
        eval(&mut s, 1, "x^2 = -4", CasMode::Solve).note,
        calc(&s, "Løs(x^2 = -4)", &[]).note,
        ok(&mut s, "Løs(x^2 = -4)").note,
    ];
    for note in &notes {
        assert_eq!(math(note), (solved.text.clone(), solved.latex.clone()));
        // Reserveteksten er den samme setningen med løsningene skrevet ut.
        assert!(note.as_ref().unwrap().message.ends_with(&solved.text), "{note:?}");
    }
}

#[test]
fn an_empty_solution_set_is_explained() {
    let mut s = session();
    let complex = eval(&mut s, 1, "x^2 + 1 = 0", CasMode::Solve);
    assert_eq!(output(&complex), "{}");
    assert_eq!(code(&complex.note), Some("solve.noRealComplex"));
    assert_eq!(math(&complex.note).0, "x = -i ∨ x = i");
    let cases = [
        ("Løs(x = x + 1)", CasMode::Exact, "solve.noReal"),
        ("exp(x) = -1", CasMode::Solve, "solve.noReal"),
        ("KLøs(x = x + 1)", CasMode::Exact, "solve.none"),
        ("NLøs(x^2 + 1, 0 <= x <= 5)", CasMode::Exact, "solve.noneFound"),
        ("L := Løs(x^2 = -4)", CasMode::Exact, "solve.noRealComplex"),
    ];
    for (line, (text, mode, expected)) in cases.into_iter().enumerate() {
        let found = eval(&mut s, line + 2, text, mode);
        assert_eq!(code(&found.note), Some(expected), "{text}: {:?}", found.error);
    }
    // Løsninger som finnes, får ingen forklaring, og senere rader ser fortsatt den tomme listen.
    assert_eq!(code(&eval(&mut s, 7, "x^2 = 4", CasMode::Solve).note), None);
    assert_eq!(next(&mut s, "$1", CasMode::Exact), "{}");
    assert_eq!(code(&eval(&mut s, 9, "{1, 2}", CasMode::Exact).note), None);
    assert_eq!(code(&calc(&s, "Løs(x^2 + 1 = 0)", &[]).note), Some("solve.noRealComplex"));
    let typed = ok(&mut session(), "Løs(x^2 + 1 = 0)");
    assert_eq!(code(&typed.note), Some("solve.noRealComplex"));
    assert_eq!(code(&ok(&mut session(), "Løs(x^2 = 1)").note), None);
}

#[test]
fn an_equation_that_is_only_computed_is_marked_as_an_equation() {
    let mut s = session();
    assert!(eval(&mut s, 1, "x^2 = 4", CasMode::Exact).equation);
    assert!(eval(&mut s, 2, "x^2 = 4", CasMode::Numeric).equation);
    assert!(eval(&mut s, 3, "x^2 = 4", CasMode::Keep).equation);
    for (line, text) in ["2 = 3", "a := 4", "x^2 - 4", "f(x) = x^2"].into_iter().enumerate() {
        assert!(!eval(&mut s, line + 4, text, CasMode::Exact).equation, "{text}");
    }
    assert!(eval(&mut s, 8, "f(x) = 0", CasMode::Exact).equation);
    assert!(!eval(&mut s, 9, "x^2 = 4", CasMode::Solve).equation);
}

/// Utregninger av alle radene, og utregninger i den symbolske motoren, så langt.
fn work(s: &Session) -> (usize, usize) {
    (s.surface.row_memo.borrow().computed, s.cas.computed())
}

/// Svaret, øyeblikksbildet etter det og sikkerhetskopien deler én utregning av radene, og en
/// endring som ikke angår en rad, spør ikke motoren om den igjen.
#[test]
fn cas_rows_are_computed_once_per_change() {
    let dir = std::env::temp_dir().join(format!("skolecas-rader-{}", std::process::id()));
    let mut host = Host::new(Some(dir.clone()));
    ok(&mut host.session, "a = 2");
    eval(&mut host.session, 1, "a + 1", CasMode::Exact);
    eval(&mut host.session, 2, "x^2 - 4", CasMode::Factor);
    let (passes, engine) = work(&host.session);
    eval(&mut host.session, 3, "x^3", CasMode::Derivative);
    host.snapshot(&Default::default()).unwrap();
    host.autosave().unwrap();
    assert!(skolecas_doc::autosave_path(&dir).exists());
    host.session.to_document().unwrap();
    assert_eq!(work(&host.session), (passes + 1, engine + 1));
    // Et nytt objekt radene ikke bruker.
    ok(&mut host.session, "b = 5");
    assert_eq!(outputs(&host.session)[0], "3");
    assert_eq!(work(&host.session), (passes + 2, engine + 1));
    // Bare raden som bruker `a`, regnes ut på nytt.
    ok(&mut host.session, "a = 4");
    assert_eq!(outputs(&host.session)[0], "5");
    assert_eq!(work(&host.session), (passes + 3, engine + 2));
    let _ = std::fs::remove_dir_all(dir);
}

/// Etter en endring regnes bare radene som kan være berørt, ut på nytt; resten spilles av.
#[test]
fn a_change_redoes_only_the_rows_it_touches() {
    let mut s = session();
    ok(&mut s, "A = (1, 2)");
    ok(&mut s, "a = 2");
    for i in 1..=20 {
        eval(&mut s, i, &format!("{i} y + 1"), CasMode::Exact);
    }
    eval(&mut s, 21, "x(A) + 1", CasMode::Exact);
    eval(&mut s, 22, "f(x) := a x", CasMode::Exact);
    eval(&mut s, 23, "f(2)", CasMode::Exact);
    eval(&mut s, 24, "$21 * 2", CasMode::Exact);
    // En rad med feil regnes alltid ut på nytt.
    s.cas_eval(25, "1 / 0", CasMode::Exact);
    let redone = |s: &Session| s.surface.row_memo.borrow().redone;
    let id = |s: &Session, name: &str| s.construction().find(name).unwrap().0;
    assert_eq!(outputs_or_errors(&s)[20..24], ["2", "f(x) = a*x", "4", "4"]);

    // Punktet flyttes: raden som bruker det, raden som bruker svaret der og feilraden.
    assert!(s.move_point(id(&s, "A"), 3.0, 0.0, 0.01, None));
    assert_eq!(outputs_or_errors(&s)[20..24], ["4", "f(x) = a*x", "4", "8"]);
    assert_eq!(redone(&s), 3);
    // Glideren endres: funksjonen og kallet på den (raden som definerer `f`, leser `a`).
    assert!(s.set_slider(id(&s, "a"), 3.0, None));
    assert_eq!(outputs_or_errors(&s)[20..24], ["4", "f(x) = a*x", "6", "8"]);
    assert_eq!(redone(&s), 3);
    // En rad skrives om: alt regnes ut (Codex F3).
    eval(&mut s, 21, "x(A) + 2", CasMode::Exact);
    assert_eq!(outputs_or_errors(&s)[20..24], ["5", "f(x) = a*x", "6", "10"]);
    assert_eq!(redone(&s), 25);
    // En celle endres: objekter som leser celler, regnes som endret (Codex F2).
    s.sheet_set("A1", "1").unwrap();
    ok(&mut s, "g(x) = A1 x");
    eval(&mut s, 26, "Normal(0, 1, g(1), false)", CasMode::Exact);
    let before = outputs_or_errors(&s)[25].clone();
    s.sheet_set("A1", "2").unwrap();
    assert_ne!(outputs_or_errors(&s)[25], before);
    assert_eq!(redone(&s), 2);
}

/// Formen på raden til et punkt eller en glider: bare tallene i verdien kan være ulike (Codex F5).
#[test]
fn the_number_form_of_a_row_allows_only_other_numbers() {
    use crate::cas_rows::number_form;
    let same = |a: &str, b: &str, name: &str| {
        number_form(a, name).is_some_and(|f| Some(f) == number_form(b, name))
    };
    assert!(same("P = (1, 2)", "P = (-1.5, 3)", "P"));
    assert!(same("P := (2, 2)", "P := (3, 2)", "P"));
    assert!(same("(1, 2)", "(3, 4)", "P"));
    assert!(same("k = 2", "k = -3", "k"));
    // Navn, indekser, eksponenter, regning og antall er ikke tall.
    assert!(!same("A_{1} = (1, 2)", "A_{2} = (1, 2)", "A_{1}"));
    assert!(number_form("P = (l(1), 2)", "P").is_none());
    assert!(number_form("P = (2^3, 1)", "P").is_none());
    assert!(number_form("P = (a, 1)", "P").is_none());
    assert!(number_form("k = 1 / 2", "k").is_none());
    assert!(!same("P = (1, 2)", "P = (1, 2, 3)", "P"));
    assert!(!same("P = (1, 2)", "(1, 2)", "P"));
}

/// Et navn som ble slått opp uten verdi, får en: radene som leste det, regnes ut på nytt, også
/// når navnet først kommer inn med `$n` (Codex F4).
#[test]
fn a_name_that_gets_a_value_redoes_the_rows_that_looked_for_it() {
    let mut s = session();
    let k = ok(&mut s, "k = 2").id;
    for (line, text) in ["a", "a := 1 / (k - 2)", "$1 + 1"].iter().enumerate() {
        s.cas_eval(line + 1, text, CasMode::Exact);
    }
    assert_eq!(outputs_or_errors(&s)[2], "a + 1");
    assert!(s.set_slider(k, 3.0, None));
    assert_eq!(outputs_or_errors(&s), ["a", "a = 1", "2"]);
    // Det samme når raden med punktet skrives om, og bare tallene er andre.
    let mut s = session();
    for (line, text) in ["a", "P := (2, 2)", "a := 1 / (x(P) - 2)", "$1 + 1"].iter().enumerate() {
        s.cas_eval(line + 1, text, CasMode::Exact);
    }
    assert_eq!(outputs_or_errors(&s)[3], "a + 1");
    s.cas_eval(2, "P := (3, 2)", CasMode::Exact);
    assert_eq!(outputs_or_errors(&s)[3], "2");
    // Gjennom en definisjon: `f` leser `a`, som først får verdi når glideren flyttes.
    let mut s = session();
    let k = ok(&mut s, "k = 2").id;
    for (line, text) in ["f(x) := a x", "a := 1 / (k - 2)", "f(1)"].iter().enumerate() {
        s.cas_eval(line + 1, text, CasMode::Exact);
    }
    assert!(s.set_slider(k, 3.0, None));
    assert_eq!(outputs_or_errors(&s)[2], "1");
}

/// En rad med et annet navn eller noe annet enn tall i verdien gir full utregning, også når
/// objektet raden viser er flyttet (Codex F5).
#[test]
fn only_the_numbers_of_a_moved_point_may_change_without_a_full_evaluation() {
    let mut s = session();
    for (line, text) in ["P := (1, 2)", "x(P)", "1 + 1", "2 + 2"].iter().enumerate() {
        s.cas_eval(line + 1, text, CasMode::Exact);
    }
    let redone = |s: &Session| s.surface.row_memo.borrow().redone;
    let p = s.construction().find("P").unwrap().0;
    // Flyttes punktet, regnes raden og raden som leser det, ut.
    assert!(s.move_point(p, 3.0, 2.0, 0.01, None));
    assert_eq!(outputs_or_errors(&s)[1], "3");
    assert_eq!(redone(&s), 2);
    // Et fortegn som skifter, er fortsatt bare et annet tall.
    assert!(s.move_point(p, -1.5, 2.0, 0.01, None));
    assert_eq!(outputs_or_errors(&s)[1], "-1.5");
    assert_eq!(redone(&s), 2);
    assert!(s.move_point(p, 3.0, 2.0, 0.01, None));
    // Skriver eleven bare et annet tall, er det som å flytte punktet.
    s.cas_eval(1, "P := (4, 2)", CasMode::Exact);
    assert_eq!(outputs_or_errors(&s)[1], "4");
    assert_eq!(redone(&s), 2);
    // En eksponent i verdien er ikke et tall: alt regnes ut, også når bare eksponenten endres
    // (tallunntaket i runde 1 slapp det gjennom).
    s.cas_eval(1, "P := (2^2, 3)", CasMode::Exact);
    assert_eq!(redone(&s), 4);
    s.cas_eval(1, "P := (2^3, 3)", CasMode::Exact);
    assert_eq!(outputs_or_errors(&s)[1], "8");
    assert_eq!(redone(&s), 4);
}

/// De huskede radene er de samme som dem en ny utregning gir, etter alt som kan endre dem.
#[test]
fn remembered_rows_follow_every_change() {
    #[track_caller]
    fn check(s: &Session) -> Vec<CasRowDto> {
        let remembered = s.cas_rows();
        let _format = s.format_scope();
        let fresh = cas_rows::evaluate(
            &document::rows(&s.surface.construction),
            &s.surface.construction,
            &crate::cas_engine::SymbolicCas::default(),
            skolecas_doc::AnswerForm::Exact,
        );
        assert_eq!(remembered, fresh);
        remembered
    }
    fn fill(s: &mut Session) {
        for (line, text) in ["a + 1/3", "sin(30)", "Løs(x^2 = -a)", "1/0 + a"].iter().enumerate() {
            s.cas_eval(line + 1, text, CasMode::Exact);
        }
        s.cas_eval(5, "Løs(x^2 = 2)", CasMode::Numeric);
    }
    fn change(s: &mut Session, f: impl FnOnce(&mut crate::DocSettings)) {
        let mut settings = s.settings();
        f(&mut settings);
        s.set_settings(settings);
    }
    let mut s = session();
    ok(&mut s, "a = 2");
    fill(&mut s);
    let start = check(&s);
    let a = named(&s, "a");
    s.set_slider(a.id, 4.0, None);
    assert_ne!(check(&s), start);
    assert!(s.undo());
    assert_eq!(check(&s), start);
    assert!(s.redo());
    check(&s);
    // En annen endring etter angring får ikke nummeret til den som ble angret.
    assert!(s.undo());
    check(&s);
    s.set_slider(a.id, -3.0, None);
    check(&s);
    change(&mut s, |c| {
        c.rounding =
            skolecas_doc::Rounding { mode: skolecas_doc::RoundingMode::Decimals, digits: 1 }
    });
    let rounded = check(&s);
    change(&mut s, |c| c.angle_unit = skolecas_doc::AngleUnit::Degrees);
    assert_ne!(check(&s), rounded);
    change(&mut s, |c| c.angle_unit = skolecas_doc::AngleUnit::Radians);
    check(&s);
    s.set_language(skolecas_doc::Language::En);
    check(&s);
    s.cas_delete(1);
    check(&s);
    // Et nytt og et åpnet dokument kan få de samme innholdsnumrene.
    let saved = s.to_document().unwrap();
    s.new_document();
    assert!(check(&s).is_empty());
    fill(&mut s);
    check(&s);
    s.load_document(&saved).unwrap();
    // De fire radene, og en rad for glideren `a`, som ble laget utenfor loggen.
    assert_eq!(check(&s).len(), 5);
    // Vinkelenheten byttes i et urørt dokument uten at innholdet får nytt nummer.
    let mut s = session();
    let before = s.revision();
    check(&s);
    let mut defaults = s.settings();
    defaults.angle_unit = skolecas_doc::AngleUnit::Degrees;
    s.set_defaults(defaults);
    assert_eq!(s.revision(), before);
    check(&s);
}

#[test]
fn a_double_definition_opens_with_an_error_on_the_later_row() {
    // Filformatet er uendret: et dokument med to definisjoner av samme navn åpnes, og den senere
    // raden viser feilen (R-a).
    let mut s = session();
    next(&mut s, "f(x) := x", CasMode::Exact);
    next_any(&mut s, "f(x) := x^2");
    let document = s.to_document().unwrap();
    let mut loaded = session();
    loaded.load_document(&document).unwrap();
    let rows = loaded.cas_rows();
    assert_eq!((rows[0].shown, rows[0].defined_in, rows[1].shown), (true, None, false));
    assert_eq!(rows[1].error.as_ref().map(|e| e.code.as_str()), Some("cas.alreadyDefined"));
    assert_eq!(named(&loaded, "f").text, "f(x) = x");
}

/// Svaret i rad `row` (fra 1), en funksjonsdefinisjon, regnet ut i `x`, og objektet `name` i
/// samme punkt: raden og grafen skal stemme.
fn answer_and_graph(s: &Session, row: usize, name: &str, x: f64) -> (f64, f64) {
    let rows = s.cas_rows();
    let text = output(&rows[row - 1]);
    let expr = skolecas_expr::parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let value = match &expr {
        skolecas_expr::Expr::Equation { rhs, .. } => rhs.as_ref(),
        other => other.assigned_value().unwrap_or(other),
    };
    let env = skolecas_expr::BindVar { name: "x", value: x, parent: &skolecas_expr::EmptyEnv };
    let answer = skolecas_expr::eval_f64(value, &env).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let graph = s.construction().eval_function(ObjectId(named(s, name).id), &[x]).unwrap();
    (answer, graph)
}

#[test]
fn rows_do_not_see_a_name_defined_below() {
    // R-b: g bygger på f; f kan ikke defineres på nytt lenger ned, så g står som den er, i både
    // svar og graf.
    let mut s = session();
    next(&mut s, "f(x) := x^2", CasMode::Exact);
    next(&mut s, "g(x) := f(x) + 1", CasMode::Exact);
    next_any(&mut s, "f(x) := x^2 + 3");
    assert_eq!(outputs_or_errors(&s)[1], "g(x) = x^2 + 1");
    assert_eq!(answer_and_graph(&s, 2, "g", 2.0), (5.0, 5.0));
    // Redigerer eleven rad 1, følger g (R-c), også i grafen.
    eval(&mut s, 1, "f(x) := x^2 + 3", CasMode::Exact);
    assert_eq!(outputs_or_errors(&s)[1], "g(x) = x^2 + 4");
    assert_eq!(answer_and_graph(&s, 2, "g", 2.0), (8.0, 8.0));

    // Et navn som ikke er definert over raden, er et fritt symbol i den, selv om det defineres
    // lenger ned. Svaret og tallene i grafen er de samme.
    let mut s = session();
    next(&mut s, "a + 1", CasMode::Exact);
    next_any(&mut s, "a := 5");
    next(&mut s, "a + 1", CasMode::Exact);
    assert_eq!(outputs(&s), ["a + 1", "a = 5", "6"]);
    // `Løs(f(1) = 3, f(2) = 9; a, b)` virker med frie a og b, også når de defineres lenger ned.
    let mut s = session();
    next(&mut s, "f(x) := a x^2 + b", CasMode::Exact);
    let solved = next(&mut s, "Løs(f(1) = 3, f(2) = 9; a, b)", CasMode::Exact);
    next(&mut s, "a := 1", CasMode::Exact);
    next(&mut s, "b := 1", CasMode::Exact);
    assert_eq!(solved, "a = 2, b = 1");
    assert_eq!(outputs(&s)[1], "a = 2, b = 1");
}

/// Svarene i radene, eller feilkoden for rader som feiler.
fn outputs_or_errors(s: &Session) -> Vec<String> {
    let text = |r: &CasRowDto| match (&r.error, &r.output) {
        (Some(e), _) => e.code.clone(),
        (None, Some(o)) => o.text.clone(),
        (None, None) => String::new(),
    };
    s.cas_rows().iter().map(text).collect()
}

#[test]
fn a_name_has_one_definition_and_rows_below_follow_an_edit() {
    // R-a og R-c: a står i rad 1; rad 3 gir feil; redigeres rad 1, følger p, i svar og graf.
    let mut s = session();
    next(&mut s, "a := 3", CasMode::Exact);
    next(&mut s, "p(x) := a x^2", CasMode::Exact);
    next_any(&mut s, "a := 5");
    assert_eq!(outputs_or_errors(&s), ["a = 3", "p(x) = 3*x^2", "cas.alreadyDefined"]);
    assert_eq!(answer_and_graph(&s, 2, "p", 1.0), (3.0, 3.0));
    let rows = s.cas_rows();
    assert_eq!((rows[0].defined_in, rows[2].defined_in), (None, Some(1)));
    assert_eq!(rows[1].input, "p(x) := a x^2");
    // Redigeres rad 1, regnes radene under ut på nytt.
    eval(&mut s, 1, "a := 7", CasMode::Exact);
    assert_eq!(answer_and_graph(&s, 2, "p", 1.0), (7.0, 7.0));
    assert_eq!(s.cas_rows()[2].defined_in, Some(1));
    // Slettes rad 1, er a et fritt symbol i p, og rad 3 definerer a.
    assert!(s.cas_delete(1));
    assert_eq!(outputs_or_errors(&s), ["p(x) = a*x^2", "a = 5"]);
}

#[test]
fn a_definition_never_sees_its_own_name_twice() {
    // `a := a + 1` etter `a := 3` er en ny definisjon av a, og gir feil på raden.
    let mut s = session();
    for text in ["a := 3", "b := a * 2", "a := a + 1", "a + b"] {
        next_any(&mut s, text);
    }
    assert_eq!(outputs_or_errors(&s), ["a = 3", "b = 6", "cas.alreadyDefined", "9"]);
    // `$n` til en rad som feiler, finnes ikke.
    // `a = 5` uten `:=` etter `a := 3` er nektet (Q13, 2026-12-09): raden sier hvor a er definert.
    let mut s = session();
    for text in ["a := 3", "a + 1"] {
        next_any(&mut s, text);
    }
    let claim = eval(&mut s, 3, "a = 5", CasMode::Exact);
    assert_eq!(claim.interpretation, None);
    assert_eq!(claim.defined_in, Some(1));
    assert_eq!(claim.error.as_ref().map(|e| e.code.as_str()), Some("cas.nameTaken"));
    assert_eq!((claim.boolean, claim.output.as_ref(), claim.can_check), (None, None, true));
    assert_eq!(output(&s.cas_rows()[1]), "4");
    // Sjekken gir det `=` ga før: `a == 5` er som `3 == 5`.
    let claim = eval(&mut s, 3, "a == 5", CasMode::Exact);
    let plain = eval(&mut s, 3, "3 == 5", CasMode::Exact);
    assert_eq!((claim.boolean, output(&claim)), (plain.boolean, output(&plain)));
    assert_eq!(claim.boolean, Some(false));
    let truth = eval(&mut s, 3, "a == 3", CasMode::Exact);
    assert_eq!((truth.boolean, output(&truth)), (Some(true), "true"));
}

#[test]
fn an_equation_in_a_name_defined_only_below_asks_what_was_meant() {
    // `a = 5` over en senere definisjon av a: raden ser ikke a, så den får valget som ellers.
    let mut s = session();
    next(&mut s, "a := 3", CasMode::Exact);
    // Rad 1 skrives om til `a = 5` etter at a er definert i rad 2: a er ikke definert over.
    next(&mut s, "b := 2", CasMode::Exact);
    eval(&mut s, 1, "b = 5", CasMode::Exact);
    let rows = s.cas_rows();
    let choice = rows[0].interpretation.as_ref().unwrap();
    // Q11 (2026-12-09): raden spør nå; reserven er definisjon (som før), til eleven har valgt.
    assert_eq!((choice.reading, choice.variable.as_str()), (crate::CasReading::Ask, "b"));
    assert_eq!(rows[0].error, None);
    // Den senere definisjonen av b får feilen så lenge raden regnes som definisjon (reserven).
    assert_eq!(rows[1].error.as_ref().map(|e| e.code.as_str()), Some("cas.alreadyDefined"));
    assert_eq!(rows[1].defined_in, Some(1));
    // Velger eleven Likning, er b fri og rad 2 definerer den.
    s.cas_interpret(1, Some(skolecas_doc::Interpretation::Equation));
    let rows = s.cas_rows();
    assert_eq!(rows[1].error, None);
    assert_eq!(rows[1].defined_in, None);
}

#[test]
fn a_definition_through_a_row_above_is_still_one_definition() {
    // `a := p(2)` etter `a := 3` og `p(x) := a x^2` er en ny definisjon av a: feil på raden, og p
    // regner med den første.
    let mut s = session();
    for text in ["a := 3", "p(x) := a x^2", "a := p(2)"] {
        next_any(&mut s, text);
    }
    let rows = s.cas_rows();
    assert_eq!(rows[2].error.as_ref().map(|e| e.code.as_str()), Some("cas.alreadyDefined"));
    assert_eq!(answer_and_graph(&s, 2, "p", 1.0), (3.0, 3.0));
}

/// Som `next`, men raden kan gi feil.
fn next_any(s: &mut Session, text: &str) {
    let line = s.cas_rows().len() + 1;
    s.cas_eval(line, text, CasMode::Exact);
}

#[test]
fn a_definition_answers_with_the_slider_names() {
    // R2: definisjonen står med glideren som symbol; rader som regner, bruker verdien.
    let mut s = session();
    let a = ok(&mut s, "a = 1");
    next(&mut s, "f(x) := a x^3", CasMode::Exact);
    next(&mut s, "f(2)", CasMode::Exact);
    next(&mut s, "h(x) = a x^3", CasMode::Exact);
    assert_eq!(outputs(&s), ["f(x) = a*x^3", "8", "h(x) = a*x^3"]);
    // Glideren dras: grafen og raden som regner, følger.
    s.set_slider(a.id, 2.0, None);
    assert_eq!(outputs(&s), ["f(x) = a*x^3", "16", "h(x) = a*x^3"]);
    assert_eq!(s.construction().eval_function(ObjectId(named(&s, "f").id), &[2.0]), Some(16.0));
    // En glider en rad eier, står også som symbol; et lokalt tall settes inn.
    let mut s = session();
    next(&mut s, "a := 2", CasMode::Exact);
    row(s.cas_show(1, true));
    next(&mut s, "b := 3", CasMode::Exact);
    next(&mut s, "f(x) := a x^2 + b", CasMode::Exact);
    next(&mut s, "f(1)", CasMode::Exact);
    assert_eq!(outputs(&s)[2..], ["f(x) = a*x^2 + 3", "5"]);
    s.set_slider(named(&s, "a").id, 4.0, None);
    assert_eq!(outputs(&s)[2..], ["f(x) = a*x^2 + 3", "7"]);
    assert_eq!(s.construction().eval_function(ObjectId(named(&s, "f").id), &[1.0]), Some(7.0));
    // Løs med parametrene som ukjente virker som før når de ikke er glidere.
    let mut s = session();
    next(&mut s, "g(x) := c x^2 + d", CasMode::Exact);
    let solved = next(&mut s, "Løs(g(1) = 3, g(2) = 9; c, d)", CasMode::Exact);
    assert_eq!(solved, "c = 2, d = 1");
}

#[test]
fn sequence_rows_are_not_redefinitions() {
    // `a(1) := 1` og `a(n) := …` er én følge, ikke en ny definisjon av a, i begge rekkefølger.
    for texts in
        [["a(1) := 1", "a(n) := a(n-1) + 2", "a(5)"], ["a(n) := a(n-1) + 2", "a(1) := 1", "a(5)"]]
    {
        let mut s = session();
        for text in texts {
            next(&mut s, text, CasMode::Exact);
        }
        let rows = s.cas_rows();
        assert!(rows.iter().all(|r| r.defined_in.is_none() && r.error.is_none()), "{texts:?}");
        assert_eq!(outputs(&s)[2], "9", "{texts:?}");
    }
}

#[test]
fn a_figure_follows_an_edited_name() {
    // Sirkelen bruker r fra rad 1; `r := 3` lenger ned er en ny definisjon og gir feil. Redigeres
    // rad 1, følger sirkelen; teksten i raden står som skrevet.
    let mut s = session();
    for text in ["r := 2", "c := Sirkel((0, 0), r)", "r := 3"] {
        next_any(&mut s, text);
    }
    assert_eq!(outputs_or_errors(&s), ["r = 2", "x^2 + y^2 = 4", "cas.alreadyDefined"]);
    eval(&mut s, 1, "r := 3", CasMode::Exact);
    assert_eq!(outputs_or_errors(&s)[1], "x^2 + y^2 = 9");
    assert_eq!(s.cas_rows()[1].input, "c := Sirkel((0, 0), r)");
    assert!(s.cas_delete(3));
    assert_eq!(outputs(&s)[1], "x^2 + y^2 = 9");
}

#[test]
fn a_sheet_that_is_edited_again_is_no_new_definition() {
    // R-d (brukerens valg 2026-12-09, Q10): regnearket oppdaterer sine egne objekter.
    let mut s = session();
    for text in ["3", "4"] {
        s.with_rows(|s| s.sheet_set("A1", text).unwrap());
        s.with_rows(|s| s.sheet_set("B1", "=A1*2").unwrap());
    }
    s.with_rows(|s| s.eval_input("P = (A1, B1)"));
    s.with_rows(|s| s.sheet_set("A1", "5").unwrap());
    let rows = s.cas_rows();
    assert!(rows.iter().all(|r| r.error.is_none() && r.defined_in.is_none()), "{rows:?}");
}

#[test]
fn sliders_get_rows_above_the_row_that_asked() {
    // H1 (orkestratorens valg 2026-12-09): «Lag glidere» setter gliderradene rett over raden som
    // spurte, så raden og radene under ser dem. Angre tar dem bort igjen.
    let mut s = session();
    next_any(&mut s, "P := (1, 2)");
    next_any(&mut s, "k(x) := q x^2 + t");
    next_any(&mut s, "k(1)");
    assert_eq!(s.cas_rows()[1].undefined_names, ["q", "t"]);
    let before = outputs_or_errors(&s);
    s.cas_show_with(2, true, Sliders::Create);
    let rows = s.cas_rows();
    assert_eq!(rows.len(), 5, "{rows:?}");
    let inputs: Vec<&str> = rows.iter().map(|r| r.input.as_str()).collect();
    assert_eq!(inputs[0], "P := (1, 2)");
    assert!(inputs[1].starts_with('q') && inputs[2].starts_with('t'), "{inputs:?}");
    assert_eq!(inputs[3], "k(x) := q x^2 + t");
    // Q11: gliderradene skrives med `:=`, så de ikke får «Mente du».
    assert!(inputs[1].contains(":=") && inputs[2].contains(":="), "{inputs:?}");
    assert!(rows[1].interpretation.is_none() && rows[2].interpretation.is_none(), "{rows:?}");
    // Raden som spurte ser gliderne, og grafen følger dem.
    assert!(rows[3].shown && rows[3].undefined_names.is_empty(), "{:?}", rows[3]);
    assert!(rows[3].error.is_none() && rows[4].error.is_none(), "{rows:?}");
    assert!(rows[3].object.is_some());
    assert!(s.undo());
    let back = s.cas_rows();
    assert_eq!(back.len(), 3);
    assert_eq!(outputs_or_errors(&s), before);
    assert_eq!(back[1].undefined_names, ["q", "t"]);
}

#[test]
fn a_function_defined_above_is_not_redefined_by_an_equals_sign() {
    // H2 (orkestratorens valg 2026-12-09): `f(x) = 2` etter `f(x) := x` tilbyr ikke «Definer».
    let mut s = session();
    next_any(&mut s, "f(x) := x");
    let claim = eval(&mut s, 2, "f(x) = 2", CasMode::Exact);
    assert_eq!(claim.interpretation, None);
    assert_eq!(claim.error, None);
    assert_eq!(claim.defined_in, Some(1));
    assert_eq!(claim.note.as_ref().map(|n| n.code.as_str()), Some("cas.definedAbove"));
    assert!(output(&claim).contains("x = 2"), "{:?}", claim.output);
    // En funksjon som ikke er definert over, spør som før.
    let mut s = session();
    next_any(&mut s, "g(x) = 2");
    assert!(s.cas_rows()[0].defined_in.is_none());
}
