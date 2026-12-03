//! Eksport som ikke krever opptegning.

use std::borrow::Cow;
use std::fmt::Write;

use crate::{CasMode, CasRow, ObjectRecord};

/// Tekst i en tabellcelle i Markdown, vist ordrett.
fn markdown_cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => out.push_str("<br>"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|' | '~' | '$' | '&' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// CAS-radene som en Markdown-tabell. Radnumrene svarer til `$n`-referansene.
pub fn export_cas_rows_markdown(rows: &[CasRow]) -> String {
    let mut out = String::from("| # | Inndata | Modus | Resultat |\n|---|---|---|---|\n");
    for (index, row) in rows.iter().enumerate() {
        let mode = match row.mode {
            CasMode::Exact => "Eksakt",
            CasMode::Numeric => "Numerisk",
            CasMode::Solve => "Løs",
            CasMode::Factor => "Faktoriser",
            CasMode::Expand => "Utvid",
            CasMode::Derivative => "Deriver",
            CasMode::Integral => "Integrer",
            CasMode::NSolve => "NLøs",
            CasMode::Keep => "Behold",
        };
        let result = row.output.as_ref().map_or("", |o| o.text.as_str());
        // Skriving til en `String` kan ikke feile.
        let _ = writeln!(
            out,
            "| {} | {} | {mode} | {} |",
            index + 1,
            markdown_cell(&row.input),
            markdown_cell(result)
        );
    }
    out
}

/// Et regneark leser et felt som begynner slik, som en formel. Tall er unntatt.
fn reads_as_formula(text: &str) -> bool {
    text.starts_with(['=', '+', '-', '@', '\t', '\r']) && text.parse::<f64>().is_err()
}

/// Et CSV-felt etter RFC 4180. Tekst som ville blitt lest som en formel, får `\'` foran.
fn csv_field(text: &str) -> Cow<'_, str> {
    let text = match reads_as_formula(text) {
        true => Cow::Owned(format!("'{text}")),
        false => Cow::Borrowed(text),
    };
    if text.contains([',', '"', '\n', '\r']) {
        Cow::Owned(format!("\"{}\"", text.replace('"', "\"\"")))
    } else {
        text
    }
}

/// Objektene som CSV med overskriftsrad, i konstruksjonsrekkefølge.
pub fn export_objects_csv(objects: &[ObjectRecord]) -> String {
    let mut out = String::from("name,kind,definition,caption,color,hidden\r\n");
    for object in objects {
        let fields = [
            object.name.as_str(),
            &object.kind,
            &object.definition,
            object.caption.as_deref().unwrap_or(""),
            &object.style.color,
            if object.style.hidden { "true" } else { "false" },
        ];
        let line: Vec<_> = fields.into_iter().map(csv_field).collect();
        out.push_str(&line.join(","));
        out.push_str("\r\n");
    }
    out
}
