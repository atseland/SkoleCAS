//! CSV-import og -eksport.

use skolecas_expr::Env;

use crate::error::SheetError;
use crate::refs::{CellRef, MAX_COLS, MAX_ROWS};
use crate::sheet::{Content, Sheet, Value, comma_number, parse_number};

/// Valg for CSV-eksport. Desimaltegnet er alltid punktum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvOptions {
    pub delimiter: char,
    /// Skriv formlene i stedet for verdiene.
    pub formulas: bool,
}

impl Default for CsvOptions {
    fn default() -> Self {
        CsvOptions { delimiter: ',', formulas: false }
    }
}

/// Skilletegnet i en CSV-tekst: semikolon eller tabulator hvis første linje har det utenfor
/// anførselstegn, ellers komma.
fn detect_delimiter(text: &str) -> char {
    let mut quoted = false;
    let (mut semicolon, mut tab) = (false, false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => semicolon = true,
            '\t' if !quoted => tab = true,
            '\n' if !quoted && (semicolon || tab) => break,
            _ => {}
        }
    }
    if semicolon {
        ';'
    } else if tab {
        '\t'
    } else {
        ','
    }
}

fn records(text: &str, delimiter: char) -> Result<Vec<Vec<String>>, SheetError> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c != '"' {
                field.push(c);
            } else if chars.next_if_eq(&'"').is_some() {
                field.push('"');
            } else {
                quoted = false;
            }
        } else if c == '"' && field.is_empty() {
            quoted = true;
        } else if c == delimiter {
            row.push(std::mem::take(&mut field));
        } else if c == '\n' || c == '\r' {
            if c == '\r' {
                chars.next_if_eq(&'\n');
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(c);
        }
    }
    if quoted {
        return Err(SheetError::UnterminatedQuote);
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

/// Feltet uten mellomrom mellom tusener, når det har slike.
fn ungrouped(field: &str) -> String {
    const SPACES: [char; 3] = [' ', '\u{a0}', '\u{202f}'];
    let trimmed = field.trim();
    let whole = trimmed.split(['.', ',']).next().unwrap_or("");
    let mut groups = whole.trim_start_matches(['-', '+', '−']).split(SPACES);
    let first = groups.next().unwrap_or("");
    let grouped = (1..=3).contains(&first.len())
        && groups.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()));
    if grouped {
        trimmed.chars().filter(|c| !SPACES.contains(c)).collect()
    } else {
        trimmed.to_owned()
    }
}

/// Skriv tall med mellomrom mellom tusener om til vanlig form. Et tall med komma blir stående som
/// tekst, merket med `'`, så det heller ikke senere leses som et tall.
fn normalize(field: &str) -> String {
    let compact = ungrouped(field);
    if comma_number(&compact).is_some() {
        format!("'{compact}")
    } else if compact != field.trim() && parse_number(&compact).is_some() {
        compact
    } else {
        field.to_owned()
    }
}

/// Antall felt i CSV-teksten som er tall skrevet med desimalkomma.
pub fn comma_numbers(text: &str) -> usize {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rows = records(text, detect_delimiter(text)).unwrap_or_default();
    rows.iter().flatten().filter(|field| comma_number(&ungrouped(field)).is_some()).count()
}

impl Sheet {
    /// Et nytt regneark fra CSV, med øverste venstre felt i `A1`.
    pub fn from_csv(text: &str, external: &dyn Env) -> Result<Self, SheetError> {
        let mut sheet = Sheet::new();
        if let Some(a1) = CellRef::new(0, 0) {
            sheet.import_csv(text, a1, external)?;
        }
        Ok(sheet)
    }

    /// Les CSV inn med øverste venstre felt i `at`. Skilletegnet oppdages automatisk, og tall
    /// har desimalpunktum. Tomme felt tømmer cellen. Felt som starter med `=` blir formler.
    pub fn import_csv(
        &mut self,
        text: &str,
        at: CellRef,
        external: &dyn Env,
    ) -> Result<Vec<CellRef>, SheetError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let rows = records(text, detect_delimiter(text))?;
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        if usize::from(at.col()) + width > usize::from(MAX_COLS)
            || usize::from(at.row()) + rows.len() > usize::from(MAX_ROWS)
        {
            return Err(SheetError::OutOfBounds);
        }
        let mut inputs = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            for (c, field) in row.iter().enumerate() {
                let cell = at.offset(c as i32, r as i32).ok_or(SheetError::OutOfBounds)?;
                inputs.push((cell, normalize(field)));
            }
        }
        Ok(self.set_many(inputs, external))
    }

    /// Hele det brukte området fra `A1` som CSV.
    pub fn export_csv(&self, options: CsvOptions) -> String {
        let Some(used) = self.used_range() else {
            return String::new();
        };
        let mut out = String::new();
        for row in used.start().row()..=used.end().row() {
            for col in used.start().col()..=used.end().col() {
                if col > used.start().col() {
                    out.push(options.delimiter);
                }
                if let Some(c) = CellRef::new(col, row) {
                    let field = self.csv_field(c, options);
                    if field.contains([options.delimiter, '"', '\n', '\r']) {
                        out.push('"');
                        out.push_str(&field.replace('"', "\"\""));
                        out.push('"');
                    } else {
                        out.push_str(&field);
                    }
                }
            }
            out.push_str("\r\n");
        }
        out
    }

    fn csv_field(&self, c: CellRef, options: CsvOptions) -> String {
        if options.formulas {
            return match self.cells.get(&c).map(|x| &x.content) {
                Some(Content::Number(v)) => v.to_string(),
                _ => self.input(c).to_owned(),
            };
        }
        match self.value(c) {
            Value::Number(v) => v.to_string(),
            Value::Text(_) => neutralized(self.display_text(c)),
            _ => self.display_text(c),
        }
    }
}

/// Et annet regneark leser et felt som begynner med disse tegnene, som en formel. Slik tekst får
/// `'` foran, som også her betyr «tekst». Tekst som bare er et tall, er ufarlig.
fn neutralized(text: String) -> String {
    let risky = text.starts_with(['=', '+', '-', '@', '\t', '\r']) && parse_number(&text).is_none();
    if risky { format!("'{text}") } else { text }
}
