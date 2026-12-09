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

    // Et navn på et objekt ingen rad eier, tas ikke over. En senere rad tar over objektet til en
    // tidligere rad (C8b); se `a_new_row_takes_over_the_object`.
    ok(&mut s, "h(x) = x");
    next(&mut s, "h(x) := x^2", CasMode::Exact);
    let line = s.cas_rows().len();
    let taken = s.cas_show(line, true);
    assert!(
        matches!(taken, CasResult::Error { ref error, .. } if error.code == "nameTaken"),
        "{taken:?}"
    );
    assert_eq!(named(&s, "h").text, "h(x) = x");
}

#[test]
fn a_new_row_takes_over_the_object() {
    let mut s = session();
    next(&mut s, "f(x) := x", CasMode::Exact);
    next(&mut s, "g(x) := f(x) + 1", CasMode::Exact);
    let (f, g) = (named(&s, "f").id, named(&s, "g").id);
    next(&mut s, "f(x) := x^2", CasMode::Exact);
    // Objektet f endres på stedet, og g følger med.
    assert_eq!((named(&s, "f").id, named(&s, "f").text.as_str()), (f, "f(x) = x^2"));
    let g_at_3 = |s: &Session| s.construction().eval_function(ObjectId(g), &[3.0]);
    assert_eq!(g_at_3(&s), Some(10.0));
    let rows = s.cas_rows();
    assert_eq!((rows[0].shown, rows[0].replaced_by, rows[0].object), (false, Some(3), None));
    assert_eq!((rows[2].shown, rows[2].replaced_by, rows[2].object), (true, None, Some(f)));
    // Angre gir den gamle raden objektet tilbake.
    assert!(s.undo());
    assert_eq!(named(&s, "f").text, "f(x) = x");
    let rows = s.cas_rows();
    assert_eq!((rows[0].shown, rows[0].replaced_by), (true, None));
    assert_eq!(rows.len(), 2);
    assert!(s.redo());
    assert_eq!(s.cas_rows()[0].replaced_by, Some(3));
    // g følger objektet også når radene regnes ut på nytt fra rad 1.
    assert_eq!(row(s.cas_interpret(1, None)).replaced_by, Some(3));
    assert_eq!(g_at_3(&s), Some(10.0));

    // En overtakelse som ikke kan vises, lar den gamle raden beholde objektet.
    next(&mut s, "f := 5", CasMode::Exact);
    let rows = s.cas_rows();
    assert_eq!((rows[2].shown, rows[3].shown), (true, false), "{:?}", rows[3]);
    assert_eq!(named(&s, "f").text, "f(x) = x^2");

    // En rad før raden som viser objektet, tar det ikke over.
    let mut s = session();
    next(&mut s, "1 + 1", CasMode::Exact);
    next(&mut s, "h(x) := x", CasMode::Exact);
    eval(&mut s, 1, "h(x) := x^3", CasMode::Exact);
    let rows = s.cas_rows();
    assert_eq!((rows[0].shown, rows[1].shown), (false, true));
    assert_eq!(named(&s, "h").text, "h(x) = x");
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
    (s.row_memo.borrow().computed, s.cas.computed())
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

/// De huskede radene er de samme som dem en ny utregning gir, etter alt som kan endre dem.
#[test]
fn remembered_rows_follow_every_change() {
    #[track_caller]
    fn check(s: &Session) -> Vec<CasRowDto> {
        let remembered = s.cas_rows();
        let _format = s.format_scope();
        let fresh = cas_rows::evaluate(
            &document::rows(&s.construction),
            &s.construction,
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
fn a_taken_over_object_survives_saving() {
    let mut s = session();
    next(&mut s, "f(x) := x", CasMode::Exact);
    next(&mut s, "f(x) := x^2", CasMode::Exact);
    let document = s.to_document().unwrap();
    let mut loaded = session();
    loaded.load_document(&document).unwrap();
    let rows = loaded.cas_rows();
    assert_eq!((rows[0].shown, rows[0].replaced_by, rows[1].shown), (false, Some(2), true));
    assert_eq!(named(&loaded, "f").text, "f(x) = x^2");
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
fn rows_above_follow_a_redefined_object() {
    // R1a: g bygger på f, og f tar over objektet i rad 3. Raden til g regnes med den nye f.
    let mut s = session();
    next(&mut s, "f(x) := x^2", CasMode::Exact);
    next(&mut s, "g(x) := f(x) + 1", CasMode::Exact);
    next(&mut s, "f(x) := x^2 + 3", CasMode::Exact);
    assert_eq!(outputs(&s)[1], "g(x) = x^2 + 4");
    assert_eq!(answer_and_graph(&s, 2, "g", 2.0), (8.0, 8.0)); // Angre gir den gamle f, og g følger.
    assert!(s.undo());
    assert_eq!(answer_and_graph(&s, 2, "g", 2.0), (5.0, 5.0));
}

#[test]
fn rows_above_follow_a_redefined_name() {
    // R1b: a er ikke et objekt, men den siste definisjonen gjelder for p over den.
    let mut s = session();
    next(&mut s, "a := 3", CasMode::Exact);
    next(&mut s, "p(x) := a x^2", CasMode::Exact);
    next(&mut s, "a := 5", CasMode::Exact);
    assert_eq!(outputs(&s), ["a = 3", "p(x) = 5*x^2", "a = 5"]);
    assert_eq!(answer_and_graph(&s, 2, "p", 1.0), (5.0, 5.0));
    // Den gamle definisjonen står som historikk, og teksten i raden til p er uendret.
    let rows = s.cas_rows();
    assert_eq!((rows[0].replaced_by, rows[2].replaced_by), (Some(3), None));
    assert_eq!(rows[1].input, "p(x) := a x^2");
    // Slettes den nye definisjonen, gjelder den gamle igjen, og angre gir den nye tilbake.
    assert!(s.cas_delete(3));
    assert_eq!(answer_and_graph(&s, 2, "p", 1.0), (3.0, 3.0));
    assert_eq!(s.cas_rows()[0].replaced_by, None);
    assert!(s.undo());
    assert_eq!(answer_and_graph(&s, 2, "p", 1.0), (5.0, 5.0));
    // Skrives den nye om, følger p.
    eval(&mut s, 3, "a := 7", CasMode::Exact);
    assert_eq!(answer_and_graph(&s, 2, "p", 1.0), (7.0, 7.0));
}

#[test]
fn redefinitions_keep_their_own_previous_value() {
    // Raden som definerer navnet på nytt, regner med verdien før; radene mellom ser den nye.
    let mut s = session();
    for text in ["a := 3", "b := a * 2", "a := a + 1", "a + b"] {
        next(&mut s, text, CasMode::Exact);
    }
    assert_eq!(outputs(&s), ["a = 3", "b = 8", "a = 4", "12"]);
    // `$n` til en rad mellom følger også.
    let mut s = session();
    for text in ["a := 3", "a + 1", "$2 * 10", "a := 5"] {
        next(&mut s, text, CasMode::Exact);
    }
    assert_eq!(outputs(&s), ["a = 3", "6", "60", "a = 5"]);
    // To navn som begge defineres på nytt.
    let mut s = session();
    for text in ["a := 1", "b := 2", "p(x) := a x + b", "a := 3", "b := a + 1"] {
        next(&mut s, text, CasMode::Exact);
    }
    assert_eq!(outputs(&s)[2], "p(x) = 3*x + 4");
    assert_eq!(answer_and_graph(&s, 3, "p", 1.0), (7.0, 7.0));
    // `a = 5` uten `:=` er en likning til eleven velger, og tar ikke over a.
    let mut s = session();
    for text in ["a := 3", "a + 1"] {
        next(&mut s, text, CasMode::Exact);
    }
    s.cas_eval(3, "a = 5", CasMode::Exact);
    assert_eq!(outputs(&s)[1], "4");
}

#[test]
fn a_redefinition_through_a_row_above_is_circular() {
    // a := p(2) bygger på a gjennom p: det kan ikke gjelde for p, så raden gir feil.
    let mut s = session();
    for text in ["a := 3", "p(x) := a x^2", "a := p(2)"] {
        let line = s.cas_rows().len() + 1;
        s.cas_eval(line, text, CasMode::Exact);
    }
    let rows = s.cas_rows();
    assert_eq!(rows[2].error.as_ref().map(|e| e.code.as_str()), Some("circular"));
    assert_eq!(answer_and_graph(&s, 2, "p", 1.0), (3.0, 3.0));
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
        assert!(rows.iter().all(|r| r.replaced_by.is_none()), "{texts:?}");
        assert_eq!(outputs(&s)[2], "9", "{texts:?}");
    }
}

#[test]
fn a_figure_follows_a_redefined_name() {
    // Sirkelen bruker den siste r; teksten i raden står som skrevet.
    let mut s = session();
    for text in ["r := 2", "c := Sirkel((0, 0), r)", "r := 3"] {
        next(&mut s, text, CasMode::Exact);
    }
    assert_eq!(outputs(&s)[1], "x^2 + y^2 = 9");
    assert_eq!(s.cas_rows()[1].input, "c := Sirkel((0, 0), r)");
    assert!(s.cas_delete(3));
    assert_eq!(outputs(&s)[1], "x^2 + y^2 = 4");
}
