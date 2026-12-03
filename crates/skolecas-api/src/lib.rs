//! DTO-er og fasaden [`Session`] som frontend-kommandoene kaller.
//!
//! JSON-formen speiles i `ui/src/api.ts`; endres den ene, må den andre endres.

// Koblet opp for kommende arbeid, så avhengighetsretningen ligger fast.
use skolecas_doc as _;

mod dto;
mod grid;
mod session;

pub use dto::{DrawItem, DrawList, InputResult, ObjectDto, Style, Viewport};
pub use session::Session;
