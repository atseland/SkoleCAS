//! Regnearket: kommandoene panelet bruker, lagring i dokumentet og CSV-filer.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skolecas_doc::Document;
use skolecas_expr::{Expr, decimal_comma_of, find_decimal_comma};
use skolecas_geo::spreadsheet::{
    Align, CellError, CellFormat, CellRange, CellRef, CsvOptions, MAX_COLS, MAX_ROWS, Sheet,
    Value as CellValue, column_index, column_name, comma_number, comma_numbers,
};
use skolecas_geo::{Construction, GeoError, SheetCell};

use crate::errors::{geo_error, written};
use crate::rpc::{FileChooser, lock};
use crate::{ErrorDto, Host, InputResult, Session};

/// Flest celler ett utsnitt, en kopi eller en innliming kan omfatte.
const MAX_BLOCK: usize = 100_000;
/// Flest elementer en liste laget fra en merking kan få.
const MAX_ELEMENTS: usize = 5_000;
/// Største CSV-fil som leses.
const MAX_CSV_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellDto {
    pub col: u16,
    pub row: u16,
    /// Råteksten, slik den står i formellinjen.
    pub input: String,
    /// Teksten cellen viser.
    pub text: String,
    /// `number`, `text`, `error` eller `empty`.
    pub kind: &'static str,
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

/// Svaret på en endring som kan avvises.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SheetReply {
    pub error: Option<ErrorDto>,
}

pub(crate) fn sheet_error(code: &str, message: &str) -> ErrorDto {
    ErrorDto { code: code.to_owned(), name: None, message: message.to_owned() }
}

fn failed(e: &GeoError) -> ErrorDto {
    match e {
        GeoError::Cycle => sheet_error(
            "sheetCircular",
            "Endringen ville laget en sirkel mellom celler og objekter.",
        ),
        other => geo_error(other, None),
    }
}

fn reply(result: Result<(), ErrorDto>) -> SheetReply {
    SheetReply { error: result.err() }
}

pub(crate) fn parse_range(text: &str) -> Result<CellRange, ErrorDto> {
    text.parse().map_err(|_| sheet_error("sheetRange", "Ugyldig celleområde."))
}

pub(crate) fn block(range: CellRange) -> Result<CellRange, ErrorDto> {
    if usize::from(range.width()) * usize::from(range.height()) <= MAX_BLOCK {
        Ok(range)
    } else {
        Err(sheet_error("sheetTooLarge", "Merkingen er for stor."))
    }
}

pub(crate) const TOO_LARGE: GeoError =
    GeoError::InvalidDefinition("innholdet får ikke plass i regnearket");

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
            CellValue::Empty => "empty",
            CellValue::Number(_) => "number",
            CellValue::Text(_) => "text",
            CellValue::Error(_) => "error",
        },
        bold: format.bold,
        align: format.align,
    }
}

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
            return Err(sheet_error("sheetTwoColumns", "Merk to kolonner for å lage punkter."));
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
        0 => Err(sheet_error("sheetNoNumbers", "Merkingen har ingen tall.")),
        n if n > MAX_ELEMENTS => Err(sheet_error("sheetTooLarge", "Merkingen er for stor.")),
        _ => Ok(Expr::List(items)),
    }
}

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
            return Err(written("sheetSyntax", comma.message()));
        }
        self.change_sheet(|sheet, env| {
            sheet.set(at, text, env);
            Ok(())
        })?;
        match self.construction().sheet().value(at) {
            CellValue::Error(CellError::Syntax(message)) if decimal_comma_of(message).is_some() => {
                Err(written("sheetSyntax", message.clone()))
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
        // --- utklipp --- adressene i det som er kopiert gjelder ikke lenger.
        self.clipboard = None;
        Ok(())
    }

    pub fn sheet_column_width(&mut self, col: u16, width: Option<u16>) -> Result<(), ErrorDto> {
        if col >= MAX_COLS {
            return Err(sheet_error("sheetRange", "Ugyldig celleområde."));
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
                InputResult::Error {
                    code: e.code,
                    name: e.name,
                    message: e.message,
                    start: 0,
                    end: 0,
                }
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
                .map_err(|_| GeoError::InvalidDefinition("CSV-filen kunne ikke leses inn"))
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
    let message = format!(
        "Celler med desimalkomma er satt inn som tekst: {count}. Bruk punktum som desimaltegn."
    );
    Err(ErrorDto { code: "decimalCommaCells".to_owned(), name: Some(count.to_string()), message })
}

// ---- Dokumentet -------------------------------------------------------------------------------

/// Formatering og kolonnebredder, slik de lagres ved siden av celleteksten.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Layout {
    formats: BTreeMap<String, CellFormat>,
    widths: BTreeMap<String, u16>,
}

pub(crate) fn write(c: &Construction, document: &mut Document) -> Result<(), String> {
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
        false => Some(serde_json::to_value(layout).map_err(|e| e.to_string())?),
    };
    Ok(())
}

