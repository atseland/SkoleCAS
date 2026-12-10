//! CAS-radene i to flater (`docs/to-flater.md`, spor D): en rad leses i rommet flaten står i, en
//! rad som hører til den andre flaten får et tilbud (`offer`), og `cas_move_to_space` flytter en
//! 2D-rad til 3D.

use serde_json::json;
use skolecas_api::rpc::call;
use skolecas_api::{
    CasMode, CasReading, CasResult, CasRowDto, Host, RowOfferDto, Session, SurfaceKind,
};
use skolecas_doc::to_bytes;
use skolecas_geo::ObjectKind as K;

use SurfaceKind::{Plane, Space};

fn session_on(kind: SurfaceKind) -> Session {
    let mut s = Session::new();
    s.set_surface(kind);
    s
}

/// Rad `text` sist på den valgte flaten.
fn put(s: &mut Session, text: &str) -> CasRowDto {
    let n = s.cas_rows().len() + 1;
    match s.cas_eval(n, text, CasMode::Exact) {
        CasResult::Ok { row } => *row,
        CasResult::Error { error, .. } => panic!("{text}: {error:?}"),
    }
}

/// Raden `text` alene på flaten `kind`.
fn alone(kind: SurfaceKind, text: &str) -> CasRowDto {
    put(&mut session_on(kind), text)
}

fn code(row: &CasRowDto) -> Option<&str> {
    row.error.as_ref().map(|e| e.code.as_str())
}

fn answer(row: &CasRowDto) -> &str {
    &row.output.as_ref().expect("svar").text
}

/// Typene objektene på den valgte flaten har, i rekkefølge.
fn kinds(s: &Session) -> Vec<K> {
    s.construction().objects().map(|o| o.kind).collect()
}

fn inputs(s: &Session, kind: SurfaceKind) -> Vec<String> {
    s.cas_rows_of(kind).into_iter().map(|r| r.input).collect()
}

// 1. Rader leses i rommet til flaten.

#[test]
fn a_surface_in_z_is_drawn_in_3d_without_asking() {
    let mut s = session_on(Space);
    for text in ["z = x^2 + y^2", "x^2 + y^2 = 4"] {
        let row = put(&mut s, text);
        assert_eq!(code(&row), None, "{text}");
        assert!(row.interpretation.is_none(), "{text}: ingen «Uklart» eller «Mente du»");
        assert!(row.shown, "{text} tegnes");
        assert!(row.offer.is_none(), "{text}");
    }
    assert_eq!(kinds(&s), [K::Surface, K::Surface]);
}

#[test]
fn the_same_equation_is_a_line_in_2d_and_a_plane_in_3d() {
    for text in ["y = 2x", "x + y = 4", "x = 3"] {
        let mut plane = session_on(Plane);
        let in_plane = put(&mut plane, text);
        let mut space = session_on(Space);
        let in_space = put(&mut space, text);
        assert_eq!(code(&in_space), None, "{text} i 3D");
        assert!(in_space.shown, "{text} tegnes i 3D");
        assert!(in_space.interpretation.is_none(), "{text} i 3D spør ikke");
        assert_eq!(kinds(&space), [K::Plane], "{text} i 3D");
        // I 2D er `x + y = 4` og `y = 2x` linjer; `x = 3` er en likning i x som løses.
        if text != "x = 3" {
            assert!(in_plane.shown, "{text} tegnes i 2D");
            assert_eq!(kinds(&plane), [K::Line], "{text} i 2D");
        }
    }
}

#[test]
fn a_function_of_one_variable_is_computed_but_not_drawn_in_3d() {
    for text in ["f(x) := x^2", "f(x) = x^2"] {
        let mut plane = session_on(Plane);
        assert!(put(&mut plane, text).shown, "{text} tegnes i 2D");
        let mut space = session_on(Space);
        let row = put(&mut space, text);
        assert!(!row.shown, "{text} tegnes ikke i 3D");
        assert_eq!(row.defines.as_deref(), Some("f"), "{text} definerer f");
        assert!(space.objects().is_empty());
        // f brukes av radene under, og en flate kan bygge på den.
        assert_eq!(answer(&put(&mut space, "f(3)")), "9");
        let surface = put(&mut space, "z = f(x) + y^2");
        assert!(surface.shown && code(&surface).is_none(), "{text}: {surface:?}");
        assert_eq!(kinds(&space), [K::Surface]);
    }
}

