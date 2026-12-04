//! Regnearket: DTO-ene og kommandoene panelet bruker. Celleoperasjonene ligger i
//! `sheet/edit.rs`, utklippet i `sheet/clipboard.rs`, CSV-filene i `sheet/files.rs` og lagringen i
//! dokumentet i `sheet/storage.rs`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::{Message, msg};
use skolecas_geo::GeoError;
use skolecas_geo::spreadsheet::{Align, CellRange, CellRef, Sheet, Value as CellValue};

use crate::errors::geo_error;
use crate::wire::{arguments, reply};
use crate::{ErrorDto, Host};

pub(crate) mod clipboard;
mod edit;
pub(crate) mod files;
mod lists;
mod storage;

pub(crate) use lists::{list_of_cells, numeric_rows};
pub(crate) use storage::{read, write};

/// Flest celler ett utsnitt, en kopi eller en innliming kan omfatte.
const MAX_BLOCK: usize = 100_000;

/// Hva en celle inneholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CellKind {
    Number,
    Text,
    Error,
    Empty,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellDto {
    pub col: u16,
    pub row: u16,
    /// Råteksten, slik den står i formellinjen.
    pub input: String,
    /// Teksten cellen viser.
    pub text: String,
    pub kind: CellKind,
    pub bold: bool,
    /// `left`, `center`, `right` eller `auto`.
    pub align: Align,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetView {
    /// Cellene med innhold i utsnittet.
    pub cells: Vec<CellDto>,
    /// Antall rader og kolonner fra `A1` til siste celle med innhold.
    pub used_rows: u16,
    pub used_cols: u16,
    /// `(kolonne, bredde)` for kolonner med annen bredde enn standard.
    pub widths: Vec<(u16, u16)>,
}

/// En celle, 0-basert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CellPos {
    pub col: u16,
    pub row: u16,
}

/// En merking: cellen det skrives i, og den andre enden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SheetSelection {
    pub active: CellPos,
    pub end: CellPos,
}

/// Tolk en adresse brukeren har skrevet, som `B3` eller `c4:$A$1`, med endene slik de står.
/// `None` når den ikke er gyldig.
pub(crate) fn typed_selection(text: &str) -> Option<SheetSelection> {
    let (active, end) = text.split_once(':').unwrap_or((text, text));
    let cell = |t: &str| t.parse::<CellRef>().ok().map(|c| CellPos { col: c.col(), row: c.row() });
    Some(SheetSelection { active: cell(active)?, end: cell(end)? })
}

/// Svaret på en endring som kan avvises.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SheetReply {
    pub error: Option<ErrorDto>,
}

fn failed(e: &GeoError) -> ErrorDto {
    match e {
        GeoError::Cycle => msg!("sheetCircular").into(),
        other => geo_error(other, None).into(),
    }
}

fn outcome(result: Result<(), ErrorDto>) -> SheetReply {
    SheetReply { error: result.err() }
}

pub(crate) fn parse_range(text: &str) -> Result<CellRange, ErrorDto> {
    text.parse().map_err(|_| ErrorDto::from(msg!("sheetRange")))
}

pub(crate) fn block(range: CellRange) -> Result<CellRange, ErrorDto> {
    if usize::from(range.width()) * usize::from(range.height()) <= MAX_BLOCK {
        Ok(range)
    } else {
        Err(ErrorDto::from(msg!("sheetTooLarge")))
    }
}

pub(crate) const TOO_LARGE: GeoError = GeoError::InvalidDefinition(msg!("sheet.doesNotFit"));

/// Delen av området som kan ha innhold.
fn used_part(sheet: &Sheet, range: CellRange) -> Vec<CellRef> {
    sheet.cells().filter(|c| range.contains(*c)).collect()
}

fn cell_dto(sheet: &Sheet, c: CellRef) -> CellDto {
    let format = sheet.format(c);
    CellDto {
        col: c.col(),
        row: c.row(),
        input: sheet.input(c).to_owned(),
        text: sheet.display_with(c, crate::format::precision()),
        kind: match sheet.value(c) {
            CellValue::Empty => CellKind::Empty,
            CellValue::Number(_) => CellKind::Number,
            CellValue::Text(_) => CellKind::Text,
            CellValue::Error(_) => CellKind::Error,
        },
        bold: format.bold,
        align: format.align,
    }
}

