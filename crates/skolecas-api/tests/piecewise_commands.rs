//! Delt forskrift: `f(a)` velger biten, kommandoene deler opp per bit (bølge 2A), og alt som ikke
//! deles gir en tydelig melding («støttes ikke ennå»), aldri et stille eller feil svar.

use serde_json::{Value, json};
use skolecas_api::{Host, rpc};
use skolecas_expr::commands::COMMANDS;

const F: &str = "f(x) := x^2 - 1, x < -1; 1 - x^2, -1 <= x < 1; x^2 - 1, x >= 1";

fn row(host: &mut Host, n: usize, text: &str) -> Value {
    let args = json!({ "row": n, "text": text, "mode": "exact" });
    let reply = rpc::call(host, "cas_eval", args).unwrap_or_else(|e| panic!("{text}: {e}"));
    // Feil som stopper raden, kommer som svaret selv med `code` og `message`.
    if reply["row"].is_null() { reply } else { reply["row"].clone() }
}

#[test]
fn the_piece_is_picked_by_the_argument() {
    let mut host = Host::new(None);
    assert_eq!(row(&mut host, 1, F)["status"], "ok");
    for (text, expected) in [("f(-2)", "3"), ("f(0)", "1"), ("f(3)", "8")] {
        let r = row(&mut host, 2, text);
        assert_eq!(r["status"], "ok", "{text}: {r}");
        assert_eq!(r["output"]["text"], expected, "{text}");
    }
}

#[test]
fn every_command_on_a_piecewise_function_answers_or_says_it_is_unsupported() {
    let mut silent = Vec::new();
    for command in COMMANDS {
        let name = command.names[0].text;
        for call in [
            format!("{name}(f)"),
            format!("{name}(f, x)"),
            format!("{name}(f; x)"),
            format!("{name}(f, 0, 1)"),
            format!("{name}(f(x))"),
            format!("{name}(f(x) = 0)"),
        ] {
            let mut host = Host::new(None);
            assert_eq!(row(&mut host, 1, F)["status"], "ok");
            let r = row(&mut host, 2, &call);
            let answered =
                r["status"] == "ok" && r["output"]["text"].as_str().is_some_and(|t| !t.is_empty());
            let error = if r["error"].is_null() { &r } else { &r["error"] };
            let explained = r["status"] == "error"
                && error["code"].as_str().is_some_and(|c| !c.is_empty())
                && error["message"].as_str().is_some_and(|m| !m.is_empty());
            if !answered && !explained {
                silent.push(format!("{call}: {r}"));
            }
        }
    }
    assert!(silent.is_empty(), "{} stille svar:\n{}", silent.len(), silent.join("\n"));
}

fn text(host: &mut Host, input: &str) -> String {
    let r = row(host, 9, input);
    match r["status"].as_str() {
        Some("ok") => r["output"]["text"].as_str().unwrap_or_default().to_owned(),
        _ => {
            format!("FEIL {}", if r["error"].is_null() { &r["code"] } else { &r["error"]["code"] })
        }
    }
}

fn host_with(definition: &str) -> Host {
    let mut host = Host::new(None);
    assert_eq!(row(&mut host, 1, definition)["status"], "ok", "{definition}");
    host
}

#[test]
fn commands_split_per_piece_and_merge() {
    let mut host = host_with(F);
    for (input, expected) in [
        ("Nullpunkt(f)", "x = -1 ∨ x = 1"),
        ("Løs(f(x) = 0)", "x = -1 ∨ x = 1"),
        ("Løs(f(x) = 0; x)", "x = -1 ∨ x = 1"),
        ("Toppunkt(f)", "{(0, 1)}"),
        ("Bunnpunkt(f)", "{(-1, 0), (1, 0)}"),
        ("Integral(f; x, -2, 2)", "4"),
        ("Grense(f(x); x, -1, -)", "0"),
        ("Grense(f(x); x, 1)", "0"),
        // Knekkpunktene er tatt ut av den deriverte, men grensene fra hver side finnes.
        ("Grense(f'(x); x, -1, -)", "-2"),
        ("Grense(f'(x); x, -1, +)", "2"),
        ("Deriver(f)", "f'(x) := 2*x, x < -1; -2*x, -1 < x < 1; 2*x, x > 1"),
        // Funksjonene får navn i grafikken, og raden sier navnet (`cas_names`).
        ("f(x) + 1", "g(x) := x^2, x < -1; 2 - x^2, -1 <= x < 1; x^2, x >= 1"),
        ("2 f(x)", "g(x) := 2*x^2 - 2, x < -1; 2 - 2*x^2, -1 <= x < 1; 2*x^2 - 2, x >= 1"),
    ] {
        assert_eq!(text(&mut host, input), expected, "{input}");
    }
    // En definisjon av en delt forskrift gir en delt forskrift.
    assert_eq!(row(&mut host, 3, "g(x) := f(x) + 1")["status"], "ok");
    // Raden under definisjonen (rad 9 ville skrevet over den, og raden `g(0)` har ikke noe objekt).
    assert_eq!(row(&mut host, 4, "g(0)")["output"]["text"], "2");
    assert_eq!(text(&mut host, "Integral(f)"), "FEIL \"fn.piecewiseIndefinite\"");
    assert_eq!(text(&mut host, "Tangent(1, f)"), "FEIL \"fn.piecewiseUnsupported\"");
}

