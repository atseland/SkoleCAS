//! DTO-er og fasaden [`Session`] som frontend-kommandoene kaller.
//!
//! JSON-formen speiles i `ui/src/api.ts`; endres den ene, må den andre endres.
//! Alle objekter ligger i [`skolecas_geo::Construction`]; den symbolske motoren kobles på gjennom
//! [`Cas`].

// Koblet opp for kommende arbeid, så avhengighetsretningen ligger fast.
use skolecas_num as _;

mod calculator;
mod cas_engine;
mod cas_rows;
mod document;
mod draw;
mod dto;
mod errors;
mod format;
mod grid;
mod host;
// --- probability ---
pub mod hypothesis;
pub mod probability;
// --- /probability ---
mod object;
pub mod rpc;
mod seams;
mod session;
// --- 3d ---
mod space;
// --- sheet ---
mod sheet;
mod stats;
mod table;

pub use cas_engine::SymbolicCas;
pub use dto::{
    CasMode, CasResult, CasRowDto, CasStatus, DocumentState, DrawItem, DrawList, ErrorDto,
    InputResult, ObjectDto, ObjectKind, ObjectPatch, PickDto, RecentDto, SliderDto, Style,
    SuggestionDto, ToolClick, ToolResult, ToolStatus, ValueDto, Viewport,
};
pub use host::Host;
pub use seams::{Cas, Definition, Definitions, Engines, NoCas};
pub use session::Session;
// --- calc ---
pub use dto::{CalcDto, CalcResult};
// --- sheet ---
pub use sheet::{CellDto, SheetReply, SheetView};
pub use stats::{BinDto, Model, OneVariable, Regression, StatRow, StatsReply};
pub use table::{FunctionDto, ManualReply, ManualTable, TableDto, TableRow};
// --- 3d ---
pub use space::{SceneQuality, SpaceToolClick};
