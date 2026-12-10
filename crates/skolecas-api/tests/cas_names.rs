//! Navnet grafikken viser, står også i CAS-raden (`cas_names`): et objekt med synlig navnelapp
//! hører ikke hjemme i en rad som ikke nevner navnet. Raden svarer som en definisjon,
//! `→ A = (1, 2)`, og `defines` sier navnet. Inndataen skrives ikke om. Gjelder 2D og 3D, rader
//! skrevet i begge og raden som flyttes med «Flytt til 3D».

use SurfaceKind::{Plane, Space};
use skolecas_api::{CasMode, CasResult, CasRowDto, ResultSign, Session, SurfaceKind, ViewUpdate};
use skolecas_doc::ViewportBounds;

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

/// V1 (brukerens valg 2026-12-10): navnelappen eksisterer i CAS uansett. Objekter uten navnelapp i
/// grafikken (linjer, kjeglesnitt, vektorer) får navnet sitt i raden; likninger i kolonformen.
/// Mangekanten har ingen verdi og sidene holdes utenfor (forslag, godtatt av brukeren).
#[test]
fn objects_without_a_label_are_named_in_the_row_too() {
    for (kind, inputs) in [(Plane, PLANE_UNLABELLED), (Space, SPACE_UNLABELLED)] {
        for text in inputs {
            let mut s = session_on(kind);
            let row = put(&mut s, text);
            assert!(row.error.is_none() && row.shown, "{text}: {row:?}");
            assert_eq!(row.input, *text, "inndataen skrives ikke om");
            if text.starts_with("Mangekant") {
                assert_eq!((row.defines.as_deref(), lines(&row).len()), (None, 0), "{text}");
                continue;
            }
            let main =
                s.construction_of(kind).objects().find(|o| Some(o.id.0) == row.object).unwrap();
            assert_eq!(row.defines.as_deref(), Some(main.name.as_str()), "{text}: {row:?}");
            let first = &lines(&row)[0];
            let (name, rest) = (&main.name, first.as_str());
            assert!(
                rest.starts_with(&format!("{name}: ")) || rest.starts_with(&format!("{name} = ")),
                "{text}: «{first}»"
            );
        }
    }
}

/// V1: `Sirkel((0, 0), 2)` gir `c: x^2 + y^2 = 4`, og linjer og kjeglesnitt bruker kolonformen.
#[test]
fn circles_lines_and_conics_use_the_colon_form() {
    let mut s = session_on(Plane);
    let circle = put(&mut s, "Sirkel((0, 0), 2)");
    assert_eq!(
        (circle.defines.as_deref(), lines(&circle)),
        (Some("c"), vec!["c: x^2 + y^2 = 4".to_owned()])
    );
    let conic = put(&mut s, "x^2/9 + y^2/4 = 1");
    assert!(lines(&conic)[0].ends_with(": x^2/9 + y^2/4 = 1"), "{conic:?}");
    let line = put(&mut s, "Linje((0, 0), (1, 1))");
    assert!(lines(&line)[0].ends_with(": y = x"), "{line:?}");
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

// Rettingsrunde 1: ett funn, én test.

/// F1: punktene en CAS-kommando tegner følger visningen, så navnelinjene følger den også. Radene
/// huskes på innholdet, ikke på visningen; navnene legges på ved hver lesing.
#[test]
fn f1_the_named_points_follow_the_view_after_a_pan() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := sin(x)");
    put(&mut s, "Nullpunkt(f)");
    let before = lines(&s.cas_rows()[1]);
    let bounds = |xmin: f64| ViewportBounds { xmin, xmax: xmin + 8.0, ymin: -3.0, ymax: 3.0 };
    let generation = s.view_state().generation;
    for xmin in [-4.0, 20.0] {
        let ack = s.set_view_state(ViewUpdate {
            generation,
            graphics: Some(bounds(xmin)),
            ..Default::default()
        });
        assert!(ack.accepted);
    }
    let after = lines(&s.cas_rows()[1]);
    assert_ne!(before, after, "punktene i raden står der visningen ble flyttet fra");
    // Linjene sier det samme som punktene i grafikken.
    let c = s.construction_of(Plane);
    let point = c.objects().find(|o| o.name == "A").unwrap();
    let shown = s.cas_rows()[1].result.iter().any(|l| l.value.text.starts_with("A = "));
    assert!(shown, "{after:?} {:?}", point.value);
}