pub(crate) fn read(document: &Document, c: &mut Construction) -> Result<(), String> {
    let layout: Layout = match &document.spreadsheet_layout {
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|e| format!("oppsettet til regnearket er ugyldig: {e}"))?,
        None => Layout::default(),
    };
    if document.spreadsheet.is_empty() && layout.formats.is_empty() && layout.widths.is_empty() {
        return Ok(());
    }
    let address = |text: &str| {
        text.parse::<CellRef>().map_err(|e| format!("regnearket har en ugyldig adresse: {e}"))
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
    c.import_sheet(cells, widths).map_err(|e| format!("regnearket kunne ikke leses: {e}"))
}

// ---- Kommandoer -------------------------------------------------------------------------------

pub(crate) fn arguments<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("ugyldige argumenter: {e}"))
}

pub(crate) fn encode(value: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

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

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, String> {
    let s = &mut host.session;
    match command {
        "sheet_view" => {
            let a: Window = arguments(args)?;
            encode(s.sheet_view(a.row, a.rows, a.col, a.cols))
        }
        "sheet_cell" => {
            encode(s.sheet_cell(&arguments::<Cell>(args)?.cell).map_err(|e| e.message)?)
        }
        "sheet_set" => {
            let a: Set = arguments(args)?;
            encode(reply(s.sheet_set(&a.cell, &a.text)))
        }
        "sheet_clear" => encode(reply(s.sheet_clear(&arguments::<Range>(args)?.range))),
        "sheet_use_points" => encode(reply(s.sheet_use_points(&arguments::<Range>(args)?.range))),
        "sheet_copy" => {
            let a: Copy = arguments(args)?;
            encode(s.sheet_copy(&a.range, a.inputs).map_err(|e| e.message)?)
        }
        "sheet_paste" => {
            let a: Set = arguments(args)?;
            encode(reply(s.sheet_paste(&a.cell, &a.text)))
        }
        "sheet_copy_paste" => {
            let a: CopyPaste = arguments(args)?;
            encode(reply(s.sheet_copy_paste(&a.source, &a.destination)))
        }
        "sheet_fill" => {
            let a: Fill = arguments(args)?;
            encode(reply(s.sheet_fill(&a.source, a.down, a.count)))
        }
        "sheet_structure" => {
            let a: Structure = arguments(args)?;
            encode(reply(s.sheet_structure(a.rows, a.delete, a.at, a.count)))
        }
        "sheet_column_width" => {
            let a: Width = arguments(args)?;
            encode(reply(s.sheet_column_width(a.col, a.width)))
        }
        "sheet_bold" => {
            let a: Bold = arguments(args)?;
            encode(reply(s.sheet_bold(&a.range, a.bold)))
        }
        "sheet_make_list" => {
            let a: List = arguments(args)?;
            encode(s.sheet_make_list(&a.range, a.points))
        }
        other => Err(format!("ukjent kommando «{other}»")),
    }
}

/// Tekst fra en CSV-fil. Filer som ikke er UTF-8 leses som Latin-1, som eldre regneark bruker.
fn read_csv(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX_CSV_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("kunne ikke lese {}: {e}", path.display()))?;
    if bytes.len() as u64 > MAX_CSV_BYTES {
        return Err("CSV-filen er for stor".to_owned());
    }
    Ok(String::from_utf8(bytes)
        .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect()))
}

pub(crate) fn call_file(
    host: &Mutex<Host>,
    command: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, String> {
    let done = |done: bool| Ok(json!({ "done": done }));
    match command {
        "sheet_import_csv" => {
            let a: Cell = arguments(args)?;
            let document = lock(host).document();
            let Some(path) = chooser.open_csv_path() else { return done(false) };
            let text = read_csv(&path)?;
            let notice = lock(host).import_csv(&a.cell, &text, document)?;
            Ok(json!({ "done": true, "notice": notice }))
        }
        "sheet_export_csv" => {
            let (suggested, document) = {
                let host = lock(host);
                let name = host.session.document_state().name;
                let name = name.unwrap_or_else(|| host.untitled.clone());
                (format!("{name}.csv"), host.document())
            };
            let Some(path): Option<PathBuf> = chooser.save_csv_path(&suggested) else {
                return done(false);
            };
            // Merket først i filen gjør at regneark leser den som UTF-8.
            let text = {
                let host = lock(host);
                host.same_document(document)?;
                format!("\u{feff}{}", host.session.sheet_csv())
            };
            crate::appdata::write(&path, text.as_bytes())?;
            done(true)
        }
        other => Err(format!("ukjent filkommando «{other}»")),
    }
}
