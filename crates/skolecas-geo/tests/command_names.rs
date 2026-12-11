//! Kommandonavn som objektnavn (GEO-1): de avvises, og filer som alt har dem, kan fortsatt åpnes.

use skolecas_geo::spreadsheet::CellRef;
use skolecas_geo::{Construction, GeoError, Record};

fn input(c: &mut Construction, text: &str) -> Result<(), GeoError> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).map(|_| ())
}

fn typed(lines: &[&str]) -> Construction {
    let mut c = Construction::new();
    for line in lines {
        input(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    c
}

fn number(c: &Construction, name: &str) -> f64 {
    let id = c.find(name).unwrap_or_else(|| panic!("{name} mangler"));
    c.value(id)
        .and_then(skolecas_geo::GeoValue::as_number)
        .unwrap_or_else(|| panic!("{name} er ikke et tall"))
}

fn reloaded(c: &Construction) -> Construction {
    let records = c.export().expect("kan lagres");
    Construction::import(&records, c.rows().to_vec()).expect("kan åpnes")
}

#[test]
fn command_names_cannot_name_objects() {
    for line in [
        "Snitt = 3",
        "Element = 2",
        "Sorter = 2",
        "Binomisk = 3",
        "Rang = 3",
        "Median = 3",
        "RegLin = 3",
        "Løs = 3",
        "Snitt(x) = 2x",
        "Sum(x) := 2x",
    ] {
        let mut c = typed(&["l = {1, 5, 9}"]);
        let name = line.split([' ', '(']).next().unwrap();
        let result = c.parse(line).map(|e| c.input(e));
        assert!(
            matches!(&result, Ok(Err(GeoError::ReservedName(n))) if n == name),
            "{line}: {result:?}"
        );
        assert_eq!(c.find(name), None, "{line}");
    }
}

#[test]
fn objects_cannot_be_renamed_to_command_names() {
    let mut c = typed(&["k = 3"]);
    let k = c.find("k").unwrap();
    for name in ["Snitt", "Element", "Sorter", "Binomisk", "Rang"] {
        assert_eq!(c.rename(k, name), Err(GeoError::ReservedName(name.to_owned())));
    }
    c.rename(k, "snitt").expect("små bokstaver er brukerens egne navn");
}

#[test]
fn own_lower_case_names_win_over_commands() {
    let mut c = typed(&["radius := 3", "areal(x) := x^2", "q = areal(radius)"]);
    assert_eq!(number(&c, "q"), 9.0);
    input(&mut c, "s = radius (1 + 1)").unwrap();
    assert_eq!(number(&c, "s"), 6.0);
}

/// Et kall skrevet med små bokstaver lagres med den registrerte skrivemåten, så et senere objekt
/// med samme navn med små bokstaver ikke endrer tolkningen ved lasting.
#[test]
fn stored_calls_survive_an_object_with_the_same_lower_case_name() {
    let mut c = typed(&["l = {1, 5, 9}", "m = median(l)", "r = rang([[1, 2], [3, 4]])"]);
    input(&mut c, "median := 3").unwrap();
    input(&mut c, "rang := 7").unwrap();
    let c = reloaded(&c);
    assert_eq!(number(&c, "m"), 5.0);
    assert_eq!(number(&c, "r"), 2.0);
}

/// En fil fra før navnene ble reservert: bygd med lovlige navn og så skrevet om til det gamle.
fn old_file(lines: &[&str], names: &[(&str, &str)]) -> Vec<Record> {
    let mut records = typed(lines).export().expect("kan lagres");
    for record in &mut records {
        for (now, old) in names {
            if record.name == *now {
                record.name = (*old).to_owned();
            }
            record.definition = record.definition.replace(now, old);
            for arg in &mut record.args {
                *arg = arg.replace(now, old);
            }
        }
    }
    records
}

fn open(records: &[Record]) -> Construction {
    let c = Construction::import(records, Vec::new()).expect("gamle filer kan åpnes");
    // Det reparerte dokumentet kan lagres og åpnes igjen.
    reloaded(&c)
}

#[test]
fn old_files_with_command_named_objects_can_be_opened() {
    let c = open(&old_file(
        &["l = {1, 5, 9}", "qa := 3", "m = Snitt(l)", "n = 2 qa"],
        &[("qa", "Snitt")],
    ));
    assert_eq!(number(&c, "Snitt_1"), 3.0);
    assert_eq!(number(&c, "m"), 5.0);
    assert_eq!(number(&c, "n"), 6.0);

    let c = open(&old_file(
        &["l = {4, 5, 9}", "qa := 2", "m = Element(l, qa)", "s = Sorter(l)", "qb := 1"],
        &[("qa", "Element"), ("qb", "Sorter")],
    ));
    assert_eq!(number(&c, "m"), 5.0);
    assert_eq!(number(&c, "Sorter_1"), 1.0);

    let c = open(&old_file(
        &["qa := 3", "p = 2 Binomisk(2, 0.5, 1)", "q = qa + p"],
        &[("qa", "Binomisk")],
    ));
    assert_eq!(number(&c, "q"), 4.0);
}

#[test]
fn old_files_keep_calls_to_a_command_named_function() {
    let c = open(&old_file(
        &["l = {1, 5, 9}", "qf(x) := 2x", "y_1 = qf(4)", "m = Sum(l)"],
        &[("qf", "Sum")],
    ));
    assert_eq!(number(&c, "y_1"), 8.0);
    assert_eq!(number(&c, "m"), 15.0);
}

/// Et kommandokall med et annet antall argumenter enn funksjonen med samme navn er kommandoen.
#[test]
fn old_files_keep_commands_next_to_a_function_with_the_same_name() {
    let c = open(&old_file(
        &["p = 2 Binomisk(2, 0.5, 1)", "qf(x) := 2x", "q = qf(4) + p"],
        &[("qf", "Binomisk")],
    ));
    assert_eq!(number(&c, "p"), 1.0);
    assert_eq!(number(&c, "q"), 9.0);

    let c = open(&old_file(
        &["r = Rang([[1, 2], [3, 4]])", "qf(x) := 2x", "q = qf(4)"],
        &[("qf", "Rang")],
    ));
    assert_eq!(number(&c, "r"), 2.0);
    assert_eq!(number(&c, "q"), 8.0);
}

/// `R2` er forklaringsgraden og kan, som andre kommandonavn, ikke navngi et objekt.
#[test]
fn r2_cannot_name_objects() {
    for line in ["R2 = 3", "R2 := 3", "R2(x) := 2x"] {
        let mut c = typed(&["k = 3"]);
        let result = c.parse(line).map(|e| c.input(e));
        assert!(
            matches!(&result, Ok(Err(GeoError::ReservedName(n))) if n == "R2"),
            "{line}: {result:?}"
        );
        assert_eq!(c.find("R2"), None, "{line}");
    }
    let mut c = typed(&["k = 3"]);
    let k = c.find("k").unwrap();
    assert_eq!(c.rename(k, "R2"), Err(GeoError::ReservedName("R2".to_owned())));
    assert!(skolecas_geo::is_reserved_command_name("R2"));
    // Små bokstaver er brukerens egne navn, og `r2(…)` er et produkt med dem.
    c.rename(k, "r2").expect("r2 er brukerens");
    input(&mut c, "p = r2(1 + 1)").unwrap();
    assert_eq!(number(&c, "p"), 6.0);
}

/// `R2(f)` er forklaringsgraden også når samme tekst bruker cellen R2.
#[test]
fn r2_is_a_call_next_to_the_cell_r2() {
    let mut c = typed(&["l = {(0, 0), (1, 1), (2, 3)}", "f(x) = RegLin(l)", "g = R2(f)"]);
    let expected = number(&c, "g");
    c.edit_sheet(|sheet, env| {
        sheet.set(CellRef::from_symbol("R2").expect("cellenavn"), "5", env);
        Ok(())
    })
    .unwrap();
    for (line, name, value) in [
        ("q = R2(f) + R2", "q", expected + 5.0),
        ("s = 2 R2 + R2 (f)", "s", 10.0 + expected),
        ("t = R2 R2(f)", "t", 5.0 * expected),
    ] {
        input(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert!((number(&c, name) - value).abs() < 1e-9, "{line}: {}", number(&c, name));
    }
    let records = c.export().expect("kan lagres");
    Construction::check_records(&records).expect("kan leses");
}

/// En fil fra før `R2` ble reservert: objektet får nytt navn, og kommandoen blir stående.
#[test]
fn old_files_with_an_object_named_r2_are_repaired() {
    let c = open(&old_file(
        &[
            "l = {(0, 0), (1, 1), (2, 3)}",
            "f(x) = RegLin(l)",
            "q = 2 R2(f) + 1",
            "qa := 3",
            "n = 2 qa",
        ],
        &[("qa", "R2")],
    ));
    assert_eq!(number(&c, "R2_1"), 3.0);
    assert_eq!(number(&c, "n"), 6.0);
    assert!((number(&c, "q") - (2.0 * 0.964285714286 + 1.0)).abs() < 1e-9);

    let c = open(&old_file(&["qf(x) := 2x", "y_1 = qf(4)"], &[("qf", "R2")]));
    assert_eq!(number(&c, "y_1"), 8.0);
}

#[test]
fn a_free_name_is_chosen_for_repaired_objects() {
    let c = open(&old_file(&["qa := 3", "Snitt_1 := 4", "n = qa + Snitt_1"], &[("qa", "Snitt")]));
    assert_eq!(number(&c, "Snitt_2"), 3.0);
    assert_eq!(number(&c, "n"), 7.0);
}

/// Hvert kommandonavn avvises som objektnavn, eller kan brukes uten at dokumentet blir uleselig.
#[test]
fn no_object_name_makes_a_document_unreadable() {
    let names = skolecas_geo::engine_command_names()
        .chain(skolecas_cas::command_names())
        .chain(skolecas_num::distribution_command_names());
    for name in names {
        for written in [name.to_owned(), name.to_lowercase()] {
            let mut c = typed(&[
                "l = {1, 5, 9}",
                "m = Median(l)",
                "s = Sorter(l)",
                "p = {(0, 0), (1, 1), (2, 3)}",
                "f(x) = RegLin(p)",
                "g = R2(f)",
                "k = 3",
            ]);
            let k = c.find("k").unwrap();
            if c.rename(k, &written).is_ok() {
                assert!(!skolecas_geo::is_reserved_command_name(&written), "{written}");
                let back = reloaded(&c);
                assert_eq!(number(&back, "m"), 5.0, "{written}");
            }
        }
    }
}
