//! Verktøy i grafikken i CAS-delappen: én handling gir én CAS-rad, og raden eier objektet.

use skolecas_api::{CasMode, CasResult, CasRowDto, Session, ToolClick, ToolStatus};

fn click(s: &mut Session, app: &str, tool: &str, x: f64, y: f64) -> ToolStatus {
    let click = ToolClick {
        app: app.into(),
        tool: tool.into(),
        view: "graphics".into(),
        x,
        y,
        units_per_px: 0.02,
        object: None,
        x_range: None,
    };
    s.tool_click(&click).status
}

fn cas(s: &mut Session, tool: &str, at: &[(f64, f64)]) {
    let mut last = ToolStatus::Ignored;
    for &(x, y) in at {
        last = click(s, "cas", tool, x, y);
    }
    assert_eq!(last, ToolStatus::Created, "{tool}");
}

fn names(s: &Session) -> Vec<String> {
    s.construction().objects().map(|o| o.name.clone()).collect()
}

fn inputs(s: &Session) -> Vec<String> {
    s.cas_rows().into_iter().map(|r| r.input).collect()
}

fn new_points(r: &CasRowDto) -> Option<String> {
    r.new_points.as_ref().map(|m| m.message.clone())
}

fn id(s: &Session, name: &str) -> u64 {
    s.construction().objects().find(|o| o.name == name).expect(name).id.0
}

fn circle(s: &mut Session) {
    cas(s, "circle", &[(0.0, 0.0), (4.0, 0.0)]);
}

#[test]
fn the_point_tool_gives_a_row_with_rounded_coordinates() {
    let mut s = Session::new();
    cas(&mut s, "point", &[(1.23456, -0.0004)]);
    assert_eq!(inputs(&s), ["A := (1.23, 0)"]);
    let row = &s.cas_rows()[0];
    assert!(row.shown && row.error.is_none(), "{row:?}");
    assert_eq!(new_points(row), None);
    assert!(!row.figure, "{row:?}");
}

#[test]
fn the_circle_tool_gives_one_row_and_names_its_new_points_under_it() {
    let mut s = Session::new();
    circle(&mut s);
    assert_eq!(inputs(&s), ["c := Sirkel(A, B)"]);
    let row = &s.cas_rows()[0];
    assert!(row.shown && row.error.is_none(), "{row:?}");
    assert_eq!(row.output.as_ref().map(|o| o.text.as_str()), Some("x^2 + y^2 = 16"));
    assert_eq!(new_points(row).as_deref(), Some("Nye punkter: A = (0, 0), B = (4, 0)"));
    assert_eq!(names(&s), ["A", "B", "c"]);
    assert!(row.figure, "{row:?}");
}

#[test]
fn the_polygon_tool_gives_one_row_that_owns_the_sides() {
    // R5 (0R, orkestratorens valg): mangekanten lager sidene, skrevet som med verktøyet, og
    // raden eier dem.
    let mut s = Session::new();
    cas(&mut s, "polygon", &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (0.0, 0.0)]);
    let rows = s.cas_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].input, "trekant1 := Mangekant(A, B, C)");
    assert_eq!(names(&s).len(), 7, "{:?}", names(&s));
    assert_eq!(
        new_points(&rows[0]).as_deref(),
        Some("Nye punkter: A = (0, 0), B = (4, 0), C = (1, 3)")
    );
    assert!(s.cas_delete(1));
    assert!(names(&s).is_empty(), "{:?}", names(&s));
}

#[test]
fn a_typed_polygon_makes_its_sides_and_a_regular_polygon_its_corners() {
    let mut s = Session::new();
    for (i, text) in
        ["A := (0, 0)", "B := (4, 0)", "C := (1, 3)", "Mangekant(A, B, C)"].into_iter().enumerate()
    {
        assert!(matches!(s.cas_eval(i + 1, text, CasMode::Exact), CasResult::Ok { .. }), "{text}");
    }
    assert_eq!(names(&s).len(), 7, "{:?}", names(&s));
    assert_eq!(s.cas_rows().len(), 4);
    let regular = s.cas_eval(5, "RegulærMangekant(A, B, 5)", CasMode::Exact);
    assert!(matches!(regular, CasResult::Ok { .. }), "{regular:?}");
    // Mangekanten og tre nye hjørner, som verktøyet.
    assert_eq!(names(&s).len(), 11, "{:?}", names(&s));
    assert_eq!(s.cas_rows().len(), 5);
    assert!(s.cas_delete(5) && s.cas_delete(4));
    assert_eq!(names(&s), ["A", "B", "C"]);
}