// Rettingsrunde 2.

/// F9: samme punkt, skrevet på ulike måter, gir samme navn i raden som i grafikken. Raden følger
/// teksten selv om tallene er skrevet annerledes enn grafikken lagrer dem.
#[test]
fn f9_a_point_written_in_other_ways_is_still_named() {
    for text in ["(1.0, 2)", "(1/2, 2)", "(2-1, 2)", "A := (1.0, 2)", "(0.5 + 0.5, 2)"] {
        let mut s = session_on(Plane);
        let row = put(&mut s, text);
        let main = s.construction_of(Plane).objects().find(|o| Some(o.id.0) == row.object).unwrap();
        let name = main.name.clone();
        assert_eq!(row.defines.as_deref(), Some(name.as_str()), "{text}: {row:?}");
        assert!(lines(&row)[0].starts_with(&format!("{name} = ")), "{text}: {row:?}");
    }
    // Et punkt som avhenger av et tall raden over definerer.
    let mut s = session_on(Plane);
    put(&mut s, "a := 3");
    let row = put(&mut s, "(a, 2)");
    assert!(row.defines.is_some() && lines(&row)[0].contains(" = (3, 2)"), "{row:?}");
    // ... og av en glider.
    let mut s = session_on(Plane);
    let _ = s.cas_eval(1, "(b, 2)", CasMode::Exact);
    let shown = s.cas_show_with(1, true, skolecas_api::Sliders::Create);
    assert!(matches!(shown, CasResult::Ok { .. }), "{shown:?}");
    let rows = s.cas_rows();
    let row = rows.iter().find(|r| r.input == "(b, 2)").unwrap();
    assert!(row.defines.is_some(), "{row:?}");
}

/// F2 (runde 2): en annen kommando med de samme argumentene er ikke den samme raden. Grafikken
/// avviser omskrivingen, og raden sier ikke navnet til punktet fra `Nullpunkt(f)`.
#[test]
fn f2b_another_command_with_the_same_arguments_is_not_followed() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x");
    put(&mut s, "Nullpunkt(f)");
    let CasResult::Ok { row } = s.cas_eval(2, "Ekstremalpunkt(f)", CasMode::Exact) else {
        panic!()
    };
    let c = s.construction_of(Plane);
    let still = c.objects().any(|o| o.name == "A" && Some(o.id.0) == row.object);
    assert!(
        row.defines.is_none() || !still,
        "raden sier navnet til punktet fra den gamle raden: {row:?}"
    );
    assert!(lines(&row).iter().all(|l| !l.starts_with("A = ")), "{row:?}");
}

/// F8 (runde 2): et punkt uten eksakt verdi fra motoren står med ≈, ikke avledet fra teksten.
#[test]
fn f8b_a_decimal_root_is_marked_approximate() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := 0.3x - 1");
    let row = put(&mut s, "Nullpunkt(f)");
    let point = row.result.iter().find(|l| l.value.text.starts_with("A = ")).expect("A");
    assert_eq!(point.sign, ResultSign::Approx, "{row:?}");
}

