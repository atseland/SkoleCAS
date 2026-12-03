//! DTO-er og fasaden [`Session`] som frontend-kommandoene kaller.
//!
//! TypeScript-typene for JSON-formen skrives til `ui/src/generated/` (se [`contract`]).
//! Alle objekter ligger i [`skolecas_geo::Construction`]; den symbolske motoren kobles på gjennom
//! [`Cas`].

// Koblet opp for kommende arbeid, så avhengighetsretningen ligger fast.
use skolecas_num as _;

// --- a11y ---
mod a11y;
// --- /a11y ---
mod calculator;
// --- utklipp og flyt ---
mod clipboard;
mod flow;
pub use flow::DeleteReport;
// --- custom tools ---
mod custom_tools;
pub use custom_tools::{Candidate, InputInfo, Scope as ToolScope, ToolInfo, ToolShelves};
// --- /custom tools ---
// --- animation export ---
mod animate;
// --- filer ---
mod appdata;
mod deep;
// --- /filer ---
mod raster;
pub use animate::{Animatable, AnimationFormat, AnimationRequest, Progress as AnimationProgress};
// --- /animation export ---
// --- dynamics ---
mod dynamics;
mod perspectives;
mod protocol;
mod templates;
mod trace;
pub use perspectives::{Perspective, Perspectives, Scope as PerspectiveScope};
pub use protocol::{Format as ProtocolFormat, Protocol, ProtocolStep};
pub use trace::TraceInfo;
// --- /dynamics ---
mod cas_engine;
mod cas_rows;
// --- help ---
pub mod commands_help;
// --- /help ---
mod document;
mod draw;
mod dto;
mod errors;
// --- settings/export/exam ---
mod exam;
mod exam_policy;
mod export;
mod labels;
// --- kommandonavn ---
mod legacy_names;
mod props;
mod region;
mod result;
mod settings;
mod settings_rpc;
mod svg;
// --- /settings/export/exam ---
mod format;
mod grid;
// --- skall ---
mod guard;
// --- /skall ---
pub mod contract;
mod host;
// --- conic ---
mod conic;
// --- /conic ---
// --- camera ---
mod camera;
pub use camera::OrbitState;
// --- /camera ---
// --- vector form ---
mod vector_form;
// --- /vector form ---
// --- probability ---
pub mod hypothesis;
pub mod probability;
// --- /probability ---
mod object;
// --- ytelse ---
mod perf;
// --- /ytelse ---
pub mod rpc;
mod seams;
mod session;
// --- 3d ---
mod snapshot;
mod space;
// --- sheet ---
mod sheet;
mod stats;
mod table;

// --- a11y ---
pub use a11y::{A11yObject, A11yView};
// --- /a11y ---
pub use appdata::AppNotice;
pub use cas_engine::SymbolicCas;
pub use dto::{
    CasMode, CasResult, CasRowDto, CasStatus, DocumentState, DrawItem, DrawList, ErrorDto,
    Extremum, InputResult, ObjectDto, ObjectKind, ObjectPatch, PickDto, RecentDto, ResultLine,
    ResultSign, SliderDto, Style, SuggestionDto, SuggestionResult, ToolClick, ToolResult,
    ToolStatus, ValueDto, Viewport,
};
pub use host::Host;
pub use seams::{Cas, Definition, Definitions, Engines, NoCas};
pub use session::Session;
pub use snapshot::{Known, Snapshot};
// --- conic ---
pub use conic::ConicDto;
// --- calc ---
pub use dto::{CalcDto, CalcResult};
// --- settings/export/exam ---
pub use exam::{ExamCounts, ExamEvent, ExamEventKind, ExamStatus, ExamSummary, exam_clock};
pub use export::ImageRequest;
pub use props::{PropsDto, PropsPatch, PropsResult};
pub use settings::{AppSettings, DocSettings, LayoutState, PanelSize, ViewState, ViewUpdate};
// --- /settings/export/exam ---
// --- sheet ---
pub use sheet::{CellDto, SheetReply, SheetView};
pub use stats::{BinDto, Model, OneVariable, Regression, StatRow, StatsReply};
pub use table::{FunctionDto, ManualReply, ManualTable, TableDto, TableRow};
// --- 3d ---
pub use space::{SceneQuality, SpaceToolClick};