#[test]
fn two_sided_limit_needs_equal_sides() {
    let mut host = host_with("v(x) := abs(x), x < 0; x + 1, x >= 0");
    assert_eq!(text(&mut host, "Grense(v(x); x, 0, -)"), "0");
    assert_eq!(text(&mut host, "Grense(v(x); x, 0, +)"), "1");
    assert_eq!(text(&mut host, "Grense(v(x); x, 0)"), "FEIL \"cas.noLimit\"");
}

#[test]
fn a_break_is_an_extremum_only_when_both_sides_agree() {
    let mut host = host_with("u(x) := x^2, x < 1; x, x >= 1");
    assert_eq!(text(&mut host, "Bunnpunkt(u)"), "{(0, 0)}");
    assert_eq!(text(&mut host, "Toppunkt(u)"), "{}");
    let mut host = host_with("w(x) := x^2, x < 1; 2 - x, x >= 1");
    assert_eq!(text(&mut host, "Toppunkt(w)"), "{(1, 1)}");
}

#[test]
fn gaps_are_errors_not_guesses() {
    let mut host = host_with("j(x) := x, x < 0; x + 1, x > 1");
    assert_eq!(text(&mut host, "Integral(j; x, -1, 0)"), "-1/2");
    assert_eq!(text(&mut host, "Integral(j; x, -1, 2)"), "FEIL \"fn.outsideDomain\"");
    assert_eq!(text(&mut host, "Grense(j(x); x, 0.5)"), "FEIL \"cas.limitNoDomain\"");
    assert_eq!(text(&mut host, "j(0.5)"), "FEIL \"fn.outsideDomain\"");
}

#[test]
fn sums_of_piecewise_functions_split_on_common_breaks() {
    let mut host = host_with("s(x) := x, x < 0; x^2, x >= 0");
    assert_eq!(row(&mut host, 2, "t(x) := 1, x < -1; 2, x >= -1")["status"], "ok");
    assert_eq!(
        text(&mut host, "s(x) + t(x)"),
        "f(x) := x + 1, x < -1; x + 2, -1 <= x < 0; x^2 + 2, x >= 0"
    );
    assert_eq!(text(&mut host, "Integral(s(x) + t(x); x, -2, 2)"), "23/3");
    assert_eq!(text(&mut host, "Løs(s(x) + t(x) = 3)"), "x = 1");
}

/// Kontinuitet slik eleven gjør det for hånd: definer f, ensidige grenser, sett lik, løs.
#[test]
fn continuity_is_solved_by_hand_with_parameters() {
    let mut host = host_with(
        "f(x) := a x^2 + 3x - 4, x < -2; b x + 6, -2 <= x <= 10/3; -a x^2 + 10 x + 6, x > 10/3",
    );
    assert_eq!(text(&mut host, "Grense(f(x); x, -2, -)"), "4*a - 10");
    assert_eq!(text(&mut host, "Grense(f(x); x, -2, +)"), "6 - 2*b");
    assert_eq!(
        text(
            &mut host,
            "Løs(Grense(f(x); x, -2, -) = Grense(f(x); x, -2, +), Grense(f(x); x, 10/3, -) = Grense(f(x); x, 10/3, +); a, b)"
        ),
        "a = 3/2, b = 5"
    );
    // Glatt skjøt med en bit gitt ved en annen funksjon, og knekkpunkt som ukjent.
    let mut host = host_with("p(x) := 2x^3 + 2x^2 - 2x");
    assert_eq!(row(&mut host, 2, "q(x) := p(x), x < k; c, x >= k")["status"], "ok");
    assert_eq!(
        text(
            &mut host,
            "Løs(Grense(q(x); x, k, -) = Grense(q(x); x, k, +), Grense(q'(x); x, k, -) = Grense(q'(x); x, k, +); c, k)"
        ),
        "(c = -10/27, k = 1/3) ∨ (c = 2, k = -1)"
    );
}