/// F1 (runde 2): hovedpunktet i `Skjæring(f, l)` følger visningen likt med de andre punktene.
#[test]
fn f1b_the_main_point_of_an_intersection_follows_the_view() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := sin(x)");
    put(&mut s, "l: y = 0");
    put(&mut s, "Skjæring(f, l)");
    let generation = s.view_state().generation;
    let bounds = ViewportBounds { xmin: 20.0, xmax: 28.0, ymin: -3.0, ymax: 3.0 };
    let update = ViewUpdate { generation, graphics: Some(bounds), ..Default::default() };
    assert!(s.set_view_state(update).accepted);
    let row = s.cas_rows().into_iter().last().unwrap();
    let xs: Vec<f64> = lines(&row)
        .iter()
        .filter_map(|l| l.split_once("= (")?.1.split(',').next()?.trim().parse().ok())
        .collect();
    assert!(!xs.is_empty(), "{row:?}");
    assert!(xs.iter().all(|x| *x > 19.0), "gamle koordinater i raden: {:?}", lines(&row));
}

/// F2: en omskriving grafikken avviser (`g(x) := a x^2` uten glider) lar det gamle objektet stå.
/// Raden sier ikke navnet til det; `defines` kommer fra inndataen.
#[test]
fn f2_a_rejected_rewrite_gets_no_name_from_the_old_object() {
    let mut s = session_on(Plane);
    put(&mut s, "x^2");
    let CasResult::Ok { row } = s.cas_eval(1, "g(x) := a x^2", CasMode::Exact) else { panic!() };
    assert_eq!(row.defines.as_deref(), Some("g"));
    assert_eq!(lines(&row), ["g(x) = a*x^2"]);
    assert!(!lines(&row).iter().any(|l| l.starts_with("f(x)")), "{row:?}");
}

/// F3: `$2` viser til svaret `x = 0` på raden over; det er ikke et punkt. Navnet står på en egen
/// linje i raden som tegner punktet, ikke foran `x = 0`.
#[test]
fn f3_a_row_reference_is_classified_by_what_it_computes() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x");
    let roots = put(&mut s, "Nullpunkt(f)");
    assert_eq!(lines(&roots)[0], "x = 0");
    assert_eq!(lines(&roots).len(), 2);
    assert!(lines(&roots)[1].starts_with("A = "), "{roots:?}");
    assert_eq!(roots.defines.as_deref(), Some("A"));
    // Raden som viser til svaret, regner `x = 0` og tegner ikke punktet en gang til.
    let reference = put(&mut s, "$2");
    assert_eq!(lines(&reference), ["x = 0"], "{reference:?}");
    assert_eq!(reference.defines, None);
}

/// F4: en rad uten navn i inndataen sier det første synlige navnet, også når hovedobjektet
/// (mangekanten) ikke har noen navnelapp.
#[test]
fn f4_defines_is_the_first_visible_name_of_the_row() {
    let mut s = session_on(Plane);
    put(&mut s, "A := (0, 0)");
    put(&mut s, "B := (4, 0)");
    let row = put(&mut s, "RegulærMangekant(A, B, 5)");
    let names: Vec<String> =
        owned(&s, Plane, &row).into_iter().filter(|(_, label)| *label).map(|(n, _)| n).collect();
    assert!(!names.is_empty());
    let first = lines(&row)[0].split(" = ").next().unwrap().to_owned();
    assert_eq!(row.defines.as_deref(), Some(first.as_str()), "{row:?}");
    assert!(names.contains(&first), "{names:?}");
}

/// F5: skrives `Nullpunkt(f)` to ganger, viser hver rad bare punktene den selv tegner.
#[test]
fn f5_two_rows_with_the_same_call_do_not_show_each_others_points() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x^2 - 1");
    put(&mut s, "Nullpunkt(f)");
    put(&mut s, "Nullpunkt(f)");
    let named = |row: &CasRowDto| -> Vec<String> {
        lines(row).into_iter().filter(|l| l.contains(" = (")).collect()
    };
    // Bare én av radene tegner punktene om gangen; den andre sier ingenting om dem.
    let rows = s.cas_rows();
    assert_eq!((named(&rows[1]).len(), named(&rows[2]).len()), (2, 0), "{rows:?}");
    assert!(matches!(s.cas_show(2, false), CasResult::Ok { .. }));
    assert!(matches!(s.cas_show(3, true), CasResult::Ok { .. }));
    let rows = s.cas_rows();
    assert_eq!((named(&rows[1]).len(), named(&rows[2]).len()), (0, 2), "{rows:?}");
    assert_eq!((rows[1].defines.as_deref(), rows[2].defines.as_deref()), (None, Some("A")));
}

