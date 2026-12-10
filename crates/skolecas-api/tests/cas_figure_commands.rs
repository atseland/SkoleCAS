//! Konstruksjonskommandoer i en CAS-rad (V2/Å2 i docs/en-flate.md): motoren regner dem ikke,
//! men raden står uten feil som figurrad, også når den er skjult. Handlinger (`Farge`, `Skjul`)
//! gjøres uten at raden eier objektet de virker på. En funksjon definert med `Hvis` står (Å6).

use skolecas_api::{CasMode, CasResult, CasRowDto, Session, SurfaceKind};

fn eval(s: &mut Session, row: usize, text: &str) -> CasRowDto {
    match s.cas_eval(row, text, CasMode::Exact) {
        CasResult::Ok { row } => *row,
        other => panic!("{text}: {other:?}"),
    }
}

fn setup() -> Session {
    let mut s = Session::new();
    for (i, text) in
        ["A := (1, 2)", "B := (5, 4)", "C := (2, 6)", "O := (0, 0)", "c := Sirkel(O, 3)"]
            .iter()
            .enumerate()
    {
        eval(&mut s, i + 1, text);
    }
    s
}

#[test]
fn construction_commands_stand_as_figure_rows_shown_and_hidden() {
    for text in [
        "Midtpunkt(A, B)",
        "Skjæring(c, Linje(A, B))",
        "PunktPå(c, 1)",
        "Tyngdepunkt(Mangekant(A, B, C))",
        "Omsenter(A, B, C)",
        "Innsenter(A, B, C)",
        "Sirkel(O, 2)",
        "Linje(A, B)",
        "Linjestykke(A, B)",
        "Ellipse(A, B, 5)",
        "Mangekant(A, B, C)",
        "Normal(Linje(A, B), C)",
        "Vektor((1, 2))",
    ] {
        let mut s = setup();
        shown_and_hidden(&mut s, 6, text);
    }
}

/// Det samme for 3D-kommandoene, på 3D-flaten (2D-flaten nekter dem).
#[test]
fn space_commands_stand_as_figure_rows_shown_and_hidden() {
    for text in [
        "Kule((0, 0, 0), 2)",
        "Plan((1, 0, 0), (0, 1, 0), (0, 0, 1))",
        "Skjæring(Plan((1, 0, 0), (0, 1, 0), (0, 0, 1)), Linje((0, 0, 0), (1, 1, 1)))",
    ] {
        let mut s = Session::new();
        s.set_surface(SurfaceKind::Space);
        shown_and_hidden(&mut s, 1, text);
    }
}

fn shown_and_hidden(s: &mut Session, row: usize, text: &str) {
    let shown = eval(s, row, text);
    assert!(shown.shown && shown.error.is_none(), "{text}: {shown:?}");
    assert!(matches!(s.cas_show(row, false), CasResult::Ok { .. }));
    let hidden = &s.cas_rows()[row - 1];
    assert!(!hidden.shown && hidden.error.is_none(), "{text} skjult: {hidden:?}");
}

#[test]
fn a_constructed_point_answers_with_its_value() {
    let mut s = setup();
    let row = eval(&mut s, 6, "Midtpunkt(A, B)");
    // Punktet får navnet «D» i grafikken, og raden sier det (`cas_names`).
    assert_eq!(row.output.map(|o| o.text).as_deref(), Some("D = (3, 3)"));
}

#[test]
fn a_misspelt_name_is_still_an_error() {
    let mut s = setup();
    let row = eval(&mut s, 6, "Midtpunkt(A, Q)");
    assert!(row.error.is_some() && !row.shown, "{row:?}");
}

#[test]
fn an_action_works_on_the_object_without_owning_it() {
    let mut s = setup();
    let a = s.construction().find("A").unwrap();
    let row = eval(&mut s, 6, "Farge(A, \"red\")");
    assert!(row.error.is_none() && !row.shown, "{row:?}");
    let color = s.construction().get(a).unwrap().style.color.clone();
    assert_eq!(eval(&mut s, 7, "Skjul(A)").error, None);
    assert!(!s.construction().get(a).unwrap().style.visible);
    // Raden eier ikke A: å slette radene tar ikke punktet med seg.
    assert!(s.cas_delete(7) && s.cas_delete(6));
    assert!(s.construction().get(a).is_some());
    assert_ne!(color, "", "Farge ga ingen farge");
    // Ett angresteg per rad.
    assert!(s.undo() && s.undo() && s.undo());
    assert!(s.construction().get(a).unwrap().style.visible);
}

/// V4: en rad som lager flere objekter (begge skjæringspunktene, hjørnene til et bilde), tar dem
/// med seg når den skjules eller slettes.
#[test]
fn a_row_takes_what_it_made_with_it() {
    for (text, made) in
        [("E := Skjæring(c, Linje(A, (4, 2)))", 2), ("t' := Speil(t, Linje(O, (1, 0)))", 4)]
    {
        let mut s = setup();
        eval(&mut s, 6, "t := Mangekant(A, B, C)");
        let before = s.construction().objects().count();
        assert!(eval(&mut s, 7, text).shown, "{text}");
        assert_eq!(s.construction().objects().count(), before + made, "{text}");
        assert!(matches!(s.cas_show(7, false), CasResult::Ok { .. }));
        assert_eq!(s.construction().objects().count(), before, "{text} skjult");
        assert!(matches!(s.cas_show(7, true), CasResult::Ok { .. }));
        assert_eq!(s.construction().objects().count(), before + made, "{text} vist igjen");
        assert!(s.cas_delete(7));
        assert_eq!(s.construction().objects().count(), before, "{text} slettet");
    }
}

#[test]
fn a_function_defined_by_cases_stands_and_chooses_its_branch_when_used() {
    let mut s = Session::new();
    let row = eval(&mut s, 1, "h(x) := Hvis(x < 1, x, 2)");
    assert!(row.error.is_none() && row.shown, "{row:?}");
    let row = eval(&mut s, 2, "h(0) + h(5)");
    assert_eq!(row.output.map(|o| o.text).as_deref(), Some("2"));
}
