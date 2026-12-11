//! Grensene i tolkingen: lange flate uttrykk skal virke, dype trær avvises uten å sprenge
//! stakken, og store tekster skal ikke ta urimelig tid.

use std::time::{Duration, Instant};

use skolecas_expr::{
    Expr, ParseContext, ParseError, parse, parse_stored, parse_with, to_latex, to_text,
};

fn numbers(count: usize) -> String {
    let items: Vec<String> = (0..count).map(|k| format!("{k}.5")).collect();
    format!("{{{}}}", items.join(", "))
}

// KJ-1: en liste er bred, ikke dyp.
#[test]
fn long_flat_lists_are_read() {
    for count in [600, 5000] {
        let e = parse(&numbers(count)).unwrap_or_else(|e| panic!("{count}: {e}"));
        assert_eq!(parse(&to_text(&e)).unwrap(), e, "{count}");
    }
    let points: Vec<String> = (0..5000).map(|k| format!("(A{k}, B{k})")).collect();
    parse(&format!("{{{}}}", points.join(", "))).expect("5000 punkter");
}

// KJ-1: kanonisk tekst er lengre enn det som skrives; selv den lengste inntastingen må kunne
// leses tilbake som lagret tekst.
#[test]
fn the_longest_inputs_can_be_read_back_as_stored_text() {
    for item in ["2x(x+1)", "sin x", "√x", "x²", "1<x<2", "|x|", "ab", "(1,2)"] {
        let accepted = |count: usize| parse(&format!("{{{}}}", vec![item; count].join(",")));
        // Den største lista av dette leddet som godtas.
        let (mut low, mut high) = (1, 200_000);
        while low + 1 < high {
            let middle = usize::midpoint(low, high);
            match accepted(middle) {
                Ok(_) => low = middle,
                Err(_) => high = middle,
            }
        }
        let e = accepted(low).unwrap();
        assert!(low >= 5000, "{item}: bare {low} ledd");
        let stored = parse_stored(&to_text(&e), &ParseContext::default());
        assert_eq!(stored.unwrap_or_else(|error| panic!("{item}: {error}")), e);
    }
}

fn on_small_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(2 * 1024 * 1024).spawn(f).unwrap().join().unwrap();
}

/// Venstrekjeder som ikke øker nøstingen i parseren.
fn deep_chains(links: usize) -> Vec<(&'static str, String)> {
    let nested = |inner: &str, wrap: &dyn Fn(String) -> String| {
        (0..90).fold(inner.to_owned(), |e, _| wrap(e))
    };
    vec![
        ("fakultet", format!("x{}", "!".repeat(links))),
        ("sum", format!("1{}", "+1".repeat(links))),
        ("potens", format!("x{}", " ²".repeat(links))),
        ("faktorer", "x ".repeat(links)),
        ("ulikheter", format!("1{}", "<1".repeat(links))),
        ("argument uten parentes", format!("sin {}", "a ".repeat(links))),
        // Hver parentes holder en kjede, og kjedene legger seg oppå hverandre.
        ("nøstede kjeder", nested("x", &|e| format!("({e}{})", "!".repeat(links / 90 + 1)))),
    ]
}

// KJ-22
#[test]
fn deep_left_chains_are_refused() {
    on_small_stack(|| {
        for (what, text) in deep_chains(5000) {
            let error = parse(&text).expect_err(what);
            assert!(
                error.message.to_string().contains("nivåer")
                    || error.message.to_string().contains("for langt"),
                "{what}: {error}"
            );
        }
    });
}

/// Tolk, skriv kanonisk og les tilbake med `read_back`.
fn round_trips(what: &str, text: String, read_back: fn(&str) -> Result<Expr, ParseError>) {
    let e = parse(&text).unwrap_or_else(|e| panic!("{what}: {e}"));
    let copy = e.clone();
    let again = read_back(&to_text(&copy)).unwrap_or_else(|error| panic!("{what}: {error}"));
    assert_eq!(again, e, "{what}");
    assert!(!to_latex(&e).is_empty());
    let _ = e.free_symbols();
    let _ = skolecas_expr::eval_f64(&e, &skolecas_expr::EmptyEnv);
}