/// F6: punkter uten verdi (f endret til `x^2 + 1`) kommer ikke med i raden.
#[test]
fn f6_undefined_points_are_left_out() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x^2 - 1");
    put(&mut s, "Nullpunkt(f)");
    let CasResult::Ok { .. } = s.cas_eval(1, "f(x) := x^2 + 1", CasMode::Exact) else { panic!() };
    let row = &s.cas_rows()[1];
    assert!(row.result.iter().all(|l| !l.value.text.contains("A =")), "{row:?}");
    assert!(row.result.iter().all(|l| !l.value.text.contains("B =")), "{row:?}");
    assert_eq!(row.defines, None);
}

/// F7: svar som er likninger står som en definisjon av likningen, `navn: likning`, på begge flater.
#[test]
fn f7_equation_answers_use_the_colon_form() {
    let mut s = session_on(Space);
    assert_eq!(lines(&put(&mut s, "x = 3")), ["plan1: x = 3"]);
    assert_eq!(lines(&put(&mut s, "Kule((0, 0, 0), 2)")), ["kule1: x^2 + y^2 + z^2 = 4"]);
    // Også i 2D (V1): kjeglesnitt og linjer har navnet i raden selv om navnelappen er skjult.
    let mut s = session_on(Plane);
    assert_eq!(lines(&put(&mut s, "x^2 + y^2 = 4")), ["c: x^2 + y^2 = 4"]);
}

/// V2 og F8: punktene står eksakt når motoren løser likningene eksakt (uttrykk fra løseren, aldri
/// tolket visningstekst), med ≈-linjen under når den er en annen; ellers bare ≈.
fn points(row: &CasRowDto) -> Vec<(ResultSign, String)> {
    row.result
        .iter()
        .filter(|l| l.value.text.contains(" = (") && !l.value.text.starts_with('{'))
        .map(|l| (l.sign, l.value.text.clone()))
        .collect()
}

#[test]
fn v2_roots_are_exact_when_the_engine_is() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x^2 - 1");
    let row = put(&mut s, "Nullpunkt(f)");
    assert_eq!(
        points(&row),
        [
            (ResultSign::Gives, "A = (-1, 0)".to_owned()),
            (ResultSign::Gives, "B = (1, 0)".to_owned())
        ]
    );
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x^2 - 2");
    let row = put(&mut s, "Nullpunkt(f)");
    let got = points(&row);
    assert_eq!(got[0], (ResultSign::Gives, "A = (-sqrt(2), 0)".to_owned()), "{row:?}");
    assert_eq!(got[1].0, ResultSign::Approx, "{row:?}");
    assert_eq!(got.len(), 4, "{row:?}");
}

#[test]
fn v2_decimals_never_give_a_rounded_value_with_equals() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := 0.3x - 1");
    let row = put(&mut s, "Nullpunkt(f)");
    for (sign, text) in points(&row) {
        assert!(sign == ResultSign::Approx || text == "A = (10/3, 0)", "{text}: {row:?}");
    }
    assert!(!points(&row).is_empty(), "{row:?}");
}

#[test]
fn v2_extrema_are_exact() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x^3 - 3x");
    let row = put(&mut s, "Ekstremalpunkt(f)");
    assert_eq!(
        points(&row),
        [
            (ResultSign::Gives, "A = (-1, 2)".to_owned()),
            (ResultSign::Gives, "B = (1, -2)".to_owned())
        ]
    );
}

