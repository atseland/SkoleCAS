//! Felt fra nyere underversjoner i de delene av dokumentet appen skriver på nytt av
//! konstruksjonen: objektene, CAS-radene og formateringen i regnearket. Resten står i dokumentet
//! økten holder på og skrives tilbake derfra.
//!
//! Et ukjent felt kan henge sammen med det som står rundt det, så det følger bare med så lenge
//! det er det samme:
//!
//! * i et objekt og stilen dets: samme objekt (også etter nytt navn) av samme slag;
//! * i verktøydefinisjonen: dessuten samme verktøy med de samme argumentene;
//! * i en CAS-rad: samme inntasting og operasjon, og i svaret: samme svar;
//! * i formateringen av en celle: samme innhold i cellen; for en celle uten innhold dessuten
//!   samme formatering.
//!
//! `probability` beholdes slik den ble lest, til panelet skriver den på nytt.
//!
//! Dette bevares ikke:
//!
//! * ukjente felt i utsnittet, kameraet og avrundingen;
//! * ukjente felt i `dynamics` og i de leselige verktøyene i `customTools`, som appen skriver på
//!   nytt av egne typer ved hver lagring;
//! * et ukjent valg (f.eks. vinkelenhet eller strektype), som blir til standardvalget.
//!
//! Et ukjent slag objekt eller verktøy, `style: null` og tall utenfor det en kjent verdi rommer,
//! stopper hele filen.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Map, Value};
use skolecas_doc::{CasMode, CasRow, Document, ObjectRecord, UnknownFields};
use skolecas_geo::spreadsheet::CellFormat;
use skolecas_geo::{Construction, ObjectId};

use crate::SurfaceKind;
use crate::document::{self, tool_parts};

struct KeptObject {
    kind: String,
    object: UnknownFields,
    style: UnknownFields,
    /// Verktøyet, argumentene og de ukjente feltene i verktøydefinisjonen.
    tool: Option<(String, Vec<String>, UnknownFields)>,
}

struct KeptRow {
    /// Plassen raden hadde.
    at: usize,
    input: String,
    mode: CasMode,
    row: UnknownFields,
    /// Svaret og de ukjente feltene i det.
    output: Option<(String, UnknownFields)>,
}

/// Det som må huskes fra dokumentet som ble lastet.
#[derive(Default)]
pub(crate) struct Preserved {
    /// Id-ene er ulike på de to flatene (3D starter på 2^40), så ett oppslag rekker.
    objects: HashMap<ObjectId, KeptObject>,
    /// Per flate, i rekkefølgen til [`SurfaceKind::ALL`].
    rows: [Vec<KeptRow>; 2],
    /// Ukjente felt på flaten selv.
    surfaces: [UnknownFields; 2],
}

impl KeptObject {
    fn of(record: &ObjectRecord) -> Option<KeptObject> {
        let tool = record
            .tool_definition
            .as_ref()
            .map(tool_parts)
            .filter(|(_, _, unknown)| !unknown.is_empty());
        let kept = KeptObject {
            kind: record.kind.clone(),
            object: record.unknown.clone(),
            style: record.style.unknown.clone(),
            tool,
        };
        (!kept.object.is_empty() || !kept.style.is_empty() || kept.tool.is_some()).then_some(kept)
    }

    fn restore(&self, record: &mut ObjectRecord) {
        if record.kind != self.kind {
            return;
        }
        record.unknown.clone_from(&self.object);
        record.style.unknown.clone_from(&self.style);
        if let Some((tool, args, unknown)) = &self.tool
            && let Some(definition) = &mut record.tool_definition
        {
            let (now, with, _) = tool_parts(definition);
            if now == *tool
                && with == *args
                && let Value::Object(fields) = definition
            {
                add_missing(fields, unknown);
            }
        }
    }
}

impl KeptRow {
    fn of(at: usize, row: &CasRow) -> Option<KeptRow> {
        let output = row
            .output
            .as_ref()
            .filter(|o| !o.unknown.is_empty())
            .map(|o| (o.text.clone(), o.unknown.clone()));
        (!row.unknown.is_empty() || output.is_some()).then(|| KeptRow {
            at,
            input: row.input.clone(),
            mode: row.mode,
            row: row.unknown.clone(),
            output,
        })
    }

    fn matches(&self, row: &CasRow) -> bool {
        row.input == self.input && row.mode == self.mode
    }

    fn restore(&self, row: &mut CasRow) {
        row.unknown.clone_from(&self.row);
        if let Some((text, unknown)) = &self.output
            && let Some(output) = &mut row.output
            && output.text == *text
        {
            output.unknown.clone_from(unknown);
        }
    }
}

