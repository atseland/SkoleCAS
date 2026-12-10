//! Eksport som ikke krever opptegning.

use std::borrow::Cow;
use std::fmt::Write;

use skolecas_expr::{Message, msg};

use crate::{CasMode, CasRow, Language, ObjectRecord};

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

/// CAS-radene som Markdown-tabeller på språket `language`. Radnumrene svarer til
/// `$n`-referansene. `from_figure` er merket til hver rad («Fra figuren: a = 1»); det står under
/// svaret, så svaret ikke står uten det det bygger på. `subtasks` gir bokstaven til radene som er
/// deloppgavemerker (`b)`); de blir en overskrift, og tabellen fortsetter under den med samme
/// nummerering.
pub fn export_cas_rows_markdown(
    rows: &[CasRow],
    from_figure: &[Option<Message>],
    subtasks: &[Option<String>],
    language: Language,
) -> String {
    let text = |message: Message| markdown_cell(&message.in_language(language.code()));
    let headings = [
        msg!("export.cas.row"),
        msg!("export.cas.input"),
        msg!("export.cas.mode"),
        msg!("export.cas.result"),
    ];
    let head = format!("| {} |\n|---|---|---|---|\n", headings.map(text).join(" | "));
    let mut out = String::new();
    let mut open = false;
    for (index, row) in rows.iter().enumerate() {
        if let Some(Some(letter)) = subtasks.get(index) {
            if !out.is_empty() {
                out.push('\n');
            }
            let _ = writeln!(out, "### {})\n", markdown_cell(letter));
            open = false;
            continue;
        }
        if !open {
            out.push_str(&head);
            open = true;
        }
        let mode = text(match row.mode {
            CasMode::Exact => msg!("export.cas.exact"),
            CasMode::Numeric => msg!("export.cas.numeric"),
            CasMode::Solve => msg!("export.cas.solve"),
            CasMode::Factor => msg!("export.cas.factor"),
            CasMode::Expand => msg!("export.cas.expand"),
            CasMode::Derivative => msg!("export.cas.derivative"),
            CasMode::Integral => msg!("export.cas.integral"),
            CasMode::NSolve => msg!("export.cas.nSolve"),
            CasMode::Keep => msg!("export.cas.keep"),
        });
        let result = row.output.as_ref().map_or("", |o| o.text.as_str());
        let mut result = markdown_cell(result);
        if let Some(Some(mark)) = from_figure.get(index) {
            result.push_str("<br>");
            result.push_str(&text(mark.clone()));
        }
        // Skriving til en `String` kan ikke feile.
        let _ =
            writeln!(out, "| {} | {} | {mode} | {result} |", index + 1, markdown_cell(&row.input),);
    }
    if out.is_empty() {
        out = head;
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
