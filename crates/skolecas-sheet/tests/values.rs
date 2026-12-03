//! Udefinerte verdier, vilkår og celler sett utenfra.

use skolecas_expr::EmptyEnv;
use skolecas_sheet::{CellRef, Sheet, Value};

fn at(s: &str) -> CellRef {
    s.parse().unwrap()
}

fn sheet(cells: &[(&str, &str)]) -> Sheet {
    let mut s = Sheet::new();
    s.set_many(cells.iter().map(|(c, v)| (at(c), *v)), &EmptyEnv);
    s
}

fn shown(formula: &str, data: &[(&str, &str)]) -> String {
    let mut s = sheet(data);
    s.set(at("Z1"), formula, &EmptyEnv);
    s.display_text(at("Z1"))
}

// KJ-8.
#[test]
fn undefined_conditions_are_not_counted_as_true() {
    let data = [("A1", "-4"), ("A2", "4"), ("A3", "9")];
    assert_eq!(shown("=AntallHvis(A1:A3; sqrt(x) > 1)", &data), "2");
    assert_eq!(shown("=AntallHvis(A1:A3; sqrt(x) = 2)", &data), "1");
    assert_eq!(shown("=AntallHvis(A1:A3; sqrt(x) <> 2)", &data), "1");
    assert_eq!(shown("=Hvis(sqrt(A1) = 2; 1; 0)", &data), "#TALL");
}

// KJ-5 og KJ-9.
#[test]
fn conditions_with_several_branches_and_both_ways_of_unequal() {
    let data = [("A1", "2")];
    assert_eq!(shown("=Hvis(A1<1; \"a\"; A1<3; \"b\"; \"c\")", &data), "b");
    assert_eq!(shown("=Hvis(A1==2; 1; 0)", &data), "1");
    assert_eq!(shown("=Hvis(A1<>2; 1; 0)", &data), "0");
    // KJ-6: i en formel betyr `!=` ulik, også uten mellomrom (eldre filer).
    assert_eq!(shown("=Hvis(A1!=3; 1; 0)", &data), "1");
}

// KJ-16: cellene sett fra resten av appen har én betydning.
#[test]
fn a_cell_as_a_number_outside_the_sheet() {
    let s = sheet(&[("A1", "2"), ("A2", "tekst"), ("A3", "=1/0")]);
    assert_eq!(s.reference_value(at("A1")), Some(2.0));
    assert_eq!(s.reference_value(at("A2")), None);
    assert!(s.reference_value(at("A3")).unwrap().is_nan());
    assert!(s.reference_value(at("B7")).unwrap().is_nan());
    assert!(matches!(s.value(at("A3")), Value::Error(_)));
}
