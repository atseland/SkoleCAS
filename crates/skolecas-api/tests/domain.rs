//! Definisjonsmengden hører til funksjonen: `f(x) := x^2, 0 <= x < 5`. Alle kommandoer regner
//! innenfor den, og bare en lukket ende kan være et topp- eller bunnpunkt.

use serde_json::to_value;
use skolecas_api::{CasMode, CasResult, Session};

/// Radene kjørt i rekkefølge i én økt; svaret på den siste som tekst, eller `ERR kode`.
fn run(rows: &[&str]) -> String {
    let mut session = Session::new();
    let mut last = String::new();
    for (i, text) in rows.iter().enumerate() {
        let row = match session.cas_eval(i + 1, text, CasMode::Exact) {
            CasResult::Ok { row } => row,
            CasResult::Error { error, .. } => {
                last = format!("ERR {}", to_value(error).unwrap()["code"].as_str().unwrap());
                continue;
            }
        };
        let row = to_value(row).unwrap();
        last = match row["error"]["code"].as_str() {
            Some(code) => format!("ERR {code}"),
            None => row["output"]["text"].as_str().unwrap_or("").to_owned(),
        };
    }
    last
}

#[test]
fn every_notation_defines_the_same_domain() {
    for definition in [
        "f(x) := x^2, 0 <= x < 5",
        "f(x) := x^2, x >= 0 and x < 5",
        "f(x) := x^2, x ∈ [0, 5⟩",
        "f(x) := x^2, D_f = [0, 5⟩",
        "f(x) = x^2, 0 <= x < 5",
        "f(x) = x^2, x ∈ [0, 5⟩",
        "f(x) = x^2, D_f = [0, 5⟩",
    ] {
        assert_eq!(run(&[definition, "f(4)"]), "16", "{definition}");
        assert_eq!(run(&[definition, "f(0)"]), "0", "{definition}");
        assert_eq!(run(&[definition, "f(5)"]), "ERR fn.outsideDomain", "{definition}");
        assert_eq!(run(&[definition, "f(-1)"]), "ERR fn.outsideDomain", "{definition}");
    }
}

#[test]
fn one_sided_and_exact_bounds_are_read() {
    assert_eq!(run(&["f(x) := ln(x), x > 0", "f(1)"]), "0");
    assert_eq!(run(&["f(x) := ln(x), x > 0", "f(0)"]), "ERR fn.outsideDomain");
    assert_eq!(run(&["f(x) := x, 0 < x"]), "f(x) = x, x > 0");
    assert_eq!(run(&["f(x) := x^2, x <= 2", "f(3)"]), "ERR fn.outsideDomain");
    assert_eq!(run(&["f(x) := x^2, x <= 2", "f(2)"]), "4");
    assert_eq!(run(&["f(x) := x, 0 < x < e", "f(2)"]), "2");
    assert_eq!(run(&["f(x) := x, 0 < x < e", "f(3)"]), "ERR fn.outsideDomain");
    assert_eq!(run(&["f(x) := x, 0 <= x <= sqrt(2)", "f(2)"]), "ERR fn.outsideDomain");
    assert_eq!(run(&["f(x) := x, 0 <= x <= pi/2", "f(sqrt(2))"]), "sqrt(2)");
}

#[test]
fn the_row_shows_the_domain_as_written() {
    assert_eq!(run(&["f(x) := x^2, 0 <= x <= 3"]), "f(x) = x^2, 0 <= x <= 3");
    assert_eq!(run(&["f(x) := x^2, x ∈ [0, 5⟩"]), "f(x) = x^2, 0 <= x < 5");
}

#[test]
fn a_domain_name_that_does_not_match_the_function_is_refused() {
    assert_eq!(run(&["f(x) := x^2, D_g = [0, 5⟩"]), "ERR parse.domainName");
    assert_eq!(run(&["f(x) := x^2, y > 1"]), "ERR parse.domainVariable");
}

