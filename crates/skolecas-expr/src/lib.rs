//! Lexer, parser, AST og utskrift (tekst + LaTeX) for SkoleCAS.
//!
//! ```
//! let e = skolecas_expr::parse("2x^2 + √x").unwrap();
//! assert_eq!(skolecas_expr::to_text(&e), "2*x^2 + sqrt(x)");
//! assert_eq!(skolecas_expr::to_latex(&e), r"2 x^{2} + \sqrt{x}");
//! ```
//!
//! # Grammatikk
//!
//! Presedens, fra svakest til sterkest:
//!
//! 1. `or` / `eller` / `∨`
//! 2. `and` / `og` / `∧` / `&&`
//! 3. `not` / `ikke` / `¬` / prefiks-`!`
//! 4. `=`, `==`, `<`, `<=`, `>`, `>=`, `!=` (`≤ ≥ ≠`). `1 < x < 5` blir to ulikheter med `and`.
//! 5. `+`, `-`
//! 6. `*`, `/` og implisitt multiplikasjon, venstreassosiativt: `1/2x` er `(1/2)*x`.
//! 7. unær minus: `-x^2` er `-(x^2)`; `√2x` er `sqrt(2)*x`.
//! 8. `^` (høyreassosiativ): `2^-x` er `2^(-x)`.
//! 9. postfiks `!`, `%`, `°`, `²`: `-x!` er `-(x!)`, `x²!` er `(x^2)!`.
//!
//! # Navn
//!
//! * Kjente funksjoner (`sin`, `ln`, `sqrt` …) og navn i [`ParseContext`] leses som hele ord.
//! * Ord på minst tre tegn med stor forbokstav og minst én liten bokstav (`Linje`, `Sirkel`) er
//!   hele navn (kommandoer).
//! * Andre ord deles: `xy` er `x*y`, `xsin(x)` er `x*sin(x)`, `pix` er `π*x`.
//! * Siffer og indeks hører til bokstaven foran: `x1`, `a_12`, `a_{ij}`.
//! * `bokstav(`: `a b c d k m n t x y z`, greske bokstaver og konstanter gir multiplikasjon;
//!   alle andre bokstaver gir funksjonskall. [`ParseContext`] overstyrer begge veier.
//! * `e` og `i` er konstanter. Vitenskapelig notasjon finnes ikke: `2e` er `2*e`.
//!
//! # `=` og `:=`
//!
//! `navn: verdi` er også en tilordning, og er måten å navngi en likning eller ulikhet på
//! (`k: x^2 + y^2 = 4`); kanonisk tekst bruker kolon for slike.
//!
//! På øverste nivå blir `navn = verdi` en tilordning når navnet er et symbol eller et
//! funksjonshode med bare variabler (`a = 3`, `A = (1, 2)`, `f(x) = x^2`), unntatt når navnet er
//! `x`, `y` eller `z`. Alt annet er en likning (`y = 2x + 1`, `x^2 = 4`, `f(2) = 4`).
//! `:=` er alltid tilordning, `==` alltid likning.
//!
//! # Parenteser
//!
//! `(a)` gruppering, `(a, b)` punkt/vektor, `{a, b}` liste, `[[1, 2], [3, 4]]` matrise,
//! `[a, b]`, `⟨a, b⟩`, `[a, b⟩`, `[a, b)`, `(a, b]` intervall, `|x|` absoluttverdi.
//! Desimalskilletegn er punktum; komma skiller argumenter.
// unwrap/expect bare i src, ikke i hjelpekode under tests/ og examples/ (S13, orkestratorens forslag).
#![warn(clippy::unwrap_used, clippy::expect_used)]

mod ast;
mod builtins;
mod decimal_comma;
mod error;
mod eval;
mod latex;
#[allow(
    clippy::expect_used,
    reason = "lexeren var et eget spor mens lintet kom på; to treff i words.rs gjenstår (S13)"
)]
mod lexer;
pub mod lexical;
mod message;
mod number;
mod parser;
mod text;

