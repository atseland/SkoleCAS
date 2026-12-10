//! Navnet grafikken viser, står også i CAS-raden (`cas_names`): et objekt med synlig navnelapp
//! hører ikke hjemme i en rad som ikke nevner navnet. Raden svarer som en definisjon,
//! `→ A = (1, 2)`, og `defines` sier navnet. Inndataen skrives ikke om. Gjelder 2D og 3D, rader
//! skrevet i begge og raden som flyttes med «Flytt til 3D».

use SurfaceKind::{Plane, Space};
use skolecas_api::{CasMode, CasResult, CasRowDto, ResultSign, Session, SurfaceKind};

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

/// Teksten i svarlinjene, en per linje.
fn lines(row: &CasRowDto) -> Vec<String> {
    row.result.iter().map(|l| l.value.text.clone()).collect()
}

/// Navn og navnelapp for alle objektene raden eier: `(navn, synlig lapp)`.
fn owned(s: &Session, kind: SurfaceKind, row: &CasRowDto) -> Vec<(String, bool)> {
    let c = s.construction_of(kind);
    row.owns
        .iter()
        .filter_map(|id| c.objects().find(|o| o.id.0 == *id))
        .map(|o| (o.name.clone(), o.style.label_visible && o.style.visible))
        .collect()
}

/// Inndata som lager objekter med navnelapp i grafikken: radene må nevne navnene.
const PLANE_LABELLED: &[&str] = &[
    "(1, 2)",
    "(1, 2) + (3, 4)",
    "(sqrt(2), 1/3)",
    "x^2",
    "sin(x)",
    "Midtpunkt((0, 0), (2, 2))",
    "Hjørne(Mangekant((5, 5), (6, 5), (5, 6)), 1)",
    "Skjæring(x^2 - 1, y = 0)",
    "Skjæring(Sirkel((0, 0), 2), Linje((0, 0), (1, 0)))",
    "Kurve(t, t^2, t, 0, 1)",
];
const SPACE_LABELLED: &[&str] = &[
    "(1, 2, 3)",
    "Midtpunkt((0, 0, 0), (2, 2, 2))",
    "x + y + z = 3",
    "x = 3",
    "z = x^2 + y^2",
    "Kule((0, 0, 0), 2)",
    "Plan((1, 0, 0), (0, 1, 0), (0, 0, 1))",
];

/// Inndata som lager objekter uten navnelapp (linjer, vektorer, kjeglesnitt, mangekanter,
/// ulikheter): svaret er som før, og raden definerer ikke noe navn.
const PLANE_UNLABELLED: &[&str] = &[
    "x^2 + y^2 = 9",
    "y = 2x + 1",
    "Linje((0, 0), (1, 1))",
    "Sirkel((0, 0), 2)",
    "Vektor((1, 2))",
    "Mangekant((0, 0), (1, 0), (0, 1))",
    "x^2 + y^2 < 9",
    "Tangent(1, x^2)",
];
const SPACE_UNLABELLED: &[&str] = &["Vektor((1, 2, 3))", "Linje((0, 0, 0), (1, 1, 1))"];

fn check_labelled(kind: SurfaceKind, inputs: &[&str]) {
    for text in inputs {
        // Hver rad alene, og alle sammen i én økt (navn tas i bruk av radene før).
        let mut s = session_on(kind);
        let row = put(&mut s, text);
        assert!(row.error.is_none() && row.shown, "{text}: {row:?}");
        let labelled: Vec<String> =
            owned(&s, kind, &row).into_iter().filter(|(_, label)| *label).map(|(n, _)| n).collect();
        assert!(!labelled.is_empty(), "{text}: ingen navnelapp å vise");
        let shown = lines(&row).join(" | ");
        for name in &labelled {
            assert!(shown.contains(name.as_str()), "{text}: navnet {name} står ikke i «{shown}»");
        }
        assert_eq!(row.input, *text, "inndataen skrives ikke om");
        let main = s.construction_of(kind).objects().find(|o| Some(o.id.0) == row.object).unwrap();
        assert_eq!(row.defines.as_deref(), Some(main.name.as_str()), "{text}");
    }
}

