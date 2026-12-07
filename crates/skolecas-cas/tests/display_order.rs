//! Visningsrekkefølge: symboler utenfor inndata kommer etter, alfabetisk; uten rekkefølge er alt
//! alfabetisk som før.

use skolecas_cas::{simplify, with_display_order};
use skolecas_expr::{parse, to_text};

fn shown(question: &str, answer: &str) -> String {
    let question = parse(question).unwrap();
    let answer = parse(answer).unwrap();
    with_display_order(&question, || to_text(&simplify(&answer).unwrap()))
}

#[test]
fn symbols_outside_the_input_come_last_alphabetically() {
    assert_eq!(shown("q p", "d c p q"), "q*p*c*d");
}

#[test]
fn without_an_order_everything_is_alphabetical() {
    assert_eq!(shown("1", "q p"), "p*q");
}

#[test]
fn numbers_and_constants_come_before_symbols() {
    assert_eq!(shown("r", "2 r π"), "2*π*r");
}

#[test]
fn the_order_is_restored_after_the_call() {
    assert_eq!(shown("q p", "q p"), "q*p");
    assert_eq!(shown("1", "q p"), "p*q");
}
