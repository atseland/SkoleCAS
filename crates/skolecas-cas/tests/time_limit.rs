//! `with_time_limit`: et oppslag som bare pynter på visningen, gir opp raskt i stedet for å bruke
//! hele budsjettet. Grensen gjelder bare mens oppslaget kjører, også etter en panic, og det
//! korteste av nøstede grenser gjelder.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use skolecas_cas::{CasError, with_time_limit};
use skolecas_expr::{Expr, parse};

/// Et system som tar flere sekunder i feilsøkingsbygget.
fn heavy() -> Expr {
    parse("{y = (x+1)^10 - (x-2)^10 + x, x^2 + y^2 = 4}").unwrap()
}

fn vars() -> [String; 2] {
    ["x".to_owned(), "y".to_owned()]
}

/// Et system som er raskt, men koster mer enn grensen `Duration::ZERO` tillater.
fn modest() -> Expr {
    parse("{x^2 + y^2 = 4, y = x}").unwrap()
}

fn solves(system: &Expr) -> bool {
    skolecas_cas::solve(system, &vars()).is_ok()
}

#[test]
fn a_short_limit_ends_a_heavy_solve_early() {
    let started = Instant::now();
    let answer =
        with_time_limit(Duration::from_millis(50), || skolecas_cas::solve(&heavy(), &vars()));
    assert!(matches!(answer, Err(CasError::TooLarge)), "{answer:?}");
    assert!(started.elapsed() < Duration::from_millis(1500), "{:?}", started.elapsed());
}

#[test]
fn an_easy_solve_is_not_affected_and_the_limit_is_gone_afterwards() {
    let easy = parse("x^2 = 4").unwrap();
    let inside = with_time_limit(Duration::from_millis(500), || {
        skolecas_cas::solve(&easy, &["x".to_owned()])
    });
    assert!(inside.is_ok(), "{inside:?}");
    assert!(skolecas_cas::solve(&easy, &["x".to_owned()]).is_ok());
}

/// Utgangspunktet: systemet er for dyrt for grensen null og greit uten den.
#[test]
fn the_zero_limit_stops_a_modest_solve() {
    assert!(solves(&modest()));
    assert!(!with_time_limit(Duration::ZERO, || solves(&modest())));
}

#[test]
fn the_limit_does_not_outlive_a_panic() {
    let result = catch_unwind(AssertUnwindSafe(|| {
        with_time_limit(Duration::ZERO, || panic!("midt i oppslaget"))
    }));
    assert!(result.is_err());
    assert!(solves(&modest()), "grensen ble hengende igjen etter panicen");
}

#[test]
fn the_shortest_of_nested_limits_applies_and_each_is_undone() {
    // Den indre grensen er lengre enn den ytre: den ytre gjelder fortsatt.
    let inner_longer = with_time_limit(Duration::ZERO, || {
        with_time_limit(Duration::from_secs(3600), || solves(&modest()))
    });
    assert!(!inner_longer, "den indre grensen overstyrte den ytre");
    // Den indre er kortere: den gjelder inni, og den ytre er tilbake etterpå.
    let (inside, after) = with_time_limit(Duration::from_secs(3600), || {
        let inside = with_time_limit(Duration::ZERO, || solves(&modest()));
        (inside, solves(&modest()))
    });
    assert!(!inside && after, "inni: {inside}, etter den indre: {after}");
    assert!(solves(&modest()), "grensen ble hengende igjen etter de nøstede kallene");
}
