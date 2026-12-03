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

mod ast;
mod builtins;
mod error;
mod eval;
mod latex;
mod lexer;
mod number;
mod parser;
mod text;

pub use ast::{BinaryOp, Constant, Expr, RelOp, UnaryOp};
pub use builtins::{builtin_function_names, constant_names, is_builtin_function};
pub use error::{ParseError, Span};
pub use eval::{BindVar, EmptyEnv, Env, EvalError, eval_f64, gamma};
pub use latex::to_latex;
pub use lexer::ParseContext;
pub use number::Number;
pub use parser::{parse, parse_with};
pub use text::to_text;
