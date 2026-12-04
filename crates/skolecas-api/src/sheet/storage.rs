//! Regnearket i dokumentet.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use skolecas_doc::Document;
use skolecas_expr::{Message, msg};
use skolecas_geo::spreadsheet::{CellFormat, CellRef, column_index, column_name, comma_number};
use skolecas_geo::{Construction, SheetCell};

use crate::errors::Reason;

/// Formatering og kolonnebredder, slik de lagres ved siden av celleteksten.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Layout {
    formats: BTreeMap<String, CellFormat>,
    widths: BTreeMap<String, u16>,
}

pub(crate) fn write(c: &Construction, document: &mut Document) -> Result<(), Message> {
    document.spreadsheet.clear();
    let mut layout = Layout::default();
    for SheetCell { cell, input, format } in c.export_sheet() {
        if !format.is_default() {
            layout.formats.insert(cell.to_string(), format);
        }
        if !input.is_empty() {
            document.spreadsheet.insert(cell.to_string(), input);
        }
    }
    for (col, width) in c.column_widths() {
        layout.widths.insert(column_name(*col), *width);
    }
    document.spreadsheet_layout = match layout.formats.is_empty() && layout.widths.is_empty() {
        true => None,
        false => Some(serde_json::to_value(layout).map_err(Reason::reason)?),
    };
    Ok(())
}

pub(crate) fn read(document: &Document, c: &mut Construction) -> Result<(), Message> {
    let layout: Layout = match &document.spreadsheet_layout {
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|e| msg!("file.sheetLayout", reason = e.to_string()))?,
        None => Layout::default(),
    };
    if document.spreadsheet.is_empty() && layout.formats.is_empty() && layout.widths.is_empty() {
        return Ok(());
    }
    let address = |text: &str| {
        text.parse::<CellRef>().map_err(|e| msg!("file.sheetAddress", reason = e.message()))
    };
    let mut cells: BTreeMap<CellRef, (String, CellFormat)> = BTreeMap::new();
    for (name, input) in &document.spreadsheet {
        // Eldre dokumenter lagret tall skrevet med komma; de var tall og skal fortsatt være det.
        let input = comma_number(input).unwrap_or_else(|| input.clone());
        cells.entry(address(name)?).or_default().0 = input;
    }
    for (name, format) in &layout.formats {
        cells.entry(address(name)?).or_default().1 = *format;
    }
    let cells = cells
        .into_iter()
        .map(|(cell, (input, format))| SheetCell { cell, input, format })
        .collect();
    let widths =
        layout.widths.iter().filter_map(|(name, w)| Some((column_index(name)?, *w))).collect();
    c.import_sheet(cells, widths).map_err(|e| msg!("file.sheetRead", reason = e.message()))
}
