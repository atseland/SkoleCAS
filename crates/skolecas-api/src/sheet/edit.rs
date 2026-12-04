//! Celleoperasjonene: vise, skrive, tømme, flytte og lime inn.

use skolecas_expr::{find_decimal_comma, msg};
use skolecas_geo::GeoError;
use skolecas_geo::spreadsheet::{
    CellError, CellFormat, CellRange, CellRef, CsvOptions, MAX_COLS, MAX_ROWS, Sheet,
    Value as CellValue, comma_number, comma_numbers,
};

use super::{
    CellDto, MAX_BLOCK, SheetView, TOO_LARGE, block, cell_dto, failed, list_of_cells, parse_range,
    used_part,
};
use crate::{ErrorDto, InputResult, Session};

impl Session {
    pub fn sheet_view(&self, row: u16, rows: u16, col: u16, cols: u16) -> SheetView {
        let _format = self.format_scope();
        let c = self.construction();
        let sheet = c.sheet();
        let corner =
            |col: u16, row: u16| CellRef::new(col.min(MAX_COLS - 1), row.min(MAX_ROWS - 1));
        let window = corner(col, row).zip(corner(
            col.saturating_add(cols.clamp(1, 100) - 1),
            row.saturating_add(rows.clamp(1, 500) - 1),
        ));
        let cells = window
            .map(|(a, b)| {
                CellRange::new(a, b)
                    .cells()
                    .filter(|c| !sheet.input(*c).is_empty() || !sheet.format(*c).is_default())
                    .map(|c| cell_dto(sheet, c))
                    .collect()
            })
            .unwrap_or_default();
        let used = sheet.used_range();
        SheetView {
            cells,
            used_rows: used.map_or(0, |r| r.end().row() + 1),
            used_cols: used.map_or(0, |r| r.end().col() + 1),
            widths: c.column_widths().iter().map(|(k, v)| (*k, *v)).collect(),
        }
    }

    pub fn sheet_cell(&self, cell: &str) -> Result<CellDto, ErrorDto> {
        let _format = self.format_scope();
        let range = parse_range(cell)?;
        Ok(cell_dto(self.construction().sheet(), range.start()))
    }

    pub(crate) fn change_sheet(
        &mut self,
        f: impl FnOnce(&mut Sheet, &dyn skolecas_expr::Env) -> Result<(), GeoError>,
    ) -> Result<(), ErrorDto> {
        self.construction_mut().edit_sheet(f).map_err(|e| failed(&e))
    }

    /// Skriv råteksten i en celle. Et tall med komma som desimaltegn avvises; en formel med et
    /// slikt tall settes inn, og svaret forklarer hva som er galt.
    pub fn sheet_set(&mut self, cell: &str, text: &str) -> Result<(), ErrorDto> {
        let at = parse_range(cell)?.start();
        if comma_number(text).is_some()
            && let Some(comma) = find_decimal_comma(text)
        {
            return Err(comma.message().into());
        }
        self.change_sheet(|sheet, env| {
            sheet.set(at, text, env);
            Ok(())
        })?;
        match self.construction().sheet().value(at) {
            CellValue::Error(CellError::Syntax(message)) if message.decimal_comma().is_some() => {
                Err(message.clone().into())
            }
            _ => Ok(()),
        }
    }

    pub fn sheet_clear(&mut self, range: &str) -> Result<(), ErrorDto> {
        let range = parse_range(range)?;
        self.change_sheet(|sheet, env| {
            sheet.clear(range, env);
            Ok(())
        })
    }

    /// Området som tabulatorskilt tekst, med råtekst (`inputs`) eller verdiene slik de vises.
    pub fn sheet_copy(&self, range: &str, inputs: bool) -> Result<String, ErrorDto> {
        let range = block(parse_range(range)?)?;
        let sheet = self.construction().sheet();
        let width = usize::from(range.width());
        let fields: Vec<String> = range
            .cells()
            .map(|c| {
                let text = if inputs { sheet.input(c).to_owned() } else { sheet.exchange_text(c) };
                text.replace(['\t', '\n', '\r'], " ")
            })
            .collect();
        Ok(fields.chunks(width).map(|r| r.join("\t")).collect::<Vec<_>>().join("\n"))
    }

    /// Lim inn tabulatorskilt tekst med øverste venstre felt i `at`. Tall med desimalkomma settes
    /// inn som tekst; da er innholdet limt inn, og feilen `decimalCommaCells` sier hvor mange.
    pub fn sheet_paste(&mut self, at: &str, text: &str) -> Result<(), ErrorDto> {
        let at = parse_range(at)?.start();
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = text.strip_suffix('\n').unwrap_or(&text);
        let mut writes = Vec::new();
        let mut commas = 0;
        for (r, line) in text.split('\n').enumerate() {
            for (c, field) in line.split('\t').enumerate() {
                let offset = i32::try_from(c).ok().zip(i32::try_from(r).ok());
                let cell = offset
                    .and_then(|(c, r)| at.offset(c, r))
                    .filter(|_| writes.len() < MAX_BLOCK)
                    .ok_or_else(|| failed(&TOO_LARGE))?;
                let text = match comma_number(field) {
                    Some(_) => {
                        commas += 1;
                        format!("'{}", field.trim())
                    }
                    None => field.to_owned(),
                };
                writes.push((cell, text));
            }
        }
        self.change_sheet(|sheet, env| {
            sheet.set_many(writes, env);
            Ok(())
        })?;
        kept_as_text(commas)
    }