#[test]
fn v2_two_functions_intersect_exactly() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x^2");
    put(&mut s, "g(x) := x + 2");
    let row = put(&mut s, "Skjæring(f, g)");
    assert_eq!(
        lines(&row),
        ["A = (-1, 1)", "B = (2, 4)"],
        "kallet selv er ikke svaret, punktene er det: {row:?}"
    );
    assert!(row.result.iter().all(|l| l.sign == ResultSign::Gives), "{row:?}");
    assert_eq!(row.defines.as_deref(), Some("A"));
    assert_eq!(row.output.as_ref().unwrap().text, "A = (-1, 1)");
}

#[test]
fn v2_circle_and_line_give_sqrt_forms() {
    // Skrevet som likninger.
    let mut s = session_on(Plane);
    put(&mut s, "c: x^2 + y^2 = 4");
    put(&mut s, "l: y = x");
    let row = put(&mut s, "Skjæring(c, l)");
    let got = points(&row);
    assert_eq!(got[0], (ResultSign::Gives, "A = (-sqrt(2), -sqrt(2))".to_owned()), "{row:?}");
    assert!(got.iter().any(|(_, t)| t == "B = (sqrt(2), sqrt(2))"), "{row:?}");
    assert!(got.iter().any(|(s, _)| *s == ResultSign::Approx), "≈-linjene beholdes: {row:?}");
    // Laget med Sirkel og Linje.
    let mut s = session_on(Plane);
    let circle = put(&mut s, "Sirkel((0, 0), 2)");
    let line = put(&mut s, "Linje((0, 0), (1, 1))");
    let (c, l) = (circle.defines.unwrap(), line.defines.unwrap());
    let row = put(&mut s, &format!("Skjæring({c}, {l})"));
    let got = points(&row);
    assert!(got.iter().any(|(s, t)| *s == ResultSign::Gives && t.contains("sqrt(2)")), "{row:?}");
}

#[test]
fn v2_periodic_intersections_fall_back_to_approximate_points() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := sin(x)");
    put(&mut s, "l: y = 0.5");
    let row = put(&mut s, "Skjæring(f, l)");
    let got = points(&row);
    assert!(!got.is_empty(), "{row:?}");
    assert!(got.iter().all(|(sign, _)| *sign == ResultSign::Approx), "{row:?}");
}

// --- Rettingsrunde 1 for V1/V2 (F1-F8) ---

/// Rad `text` med en gitt regnemåte (Ctrl/Cmd+Enter er `Numeric`).
fn put_mode(s: &mut Session, text: &str, mode: CasMode) -> CasRowDto {
    let n = s.cas_rows().len() + 1;
    match s.cas_eval(n, text, mode) {
        CasResult::Ok { row } => *row,
        CasResult::Error { error, .. } => panic!("{text}: {error:?}"),
    }
}

/// Punktlinjene som står med `=`.
fn exact_points(row: &CasRowDto) -> Vec<String> {
    points(row).into_iter().filter(|(s, _)| *s == ResultSign::Gives).map(|(_, t)| t).collect()
}

/// F1: et punkt som får navnet i inndataen (`P := Skjæring(c, l, 1)`) får også eksakte koordinater.
#[test]
fn r1_f1_a_point_named_in_the_input_gets_exact_coordinates() {
    let mut s = session_on(Plane);
    put(&mut s, "c: x^2 + y^2 = 4");
    put(&mut s, "l: y = x");
    let row = put(&mut s, "P := Skjæring(c, l, 1)");
    assert_eq!(row.defines.as_deref(), Some("P"));
    let exact = exact_points(&row);
    assert_eq!(exact.len(), 1, "{row:?}");
    assert!(exact[0].starts_with("P = (") && exact[0].contains("sqrt(2)"), "{row:?}");
    assert!(row.output.as_ref().unwrap().text.contains("sqrt(2)"), "{row:?}");
}