impl Preserved {
    /// Husk det ukjente i `source`, som flatene i `constructions` (2D, så 3D) er laget av.
    pub(crate) fn of(source: &Document, constructions: [&Construction; 2]) -> Preserved {
        let mut kept = Preserved::default();
        for (n, kind) in SurfaceKind::ALL.into_iter().enumerate() {
            let content = document::content(source, kind);
            kept.objects.extend(content.objects.iter().filter_map(|record| {
                let object = KeptObject::of(record)?;
                Some((constructions[n].find(&record.name)?, object))
            }));
            kept.rows[n] = content
                .cas_rows
                .iter()
                .enumerate()
                .filter_map(|(at, row)| KeptRow::of(at, row))
                .collect();
            kept.surfaces[n].clone_from(&content.unknown);
        }
        kept
    }

    /// Legg det ukjente tilbake i `out`, som er skrevet av `constructions`. `loaded` er
    /// dokumentet økten holder på, med regnearket slik det ble lastet.
    pub(crate) fn restore(
        &self,
        loaded: &Document,
        constructions: [&Construction; 2],
        out: &mut Document,
    ) {
        for (n, kind) in SurfaceKind::ALL.into_iter().enumerate() {
            let content = document::content_mut(out, kind);
            for (name, value) in &self.surfaces[n] {
                content.unknown.entry(name.clone()).or_insert_with(|| value.clone());
            }
            if !self.objects.is_empty() {
                for record in &mut content.objects {
                    let id = constructions[n].find(&record.name);
                    if let Some(kept) = id.and_then(|id| self.objects.get(&id)) {
                        kept.restore(record);
                    }
                }
            }
            restore_rows(&self.rows[n], &mut content.cas_rows);
        }
        restore_layout(loaded, out);
    }
}

/// Rader som står der de sto, først; så dem som har flyttet seg.
fn restore_rows(kept_rows: &[KeptRow], rows: &mut [CasRow]) {
    let mut unused: Vec<&KeptRow> = Vec::new();
    let mut taken = vec![false; rows.len()];
    for kept in kept_rows {
        match rows.get_mut(kept.at).filter(|row| kept.matches(row)) {
            Some(row) => {
                kept.restore(row);
                taken[kept.at] = true;
            }
            None => unused.push(kept),
        }
    }
    for kept in unused {
        let free = rows.iter().zip(&taken).position(|(row, t)| !t && kept.matches(row));
        if let Some(at) = free {
            kept.restore(&mut rows[at]);
            taken[at] = true;
        }
    }
}

fn add_missing(fields: &mut Map<String, Value>, unknown: &UnknownFields) {
    for (name, value) in unknown {
        fields.entry(name.clone()).or_insert_with(|| value.clone());
    }
}

/// Den delen av en lagret celleformatering appen kjenner.
fn recognised(format: Option<&Value>) -> CellFormat {
    format.and_then(|f| CellFormat::deserialize(f).ok()).unwrap_or_default()
}

/// Ukjente felt i `spreadsheetLayout`: ved siden av formateringen og bredden, og i formateringen
/// av hver celle.
fn restore_layout(loaded: &Document, out: &mut Document) {
    let Some(Value::Object(before)) = &loaded.spreadsheet_layout else { return };
    let mut layout = match out.spreadsheet_layout.take() {
        Some(Value::Object(layout)) => layout,
        _ => Map::new(),
    };
    for (name, value) in before {
        if name != "formats" && name != "widths" {
            layout.entry(name.clone()).or_insert_with(|| value.clone());
        }
    }
    // Alle feltene i en celleformatering skrives alltid, så dette er navnene appen kjenner.
    let known = serde_json::to_value(CellFormat::default()).unwrap_or_default();
    let formats = before.get("formats").and_then(Value::as_object);
    for (cell, format) in formats.into_iter().flatten() {
        let unknown: UnknownFields = format
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(name, _)| known.get(name.as_str()).is_none())
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        // En celle uten innhold har bare formateringen å kjennes igjen på.
        let input = loaded.spreadsheet.get(cell);
        let now = layout.get("formats").and_then(|f| f.get(cell));
        if unknown.is_empty()
            || input != out.spreadsheet.get(cell)
            || (input.is_none() && recognised(Some(format)) != recognised(now))
        {
            continue;
        }
        let formats = layout.entry("formats").or_insert_with(|| Value::Object(Map::new()));
        if let Some(formats) = formats.as_object_mut()
            && let Value::Object(fields) =
                formats.entry(cell.clone()).or_insert_with(|| Value::Object(Map::new()))
        {
            add_missing(fields, &unknown);
        }
    }
    out.spreadsheet_layout = (!layout.is_empty()).then_some(Value::Object(layout));
}
