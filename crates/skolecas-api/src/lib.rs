//! DTO-er og fasaden [`Session`] som frontend-kommandoene kaller.
//!
//! TypeScript-typene for JSON-formen skrives til `ui/src/generated/` (se [`contract`]).
//! Alle objekter ligger i [`skolecas_geo::Construction`]; CAS-radene regnes av den symbolske
//! motoren (`skolecas-cas`).
// unwrap/expect bare i src, ikke i hjelpekode under tests/ og examples/ (S13, orkestratorens forslag).
#![warn(clippy::unwrap_used, clippy::expect_used)]

mod a11y;
mod calculator;
pub use calculator::{CalcEntry, CalcRun};
mod flow;
pub use flow::DeleteReport;
pub use skolecas_doc::Language;
pub use skolecas_expr::{Message, Param, msg};
pub use skolecas_geo::Sliders;
mod custom_tools;
pub use custom_tools::{Candidate, InputInfo, Scope as ToolScope, ToolInfo, ToolShelves};
mod animate;
mod answers;
pub use answers::{AnswerRow, AnswerSection, AnswerView, FigureDto, OrphanAnswer};
mod appdata;
mod backup;
mod base64;
mod deep;
mod delivery;
pub use delivery::{DeliveryRow, DeliverySection, DeliveryTask, DeliveryView, HeaderDto};
mod raster;
pub use animate::{Animatable, AnimationFormat, AnimationRequest, Progress as AnimationProgress};
mod dynamics;
mod perspectives;
mod protocol;
mod templates;
mod trace;
pub use perspectives::{Perspective, Perspectives, Scope as PerspectiveScope};
pub use protocol::{Format as ProtocolFormat, Protocol, ProtocolStep};
pub use trace::TraceInfo;
mod camera;
mod cas_engine;
mod cas_names;
mod cas_points;
mod cas_rows;
mod cas_sequences;
pub mod commands_help;
mod conic;
pub mod contract;
mod document;
mod draw;
mod dto;
mod errors;
mod exam;
pub mod exam_policy;
mod export;
mod files;
mod format;
mod grid;
mod guard;
mod host;
mod labels;
mod legacy_names;
mod props;
mod python;
mod python_graphics;
mod region;
mod regression;
pub use regression::{DataReply, MODEL_KINDS, ModelFit, ModelKind, ModelOptions};
mod result;
mod settings;
mod settings_rpc;
mod svg;
pub use camera::OrbitState;
pub mod hypothesis;
mod object;
mod perf;
mod preserved;
pub mod probability;
pub mod rpc;
mod session;
mod shapes;
mod sheet;
mod snapshot;
mod solve_note;
mod space;
mod stats;
mod subtasks;
mod table;
mod tasks;
mod toolbox;
mod vector_form;
mod wire;

pub use a11y::{A11yObject, A11yView};
pub use appdata::{AppNotice, NoticeKind};
pub use conic::{ConicDto, ConicSubtype};
pub use dto::{CalcDto, CalcResult, CalcTranslation};
pub use dto::{
    CasMode, CasReading, CasResult, CasRowDto, CasStatus, DocumentState, DrawItem, DrawList,
    ErrorDto, Extremum, GraphicsFrame, InputResult, InterpretationDto, NextPickDto, ObjectDto,
    ObjectKind, PickDto, RecentDto, ResultLine, ResultSign, RowOfferDto, SliderDto, Style,
    SuggestionDto, SuggestionResult, ToolClick, ToolResult, ToolStatus, ValueDto, Viewport,
};
pub use exam::{ExamCounts, ExamEvent, ExamEventKind, ExamStatus, ExamSummary, exam_clock};
pub use exam_policy::ExamRules;
pub use export::ImageRequest;
pub use host::Host;
pub use props::{ObjectPatch, PropsDto};
pub use python_graphics::{
    MAX_POINTS as PYTHON_MAX_POINTS, PythonSent, PythonSeries, PythonSeriesDto, PythonThinned,
    SeriesKind,
};
pub use session::{Session, SurfaceKind, SweepPhase};
pub use settings::{
    AppSettings, DocSettings, LayoutState, PanelSize, ViewAck, ViewState, ViewUpdate,
};
pub use sheet::{CellDto, CellKind, SheetReply, SheetView};
pub use snapshot::{Known, ObjectList, RowAt, RowList, Snapshot};
pub use space::{SceneQuality, SpaceToolClick};
pub use stats::{BinDto, Model, OneVariable, Regression, StatRow, StatsReply};
pub use subtasks::{Subtask, SubtaskRow, Subtasks};
pub use table::{FunctionDto, ManualReply, ManualTable, TableDto, TableRow};
pub use tasks::{TaskDto, TaskList};
pub use toolbox::{ValueKind, ValueQuestion};

#[cfg(test)]
mod drawing_tests;