    /// Gjør tallene med desimalkomma i området, skrevet som tekst, om til tall med punktum.
    pub fn sheet_use_points(&mut self, range: &str) -> Result<(), ErrorDto> {
        let range = parse_range(range)?;
        let sheet = self.construction().sheet();
        let writes: Vec<(CellRef, String)> = used_part(sheet, range)
            .into_iter()
            .filter_map(|c| comma_text(sheet.input(c)).map(|corrected| (c, corrected)))
            .collect();
        if writes.is_empty() {
            return Ok(());
        }
        self.change_sheet(|sheet, env| {
            sheet.set_many(writes, env);
            Ok(())
        })
    }

    /// Lim inn et område fra arket selv; relative referanser flyttes med.
    pub fn sheet_copy_paste(&mut self, source: &str, destination: &str) -> Result<(), ErrorDto> {
        let source = block(parse_range(source)?)?;
        let destination = block(parse_range(destination)?)?;
        self.change_sheet(|sheet, env| {
            sheet.copy_paste(source, destination, env).map(drop).map_err(|_| TOO_LARGE)
        })
    }

    /// Fyll `count` rader nedover (`down`) eller kolonner mot høyre fra `source`.
    pub fn sheet_fill(&mut self, source: &str, down: bool, count: u16) -> Result<(), ErrorDto> {
        let source = block(parse_range(source)?)?;
        let lanes = usize::from(if down { source.width() } else { source.height() });
        if lanes * usize::from(count) > MAX_BLOCK {
            return Err(failed(&TOO_LARGE));
        }
        self.change_sheet(|sheet, env| {
            let filled = if down {
                sheet.fill_down(source, count, env)
            } else {
                sheet.fill_right(source, count, env)
            };
            filled.map(drop).map_err(|_| TOO_LARGE)
        })
    }

    pub fn sheet_structure(
        &mut self,
        rows: bool,
        delete: bool,
        at: u16,
        count: u16,
    ) -> Result<(), ErrorDto> {
        self.construction_mut().shift_sheet(rows, delete, at, count).map_err(|e| failed(&e))?;
        // Adressene i det som er kopiert gjelder ikke lenger.
        self.clipboard.clear();
        Ok(())
    }

    pub fn sheet_column_width(&mut self, col: u16, width: Option<u16>) -> Result<(), ErrorDto> {
        if col >= MAX_COLS {
            return Err(ErrorDto::from(msg!("sheetRange")));
        }
        self.construction_mut().set_column_width(col, width).map_err(|e| failed(&e))
    }

    pub fn sheet_bold(&mut self, range: &str, bold: bool) -> Result<(), ErrorDto> {
        let range = block(parse_range(range)?)?;
        self.change_sheet(|sheet, _| {
            sheet.update_format(range, |f: &mut CellFormat| f.bold = bold);
            Ok(())
        })
    }

    /// Lag en liste (eller en liste med punkter) som følger cellene i området.
    pub fn sheet_make_list(&mut self, range: &str, points: bool) -> InputResult {
        let list =
            parse_range(range).and_then(|r| list_of_cells(self.construction().sheet(), r, points));
        let result =
            list.and_then(|expr| self.construction_mut().input(expr).map_err(|e| failed(&e)));
        match result.map(|ids| ids.first().and_then(|id| self.object(id.0))) {
            Ok(Some(object)) => InputResult::Ok { object: Box::new(object) },
            other => {
                let e = other.err().unwrap_or_else(|| failed(&TOO_LARGE));
                InputResult::Error { error: e, start: 0, end: 0 }
            }
        }
    }

    /// Les CSV inn med øverste venstre felt i `at`.
    pub fn sheet_import_csv(&mut self, at: &str, text: &str) -> Result<(), ErrorDto> {
        let at_cell = parse_range(at)?.start();
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if single_column(text) {
            return self.sheet_paste(at, text);
        }
        self.change_sheet(|sheet, env| {
            sheet
                .import_csv(text, at_cell, env)
                .map(drop)
                .map_err(|_| GeoError::InvalidDefinition(msg!("sheet.csvUnreadable")))
        })?;
        kept_as_text(comma_numbers(text))
    }

    /// Regnearket som CSV med komma som skilletegn og punktum som desimaltegn.
    pub fn sheet_csv(&self) -> String {
        self.construction().sheet().export_csv(CsvOptions::default())
    }
}

/// En kolonne med desimalkomma har ikke noe skilletegn, så komma skal ikke dele den.
fn single_column(text: &str) -> bool {
    let lines = || text.lines().filter(|l| !l.trim().is_empty());
    !text.contains([';', '\t', '"'])
        && lines().any(|l| !l.contains(','))
        && lines().all(|l| l.matches(',').count() <= 1)
        && lines().any(|l| comma_number(l).is_some())
}

/// Tallet med punktum, når celleteksten er et tall med desimalkomma skrevet som tekst.
fn comma_text(input: &str) -> Option<String> {
    comma_number(input.strip_prefix('\'').unwrap_or(input))
}

/// Si fra når `count` innlagte celler med desimalkomma står som tekst.
fn kept_as_text(count: usize) -> Result<(), ErrorDto> {
    if count == 0 {
        return Ok(());
    }
    Err(msg!("decimalCommaCells", count = count).into())
}