#[test]
fn what_only_computes_is_the_same_in_both() {
    for text in ["Løs(x^2 = 4)", "Deriver(x^3)", "2 + 3", "Løs(x + z = 3; z)", "Integral(x^2)"] {
        let plane = alone(Plane, text);
        let space = alone(Space, text);
        assert_eq!(code(&plane), None, "{text} i 2D");
        assert_eq!(code(&space), None, "{text} i 3D");
        assert_eq!(answer(&plane), answer(&space), "{text}");
        assert!(plane.offer.is_none() && space.offer.is_none(), "{text}");
        assert!(!plane.shown && !space.shown, "{text} regnes bare");
    }
    // Løs-knappen på en likning i z regnes som `Løs(…)`, ikke som et romuttrykk.
    let mut s = session_on(Plane);
    let CasResult::Ok { row } = s.cas_eval(1, "x + z = 3", CasMode::Solve) else { panic!() };
    assert_eq!(code(&row), None);
}

#[test]
fn a_space_row_is_refused_before_the_engine_calculates_it() {
    // 3D-vektorer regnes ikke i 2D, heller ikke som ledd.
    let row = alone(Plane, "Skalarprodukt((1, 2, 3), (4, 5, 6))");
    assert_eq!(code(&row), Some("plane.spaceVector"));
    assert!(row.output.is_none() && row.result.is_empty());
    assert!(row.interpretation.is_none());
    assert!(!row.shown);
    // Og planpunkter ikke i 3D.
    assert_eq!(code(&alone(Space, "(2, 1)")), Some("space.planePoint"));
}

// 2. `offer` utledes av feilen raden har.

#[test]
fn space_values_and_vectors_in_2d_offer_a_move() {
    for (text, expected) in [
        ("z = x^2 + y^2", "plane.spaceValue"),
        ("x^2 + y^2 + z^2 = 4", "plane.spaceValue"),
        ("(1, 2, 3)", "plane.spaceValue"),
        ("A = (1, 2, 3)", "plane.spaceValue"),
        ("Plan((0, 0, 0), (1, 0, 0), (0, 1, 0))", "plane.spaceValue"),
        ("Kule((0, 0, 0), 2)", "plane.spaceValue"),
        ("Vektor(1, 2, 3)", "plane.spaceVector"),
        ("(1, 2, 3) × (4, 5, 6)", "plane.spaceVector"),
        ("u := (1, 2, 3) + (1, 1, 1)", "plane.spaceVector"),
    ] {
        let row = alone(Plane, text);
        assert_eq!(code(&row), Some(expected), "{text}");
        assert_eq!(row.offer, Some(RowOfferDto::MoveToSpace), "{text}");
    }
}

#[test]
fn a_plane_point_in_3d_offers_the_row_written_with_three_coordinates() {
    for (text, rewrite) in [
        ("(2, 1)", "(2, 1, 0)"),
        ("A = (2, 1)", "A = (2, 1, 0)"),
        ("Plan((0, 0), (1, 0), (0, 1))", "Plan((0, 0, 0), (1, 0, 0), (0, 1, 0))"),
        ("Avstand((0, 0), (3, 4))", "Avstand((0, 0, 0), (3, 4, 0))"),
    ] {
        let row = alone(Space, text);
        assert_eq!(code(&row), Some("space.planePoint"), "{text}");
        assert_eq!(row.offer, Some(RowOfferDto::Rewrite { text: rewrite.to_owned() }), "{text}");
        // Omskrivingen er en vanlig redigering av raden (`cas_eval`): ingen ny kommando trengs.
        let mut s = session_on(Space);
        put(&mut s, text);
        let CasResult::Ok { row } = s.cas_eval(1, rewrite, CasMode::Exact) else { panic!() };
        assert_eq!(code(&row), None, "{rewrite}");
        assert_eq!(s.cas_rows().len(), 1, "{text}: redigeringen la ikke til en rad");
    }
}