#[test]
fn a_point_is_named_under_the_first_row_that_uses_it() {
    let mut s = Session::new();
    circle(&mut s);
    // Sentrum i (4, 0) er punktet B fra før.
    cas(&mut s, "circle", &[(4.0, 0.0), (8.0, 0.0)]);
    let rows = s.cas_rows();
    assert_eq!(rows[1].input, "d := Sirkel(B, C)");
    assert_eq!(new_points(&rows[1]).as_deref(), Some("Nye punkter: C = (8, 0)"));
}

fn point_at(s: &Session, name: &str) -> Option<(f64, f64)> {
    let object = s.construction().objects().find(|o| o.name == name)?;
    object.value.as_point().map(|p| (p.x, p.y))
}

#[test]
fn a_new_object_that_takes_a_deleted_objects_name_is_not_the_rows() {
    // A3: raden peker på objektet med id, ikke navn.
    let mut s = Session::new();
    cas(&mut s, "point", &[(1.0, 1.0)]);
    assert!(s.delete_object(id(&s, "A")));
    assert_eq!(click(&mut s, "geometry", "point", 5.0, 5.0), ToolStatus::Created);
    assert_eq!(point_at(&s, "A"), Some((5.0, 5.0)));
    assert!(!s.cas_rows()[0].shown);
    // En ny rad regner ut og oppdaterer radene; det nye punktet flyttes ikke.
    assert!(matches!(s.cas_eval(2, "1 + 1", CasMode::Exact), CasResult::Ok { .. }));
    assert_eq!(point_at(&s, "A"), Some((5.0, 5.0)));
    // Å slette raden sletter ikke det nye punktet.
    assert!(s.cas_delete(1));
    assert_eq!(point_at(&s, "A"), Some((5.0, 5.0)));
}

#[test]
fn a_renamed_object_stays_the_rows_and_the_row_takes_the_new_name() {
    // A3: raden følger objektet når det får nytt navn.
    let mut s = Session::new();
    cas(&mut s, "point", &[(1.0, 1.0)]);
    let patch = skolecas_api::ObjectPatch { name: Some("P".into()), ..Default::default() };
    assert!(matches!(
        s.update_objects(&[id(&s, "A")], &patch),
        skolecas_api::InputResult::Ok { .. }
    ));
    assert!(s.cas_rows()[0].shown);
    assert_eq!(inputs(&s), ["P := (1, 1)"]);
    assert!(matches!(s.cas_eval(2, "1 + 1", CasMode::Exact), CasResult::Ok { .. }));
    assert_eq!(point_at(&s, "P"), Some((1.0, 1.0)));
    let document = s.to_document().unwrap();
    assert_eq!(document.tasks[0].plane.cas_rows[0].graphics.as_deref(), Some("P"));
    assert!(s.cas_delete(1));
    assert!(names(&s).is_empty(), "{:?}", names(&s));
}

#[test]
fn the_whole_action_is_one_undo_step() {
    let mut s = Session::new();
    circle(&mut s);
    assert!(s.undo());
    assert!(names(&s).is_empty() && inputs(&s).is_empty());
    assert!(s.redo());
    assert_eq!(inputs(&s), ["c := Sirkel(A, B)"]);
}

#[test]
fn deleting_the_row_removes_the_object_and_its_new_points() {
    let mut s = Session::new();
    circle(&mut s);
    assert!(s.cas_delete(1));
    assert!(names(&s).is_empty(), "{:?}", names(&s));
    assert!(s.undo());
    assert_eq!(names(&s), ["A", "B", "c"]);
}

