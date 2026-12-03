//! DTO-er og fasaden [`Session`] som frontend-kommandoene kaller.
//!
//! JSON-formen speiles i `ui/src/api.ts`; endres den ene, må den andre endres.
//! Motorene (cas, num, geo, doc) kobles på gjennom trait-ene i [`Engines`].

// Koblet opp for kommende arbeid, så avhengighetsretningen ligger fast.
use skolecas_cas as _;
use skolecas_doc as _;
use skolecas_geo as _;
use skolecas_num as _;

mod cas_rows;
mod draw;
mod dto;
mod format;
mod grid;
mod seams;
mod session;
mod store;

pub use dto::{
    CasMode, CasResult, CasRowDto, CasStatus, DocumentState, DrawItem, DrawList, ErrorDto,
    InputResult, ObjectDto, ObjectKind, ObjectPatch, SliderDto, Style, SuggestionDto, ToolClick,
    ValueDto, Viewport,
};
pub use seams::{
    Analyzer, Cas, Definition, Definitions, Engines, Geometry, NoCas, NoGeometry, NoStorage,
    Sampler, SavedCasRow, SavedDocument, SavedObject, Storage, StubAnalyzer, UniformSampler,
};
pub use session::Session;