#[test]
fn only_a_row_that_can_be_fixed_or_moved_has_an_offer() {
    // Ingen omskriving finnes, så ingen «Mente du».
    for text in ["Sirkel((0, 0), 2)", "Parallell(A, f)"] {
        let row = alone(Space, text);
        assert!(row.error.is_some(), "{text}");
        assert!(row.offer.is_none(), "{text}: {:?}", row.error);
    }
    // 2D-objekter i 3D, og rader uten feil.
    for (kind, text) in [(Plane, "y = 2x"), (Plane, "Sirkel((0, 0), 2)"), (Space, "z = x + y")] {
        assert!(alone(kind, text).offer.is_none(), "{text}");
    }
    // En rad som viser til svaret på en annen, kan ikke flyttes: nummeret ville pekt på en
    // annen rad i 3D.
    let mut s = session_on(Plane);
    put(&mut s, "2 + 3");
    let row = put(&mut s, "$1 + (1, 2, 3)");
    assert_eq!(code(&row), Some("plane.spaceVector"));
    assert!(row.offer.is_none());
}

#[test]
fn the_offer_is_derived_and_never_stored() {
    let mut s = session_on(Plane);
    put(&mut s, "A = (1, 2, 3)");
    s.set_surface(Space);
    put(&mut s, "B = (1, 2)");
    let bytes = to_bytes(&s.to_document().unwrap()).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("offer"));
    // Åpnes filen igjen, har radene samme tilbud.
    let mut loaded = Session::new();
    loaded.load_document(&s.to_document().unwrap()).unwrap();
    assert_eq!(loaded.cas_rows_of(Plane)[0].offer, Some(RowOfferDto::MoveToSpace));
    assert_eq!(
        loaded.cas_rows_of(Space)[0].offer,
        Some(RowOfferDto::Rewrite { text: "B = (1, 2, 0)".into() })
    );
}

// 3. `cas_move_to_space`

#[test]
fn a_row_moves_to_the_end_of_3d_and_3d_is_selected() {
    let mut s = session_on(Plane);
    put(&mut s, "y = 2x");
    put(&mut s, "A = (1, 2, 3)");
    put(&mut s, "2 + 3");
    s.set_surface(Space);
    put(&mut s, "z = x + y");
    s.set_surface(Plane);

    s.cas_move_to_space(2).unwrap();

    assert_eq!(s.selected_surface(), Space);
    assert_eq!(inputs(&s, Plane), ["y = 2x", "2 + 3"]);
    assert_eq!(inputs(&s, Space), ["z = x + y", "A = (1, 2, 3)"]);
    let moved = &s.cas_rows()[1];
    assert_eq!(code(moved), None);
    assert_eq!(moved.defines.as_deref(), Some("A"));
    assert!(moved.shown, "punktet tegnes i 3D");
    assert!(moved.offer.is_none());
    // 2D-radene ble nummerert på nytt og har ingen feil.
    assert!(s.cas_rows_of(Plane).iter().all(|r| r.error.is_none()));
    assert_eq!(s.cas_rows_of(Plane)[1].row, 2);
}

#[test]
fn a_row_moves_with_its_mode_and_from_any_selected_surface() {
    let mut s = session_on(Plane);
    s.cas_eval(1, "Skalarprodukt((1, 2, 3), (4, 5, 6))", CasMode::Numeric);
    s.set_surface(Space);
    s.cas_move_to_space(1).unwrap();
    assert_eq!(s.selected_surface(), Space);
    let row = &s.cas_rows()[0];
    assert_eq!((row.mode, answer(row)), (CasMode::Numeric, "32"));
    assert!(s.cas_rows_of(Plane).is_empty());
}

#[test]
fn the_move_is_two_undo_steps_one_per_surface() {
    let mut s = session_on(Plane);
    put(&mut s, "A = (1, 2, 3)");
    s.cas_move_to_space(1).unwrap();
    assert!(s.cas_rows_of(Plane).is_empty() && s.cas_rows_of(Space).len() == 1);

    // Angre i 3D tar raden ut av 3D; 2D er urørt.
    assert!(s.undo());
    assert!(s.cas_rows_of(Space).is_empty());
    assert!(s.cas_rows_of(Plane).is_empty());
    assert!(s.redo());
    assert_eq!(inputs(&s, Space), ["A = (1, 2, 3)"]);

    // Angre i 2D setter raden tilbake i 2D (som en rad med tilbudet), uten å røre 3D.
    s.set_surface(Plane);
    assert!(s.undo());
    assert_eq!(inputs(&s, Plane), ["A = (1, 2, 3)"]);
    assert_eq!(s.cas_rows()[0].offer, Some(RowOfferDto::MoveToSpace));
    assert_eq!(inputs(&s, Space), ["A = (1, 2, 3)"]);
    // Det neste steget i 2D er raden som ble skrevet der, ikke noe fra 3D.
    assert!(s.undo());
    assert!(s.cas_rows().is_empty());
    assert!(!s.undo());
    s.set_surface(Space);
    assert_eq!(inputs(&s, Space), ["A = (1, 2, 3)"]);
    assert!(s.undo());
    assert!(!s.undo(), "3D har bare ett steg");
}