/// F2: to punkter langt fra origo som ligger tett (relativt) kobles til hver sin løsning.
#[test]
fn r1_f2_close_points_far_from_the_origin_get_one_solution_each() {
    let mut s = session_on(Plane);
    let circle = put(&mut s, "Sirkel((10000000, 0), 2)").defines.unwrap();
    let line = put(&mut s, "Linje((0, 1), (1, 1))").defines.unwrap();
    let row = put(&mut s, &format!("Skjæring({circle}, {line})"));
    let exact = exact_points(&row);
    assert_eq!(exact.len(), 2, "{row:?}");
    let value = |t: &String| t.split_once(" = ").unwrap().1.to_owned();
    assert_ne!(value(&exact[0]), value(&exact[1]), "begge punktene fikk samme løsning: {row:?}");
    assert!(exact.iter().all(|t| t.contains("sqrt(3)")), "{row:?}");
}

/// F3: likningene bygges av punktdefinisjonene, ikke flyttallene.
#[test]
fn r1_f3_lines_through_named_points_use_the_definitions() {
    let mut s = session_on(Plane);
    put(&mut s, "A := (0, 0)");
    put(&mut s, "B := (1/3, 1)");
    let line = put(&mut s, "Linje(A, B)").defines.unwrap();
    put(&mut s, "h: y = 1/2");
    let row = put(&mut s, &format!("Skjæring({line}, h)"));
    let exact = exact_points(&row);
    assert_eq!(exact.len(), 1, "{row:?}");
    assert!(exact[0].ends_with("= (1/6, 1/2)"), "{row:?}");
}

#[test]
fn r1_f3_a_tiny_offset_is_never_rounded_away_behind_an_equals_sign() {
    let mut s = session_on(Plane);
    put(&mut s, "A := (1 + 1/10000000000000, 0)");
    put(&mut s, "B := (1 + 1/10000000000000, 1)");
    let line = put(&mut s, "Linje(A, B)").defines.unwrap();
    put(&mut s, "h: y = 2");
    let row = put(&mut s, &format!("Skjæring({line}, h)"));
    for (sign, text) in points(&row) {
        assert!(
            sign == ResultSign::Approx || text.contains("10000000000001/10000000000000"),
            "{text}: {row:?}"
        );
    }
}

/// F4: i gradmodus er skrevne likninger i grader, så `y = sin(x)` mot `x = 30` er (30, 1/2).
#[test]
fn r1_f4_written_equations_are_read_in_degrees_in_degree_mode() {
    let mut s = session_on(Plane);
    let mut settings = s.settings();
    settings.angle_unit = skolecas_doc::AngleUnit::Degrees;
    s.set_settings(settings);
    put(&mut s, "g: y = sin(x)");
    put(&mut s, "v: x = 30");
    let row = put(&mut s, "Skjæring(g, v)");
    assert_eq!(exact_points(&row), ["A = (30, 1/2)"], "{row:?}");
}

/// F5: er løsningene blandet, vurderes hver for seg.
#[test]
fn r1_f5_a_mixed_solution_set_keeps_the_exact_ones() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := x*(x^5 - x - 1)");
    let row = put(&mut s, "Nullpunkt(f)");
    assert!(exact_points(&row).contains(&"A = (0, 0)".to_owned()), "{row:?}");
    assert!(
        points(&row).iter().any(|(s, t)| *s == ResultSign::Approx && t.starts_with("B = (1.16")),
        "{row:?}"
    );
}