#[test]
fn deleting_a_row_keeps_points_other_rows_use() {
    let mut s = Session::new();
    circle(&mut s);
    cas(&mut s, "circle", &[(4.0, 0.0), (8.0, 0.0)]);
    assert!(s.cas_delete(1));
    assert_eq!(names(&s), ["B", "C", "d"]);
    // B står nå under raden som bruker det.
    let row = &s.cas_rows()[0];
    assert_eq!(new_points(row).as_deref(), Some("Nye punkter: B = (4, 0), C = (8, 0)"));
}

#[test]
fn deleting_a_row_keeps_points_a_calculation_row_uses() {
    // Codex-review 2026-12-08: en regnerad som ikke vises i grafikken, mistet punktene sine.
    let mut s = Session::new();
    circle(&mut s);
    assert!(matches!(s.cas_eval(2, "Avstand(A, B)", CasMode::Exact), CasResult::Ok { .. }));
    assert!(s.cas_delete(1));
    assert_eq!(names(&s), ["A", "B"]);
    let row = &s.cas_rows()[0];
    assert!(row.error.is_none(), "{row:?}");
}

fn type_rows(s: &mut Session, texts: &[&str]) {
    for text in texts {
        let line = s.cas_rows().len() + 1;
        let result = s.cas_eval(line, text, CasMode::Exact);
        assert!(matches!(result, CasResult::Ok { .. }), "{text}: {result:?}");
    }
}

#[test]
fn deleting_a_point_row_deletes_what_builds_on_it_with_its_rows() {
    // C5 (orkestratorens valg 2026-12-09): som i Utforsk går s med A, og raden til s går også.
    let mut s = Session::new();
    type_rows(&mut s, &["A = (0, 0)", "B = (2, 0)", "s = Linjestykke(A, B)", "Avstand(A, B)"]);
    assert_eq!(names(&s), ["A", "B", "s"]);
    let before = inputs(&s);
    let report = s.cas_delete_reporting(1).unwrap();
    assert_eq!(
        (report.name.as_str(), report.dependents.as_slice()),
        ("A", ["s".to_owned()].as_slice())
    );
    assert_eq!(names(&s), ["B"]);
    // En regnerad som bare nevner A, eier ingenting og blir stående.
    assert_eq!(inputs(&s), [before[1].as_str(), "Avstand(A, B)"]);
    // Ett angresteg gir alt tilbake.
    assert!(s.undo());
    assert_eq!(names(&s), ["A", "B", "s"]);
    assert_eq!(inputs(&s), before);
}

#[test]
fn deleting_a_row_reports_nothing_for_what_it_owns() {
    let mut s = Session::new();
    cas(&mut s, "polygon", &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (0.0, 0.0)]);
    let report = s.cas_delete_reporting(1).unwrap();
    assert!(report.dependents.is_empty(), "{report:?}");
    assert!(names(&s).is_empty(), "{:?}", names(&s));
    // En rad uten objekt slettes uten at noe annet går.
    type_rows(&mut s, &["1 + 1"]);
    let report = s.cas_delete_reporting(1).unwrap();
    assert!(report.dependents.is_empty() && s.cas_rows().is_empty(), "{report:?}");
    assert!(s.cas_delete_reporting(1).is_none());
}

#[test]
fn a_row_deleted_with_a_point_takes_its_new_points_along() {
    let mut s = Session::new();
    type_rows(&mut s, &["P = (0, 0)"]);
    // Sirkelen har sentrum i P og et nytt punkt på periferien.
    cas(&mut s, "circle", &[(0.0, 0.0), (4.0, 0.0)]);
    assert_eq!(s.cas_rows().len(), 2, "{:?}", inputs(&s));
    assert_eq!(names(&s).len(), 3, "{:?}", names(&s));
    let report = s.cas_delete_reporting(1).unwrap();
    assert_eq!(report.dependents.len(), 1, "{report:?}");
    assert!(names(&s).is_empty(), "{:?}", names(&s));
    assert!(s.cas_rows().is_empty());
}