#[test]
fn rows_without_a_name_show_the_name_the_plane_graphics_shows() {
    check_labelled(Plane, PLANE_LABELLED);
}

#[test]
fn rows_without_a_name_show_the_name_the_space_graphics_shows() {
    check_labelled(Space, SPACE_LABELLED);
}

#[test]
fn a_point_answers_as_a_definition_in_the_plane() {
    let mut s = session_on(Plane);
    let row = put(&mut s, "(1, 2)");
    assert_eq!(row.defines.as_deref(), Some("A"));
    assert_eq!(lines(&row), ["A = (1, 2)"]);
    assert_eq!(row.result[0].sign, ResultSign::Gives);
    assert_eq!(row.output.as_ref().unwrap().text, "A = (1, 2)");
    assert_eq!(row.result[0].value.latex, "A = (1, 2)");
    assert_eq!(row.input, "(1, 2)");
    // Navnet kan brukes i raden under.
    let next = put(&mut s, "A + (1, 1)");
    assert!(next.error.is_none(), "{next:?}");
    assert_eq!(lines(&next), ["B = (2, 3)"]);
}

#[test]
fn a_point_answers_as_a_definition_in_space() {
    let mut s = session_on(Space);
    let row = put(&mut s, "(1, 2, 3)");
    assert_eq!(row.defines.as_deref(), Some("A"));
    assert_eq!(lines(&row), ["A = (1, 2, 3)"]);
    assert_eq!(row.result[0].sign, ResultSign::Gives);
    assert_eq!(row.input, "(1, 2, 3)");
    let next = put(&mut s, "Midtpunkt(A, (3, 4, 5))");
    assert_eq!(lines(&next), ["B = (2, 3, 4)"]);
}

#[test]
fn the_exact_and_decimal_lines_keep_their_form_under_the_name() {
    let mut s = session_on(Plane);
    let row = put(&mut s, "(sin(30), 1)");
    let signs: Vec<ResultSign> = row.result.iter().map(|l| l.sign).collect();
    assert_eq!(signs, [ResultSign::Gives, ResultSign::Approx]);
    assert_eq!(row.result[0].value.text, "A = (sin(30), 1)");
    assert!(!row.result[1].value.text.contains('A'), "bare den første linjen får navnet");
}

#[test]
fn functions_planes_and_spheres_get_their_name_in_the_form_a_definition_has() {
    let mut s = session_on(Plane);
    let f = put(&mut s, "x^2");
    assert_eq!((f.defines.as_deref(), lines(&f)), (Some("f"), vec!["f(x) = x^2".to_owned()]));
    let mut s = session_on(Space);
    let plane = put(&mut s, "x + y + z = 3");
    assert_eq!(lines(&plane), ["plan1: x + y + z = 3"]);
    let sphere = put(&mut s, "Kule((0, 0, 0), 2)");
    assert_eq!(lines(&sphere), ["kule1: x^2 + y^2 + z^2 = 4"]);
    let surface = put(&mut s, "z = x^2 + y^2");
    assert_eq!(lines(&surface), ["flate1: z = x^2 + y^2"]);
}

#[test]
fn a_figure_row_with_an_angle_says_the_angle_name() {
    let mut s = session_on(Plane);
    for text in ["P := (1, 0)", "O := (0, 0)", "Q := (0, 1)"] {
        put(&mut s, text);
    }
    let row = put(&mut s, "Vinkel(P, O, Q)");
    assert!(row.shown, "{row:?}");
    assert_eq!(row.defines.as_deref(), Some("α"));
    // Vinkelen står i radianer til eleven velger grader; tegnet er som før.
    assert_eq!(lines(&row), ["α = 1.570796327"]);
    assert_eq!(row.result[0].sign, ResultSign::Approx);
}

#[test]
fn objects_without_a_label_leave_the_row_as_it_was() {
    for (kind, inputs) in [(Plane, PLANE_UNLABELLED), (Space, SPACE_UNLABELLED)] {
        for text in inputs {
            let mut s = session_on(kind);
            let row = put(&mut s, text);
            assert!(row.error.is_none() && row.shown, "{text}: {row:?}");
            assert!(
                owned(&s, kind, &row).iter().all(|(_, label)| !label),
                "{text}: har en navnelapp og hører hjemme i den andre listen"
            );
            assert_eq!(row.defines, None, "{text}");
        }
    }
}