#[test]
fn false_solutions_are_removed_by_the_domain() {
    let f = "f(x) := x^2, 0 <= x <= 3";
    assert_eq!(run(&[f, "Løs(f(x) = 16)"]), "{}");
    assert_eq!(run(&[f, "Løs(f(x) = 4)"]), "{x = 2}");
    // Åpen ende: nullpunktet ved 0 er ikke med.
    assert_eq!(run(&["f(x) := x^2 - 4x, 0 < x < 5", "Løs(f(x) = 0)"]), "{x = 4}");
    assert_eq!(run(&["f(x) := (x-1)^2, 0 <= x < 1", "Nullpunkt(f)"]), "{}");
    assert_eq!(run(&[f, "Nullpunkt(f)"]), "{x = 0}");
}

#[test]
fn only_a_closed_end_is_an_extremum() {
    // Begge ender lukket.
    assert_eq!(
        run(&["f(x) := x^2, 0 <= x <= 3", "Ekstremalpunkt(f)"]),
        "{Bunnpunkt = (0, 0), Toppunkt = (3, 9)}"
    );
    assert_eq!(
        run(&["f(x) := 5 - (x-2)^2, 0 <= x <= 1", "Ekstremalpunkt(f)"]),
        "{Bunnpunkt = (0, 1), Toppunkt = (1, 4)}"
    );
    // Åpen ende er aldri et punkt: bare det indre bunnpunktet er igjen.
    assert_eq!(run(&["f(x) := x^2 - 4x, 0 < x < 5", "Ekstremalpunkt(f)"]), "{Bunnpunkt = (2, -4)}");
    // Åpen høyre ende, lukket venstre.
    assert_eq!(run(&["f(x) := (x-1)^2, 0 <= x < 1", "Ekstremalpunkt(f)"]), "{Toppunkt = (0, 1)}");
    // Uendelig ende er heller ikke et punkt.
    assert_eq!(run(&["f(x) := ln(x) - x, x > 0", "Ekstremalpunkt(f)"]), "{Toppunkt = (1, -1)}");
}

#[test]
fn a_function_with_a_domain_is_still_differentiable() {
    assert_eq!(run(&["f(x) := 5 - (x-2)^2, 0 <= x <= 1", "Deriver(f)"]), "-2*x + 4");
}

mod in_explore {
    use skolecas_api::{InputResult, Session};

    fn make(s: &mut Session, text: &str) {
        match s.eval_input(text) {
            InputResult::Ok { .. } => {}
            other => panic!("{text}: {other:?}"),
        }
    }

    fn shown(s: &Session) -> String {
        let all: Vec<String> = s
            .objects()
            .into_iter()
            .filter(|o| o.name.as_deref() != Some("f"))
            .map(|o| {
                format!(
                    "{} = {}",
                    o.text,
                    o.result.iter().map(|r| format!("{r:?}")).collect::<String>()
                )
            })
            .collect();
        all.join(" | ")
    }

    #[test]
    fn open_ends_of_the_graph_are_no_points() {
        let mut s = Session::new();
        make(&mut s, "f(x) = x + 1, 0 <= x < 5");
        make(&mut s, "Ekstremalpunkt(f)");
        // Bunnpunktet ved det lukkede venstre endepunktet; den åpne enden ved 5 er ikke med.
        let shown = shown(&s);
        assert!(shown.contains("(0, 1)"), "{shown}");
        assert!(!shown.contains("(5, 6)"), "{shown}");
    }

    #[test]
    fn roots_are_taken_inside_the_domain_only() {
        let mut s = Session::new();
        make(&mut s, "f(x) = x^2 - 4, x > 0");
        make(&mut s, "Nullpunkt(f)");
        let shown = shown(&s);
        assert!(shown.contains("(2, 0)"), "{shown}");
        assert!(!shown.contains("-2"), "{shown}");
    }
}