/// F6: oppslaget for visningen har et kort budsjett; svaret blir ≈ og husket.
#[test]
fn r1_f6_a_slow_exact_lookup_gives_up_quickly() {
    let mut s = session_on(Plane);
    put(&mut s, "f(x) := (x+1)^10 - (x-2)^10 + x");
    put(&mut s, "c: x^2 + y^2 = 4");
    let started = std::time::Instant::now();
    let row = put(&mut s, "Skjæring(f, c)");
    assert!(started.elapsed() < std::time::Duration::from_millis(2500), "{:?}", started.elapsed());
    assert!(!points(&row).is_empty() && exact_points(&row).is_empty(), "{row:?}");
    let again = std::time::Instant::now();
    s.cas_rows();
    assert!(again.elapsed() < std::time::Duration::from_millis(250), "{:?}", again.elapsed());
}

/// F7: en rad regnet numerisk (Ctrl/Cmd+Enter) viser desimaler, ikke `±sqrt(2)`.
#[test]
fn r1_f7_a_numeric_row_shows_no_exact_points() {
    let mut s = session_on(Plane);
    put(&mut s, "c: x^2 + y^2 = 4");
    put(&mut s, "l: y = x");
    let row = put_mode(&mut s, "Skjæring(c, l)", CasMode::Numeric);
    assert!(!points(&row).is_empty(), "{row:?}");
    assert!(row.result.iter().all(|l| !l.value.text.contains("sqrt")), "{row:?}");
}

/// Runde 2, F2: to ulike eksakte løsninger som har samme f64-koordinater kan ikke skilles; da står
/// ≈. En ekte dobbeltrot (samme eksakte verdi) er ett punkt og får `=`.
#[test]
fn r2_f2_solutions_that_are_equal_in_f64_are_approximate_but_a_double_root_is_exact() {
    let mut s = session_on(Plane);
    let circle = put(&mut s, "Sirkel((100000000000000, 0), 1/1000)").defines.unwrap();
    let line = put(&mut s, "Linje((0, 0), (1, 0))").defines.unwrap();
    let row = put(&mut s, &format!("Skjæring({circle}, {line})"));
    assert!(!points(&row).is_empty(), "{row:?}");
    assert!(exact_points(&row).is_empty(), "{row:?}");
    // Tangenten rører sirkelen i ett punkt; grafikken har to punkter der, og begge er eksakte.
    let mut s = session_on(Plane);
    let circle = put(&mut s, "Sirkel((0, 1), 1)").defines.unwrap();
    let line = put(&mut s, "Linje((0, 0), (1, 0))").defines.unwrap();
    let row = put(&mut s, &format!("Skjæring({circle}, {line})"));
    assert_eq!(exact_points(&row), ["A = (0, 0)", "B = (0, 0)"], "{row:?}");
}

/// Runde 2, F11: punktene i en konstruert kurve leses i grader i gradmodus, som skrevne likninger.
#[test]
fn r2_f11_points_of_a_constructed_curve_are_read_in_degrees_in_degree_mode() {
    let mut s = session_on(Plane);
    let mut settings = s.settings();
    settings.angle_unit = skolecas_doc::AngleUnit::Degrees;
    s.set_settings(settings);
    put(&mut s, "A := (100000000 + 30°, 0)");
    put(&mut s, "B := (100000000 + 30°, 1)");
    let line = put(&mut s, "Linje(A, B)").defines.unwrap();
    put(&mut s, "h: y = 2");
    let row = put(&mut s, &format!("Skjæring({line}, h)"));
    for (sign, text) in points(&row) {
        assert!(
            sign == ResultSign::Approx || text.ends_with("= (100000030, 2)"),
            "{text}: {row:?}"
        );
    }
    assert_eq!(exact_points(&row).len(), 1, "{row:?}");
}

/// F8: ulikheter og likninger får navnet på svarlinjen som finnes, ikke en ekstra linje.
#[test]
fn r1_f8_inequalities_and_equations_are_named_on_the_existing_line() {
    for text in ["x^2 + y^2 < 9", "x^4 + y^4 = 4"] {
        let mut s = session_on(Plane);
        let row = put(&mut s, text);
        let name = row.defines.clone().unwrap();
        assert_eq!(lines(&row), [format!("{name}: {text}")], "{row:?}");
    }
}
