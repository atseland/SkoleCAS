//! En panic midt i en endring skal ikke etterlate en halvferdig konstruksjon (API-1).

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;

fn text(c: &Construction) -> Vec<String> {
    c.rows().iter().map(|r| format!("{r:?}")).collect()
}

fn with_two_numbers() -> Construction {
    let mut c = Construction::new();
    for input in ["a = 1", "b = a + 1"] {
        let expr = c.parse(input).unwrap();
        c.add(Definition::Expression(expr)).unwrap();
    }
    c
}

#[test]
fn a_panic_inside_an_edit_restores_the_state() {
    let mut c = with_two_numbers();
    let (before, revision) = (c.state.clone(), c.revision());
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        c.edit(|state| -> Result<(), GeoError> {
            state.objects.clear();
            panic!("midt i endringen")
        })
    }));
    assert!(panicked.is_err());
    assert!(c.state == before, "tilstanden er halvferdig");
    assert_eq!(c.revision(), revision);
    assert!(text(&c).is_empty());
}

#[test]
fn abandoned_groups_go_back_to_where_the_outermost_began() {
    let mut c = with_two_numbers();
    let (before, revision) = (c.state.clone(), c.revision());
    c.begin_gesture(None);
    let a = c.find("a").unwrap();
    c.delete(a).unwrap();
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        c.transaction(|c| -> Result<(), GeoError> {
            let expr = c.parse("d = 4").unwrap();
            c.add(Definition::Expression(expr))?;
            panic!("midt i transaksjonen")
        })
    }));
    assert!(panicked.is_err());
    c.abandon_groups();
    assert!(c.state == before);
    assert_eq!(c.revision(), revision);
    // Angreloggen virker som før: ett steg per inntasting.
    assert!(c.undo());
    assert!(c.find("b").is_none() && c.find("a").is_some());
}
