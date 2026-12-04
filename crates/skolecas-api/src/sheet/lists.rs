//! Cellene lest som tall: radene statistikken regner på, og listen en merking blir til.

use std::collections::BTreeMap;

use skolecas_expr::{Expr, msg};
use skolecas_geo::spreadsheet::{CellRange, CellRef, Sheet, Value as CellValue};

use super::used_part;
use crate::ErrorDto;

/// Flest elementer en liste laget fra en merking kan få.
const MAX_ELEMENTS: usize = 5_000;

/// Radene i `range` der alle kolonnene har et tall, med cellene.
pub(crate) fn numeric_rows(sheet: &Sheet, range: CellRange) -> Vec<Vec<(CellRef, f64)>> {
    let mut rows: BTreeMap<u16, Vec<(CellRef, f64)>> = BTreeMap::new();
    for c in used_part(sheet, range) {
        if let CellValue::Number(v) = sheet.value(c) {
            rows.entry(c.row()).or_default().push((c, *v));
        }
    }
    rows.into_values().filter(|r| r.len() == usize::from(range.width())).collect()
}

/// Listen `{A1, A2, …}` eller `{(A1, B1), …}`, så den følger cellene.
pub(crate) fn list_of_cells(
    sheet: &Sheet,
    range: CellRange,
    points: bool,
) -> Result<Expr, ErrorDto> {
    let symbol = |c: CellRef| Expr::symbol(c.to_string());
    let items: Vec<Expr> = if points {
        if range.width() != 2 {
            return Err(ErrorDto::from(msg!("sheetPointColumns")));
        }
        numeric_rows(sheet, range)
            .iter()
            .map(|r| Expr::Tuple(r.iter().map(|(c, _)| symbol(*c)).collect()))
            .collect()
    } else {
        used_part(sheet, range)
            .into_iter()
            .filter(|c| matches!(sheet.value(*c), CellValue::Number(_)))
            .map(symbol)
            .collect()
    };
    match items.len() {
        0 => Err(ErrorDto::from(msg!("sheetNoNumbers"))),
        n if n > MAX_ELEMENTS => Err(ErrorDto::from(msg!("sheetTooLarge"))),
        _ => Ok(Expr::List(items)),
    }
}
