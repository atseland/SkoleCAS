//! Serialisering: bare råtekst og format lagres; verdiene regnes ut ved lasting.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use skolecas_expr::EmptyEnv;

use crate::format::CellFormat;
use crate::refs::CellRef;
use crate::sheet::Sheet;

#[derive(Serialize, Deserialize)]
struct StoredCell {
    cell: CellRef,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    input: String,
    #[serde(default, skip_serializing_if = "CellFormat::is_default")]
    format: CellFormat,
}

#[derive(Serialize, Deserialize)]
struct StoredSheet {
    cells: Vec<StoredCell>,
}

impl Serialize for Sheet {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let cells = self
            .cells()
            .map(|c| StoredCell {
                cell: c,
                input: self.input(c).to_owned(),
                format: self.format(c),
            })
            .collect();
        StoredSheet { cells }.serialize(s)
    }
}

/// Lastede ark er regnet ut uten eksterne navn. Kall [`Sheet::set_parse_context`] og/eller
/// [`Sheet::recalculate`] med appens miljø etterpå.
impl<'de> Deserialize<'de> for Sheet {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let stored = StoredSheet::deserialize(d)?;
        let mut sheet = Sheet::new();
        for c in &stored.cells {
            sheet.set_format(c.cell, c.format);
        }
        sheet.set_many(stored.cells.into_iter().map(|c| (c.cell, c.input)), &EmptyEnv);
        Ok(sheet)
    }
}
