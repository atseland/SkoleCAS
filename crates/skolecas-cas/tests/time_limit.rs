//! `with_time_limit`: et oppslag som bare pynter på visningen, gir opp raskt i stedet for å bruke
//! hele budsjettet, og grensen gjelder bare mens oppslaget kjører.

use std::time::{Duration, Instant};

use skolecas_cas::{CasError, with_time_limit};
use skolecas_expr::parse;

/// Et system som tar flere sekunder i feilsøkingsbygget.
fn heavy() -> skolecas_expr::Expr {
    parse("{y = (x+1)^10 - (x-2)^10 + x, x^2 + y^2 = 4}").unwrap()
}

#[test]
fn a_short_limit_ends_a_heavy_solve_early() {
    let vars = ["x".to_owned(), "y".to_owned()];
    let started = Instant::now();
    let answer =
        with_time_limit(Duration::from_millis(50), || skolecas_cas::solve(&heavy(), &vars));
    assert!(matches!(answer, Err(CasError::TooLarge)), "{answer:?}");
    assert!(started.elapsed() < Duration::from_millis(1500), "{:?}", started.elapsed());
}

#[test]
fn an_easy_solve_is_not_affected_and_the_limit_is_gone_afterwards() {
    let vars = ["x".to_owned()];
    let easy = parse("x^2 = 4").unwrap();
    let inside = with_time_limit(Duration::from_millis(500), || skolecas_cas::solve(&easy, &vars));
    assert!(inside.is_ok(), "{inside:?}");
    assert!(skolecas_cas::solve(&easy, &vars).is_ok());
}