pub use ast::{BinaryOp, Constant, Expr, Piece, RelOp, UnaryOp};
pub use builtins::{
    builtin_function_names, constant_names, gives_angle, is_builtin_function, takes_angle,
};
pub use decimal_comma::{DecimalComma, find_decimal_comma};
pub use error::{ParseError, Span};
pub use eval::{BindVar, EmptyEnv, Env, EvalError, eval_f64, gamma};

pub mod combinatorics;
pub mod commands;
pub mod domain;
pub mod format;
pub mod pieces;
pub mod polynomial;
pub mod sequence;
pub use latex::{cases_block, fenced, is_equation_set, to_latex};
pub use lexer::ParseContext;
pub use message::{CATALOG_LANGUAGES, LanguageScope, Message, Param, language_scope, template};
pub use number::Number;
pub use parser::{TopEquality, as_check, parse, parse_stored, parse_with, top_level_equality};
pub use text::to_text;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_letter_names_are_calls() {
        let cases = [
            ("factorial(5)", "factorial(5)"),
            ("fakultet(5)", "factorial(5)"),
            ("Fakultet(5)", "Fakultet(5)"),
            ("2 factorial(n + 1)", "2*factorial(n + 1)"),
            ("faktoriser(x^2 - 1)", "faktoriser(x^2 - 1)"),
            ("løs(x = 1)", "løs(x = 1)"),
            ("nløs (x = 1)", "nløs(x = 1)"),
            ("summer(k; k, 1, 4)", "summer(k; k, 1, 4)"),
            ("produkt(k; k, 1, 4)", "produkt(k; k, 1, 4)"),
            ("delbrøk(1/x)", "delbrøk(1/x)"),
            ("Delbrøk(1/x)", "Delbrøk(1/x)"),
            ("PartialFractions(1/x)", "PartialFractions(1/x)"),
            ("tangent(1, x^2)", "tangent(1, x^2)"),
            // Uten parentes er det fortsatt bokstaver ganget sammen.
            ("los", "l*o*s"),
            ("limit + 1", "l*i*m*i*t + 1"),
        ];
        for (input, want) in cases {
            let e = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
            assert_eq!(to_text(&e), want, "{input}");
            assert_eq!(parse(&to_text(&e)).unwrap(), e, "{input}");
        }
        assert_eq!(eval_f64(&parse("factorial(5)").unwrap(), &EmptyEnv), Ok(120.0));
        assert_eq!(to_latex(&parse("fakultet(n)").unwrap()), "n!");
    }

    #[test]
    fn registered_commands_are_read_in_any_case() {
        let mut ctx = ParseContext::new();
        for name in ["Median", "NLøs", "RREF", "sum", "Sum"] {
            ctx.define_command(name);
        }
        ctx.define_variable("median_1");
        let read = |text: &str, ctx: &ParseContext| to_text(&parse_with(text, ctx).unwrap());
        for (input, want) in [
            ("median(x)", "Median(x)"),
            ("MEDIAN(x)", "Median(x)"),
            ("nløs(x)", "NLøs(x)"),
            ("rref(x)", "RREF(x)"),
            // Den innebygde funksjonen og kommandoen holdes fra hverandre.
            ("sum(x)", "sum(x)"),
            ("Sum(x)", "Sum(x)"),
            ("SUM(x)", "Sum(x)"),
            ("NCR(5, 2)", "nCr(5, 2)"),
        ] {
            assert_eq!(read(input, &ctx), want, "{input}");
        }
        // Brukerens egne navn går foran.
        let mut own = ctx.clone();
        own.define_variable("median");
        assert_eq!(read("median(2)", &own), "median*2");
        // En definisjon av et navn med små bokstaver er brukerens funksjon.
        assert_eq!(read("median(x) = x^2", &ctx), "median(x) = x^2");
    }
}