#[test]
fn a_row_with_a_name_in_the_input_is_not_renamed() {
    let mut s = session_on(Plane);
    let row = put(&mut s, "P := (1, 2)");
    assert_eq!((row.defines.as_deref(), lines(&row)), (Some("P"), vec!["P = (1, 2)".to_owned()]));
    let row = put(&mut s, "M := Midtpunkt(P, (3, 4))");
    assert_eq!(row.defines.as_deref(), Some("M"));
    assert_eq!(lines(&row), ["(2, 3)"], "figurraden sier navnet i inndataen");
}

#[test]
fn the_other_solutions_a_row_makes_are_named_too() {
    let mut s = session_on(Plane);
    let row = put(&mut s, "Skjæring(Sirkel((0, 0), 2), Linje((0, 0), (1, 0)))");
    let labelled: Vec<_> = owned(&s, Plane, &row).into_iter().map(|(n, _)| n).collect();
    assert_eq!(labelled.len(), 2, "to punkter: {labelled:?}");
    let shown = lines(&row);
    // Svaret på raden er det første punktet; det andre kommer som egen linje.
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(shown[0].starts_with(&format!("{} = ", row.defines.as_deref().unwrap())));
    assert!(labelled.iter().all(|n| shown.iter().any(|l| l.starts_with(&format!("{n} = ")))));
}

#[test]
fn roots_answer_with_the_solutions_and_name_the_points_below() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x^2 - 1");
    let row = put(&mut s, "Nullpunkt(f)");
    assert_eq!(lines(&row), ["x = -1 ∨ x = 1", "A = (-1, 0)", "B = (1, 0)"]);
    assert_eq!(row.defines.as_deref(), Some("A"));
}

#[test]
fn a_hidden_row_names_nothing_and_a_shown_row_names_again() {
    let mut s = session_on(Plane);
    put(&mut s, "(1, 2)");
    assert!(matches!(s.cas_show(1, false), CasResult::Ok { .. }));
    let hidden = &s.cas_rows()[0];
    assert!(!hidden.shown);
    assert_eq!((hidden.defines.as_deref(), lines(hidden)), (None, vec!["(1, 2)".to_owned()]));
    assert!(matches!(s.cas_show(1, true), CasResult::Ok { .. }));
    assert_eq!(lines(&s.cas_rows()[0]), ["A = (1, 2)"]);
}

#[test]
fn the_row_moved_with_move_to_3d_shows_the_name_the_3d_graphics_shows() {
    let mut s = session_on(Plane);
    put(&mut s, "(1, 2)");
    let typed = put(&mut s, "(1, 2, 3)");
    assert!(typed.error.is_some(), "3D-punktet hører til 3D: {typed:?}");
    s.cas_move_to_space(2).unwrap();
    assert_eq!(s.selected_surface(), Space);

    let rows = s.cas_rows_of(Space);
    let moved = &rows[0];
    assert_eq!(moved.input, "(1, 2, 3)", "inndataen skrives ikke om");
    let object = s.construction_of(Space).objects().find(|o| Some(o.id.0) == moved.object).unwrap();
    assert!(object.style.label_visible);
    assert_eq!(object.name, "A");
    assert_eq!(moved.defines.as_deref(), Some("A"));
    assert_eq!(lines(moved), ["A = (1, 2, 3)"]);
    // 2D beholder sitt eget punkt A; flatene deler ingen navn.
    assert_eq!(lines(&s.cas_rows_of(Plane)[0]), ["A = (1, 2)"]);
}

#[test]
fn a_moved_function_of_space_keeps_the_name_graphics_gives_it() {
    let mut s = session_on(Plane);
    let typed = put(&mut s, "x + y + z = 3");
    assert!(typed.error.is_some(), "{typed:?}");
    s.cas_move_to_space(1).unwrap();
    let moved = &s.cas_rows_of(Space)[0];
    assert_eq!(lines(moved), ["plan1: x + y + z = 3"]);
    assert_eq!(moved.defines.as_deref(), Some("plan1"));
}