// Kommandoer.

#[derive(Deserialize)]
struct Window {
    row: u16,
    rows: u16,
    col: u16,
    cols: u16,
}

#[derive(Deserialize)]
struct Cell {
    cell: String,
}

#[derive(Deserialize)]
struct Typed {
    text: String,
}

#[derive(Deserialize)]
struct Set {
    cell: String,
    text: String,
}

#[derive(Deserialize)]
struct Range {
    range: String,
}

#[derive(Deserialize)]
struct Copy {
    range: String,
    inputs: bool,
}

#[derive(Deserialize)]
struct CopyPaste {
    source: String,
    destination: String,
}

#[derive(Deserialize)]
struct Fill {
    source: String,
    down: bool,
    count: u16,
}

#[derive(Deserialize)]
struct Structure {
    rows: bool,
    delete: bool,
    at: u16,
    count: u16,
}

#[derive(Deserialize)]
struct Width {
    col: u16,
    width: Option<u16>,
}

#[derive(Deserialize)]
struct Bold {
    range: String,
    bold: bool,
}

#[derive(Deserialize)]
struct List {
    range: String,
    points: bool,
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("sheet_")
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    let s = &mut host.session;
    match command {
        "sheet_view" => {
            let a: Window = arguments(args)?;
            reply(s.sheet_view(a.row, a.rows, a.col, a.cols))
        }
        "sheet_address" => reply(typed_selection(&arguments::<Typed>(args)?.text)),
        "sheet_cell" => reply(s.sheet_cell(&arguments::<Cell>(args)?.cell)?),
        "sheet_set" => {
            let a: Set = arguments(args)?;
            reply(outcome(s.sheet_set(&a.cell, &a.text)))
        }
        "sheet_clear" => reply(outcome(s.sheet_clear(&arguments::<Range>(args)?.range))),
        "sheet_use_points" => reply(outcome(s.sheet_use_points(&arguments::<Range>(args)?.range))),
        "sheet_copy" => {
            let a: Copy = arguments(args)?;
            reply(s.sheet_copy(&a.range, a.inputs)?)
        }
        "sheet_paste" => {
            let a: Set = arguments(args)?;
            reply(outcome(s.sheet_paste(&a.cell, &a.text)))
        }
        "sheet_copy_paste" => {
            let a: CopyPaste = arguments(args)?;
            reply(outcome(s.sheet_copy_paste(&a.source, &a.destination)))
        }
        "sheet_fill" => {
            let a: Fill = arguments(args)?;
            reply(outcome(s.sheet_fill(&a.source, a.down, a.count)))
        }
        "sheet_structure" => {
            let a: Structure = arguments(args)?;
            reply(outcome(s.sheet_structure(a.rows, a.delete, a.at, a.count)))
        }
        "sheet_column_width" => {
            let a: Width = arguments(args)?;
            reply(outcome(s.sheet_column_width(a.col, a.width)))
        }
        "sheet_bold" => {
            let a: Bold = arguments(args)?;
            reply(outcome(s.sheet_bold(&a.range, a.bold)))
        }
        "sheet_make_list" => {
            let a: List = arguments(args)?;
            reply(s.sheet_make_list(&a.range, a.points))
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_address_keeps_its_ends() {
        let read = |text: &str| {
            typed_selection(text).map(|s| (s.active.col, s.active.row, s.end.col, s.end.row))
        };
        for (text, expected) in [
            ("B3", (1, 2, 1, 2)),
            (" aa10 ", (26, 9, 26, 9)),
            ("c4:$A$1", (2, 3, 0, 0)),
            ("A1 : zz9999", (0, 0, 701, 9998)),
        ] {
            assert_eq!(read(text), Some(expected), "{text}");
        }
        for text in ["", "A", "1", "A0", "A01", "A10000", "AAA1", "A1:B2:C3", "A1:", ":A1", "A 1"] {
            assert_eq!(read(text), None, "{text}");
        }
    }
}
