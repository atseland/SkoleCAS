//! Dokumentmodell, filformatet `.skcas`, gjenoppretting og tekstbasert eksport.
//!
//! Objekter lagres som kanonisk tekst og tolkes på nytt av den som laster dokumentet.
//! Denne craten kjenner derfor verken uttrykkstreet, geometrikjernen eller CAS-motoren.
// unwrap/expect bare i src, ikke i hjelpekode under tests/ og examples/ (S13, orkestratorens forslag).
#![warn(clippy::unwrap_used, clippy::expect_used)]

mod error;
mod export;
mod file;
mod limits;
mod model;
mod python;
mod recovery;
mod toolfile;

pub use error::DocError;
pub use export::{export_cas_rows_markdown, export_objects_csv};
pub use file::remove_stale_temp_files;
pub use file::{FILE_EXTENSION, from_bytes, load, save, to_bytes, write_atomic};
pub use limits::{
    MAX_ANSWER_CHARS, MAX_CELLS, MAX_HEADER_CHARS, MAX_PYTHON_FILE_BYTES, MAX_TASK_NAME_CHARS,
    MAX_TASKS, is_subtask_letter,
};
pub use model::{
    AngleUnit, AnswerForm, Camera, CasMode, CasOutput, CasRow, Document, FormatVersion,
    GraphicsView, GridType, Header, Interpretation, LabelMode, Labeling, Language, Layout,
    LineDash, Metadata, ObjectRecord, Panel, PointStyle, Rounding, RoundingMode, Settings, Style,
    SubApp, SurfaceContent, Task, UnknownFields, View3d, ViewportBounds, Views,
};
pub use python::{
    FILE_TYPES as PYTHON_FILE_TYPES, MAIN_PROGRAM as PYTHON_MAIN, PythonProgram,
    valid_file_name as valid_python_file_name,
};
pub use recovery::{
    MAX_RECENT_FILES, RecentFiles, autosave_path, discard_autosave, recover_autosave, set_aside,
    write_autosave,
};
pub use toolfile::{Archive, MAX_TOOL_BYTES, TOOL_EXTENSION, tools_from_bytes, tools_to_bytes};
