//! Regneark: celler, referanser, formler og omregning.
//!
//! ```
//! use skolecas_expr::EmptyEnv;
//! use skolecas_sheet::{CellRef, Sheet, Value};
//!
//! let at = |s: &str| s.parse::<CellRef>().unwrap();
//! let mut sheet = Sheet::new();
//! sheet.set(at("A1"), "2", &EmptyEnv);
//! sheet.set(at("A2"), "3.5", &EmptyEnv);
//! sheet.set(at("B1"), "=Sum(A1:A2)^2", &EmptyEnv);
//! assert_eq!(sheet.value(at("B1")), &Value::Number(30.25));
//! ```
//!
//! # Celleinnhold
//!
//! * tomt: ingen verdi
//! * tall, med desimalpunktum (`3,5` er tekst)
//! * `=formel`
//! * `'tekst` (apostrofen tvinger tekst), ellers er alt annet tekst
//!
//! # Formler
//!
//! Formler tolkes av `skolecas-expr`. Cellereferanser skrives med store bokstaver (`A1`, `$A$1`,
//! `A$1`) og områder som `A1:B5`. Semikolon kan brukes som argumentskille og `<>` for ulik. Desimalskilletegnet i
//! formler er punktum. Cellenavn skygger for objekter i appen med samme navn.
//!
//! Formler har ingen tallform med E. Et tall satt rett inntil `e` eller `E` og siffer (`=1E3`,
//! `=2e-1`) er en feil som foreslår produktet (`1*E3`) eller tallet (`1000`); `=2A1` er fortsatt
//! `2` ganger `A1`.
//!
//! Funksjoner (norske og engelske navn, uavhengig av store og små bokstaver): `Sum`/`Summer`,
//! `Mean`/`Snitt`/`Gjennomsnitt`/`Average`, `Median`, `Min`, `Max`/`Maks`, `Count`/`Antall`,
//! `Stdav`/`Stdev` (utvalg), `Stdavp`/`Stdevp` (populasjon), `Variance`/`Varians` (utvalg),
//! `Variancep`/`Variansp`, `Q1`/`Kvartil1`, `Q3`/`Kvartil3`, `CountIf`/`AntallHvis`,
//! `If`/`Hvis`.
//!
//! I `AntallHvis(område, vilkår)` er vilkåret en tekst (`">=4"`, `"<>0"`, `"ja"`), et uttrykk
//! i `x` (`x > 4`) eller en verdi som cellene skal være lik.
//!
//! # Eksterne navn
//!
//! Alle metoder som regner om tar et [`Env`](skolecas_expr::Env) for navn utenfor regnearket
//! (f.eks. en glider `a`). Gi det samme miljøet hver gang, og kall
//! [`Sheet::recalculate_external`] når et eksternt objekt endres.
// unwrap/expect bare i src, ikke i hjelpekode under tests/ og examples/ (S13, orkestratorens forslag).
#![warn(clippy::unwrap_used, clippy::expect_used)]

mod aggregate;
mod csv;
mod edit;
mod error;
mod format;
mod formula;
mod functions;
mod patch;
mod refs;
mod scan;
mod sheet;
mod statistics;
mod storage;

pub use csv::{CsvOptions, comma_numbers};
pub use edit::Clip;
pub use error::{CellError, SheetError};
pub use format::{Align, CellFormat};
pub use functions::function_names;
pub use patch::SheetPatch;
pub use refs::{CellRange, CellRef, MAX_COLS, MAX_ROWS, column_index, column_name};
pub use sheet::{GraphNode, Segment, Sheet, Value, comma_number, parse_number, strongly_connected};
