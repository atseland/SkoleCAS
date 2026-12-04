//! Navnebytte og radflytting skal nå alle steder en referanse kan stå: i alle uttrykksnoder
//! (også matriser), i vilkår, farger og tekster.

mod common;

use skolecas_expr::to_text;
use skolecas_geo::spreadsheet::CellRef;
use skolecas_geo::{ColorRule, Construction, GeoValue, ObjectId, TextPiece};

fn at(cell: &str) -> CellRef {
    cell.parse().expect("gyldig celle")
}

fn set(c: &mut Construction, cell: &str, text: &str) {
    c.edit_sheet(|sheet, env| {
        sheet.set(at(cell), text, env);
        Ok(())
    })
    .unwrap();
}

fn add(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn definition(c: &Construction, id: ObjectId) -> String {
    to_text(&c.definition_expr(id).unwrap())
}

fn named(c: &Construction, name: &str) -> ObjectId {
    c.find(name).unwrap_or_else(|| panic!("mangler {name}"))
}

fn matrix(c: &Construction, id: ObjectId) -> String {
    match c.value(id) {
        Some(value @ GeoValue::Matrix(_)) => format!("{value:?}"),
        other => panic!("ikke en matrise: {other:?}"),
    }
}

#[test]
fn a_variable_inside_a_matrix_can_be_renamed() {
    let mut c = Construction::new();
    add(&mut c, "a = 2");
    let m = add(&mut c, "M = [[a, 1], [0, 1]]");
    let before = matrix(&c, m);
    c.rename(named(&c, "a"), "q").unwrap();
    assert_eq!(definition(&c, m), "M = [[q, 1], [0, 1]]");
    assert_eq!(matrix(&c, m), before);
    c.set_number(named(&c, "q"), 3.0).unwrap();
    assert_ne!(matrix(&c, m), before);
}

#[test]
fn inserted_rows_move_references_inside_a_matrix() {
    let mut c = Construction::new();
    set(&mut c, "A1", "7");
    let m = add(&mut c, "M = [[A1, 1], [0, 1]]");
    let before = matrix(&c, m);
    c.shift_sheet(true, false, 0, 1).unwrap();
    assert_eq!(definition(&c, m), "M = [[A2, 1], [0, 1]]");
    assert_eq!(matrix(&c, m), before);
}

#[test]
fn a_custom_tool_substitutes_inside_a_matrix() {
    let mut c = Construction::new();
    add(&mut c, "A = (2, 0)");
    let m = add(&mut c, "M = [[x(A), 0], [0, 1]]");
    let tool = c.capture_tool(&[named(&c, "A")], &[m]).unwrap();
    let mut other = Construction::new();
    add(&mut other, "P = (5, 0)");
    let made = other.apply_tool(&tool, &[named(&other, "P")], Some("N")).unwrap();
    assert!(definition(&other, made[0]).contains("x(P)"), "{}", definition(&other, made[0]));
    let expected = add(&mut other, "K = [[5, 0], [0, 1]]");
    assert_eq!(matrix(&other, made[0]), matrix(&other, expected));
}

#[test]
fn inserted_rows_move_references_in_conditions_and_colours() {
    let mut c = Construction::new();
    set(&mut c, "A1", "7");
    let p = add(&mut c, "P = (1, 2)");
    let condition = {
        let mut parsed = c.parse("A1 > 0").ok();
        if parsed.is_none() {
            add(&mut c, "b = A1");
            parsed = c.parse("A1 > 0").ok();
        }
        parsed.unwrap()
    };
    c.set_condition(p, Some(condition)).unwrap();
    let hue = c.parse("A1 / 10").unwrap();
    c.set_color_rule(p, Some(ColorRule::Hue(hue))).unwrap();
    assert!(c.is_shown(p));
    c.shift_sheet(true, false, 0, 1).unwrap();
    let look = &c.get(p).unwrap().style.look;
    assert_eq!(to_text(look.condition.as_ref().unwrap()), "A2 > 0");
    let Some(ColorRule::Hue(hue)) = &look.color_rule else { panic!("mangler farge") };
    assert_eq!(to_text(hue), "A2/10");
    assert!(c.is_shown(p));
}

#[test]
fn inserted_and_deleted_rows_move_references_in_texts() {
    let mut c = Construction::new();
    set(&mut c, "A1", "7");
    set(&mut c, "A2", "8");
    // Teksten leser bare cellene.
    let t = add(&mut c, "t = Tekst(\"%A1 og %A2 og 100%%\", (0, 0))");
    let values = |c: &Construction| -> Vec<f64> {
        let template = definition(c, t);
        let inner = template.split('"').nth(1).unwrap().to_owned();
        c.text_pieces(&inner)
            .into_iter()
            .filter_map(|p| match p {
                TextPiece::Number(v) => Some(v),
                _ => None,
            })
            .collect()
    };
    assert_eq!(values(&c), [7.0, 8.0]);
    c.shift_sheet(true, false, 0, 1).unwrap();
    assert!(definition(&c, t).contains("%A2 og %A3 og 100%%"), "{}", definition(&c, t));
    assert_eq!(values(&c), [7.0, 8.0]);
    c.shift_sheet(true, true, 1, 1).unwrap();
    assert!(definition(&c, t).contains("? og %A2 og 100%%"), "{}", definition(&c, t));
    assert_eq!(values(&c), [8.0]);
}

#[test]
fn matrices_survive_saving_before_and_after_renaming() {
    let mut c = Construction::new();
    set(&mut c, "A1", "7");
    add(&mut c, "a = 2");
    add(&mut c, "M = [[a, A1], [0, 1]]");
    add(&mut c, "N = M * M");
    let check = |c: &Construction| {
        let records = c.export().unwrap();
        let mut copy = Construction::import(&records, Vec::new()).unwrap_or_else(|e| panic!("{e}"));
        copy.import_sheet(c.export_sheet(), c.column_widths().clone()).unwrap();
        for name in ["M", "N"] {
            let (mine, theirs) = (named(c, name), named(&copy, name));
            assert_eq!(definition(&copy, theirs), definition(c, mine), "{name}");
            assert_eq!(matrix(&copy, theirs), matrix(c, mine), "{name}");
        }
        assert_eq!(copy.export().unwrap(), records);
    };
    check(&c);
    c.rename(named(&c, "a"), "q").unwrap();
    c.rename(named(&c, "M"), "K").unwrap();
    assert_eq!(definition(&c, named(&c, "K")), "K = [[q, A1], [0, 1]]");
    assert!(definition(&c, named(&c, "N")).contains('K'));
    c.rename(named(&c, "K"), "M").unwrap();
    check(&c);
    assert!(c.undo() && c.undo() && c.undo());
    assert_eq!(definition(&c, named(&c, "M")), "M = [[a, A1], [0, 1]]");
    check(&c);
}
