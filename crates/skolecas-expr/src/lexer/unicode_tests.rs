//! E27: lexeren skjærer inndata på byteindeks. Testen setter sammen æ/ø/å, hevet og senket skrift,
//! greske bokstaver, emoji og kombinerende tegn rundt og inni tall, tekster, navn, indekser og
//! `dy/dx`, og krever at verken `lex` eller `parse_with` får panikk, og at hvert spenn i tokens og
//! feil ligger på tegngrenser. Ingen `proptest` i workspacet, så kombinasjonene er faste: alle par
//! og tripler av bitene, og lengre strenger fra en enkel xorshift med fast frø.

use super::{ParseContext, lex};
use crate::{Span, parse_with};

const PIECES: &[&str] = &[
    "0", "12", "3.5", ".", "\"", "\\", "_", "{", "}", "'", "d", "/", "^2", "²", "³", "⁻", "ⁿ", "₁",
    "æ", "ø", "Å", "α", "π", "😀", "e\u{301}", "x", "(", ")", " ", "=", "≤", "−", ":=",
];

fn contexts() -> Vec<ParseContext> {
    let mut named = ParseContext::new();
    for name in ["æble", "fø", "Ål", "α₁", "x😀"] {
        named.define_variable(name);
    }
    named.define_function("gå");
    named.define_point("Ø");
    named.read_numbered_names_as_factors();
    vec![ParseContext::new(), named]
}

fn on_boundary(src: &str, span: Span, what: &str) {
    assert!(
        span.start <= span.end
            && span.end <= src.len()
            && src.is_char_boundary(span.start)
            && src.is_char_boundary(span.end),
        "{what} {span:?} er ikke på tegngrense i {src:?}",
    );
}

fn check(src: &str, ctx: &ParseContext) {
    match lex(src, ctx) {
        Ok(tokens) => tokens.iter().for_each(|t| on_boundary(src, t.span, "token")),
        Err(e) => on_boundary(src, e.span, "lexerfeil"),
    }
    if let Err(e) = parse_with(src, ctx) {
        on_boundary(src, e.span, "parserfeil");
    }
}

#[test]
fn all_pairs_and_triples_lex_and_parse_without_panic() {
    for ctx in contexts() {
        for a in PIECES {
            for b in PIECES {
                check(&format!("{a}{b}"), &ctx);
                for c in PIECES {
                    check(&format!("{a}{b}{c}"), &ctx);
                }
            }
        }
    }
}

#[test]
fn longer_mixed_strings_lex_and_parse_without_panic() {
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for ctx in contexts() {
        for _ in 0..3000 {
            let len = next() % 16 + 4;
            let src: String =
                (0..len).map(|_| PIECES[(next() % PIECES.len() as u64) as usize]).collect();
            check(&src, &ctx);
        }
    }
}

/// Mer enn `SCANNED_SPLITS` deler i ett ukjent ord tar veien om `Known::longest_prefix`.
#[test]
fn long_unknown_words_split_on_char_boundaries() {
    for ctx in contexts() {
        for piece in ["æ", "αø", "Ålx", "e\u{301}", "fø"] {
            check(&piece.repeat(80), &ctx);
            check(&format!("2{}²", piece.repeat(80)), &ctx);
        }
    }
}

/// Stedene kartleggingen pekte på (`literals.rs` tall og tekst, `words.rs` ord og indeks), med
/// tegn på flere byte rett før og etter.
#[test]
fn named_places_keep_their_meaning_with_multibyte_neighbours() {
    let ctx = ParseContext::new();
    for src in [
        "æ3.5ø",
        "3.5æ",
        "\"æøå 😀\"",
        "\"\\æ\"",
        "\"æ",
        "ø_{æ}",
        "x_{α}²",
        "x_æ",
        "x_😀",
        "x_{😀}",
        "α2²",
        "d²y/dx²",
        "dæ/dx",
        "😀 + 1",
        "2⁻³",
    ] {
        check(src, &ctx);
    }
    let text = lex("\"æøå 😀\"", &ctx).expect("tekst");
    assert_eq!(text[0].tok, super::Tok::Str("æøå 😀".to_owned()));
}
