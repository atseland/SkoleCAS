//! Oversettelsen mellom objektmodellen og dokumentet i `.skcas`-filen.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skolecas_doc::{CasOutput, CasRow, Document, ObjectRecord, Style as DocStyle};
use skolecas_geo::{Construction, ObjectKind, Record, SliderSpec, Style, TextRow};

use crate::cas_rows::Row;
use crate::{CasMode, CasRowDto};

/// Geometrikjernens egen del av en objektpost.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct ToolDefinition {
    tool: String,
    args: Vec<String>,
    order: u64,
    exact: bool,
    slider: Option<SliderSpec>,
}

fn doc_mode(mode: CasMode) -> skolecas_doc::CasMode {
    use skolecas_doc::CasMode as D;
    match mode {
        CasMode::Exact => D::Exact,
        CasMode::Numeric => D::Numeric,
        CasMode::Solve => D::Solve,
        CasMode::Factor => D::Factor,
        CasMode::Expand => D::Expand,
        CasMode::Derivative => D::Derivative,
        CasMode::Integral => D::Integral,
        CasMode::NSolve => D::NSolve,
        CasMode::Keep => D::Keep,
    }
}

fn api_mode(mode: skolecas_doc::CasMode) -> CasMode {
    use skolecas_doc::CasMode as D;
    match mode {
        D::Exact => CasMode::Exact,
        D::Numeric => CasMode::Numeric,
        D::Solve => CasMode::Solve,
        D::Factor => CasMode::Factor,
        D::Expand => CasMode::Expand,
        D::Derivative => CasMode::Derivative,
        D::Integral => CasMode::Integral,
        D::NSolve => CasMode::NSolve,
        D::Keep => CasMode::Keep,
    }
}

/// Skiller operasjonen fra navnet på objektet raden vises som i merket på en rad.
const SHOWN: char = '|';

/// CAS-radene lagres i objektmodellen, så de følger samme angrelogg.
pub(crate) fn text_row(row: &Row) -> TextRow {
    let mut tag = serde_json::to_value(row.mode)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    if let Some(name) = &row.graphics {
        tag.push(SHOWN);
        tag.push_str(name);
    }
    TextRow { input: row.input.clone(), tag }
}

pub(crate) fn rows(c: &Construction) -> Vec<Row> {
    c.rows()
        .iter()
        .map(|r| {
            let (mode, graphics) = match r.tag.split_once(SHOWN) {
                Some((mode, name)) => (mode, Some(name.to_owned())),
                None => (r.tag.as_str(), None),
            };
            Row {
                input: r.input.clone(),
                mode: serde_json::from_value(Value::String(mode.to_owned()))
                    .unwrap_or(CasMode::Exact),
                graphics,
            }
        })
        .collect()
}

fn object_record(record: Record) -> ObjectRecord {
    let tool = ToolDefinition {
        tool: record.tool,
        args: record.args,
        order: record.order,
        exact: record.style.exact,
        slider: record.slider,
    };
    let s = record.style;
    ObjectRecord {
        name: record.name,
        kind: json!(record.kind).as_str().unwrap_or_default().to_owned(),
        definition: record.definition,
        tool_definition: Some(json!(tool)),
        style: DocStyle {
            color: s.color,
            thickness: s.line_thickness,
            point_size: s.point_size,
            fill_opacity: s.fill_opacity,
            label_visible: s.label_visible,
            layer: s.layer,
            hidden: !s.visible,
            auxiliary: record.auxiliary,
            ..DocStyle::default()
        },
        caption: None,
    }
}

/// Fyll dokumentet med innholdet i konstruksjonen. `results` er svarene på CAS-radene.
pub(crate) fn write(
    c: &Construction,
    results: &[CasRowDto],
    document: &mut Document,
) -> Result<(), String> {
    document.objects =
        c.export().map_err(|e| e.to_string())?.into_iter().map(object_record).collect();
    document.cas_rows = rows(c)
        .into_iter()
        .zip(results)
        .map(|(row, result)| CasRow {
            input: row.input,
            mode: doc_mode(row.mode),
            graphics: row.graphics,
            output: result
                .output
                .as_ref()
                .map(|o| CasOutput { text: o.text.clone(), latex: Some(o.latex.clone()) }),
        })
        .collect();
    // --- sheet ---
    crate::sheet::write(c, document)?;
    // --- probability ---
    document.probability =
        c.panel_state(crate::probability::PANEL).and_then(|s| serde_json::from_str(s).ok());
    // --- /probability ---
    Ok(())
}

fn record(object: &ObjectRecord) -> Result<Record, String> {
    let tool: ToolDefinition = match &object.tool_definition {
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|e| format!("verktøydefinisjonen til «{}» er ugyldig: {e}", object.name))?,
        None => ToolDefinition::default(),
    };
    let kind: ObjectKind = serde_json::from_value(Value::String(object.kind.clone()))
        .map_err(|_| format!("«{}» har den ukjente typen «{}»", object.name, object.kind))?;
    let s = &object.style;
    Ok(Record {
        order: tool.order,
        name: object.name.clone(),
        kind,
        definition: object.definition.clone(),
        tool: tool.tool,
        args: tool.args,
        style: Style {
            color: s.color.clone(),
            line_thickness: s.thickness,
            point_size: s.point_size,
            fill_opacity: s.fill_opacity,
            visible: !s.hidden,
            label_visible: s.label_visible,
            layer: s.layer,
            exact: tool.exact,
        },
        auxiliary: s.auxiliary,
        slider: tool.slider,
    })
}

/// Gjenskap konstruksjonen i et dokument.
pub(crate) fn read(document: &Document) -> Result<Construction, String> {
    let records = document.objects.iter().map(record).collect::<Result<Vec<_>, _>>()?;
    let rows = document
        .cas_rows
        .iter()
        .map(|r| {
            text_row(&Row {
                input: r.input.clone(),
                mode: api_mode(r.mode),
                graphics: r.graphics.clone(),
            })
        })
        .collect();
    let mut c = Construction::import(&records, rows).map_err(|e| e.to_string())?;
    // --- probability ---
    if let Some(state) = &document.probability {
        c.set_panel_state(crate::probability::PANEL, state.to_string());
        c.clear_history();
    }
    // --- /probability ---
    // --- sheet ---
    crate::sheet::read(document, &mut c)?;
    Ok(c)
}