#[test]
fn a_row_without_the_offer_is_not_moved() {
    let mut s = session_on(Plane);
    put(&mut s, "y = 2x");
    put(&mut s, "(2, 1)");
    s.set_surface(Space);
    put(&mut s, "(2, 1)");
    for (selected, row) in [(Plane, 1), (Plane, 2), (Plane, 3), (Plane, 0), (Space, 1)] {
        s.set_surface(selected);
        let revision = s.document_revision();
        let e = s.cas_move_to_space(row).unwrap_err();
        assert_eq!(e.code, "cas.cannotMove", "rad {row} på {selected:?}");
        assert_eq!(s.document_revision(), revision, "ingenting er endret");
        assert_eq!(s.selected_surface(), selected);
    }
    assert_eq!(inputs(&s, Plane), ["y = 2x", "(2, 1)"]);
}

#[test]
fn a_row_3d_refuses_has_no_offer_and_stays_in_2d() {
    // DF5: `Sirkel((0, 0, 0), 2)` er et romuttrykk i 2D, men Sirkel finnes bare i 2D: 3D nekter
    // den, så tilbudet om å flytte den gis ikke.
    let mut s = session_on(Plane);
    let row = put(&mut s, "Sirkel((0, 0, 0), 2)");
    assert_eq!(code(&row), Some("plane.spaceValue"));
    assert_eq!(row.offer, None, "{row:?}");
    let revision = s.document_revision();
    let e = s.cas_move_to_space(1).unwrap_err();
    assert_eq!(e.code, "cas.cannotMove");
    assert_eq!(s.document_revision(), revision, "ingenting er endret");
    assert_eq!(inputs(&s, Plane), ["Sirkel((0, 0, 0), 2)"]);
    assert!(s.cas_rows_of(Space).is_empty());
    assert_eq!(s.selected_surface(), Plane);
}

#[test]
fn the_command_answers_like_set_surface() {
    let mut host = Host::new(None);
    call(&mut host, "cas_eval", json!({ "row": 1, "text": "A = (1, 2, 3)", "mode": "exact" }))
        .unwrap();
    let state = call(&mut host, "cas_move_to_space", json!({ "row": 1 })).unwrap();
    let same = call(&mut host, "document_state", json!({})).unwrap();
    assert_eq!(state, same);
    assert_eq!(state["surface"], "space");
    let e = call(&mut host, "cas_move_to_space", json!({ "row": 1 })).unwrap_err();
    assert_eq!(e.code, "cas.cannotMove");
}

// Navn som flyttes

/// Radene som ikke bruker raden som flyttes, ser det samme før og etter. Navnet raden definerer er
/// definert i 3D, der raden står, og bare der.
#[test]
fn rows_not_using_a_moved_name_behave_the_same_before_and_after() {
    let mut s = session_on(Plane);
    put(&mut s, "A = (1, 2, 3)");
    put(&mut s, "a = 2");
    let before = put(&mut s, "a + 1");
    s.cas_move_to_space(1).unwrap();
    s.set_surface(Plane);
    let after = &s.cas_rows()[1];
    assert_eq!(after.row, 2);
    assert_eq!((code(&before), answer(&before)), (code(after), answer(after)));
    s.set_surface(Space);
    assert_eq!(answer(&put(&mut s, "A + (0, 0, 1)")), "(1, 2, 4)");
    assert_eq!(s.cas_rows_of(Plane)[1].defines.as_deref(), None);
}

#[test]
fn a_new_name_with_a_number_asks_in_both() {
    // `a = 5` spør i begge rom; det er bare x, y og z i 3D som er koordinater.
    for kind in [Plane, Space] {
        let row = alone(kind, "a = 5");
        assert_eq!(row.interpretation.map(|i| i.reading), Some(CasReading::Ask), "{kind:?}");
    }
}