#[test]
fn a_tool_skips_names_rows_already_define() {
    // Codex-review 2026-12-08: punktverktøyet ga et nytt punkt navnet til en uvist CAS-rad.
    let mut s = Session::new();
    assert!(matches!(s.cas_eval(1, "A = (1, 2)", CasMode::Exact), CasResult::Ok { .. }));
    assert!(matches!(s.cas_eval(2, "a := 3", CasMode::Exact), CasResult::Ok { .. }));
    cas(&mut s, "point", &[(5.0, 5.0)]);
    assert_eq!(inputs(&s)[2], "B := (5, 5)");
}

#[test]
fn editing_the_row_changes_the_object() {
    let mut s = Session::new();
    circle(&mut s);
    let edited = s.cas_eval(1, "c = Sirkel(B, A)", CasMode::Exact);
    assert!(matches!(edited, CasResult::Ok { .. }), "{edited:?}");
    let c = s.construction().objects().find(|o| o.name == "c").unwrap();
    let text = s.construction().definition_expr(c.id).map(|e| skolecas_expr::to_text(&e));
    assert_eq!(text.unwrap(), "c = Sirkel(B, A)");
}

#[test]
fn editing_a_point_row_moves_the_point() {
    let mut s = Session::new();
    cas(&mut s, "point", &[(1.0, 1.0)]);
    assert!(matches!(s.cas_eval(1, "A = (2, 5)", CasMode::Exact), CasResult::Ok { .. }));
    let a = s.construction().objects().find(|o| o.name == "A").unwrap();
    assert_eq!(a.value.as_point().map(|p| (p.x, p.y)), Some((2.0, 5.0)));
}

#[test]
fn dragging_a_free_point_updates_the_text() {
    let mut s = Session::new();
    cas(&mut s, "point", &[(1.0, 1.0)]);
    let a = id(&s, "A");
    assert!(s.move_point(a, 2.5, -1.0, 0.02, Some(1)));
    assert_eq!(inputs(&s), ["A := (2.5, -1)"]);
    // En annen rad regnes ut; punktet blir der det ble dratt.
    s.cas_eval(2, "1 + 1", CasMode::Exact);
    let moved = s.construction().objects().find(|o| o.name == "A").unwrap();
    assert_eq!(moved.value.as_point().map(|p| (p.x, p.y)), Some((2.5, -1.0)));
    // Den nye punktlinjen følger også et punkt uten egen rad.
    let mut t = Session::new();
    circle(&mut t);
    assert!(t.move_point(id(&t, "B"), 3.0, 0.0, 0.02, Some(1)));
    assert_eq!(
        new_points(&t.cas_rows()[0]).as_deref(),
        Some("Nye punkter: A = (0, 0), B = (3, 0)")
    );
}

#[test]
fn dragging_a_slider_updates_the_text_and_the_rows_after() {
    let mut s = Session::new();
    s.cas_eval(1, "a := 2", CasMode::Exact);
    assert!(matches!(s.cas_show(1, true), CasResult::Ok { .. }));
    s.cas_eval(2, "a^2", CasMode::Exact);
    assert_eq!(answer(&s.cas_rows()[1]).as_deref(), Some("4"));
    assert!(s.set_slider(id(&s, "a"), 3.0, Some(1)));
    assert_eq!(inputs(&s), ["a := 3", "a^2"]);
    assert_eq!(answer(&s.cas_rows()[1]).as_deref(), Some("9"));
}

