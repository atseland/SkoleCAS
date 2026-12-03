//! Dokumentmodell, filformatet `.skcas`, gjenoppretting og tekstbasert eksport.
//!
//! Objekter lagres som kanonisk tekst og tolkes på nytt av den som laster dokumentet.
//! Denne craten kjenner derfor verken uttrykkstreet, geometrikjernen eller CAS-motoren.

mod error;
mod export;
mod file;
mod limits;
mod model;
mod recovery;
// --- custom tools ---
mod toolfile;

pub use error::DocError;
pub use export::{export_cas_rows_markdown, export_objects_csv};
pub use file::{
    FILE_EXTENSION, from_bytes, load, load_thumbnail, migrate, save, save_with_thumbnail,
    thumbnail_from_bytes, to_bytes, to_bytes_with_thumbnail, write_atomic,
};
// --- filer ---
pub use limits::{MAX_CAS_ROWS, MAX_CELLS, MAX_DOCUMENT_BYTES, MAX_FILE_BYTES, MAX_OBJECTS};
pub use model::{
    AngleUnit, Camera, CasMode, CasOutput, CasRow, Document, ExamMode, FormatVersion, GraphicsView,
    GridType, LabelMode, Labeling, Language, Layout, LineDash, Metadata, ObjectRecord, Panel,
    PointStyle, Rounding, RoundingMode, Settings, Style, SubApp, View3d, ViewportBounds, Views,
};
pub use recovery::{
    MAX_RECENT_FILES, RecentFiles, autosave_path, discard_autosave, recover_autosave, set_aside,
    write_autosave,
};
// --- filer ---
pub use file::remove_stale_temp_files;
// --- custom tools ---
pub use toolfile::{Archive, MAX_TOOL_BYTES, TOOL_EXTENSION, tools_from_bytes, tools_to_bytes};