/// En rad som var gyldig i 2D og er skrevet om til et romuttrykk, eier fortsatt objektet sitt.
/// Bygger andre rader på det, ville flyttingen tatt dem med seg (som å slette raden). Valget
/// (agentens): da får raden ikke tilbudet, og `cas_move_to_space` nekter, så ingenting forsvinner
/// stille. Bygger ingenting på objektet, flyttes raden og objektet går bort sammen med den.
#[test]
fn a_row_other_rows_build_on_is_not_moved() {
    let mut s = session_on(Plane);
    for text in ["A = (1, 2)", "B = (3, 4)", "Linje(A, B)"] {
        put(&mut s, text);
    }
    let CasResult::Ok { row } = s.cas_eval(1, "A = (1, 2, 3)", CasMode::Exact) else { panic!() };
    assert_eq!(code(&row), Some("plane.spaceValue"));
    assert!(row.shown, "raden eier fortsatt det gamle punktet");
    assert_eq!(row.offer, None);
    let revision = s.document_revision();
    assert_eq!(s.cas_move_to_space(1).unwrap_err().code, "cas.cannotMove");
    assert_eq!(s.document_revision(), revision);
    assert_eq!(s.selected_surface(), Plane);
    assert_eq!(s.cas_rows().len(), 3);

    // Uten rader som bygger på punktet, flyttes raden.
    let mut s = session_on(Plane);
    put(&mut s, "A = (1, 2)");
    put(&mut s, "B = (3, 4)");
    s.cas_eval(1, "A = (1, 2, 3)", CasMode::Exact);
    assert_eq!(s.cas_rows()[0].offer, Some(RowOfferDto::MoveToSpace));
    s.cas_move_to_space(1).unwrap();
    assert_eq!(inputs(&s, Plane), ["B = (3, 4)"]);
    assert_eq!(s.cas_rows_of(Plane).len(), 1);
    assert_eq!(s.construction_of(Plane).objects().count(), 1);
}

/// Å skrive navnet på nytt under en rad som står på feil flate, er nektet: raden regnes som
/// definisjonen av navnet. Raden som skriver navnet på nytt, bruker navnet, så den første raden kan
/// ikke flyttes før den er borte.
#[test]
fn a_name_in_a_wrong_room_row_is_still_taken() {
    let mut s = session_on(Plane);
    put(&mut s, "A = (1, 2, 3)");
    let again = put(&mut s, "A = (1, 2)");
    assert_eq!((code(&again), again.defined_in), (Some("cas.nameTaken"), Some(1)));
    assert_eq!(s.cas_rows()[0].offer, None);
    s.cas_eval(2, "B = (1, 2)", CasMode::Exact);
    assert_eq!(s.cas_rows()[0].offer, Some(RowOfferDto::MoveToSpace));
}

/// «Mente du» prøves mot konstruksjonen, som ikke kjenner navn definert i en CAS-rad: en rad som
/// bruker et slikt navn, får ingen omskriving (bare feilen).
#[test]
fn a_rewrite_is_not_offered_for_a_row_using_a_row_local_name() {
    let mut s = session_on(Space);
    put(&mut s, "k := 2");
    let row = put(&mut s, "(k, 1)");
    assert_eq!(code(&row), Some("space.planePoint"));
    assert_eq!(row.offer, None);
}

// Codex-review, rettingsrunde 1.

/// DF1: flyttingen sjekkes i 3D før noe skrives. `A := (9, 9, 9)` finnes alt i 3D, så raden ville
/// fått `cas.alreadyDefined` der; da blir begge flater urørt og feilen svares.
#[test]
fn df1_a_move_that_fails_in_3d_changes_nothing() {
    let mut s = session_on(Space);
    put(&mut s, "A := (9, 9, 9)");
    s.set_surface(Plane);
    put(&mut s, "A := (1, 2, 3)");
    assert_eq!(s.cas_rows()[0].offer, Some(RowOfferDto::MoveToSpace));
    let revision = s.document_revision();
    let e = s.cas_move_to_space(1).unwrap_err();
    assert_eq!(e.code, "cas.alreadyDefined");
    assert_eq!(s.document_revision(), revision);
    assert_eq!(s.selected_surface(), Plane);
    assert_eq!(inputs(&s, Plane), ["A := (1, 2, 3)"]);
    assert_eq!(inputs(&s, Space), ["A := (9, 9, 9)"]);
    // Ingen rest etter forsøket: 3D har ingenting å gjøre om igjen.
    s.set_surface(Space);
    assert!(!s.redo());
    assert_eq!(code(&s.cas_rows()[0]), None);
}