fn flat_chains(links: usize) -> [(&'static str, String); 3] {
    [
        ("fakultet", format!("x{}", "!".repeat(links))),
        ("sum", format!("1{}", "+1".repeat(links / 2))),
        ("faktorer", "x ".repeat(links)),
    ]
}

fn stored(text: &str) -> Result<Expr, ParseError> {
    parse_stored(text, &ParseContext::default())
}

// KJ-22: vanlige lengder tåler en tråd med standardstakk, også uten optimalisering.
#[test]
fn long_chains_survive_a_default_thread() {
    on_small_stack(|| {
        for (what, text) in flat_chains(450) {
            round_trips(what, text, parse);
        }
    });
}

// KJ-22: de dypeste trærne som godtas. Så dype trær trenger stor stakk uten optimalisering;
// motortråden og filarbeidet har det.
#[test]
fn the_deepest_accepted_chains_round_trip() {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            for (what, text) in flat_chains(999) {
                round_trips(what, text, stored);
            }
            // Kanonisk tekst får en parentes per ledd: `((x^2)^2)^2`.
            round_trips("hevede eksponenter", format!("x{}", " ²".repeat(998)), stored);
        })
        .unwrap()
        .join()
        .unwrap();
}

fn quickly(what: &str, f: impl FnOnce()) {
    let start = Instant::now();
    f();
    let spent = start.elapsed();
    assert!(spent < Duration::from_secs(5), "{what} tok {spent:?}");
}

// KJ-21
#[test]
fn large_texts_do_not_take_quadratic_time() {
    // Ubalanserte parenteser etter den ukjente funksjonen.
    quickly("y(", || assert!(parse(&format!("y'{}", "+y(".repeat(65_000))).is_err()));
    // Balanserte, nøstede kall av den ukjente.
    quickly("y(y(", || {
        let n = 20_000;
        let text = format!("y'+{}1{}", "y(".repeat(n), ")".repeat(n));
        assert!(parse(&text).is_err());
    });
    quickly("parametre", || {
        let params: Vec<String> = (0..25_000).map(|k| format!("a{k}")).collect();
        let _ = parse(&format!("f({}) = 1", params.join(",")));
    });
    quickly("enormt", || assert!(parse(&"1+".repeat(5_000_000)).is_err()));
}

// KJ-4: et tomt navn matcher alt med lengde null, og delingen av ord sto stille.
#[test]
fn empty_names_do_not_hang_the_lexer() {
    let mut ctx = ParseContext::new();
    ctx.define_variable("");
    ctx.define_function("");
    ctx.define_point("");
    assert_eq!(to_text(&parse_with("qq", &ctx).unwrap()), "q*q");
}

// KJ-21: delingen av et ukjent ord gikk gjennom alle navnene for hver bit.
#[test]
fn long_words_are_split_quickly_among_many_names() {
    let mut ctx = ParseContext::new();
    for k in 0..3000 {
        ctx.define_variable(format!("p_{k}"));
    }
    ctx.define_variable("qq");
    assert_eq!(to_text(&parse_with("qqq", &ctx).unwrap()), "qq*q");
    quickly("langt ord", || assert!(parse_with(&"z".repeat(100_000), &ctx).is_err()));
}

// Parserens egen rekursjon i lagret tekst går helt til grensen, også uten optimalisering.
#[test]
fn the_deepest_stored_nesting_is_read_on_a_large_stack() {
    let nested = |open: &str, count: usize| format!("{}x{}", open.repeat(count), ")".repeat(count));
    std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(move || {
            for text in [nested("(", 1599), nested("-(", 750), nested("1+(", 750)] {
                stored(&text).unwrap_or_else(|e| panic!("{}: {e}", &text[..6]));
            }
            assert!(stored(&nested("(", 1700)).is_err());
        })
        .unwrap()
        .join()
        .unwrap();
}

// KJ-22: minusene i `sin^---x(…)` er også nivåer i treet.
#[test]
fn negated_function_exponents_count_as_levels() {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let text = format!("sin^{}x(x){}", "-".repeat(1400), "!".repeat(1400));
            let error = stored(&text).expect_err("2800 nivåer");
            assert!(error.message.to_string().contains("nivåer"), "{error}");
            stored(&format!("sin^{}x(x)", "-".repeat(1400))).expect("1400 nivåer");
        })
        .unwrap()
        .join()
        .unwrap();
}
