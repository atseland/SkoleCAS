//! Regneark, statistikk og verditabell gjennom `Session`.

use skolecas_api::{CellKind, InputResult, Model, Session};

fn rows(s: &Session, range: &str) -> String {
    s.sheet_copy(range, false).expect("gyldig område")
}

#[test]
fn formulas_fill_with_relative_references() {
    let mut s = Session::new();
    s.sheet_paste("A1", "1\t=A1*10\n2\n3\n").unwrap();
    s.sheet_fill("B1", true, 2).unwrap();
    assert_eq!(rows(&s, "B1:B3"), "10\n20\n30");
    assert_eq!(s.sheet_copy("B3", true).unwrap(), "=A3*10");
    assert!(s.dirty());
    assert!(s.undo());
    assert_eq!(rows(&s, "B1:B3"), "10\n\n");
}

#[test]
fn point_list_and_regression_from_two_columns() {
    let mut s = Session::new();
    s.sheet_paste("A1", "x\ty\n1\t3\n2\t5\n3\t7").unwrap();
    let InputResult::Ok { object } = s.sheet_make_list("A1:B4", true) else { panic!("listen") };
    assert_eq!(object.text, "liste1 := {(A2, B2), (A3, B3), (A4, B4)}");

    let fit = s.stats_regression("A1:B4", Model::Linear).unwrap();
    assert_eq!(fit.r2, "1");
    assert_eq!(fit.formula.text, "y = 2*x + 1");
    let before = s.objects().len();
    assert_eq!(s.stats_to_graphics("A1:B4", Model::Linear).unwrap().len(), 2);
    assert_eq!(s.objects().len(), before + 2);
    // Punktene får et navn som sier hva de er, og en ny kopi får neste nummer.
    s.stats_to_graphics("A1:B4", Model::Linear).unwrap();
    let names: Vec<String> = s.objects().into_iter().filter_map(|o| o.name).collect();
    assert!(names.iter().any(|n| n == "data1") && names.iter().any(|n| n == "data2"), "{names:?}");
    assert!(s.undo());
    assert!(s.undo());
    assert_eq!(s.objects().len(), before, "ett angresteg");
}

#[test]
fn one_variable_statistics() {
    let mut s = Session::new();
    s.sheet_paste("A1", "2\n4\n4\n4\n5\n5\n7\n9").unwrap();
    let stats = s.stats_one("A1:A8").unwrap();
    let value = |key: &str| stats.rows.iter().find(|r| r.key == key).unwrap().value.clone();
    assert_eq!(value("mean"), "5");
    assert_eq!(value("median"), "4.5");
    assert_eq!(value("stdPopulation"), "2");
    assert_eq!(stats.bins.iter().map(|b| b.count).sum::<usize>(), 8);
    assert!(s.stats_one("C1:C3").is_err());
}

#[test]
fn table_of_values_and_manual_points() {
    let mut s = Session::new();
    s.eval_input("f(x) = x^2");
    let id = s.table_functions()[0].id;
    let table = s.table_values(&[id], -1.0, 1.0, 0.5).unwrap();
    let flat: Vec<_> = table.rows.iter().map(|r| format!("{} {}", r.x, r.values[0])).collect();
    assert_eq!(flat, ["-1 1", "-0.5 0.25", "0 0", "0.5 0.25", "1 1"]);
    assert!(s.table_values(&[id], 0.0, 1.0, -1.0).is_err());
    assert!(s.table_values(&[id], 0.0, 1e9, 1.0).unwrap().truncated);

    let row = |x: &str, y: &str| [x.to_owned(), y.to_owned()];
    let list = s.table_manual_set(None, &[row("1", "2.5"), row("", "")]).unwrap();
    assert_eq!(s.table_manual()[0].rows, [row("1", "2.5")]);
    let again = s.table_manual_set(list, &[row("1", "2"), row("-3", "4")]).unwrap();
    assert_eq!(again, list);
    assert_eq!(s.table_manual()[0].rows, [row("1", "2"), row("-3", "4")]);
    assert!(s.table_manual_set(list, &[row("1", "")]).is_err());
    assert_eq!(s.table_manual_set(list, &[]).unwrap(), None);
    assert!(s.table_manual().is_empty());
}

#[test]
fn csv_uses_a_period_and_says_when_a_comma_is_kept_as_text() {
    let mut s = Session::new();
    s.sheet_import_csv("A1", "\u{feff}a;b\r\n1.5;=A2*2\r\n").unwrap();
    assert_eq!(rows(&s, "A1:B2"), "a\tb\n1.5\t3");
    assert_eq!(s.sheet_csv(), "a,b\r\n1.5,3\r\n");
    // En enkelt kolonne har ikke noe skilletegn, og kommaet gjør ikke feltene til tall.
    let notice = s.sheet_import_csv("D1", "tall\n1,5\n2,25\n").unwrap_err();
    assert_eq!(
        (notice.code.as_str(), notice.text_param("count")),
        ("decimalCommaCells", Some("2"))
    );
    assert_eq!(rows(&s, "D2:E3"), "1,5\t\n2,25\t");
    s.sheet_use_points("D1:D3").unwrap();
    assert_eq!(s.sheet_cell("D2").unwrap().kind, CellKind::Number);
    assert_eq!(rows(&s, "D2:E3"), "1.5\t\n2.25\t");
}

#[test]
fn the_sheet_is_saved_with_the_document() {
    let mut s = Session::new();
    s.eval_input("a = 2");
    s.sheet_set("A1", "=a*21").unwrap();
    s.sheet_set("B1", "tekst").unwrap();
    s.sheet_bold("B1", true).unwrap();
    s.sheet_column_width(0, Some(120)).unwrap();
    s.eval_input("P = (A1, 1)");
    let document = s.to_document().unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&document).unwrap();
    assert_eq!(rows(&loaded, "A1:B1"), "42\ttekst");
    assert!(loaded.sheet_cell("B1").unwrap().bold);
    assert_eq!(loaded.sheet_view(0, 10, 0, 5).widths, [(0, 120)]);
    assert_eq!(loaded.objects().len(), 2);
    assert!(!loaded.dirty());
}

/// Grovt tak, så en omregning ved draing ikke blir kvadratisk i antall celler.
#[test]
fn dragging_a_slider_stays_fast_with_many_formulas() {
    let mut s = Session::new();
    s.eval_input("a = 1");
    s.sheet_set("A1", "=a").unwrap();
    s.sheet_set("A2", "=A1+a").unwrap();
    s.sheet_fill("A2", true, 1998).unwrap();
    s.eval_input("b = A2000");
    let a = s.objects()[0].id;
    let started = std::time::Instant::now();
    for step in 0..10 {
        assert!(s.set_slider(a, f64::from(step) / 10.0, Some(1)));
    }
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    assert_eq!(s.sheet_copy("A2000", false).unwrap(), "1800");
}

#[test]
fn long_object_names_work_in_formulas_after_reopening() {
    let mut s = Session::new();
    assert!(matches!(s.eval_input("fart := 3"), InputResult::Ok { .. }));
    s.sheet_set("A1", "=fart*2").unwrap();
    assert_eq!(rows(&s, "A1"), "6");
    let mut loaded = Session::new();
    loaded.load_document(&s.to_document().unwrap()).unwrap();
    assert_eq!(rows(&loaded, "A1"), "6");
}