/// DF2: en annen rad som bygger på raden gjør at den ikke kan flyttes, enten den viser til den
/// med `$n` eller bruker et navn den definerer.
#[test]
fn df2_a_row_other_rows_depend_on_is_not_moved() {
    for dependent in ["B := $1", "Avstand(A, C)", "2 A"] {
        let mut s = session_on(Plane);
        put(&mut s, "A := (1, 2, 3)");
        put(&mut s, "C := (4, 5)");
        s.cas_eval(3, dependent, CasMode::Exact);
        assert_eq!(s.cas_rows()[0].offer, None, "{dependent}");
        let revision = s.document_revision();
        assert_eq!(s.cas_move_to_space(1).unwrap_err().code, "cas.cannotMove", "{dependent}");
        assert_eq!(s.document_revision(), revision, "{dependent}");
        assert!(s.cas_rows_of(Space).is_empty(), "{dependent}");
    }
    // Uten rader som bruker den, flyttes raden.
    let mut s = session_on(Plane);
    put(&mut s, "A := (1, 2, 3)");
    put(&mut s, "C := (4, 5)");
    assert_eq!(s.cas_rows()[0].offer, Some(RowOfferDto::MoveToSpace));
}

/// DF3: et navn med verdi er ikke koordinaten, og en sjekk (`==`) er aldri en romlikning.
#[test]
fn df3_a_bound_name_and_a_check_are_not_space_coordinates() {
    let mut s = session_on(Plane);
    put(&mut s, "z := 2");
    let line = put(&mut s, "y = z x");
    assert_eq!(code(&line), None, "{line:?}");
    assert!(line.shown, "{line:?}");
    assert_eq!(kinds(&s), [K::Line]);
    let yes = put(&mut s, "z == 2");
    assert_eq!((code(&yes), yes.boolean), (None, Some(true)), "{yes:?}");
    let no = put(&mut s, "z == 3");
    assert_eq!((code(&no), no.boolean), (None, Some(false)), "{no:?}");
    // Uten verdi er z fortsatt koordinaten: en likning i z hører til 3D.
    assert_eq!(code(&alone(Plane, "y = z x")), Some("plane.spaceValue"));
}

/// DF4: en funksjon med tre koordinater er en romkurve i 3D; en tallfunksjon tegnes ikke.
#[test]
fn df4_a_vector_function_is_drawn_as_a_space_curve_in_3d() {
    let mut s = session_on(Space);
    let curve = put(&mut s, "r(t) := (t, t^2, 3t)");
    assert_eq!(code(&curve), None, "{curve:?}");
    assert!(curve.shown, "{curve:?}");
    assert_eq!(kinds(&s), [K::Curve3]);
    let scalar = put(&mut s, "f(x) := x^2");
    assert_eq!(code(&scalar), None);
    assert!(!scalar.shown, "{scalar:?}");
    assert_eq!(s.construction().objects().count(), 1);
}

/// DF6: et navn definert i 2D betyr noe annet (eller ingenting) i 3D, så en rad som leser det,
/// får ikke tilbudet og kan ikke flyttes. Innebygde funksjoner og konstanter teller ikke.
#[test]
fn df6_a_row_reading_a_2d_name_is_not_moved() {
    let mut s = session_on(Plane);
    put(&mut s, "k := 2");
    let row = put(&mut s, "k (1, 2, 3)");
    assert_eq!(code(&row), Some("plane.spaceVector"));
    assert_eq!(row.offer, None);
    assert_eq!(s.cas_move_to_space(2).unwrap_err().code, "cas.cannotMove");
    assert_eq!(inputs(&s, Plane), ["k := 2", "k (1, 2, 3)"]);
    assert!(s.cas_rows_of(Space).is_empty());

    let mut s = session_on(Plane);
    put(&mut s, "k := 2");
    let builtin = put(&mut s, "sin(pi) (1, 2, 3)");
    assert_eq!(builtin.offer, Some(RowOfferDto::MoveToSpace), "{builtin:?}");
}