#[test]
fn the_geometry_app_makes_no_rows() {
    let mut s = Session::new();
    for (x, y) in [(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (0.0, 0.0)] {
        click(&mut s, "geometry", "polygon", x, y);
    }
    assert!(inputs(&s).is_empty());
    assert_eq!(names(&s).len(), 7, "mangekanten med sider, som før");
}

#[test]
fn tool_rows_survive_saving_and_opening() {
    let mut s = Session::new();
    circle(&mut s);
    cas(&mut s, "point", &[(2.0, 2.0)]);
    let dir = std::env::temp_dir().join(format!("skolecas-test-{}-tool-rows", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rader.skcas");
    skolecas_doc::save(&s.to_document().unwrap(), &path).unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&skolecas_doc::load(&path).unwrap()).unwrap();
    assert_eq!(inputs(&loaded), ["c := Sirkel(A, B)", "C := (2, 2)"]);
    assert_eq!(names(&loaded), names(&s));
    assert!(loaded.cas_rows().iter().all(|r| r.shown));
    assert!(loaded.cas_delete(1));
    assert_eq!(names(&loaded), ["C"]);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn deleting_a_typed_row_takes_unlisted_points_from_another_tab_and_one_undo_restores_all() {
    // Punkter laget i Geometri står under raden som «Nye punkter» og går med raden.
    let mut s = Session::new();
    for (x, y) in [(0.0, 0.0), (4.0, 0.0)] {
        assert_eq!(click(&mut s, "geometry", "point", x, y), ToolStatus::Created);
    }
    assert!(matches!(s.cas_eval(1, "c = Sirkel(A, B)", CasMode::Exact), CasResult::Ok { .. }));
    assert!(matches!(s.cas_show(1, true), CasResult::Ok { .. }));
    assert_eq!(
        new_points(&s.cas_rows()[0]).as_deref(),
        Some("Nye punkter: A = (0, 0), B = (4, 0)")
    );
    assert!(s.cas_delete(1));
    assert!(names(&s).is_empty() && inputs(&s).is_empty(), "{:?}", names(&s));
    assert!(s.undo());
    assert_eq!(names(&s), ["A", "B", "c"]);
    assert_eq!(inputs(&s), ["c = Sirkel(A, B)"]);
    assert!(s.cas_rows()[0].shown);
}

#[test]
fn undo_after_a_drag_restores_both_the_point_and_the_text() {
    let mut s = Session::new();
    cas(&mut s, "point", &[(1.0, 1.0)]);
    let a = id(&s, "A");
    assert!(s.move_point(a, 2.5, -1.0, 0.02, Some(1)));
    s.release_gesture(Some(1));
    assert!(s.undo());
    assert_eq!(inputs(&s), ["A := (1, 1)"]);
    let point = |s: &Session| {
        s.construction()
            .objects()
            .find(|o| o.name == "A")
            .unwrap()
            .value
            .as_point()
            .map(|p| (p.x, p.y))
    };
    assert_eq!(point(&s), Some((1.0, 1.0)));
    assert!(s.redo());
    assert_eq!(inputs(&s), ["A := (2.5, -1)"]);
    assert_eq!(point(&s), Some((2.5, -1.0)));
    assert!(s.undo());
    // En annen rad regnes ut; punktet blir der angringen satte det.
    s.cas_eval(2, "1 + 1", CasMode::Exact);
    assert_eq!(point(&s), Some((1.0, 1.0)));
    assert_eq!(inputs(&s)[0], "A := (1, 1)");
}

fn answer(row: &CasRowDto) -> Option<String> {
    row.result.first().map(|l| l.value.text.clone())
}

fn typed(s: &mut Session, rows: &[&str]) {
    for (i, text) in rows.iter().enumerate() {
        assert!(matches!(s.cas_eval(i + 1, text, CasMode::Exact), CasResult::Ok { .. }), "{text}");
    }
    let last = rows.len();
    assert!(matches!(s.cas_show(last, true), CasResult::Ok { .. }));
}

#[test]
fn a_circle_row_answers_with_its_equation_and_no_definition_tag() {
    let mut s = Session::new();
    typed(&mut s, &["A = (2, 3)", "B = (4, 6)", "c = Sirkel(A, B)"]);
    let row = &s.cas_rows()[2];
    assert!(row.figure && row.shown, "{row:?}");
    assert_eq!(answer(row).as_deref(), Some("(x - 2)^2 + (y - 3)^2 = 13"));
    assert_eq!(row.result[0].sign, skolecas_api::ResultSign::Gives);
}

#[test]
fn the_equation_is_exact_when_the_points_are() {
    let mut s = Session::new();
    typed(&mut s, &["A = (1/3, -2)", "B = (1/3 + 1/2, -2)", "c = Sirkel(A, B)"]);
    let row = &s.cas_rows()[2];
    assert_eq!(answer(row).as_deref(), Some("(x - 1/3)^2 + (y + 2)^2 = 1/4"), "{row:?}");
}

#[test]
fn a_circle_through_a_construction_answers_with_decimals() {
    let mut s = Session::new();
    typed(&mut s, &["A = (0, 0)", "B = (4, 0)", "C = (0, 3)", "c = Sirkel(A, B, C)"]);
    let row = &s.cas_rows()[3];
    assert_eq!(answer(row).as_deref(), Some("(x - 2)^2 + (y - 1.5)^2 = 6.25"), "{row:?}");
    assert_eq!(row.result[0].sign, skolecas_api::ResultSign::Approx);
}

#[test]
fn a_polygon_row_has_no_answer_and_a_point_row_has_one() {
    let mut s = Session::new();
    cas(&mut s, "polygon", &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (0.0, 0.0)]);
    assert!(s.cas_rows()[0].result.is_empty());
    let mut s = Session::new();
    cas(&mut s, "point", &[(1.0, 2.0)]);
    assert!(!s.cas_rows()[0].result.is_empty());
}
#[test]
fn a_tool_circle_with_decimal_points_answers_with_decimals() {
    let mut s = Session::new();
    cas(&mut s, "circle", &[(1.23, 0.0), (4.0, 0.0)]);
    let row = &s.cas_rows()[0];
    assert_eq!(answer(row).as_deref(), Some("(x - 1.23)^2 + y^2 = 7.6729"), "{row:?}");
}

/// V1: et verktøy som spør etter et tall, gir rad, og klikket og tallet er ett angresteg.
#[test]
fn a_tool_that_asks_for_a_value_gives_one_row_and_one_undo_step() {
    let mut s = Session::new();
    assert_eq!(click(&mut s, "cas", "circleRadius", 0.0, 0.0), ToolStatus::NeedsValue);
    assert_eq!(s.tool_value("3").status, ToolStatus::Created);
    assert_eq!(inputs(&s), ["c := Sirkel(A, 3)"]);
    assert!(s.cas_rows()[0].error.is_none());
    assert!(s.undo());
    assert!(names(&s).is_empty() && s.cas_rows().is_empty());
}

/// V5: vinkelen fra vinkelverktøyet står i grader i gradmodus.
#[test]
fn an_angle_from_the_tool_reads_in_degrees() {
    let mut s = Session::new();
    let mut settings = s.settings();
    settings.angle_unit = skolecas_doc::AngleUnit::Degrees;
    s.set_settings(settings);
    cas(&mut s, "angle", &[(4.0, 0.0), (0.0, 0.0), (0.0, 4.0)]);
    let row = &s.cas_rows()[0];
    assert_eq!(answer(row).as_deref(), Some("α = 90°"), "{row:?}");
}

/// V6: et punkt på et objekt får en parameter som kan leses, og står der raden sier.
#[test]
fn a_point_on_an_object_has_a_readable_parameter() {
    let mut s = Session::new();
    circle(&mut s);
    cas(&mut s, "pointOnObject", &[(4.0 * 0.6, 4.0 * 0.8 + 0.013)]);
    let row = s.cas_rows()[1].input.clone();
    assert_eq!(row, "C := PunktPå(c, 0.93)");
    let at = point_at(&s, "C");
    // En ny utregning av raden flytter ikke punktet.
    assert!(matches!(s.cas_eval(2, &row, CasMode::Exact), CasResult::Ok { .. }));
    assert_eq!(point_at(&s, "C"), at);
}

#[test]
fn rows_using_new_points_say_they_come_from_the_figure() {
    // B1: punktene et verktøy lager, har ingen egen rad («Nye punkter»), så en rad som bruker dem,
    // merkes «Fra figuren».
    let mut s = Session::new();
    circle(&mut s);
    type_rows(&mut s, &["Avstand(A, B)"]);
    let row = &s.cas_rows()[1];
    let mark = row.from_figure.as_ref().map(|m| m.message.as_str());
    assert_eq!(
        (row.output.as_ref().map(|o| o.text.as_str()), mark),
        (Some("4"), Some("Fra figuren: A, B"))
    );
}
