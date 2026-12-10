//! `surface` i argumentene (`rpc::call`): kommandoen virker på den flaten, uansett hvilken som er
//! valgt, og valget er uendret etterpå. Uten `surface` virker den på den valgte flaten.

use serde_json::{Value, json};
use skolecas_api::rpc::call;
use skolecas_api::{Host, SurfaceKind};

fn rows_on(host: &mut Host, surface: &str) -> Vec<String> {
    let rows = call(host, "cas_rows", json!({ "surface": surface })).unwrap();
    rows.as_array().unwrap().iter().map(|row| row["input"].as_str().unwrap().to_string()).collect()
}

fn eval(host: &mut Host, args: Value) -> Value {
    call(host, "cas_eval", args).unwrap()
}

#[test]
fn a_call_marked_plane_lands_in_the_plane_while_space_is_selected() {
    let mut host = Host::new(None);
    call(&mut host, "set_surface", json!({ "surface": "space" })).unwrap();

    let reply = eval(
        &mut host,
        json!({ "row": 1, "text": "A = (1, 2)", "mode": "exact", "surface": "plane" }),
    );
    assert_eq!(reply["status"], "ok");

    // Valget er uendret, og raden står i planet og ikke i rommet.
    assert_eq!(host.session.selected_surface(), SurfaceKind::Space);
    assert_eq!(rows_on(&mut host, "plane"), ["A = (1, 2)"]);
    assert!(rows_on(&mut host, "space").is_empty());
    // Uten `surface` er det den valgte flaten (rommet), som før.
    assert!(call(&mut host, "cas_rows", json!({})).unwrap().as_array().unwrap().is_empty());
}

#[test]
fn a_call_marked_space_lands_in_space_while_the_plane_is_selected() {
    let mut host = Host::new(None);
    assert_eq!(host.session.selected_surface(), SurfaceKind::Plane);

    let reply = eval(
        &mut host,
        json!({ "row": 1, "text": "M = (1, 0, 0)", "mode": "exact", "surface": "space" }),
    );
    assert_eq!(reply["status"], "ok");

    assert_eq!(host.session.selected_surface(), SurfaceKind::Plane);
    assert_eq!(rows_on(&mut host, "space"), ["M = (1, 0, 0)"]);
    assert!(rows_on(&mut host, "plane").is_empty());
}

#[test]
fn undo_follows_the_surface_of_the_call() {
    let mut host = Host::new(None);
    eval(&mut host, json!({ "row": 1, "text": "A = (1, 2)", "mode": "exact" }));
    eval(
        &mut host,
        json!({ "row": 1, "text": "M = (1, 0, 0)", "mode": "exact", "surface": "space" }),
    );

    assert_eq!(call(&mut host, "undo", json!({ "surface": "space" })).unwrap(), json!(true));

    assert_eq!(host.session.selected_surface(), SurfaceKind::Plane);
    assert!(rows_on(&mut host, "space").is_empty());
    assert_eq!(rows_on(&mut host, "plane"), ["A = (1, 2)"]);
}

#[test]
fn the_choice_survives_a_failing_call() {
    let mut host = Host::new(None);
    call(&mut host, "set_surface", json!({ "surface": "space" })).unwrap();
    // Mangler argumentene, svarer kallet med feil; valget står likevel.
    let failed = call(&mut host, "cas_eval", json!({ "surface": "plane" }));
    assert!(failed.is_err());
    assert_eq!(host.session.selected_surface(), SurfaceKind::Space);
}

#[test]
fn set_surface_keeps_its_own_argument_and_a_bad_surface_is_refused() {
    let mut host = Host::new(None);
    let state = call(&mut host, "set_surface", json!({ "surface": "space" })).unwrap();
    assert_eq!(state["surface"], "space");
    assert!(call(&mut host, "cas_rows", json!({ "surface": "kule" })).is_err());
}

#[test]
fn a_move_to_space_still_selects_space_whatever_the_call_says() {
    let mut host = Host::new(None);
    eval(&mut host, json!({ "row": 1, "text": "(1, 2, 3)", "mode": "exact", "surface": "plane" }));
    let state =
        call(&mut host, "cas_move_to_space", json!({ "row": 1, "surface": "plane" })).unwrap();
    assert_eq!(state["surface"], "space");
    assert_eq!(host.session.selected_surface(), SurfaceKind::Space);
    assert_eq!(rows_on(&mut host, "space"), ["(1, 2, 3)"]);
    assert!(rows_on(&mut host, "plane").is_empty());
}
