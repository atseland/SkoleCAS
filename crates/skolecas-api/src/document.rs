//! Oversettelsen mellom objektmodellen og dokumentet i `.skcas`-filen.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skolecas_doc::{
    AngleUnit, CasOutput, CasRow, Document, LabelMode, LineDash, ObjectRecord,
    PointStyle as DocPoint, Style as DocStyle,
};
use skolecas_expr::to_text;
use skolecas_geo::{
    ColorRule, Construction, Dash, LabelContent, Look, ObjectKind, PointStyle, Record, SliderSpec,
    Style, TextRow,
};

use crate::cas_rows::Row;
use crate::settings::DocSettings;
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
    // --- conic ---
    /// Likningen til et kjeglesnitt vises på generell form.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    general_form: bool,
    // --- dynamics ---
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    trace: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    breakpoint: bool,
    /// Uttrykkene bak en dynamisk farge.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    color_rule: Vec<String>,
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

// --- settings/export/exam ---
fn doc_dash(dash: Dash) -> (LineDash, bool) {
    match dash {
        Dash::Auto => (LineDash::Solid, true),
        Dash::Solid => (LineDash::Solid, false),
        Dash::Dashed => (LineDash::Dashed, false),
        Dash::Dotted => (LineDash::Dotted, false),
        Dash::DashDot => (LineDash::DashDot, false),
    }
}

fn look(object: &ObjectRecord) -> Look {
    let s = &object.style;
    Look {
        dash: match s.line_dash {
            _ if s.dash_auto => Dash::Auto,
            LineDash::Solid => Dash::Solid,
            LineDash::Dashed => Dash::Dashed,
            LineDash::Dotted => Dash::Dotted,
            LineDash::DashDot => Dash::DashDot,
        },
        point_style: match s.point_style {
            DocPoint::Dot => PointStyle::Dot,
            DocPoint::Ring => PointStyle::Ring,
            DocPoint::Cross => PointStyle::Cross,
            DocPoint::Square => PointStyle::Square,
            DocPoint::Diamond => PointStyle::Diamond,
        },
        label_content: match s.label_mode {
            LabelMode::Name => LabelContent::Name,
            LabelMode::NameAndValue => LabelContent::NameAndValue,
            LabelMode::Value => LabelContent::Value,
            LabelMode::Caption => LabelContent::Caption,
        },
        caption: object.caption.clone().unwrap_or_default(),
        // Vilkåret tolkes når alle navnene finnes, se [`restore_conditions`].
        condition: None,
        fixed: s.fixed,
        unselectable: s.unselectable,
        // --- conic --- ligger i geometrikjernens del av posten, se [`record`].
        general_form: false,
        // --- dynamics --- likeså. Fargeuttrykkene tolkes med vilkårene.
        trace: false,
        breakpoint: false,
        color_rule: None,
    }
}

fn restore_conditions(c: &mut Construction, objects: &[ObjectRecord]) -> Result<(), String> {
    for object in objects {
        let Some(text) = &object.style.condition else { continue };
        let broken = |e: String| format!("vilkåret til «{}» kunne ikke leses: {e}", object.name);
        let Some(id) = c.find(&object.name) else { continue };
        let condition = c.parse_stored(text).map_err(|e| broken(e.message))?;
        let mut style = c
            .get(id)
            .map(|o| o.style.clone())
            .unwrap_or_else(|| Style::for_kind(skolecas_geo::ObjectKind::Number, false));
        style.look.condition = Some(condition);
        c.set_style(id, style).map_err(|e| broken(e.to_string()))?;
    }
    c.clear_history();
    Ok(())
}
// --- /settings/export/exam ---

// --- dynamics ---
/// Dynamiske farger kan vise til alle objekter, så de tolkes etter at objektene er laget.
fn restore_colors(c: &mut Construction, objects: &[ObjectRecord]) -> Result<(), String> {
    for object in objects {
        let Some(tool) = &object.tool_definition else { continue };
        let Ok(tool) = serde_json::from_value::<ToolDefinition>(tool.clone()) else { continue };
        if tool.color_rule.is_empty() {
            continue;
        }
        let broken = |e: String| format!("fargen til «{}» kunne ikke leses: {e}", object.name);
        let Some(id) = c.find(&object.name) else { continue };
        let channels = tool
            .color_rule
            .iter()
            .map(|t| c.parse_stored(t).map_err(|e| broken(e.message)))
            .collect::<Result<Vec<_>, _>>()?;
        let Some(mut style) = c.get(id).map(|o| o.style.clone()) else { continue };
        // Uttrykk som viser til noe som ikke finnes mer, beholdes: fargen virker ikke da.
        style.look.color_rule = ColorRule::from_channels(channels);
        c.set_style(id, style).map_err(|e| broken(e.to_string()))?;
    }
    c.clear_history();
    Ok(())
}

fn object_record(record: Record) -> ObjectRecord {
    let tool = ToolDefinition {
        tool: record.tool,
        args: record.args,
        order: record.order,
        exact: record.style.exact,
        slider: record.slider,
        // --- conic ---
        general_form: record.style.look.general_form,
        // --- dynamics ---
        trace: record.style.look.trace,
        breakpoint: record.style.look.breakpoint,
        color_rule: record
            .style
            .look
            .color_rule
            .iter()
            .flat_map(ColorRule::channels)
            .map(to_text)
            .collect(),
    };
    let s = record.style;
    let look = s.look;
    let (line_dash, dash_auto) = doc_dash(look.dash);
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
            line_dash,
            dash_auto,
            point_style: match look.point_style {
                PointStyle::Dot => DocPoint::Dot,
                PointStyle::Ring => DocPoint::Ring,
                PointStyle::Cross => DocPoint::Cross,
                PointStyle::Square => DocPoint::Square,
                PointStyle::Diamond => DocPoint::Diamond,
            },
            label_mode: match look.label_content {
                LabelContent::Name => LabelMode::Name,
                LabelContent::NameAndValue => LabelMode::NameAndValue,
                LabelContent::Value => LabelMode::Value,
                LabelContent::Caption => LabelMode::Caption,
            },
            condition: look.condition.as_ref().map(to_text),
            fixed: look.fixed,
            unselectable: look.unselectable,
        },
        caption: Some(look.caption).filter(|c| !c.is_empty()),
    }
}

/// Fyll dokumentet med innholdet i konstruksjonen. `results` er svarene på CAS-radene.
pub(crate) fn write(
    c: &Construction,
    results: &[CasRowDto],
    document: &mut Document,
) -> Result<(), String> {
    let records = c.export().map_err(|e| e.to_string())?;
    document.objects = records.into_iter().map(object_record).collect();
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
            // --- conic ---
            look: Look {
                general_form: tool.general_form,
                // --- dynamics ---
                trace: tool.trace,
                breakpoint: tool.breakpoint,
                ..look(object)
            },
        },
        auxiliary: s.auxiliary,
        slider: tool.slider,
    })
}

// --- filer ---
fn unsaveable(reason: impl std::fmt::Display) -> String {
    format!(
        "dokumentet ble ikke lagret, for det kunne ikke blitt åpnet igjen ({reason}). \
         Forenkle eller slett objektet, og lagre på nytt"
    )
}

/// Kan tekstene i konstruksjonen leses igjen? Sjekkes ved lagring til fil, så en fil aldri
/// erstattes av en som ikke kan åpnes.
pub(crate) fn check_saveable(c: &Construction) -> Result<(), String> {
    let records = c.export().map_err(|e| e.to_string())?;
    Construction::check_records(&records).map_err(unsaveable)?;
    check_looks(c, &records).map_err(unsaveable)
}

/// Vilkår og fargeuttrykk tolkes også på nytt ved åpning.
fn check_looks(c: &Construction, records: &[Record]) -> Result<(), String> {
    for record in records {
        let look = &record.style.look;
        let colors = look.color_rule.iter().flat_map(ColorRule::channels);
        for expr in look.condition.iter().chain(colors) {
            c.parse_stored(&to_text(expr)).map_err(|e| {
                format!("vilkåret eller fargen til «{}»: {}", record.name, e.message)
            })?;
        }
    }
    Ok(())
}

/// Gjenskap konstruksjonen i et dokument.
pub(crate) fn read(document: &Document) -> Result<Construction, String> {
    read_content(document).map_err(|reason| match document.format {
        newer if newer.minor_is_newer() => format!(
            "filen er laget med en nyere versjon av SkoleCAS (filformat {newer}) og har innhold \
             denne versjonen ikke kan lese. Oppdater SkoleCAS for å åpne den ({reason})"
        ),
        _ => reason,
    })
}
// --- /filer ---

fn read_content(document: &Document) -> Result<Construction, String> {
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
    let settings = DocSettings::of(document);
    let degrees = document.settings.angle_unit == AngleUnit::Degrees;
    let mut c = Construction::import_with(&records, rows, degrees).map_err(|e| e.to_string())?;
    settings.configure(&mut c);
    // --- probability ---
    if let Some(state) = &document.probability {
        let state = crate::probability::with_points(state.clone());
        c.set_panel_state(crate::probability::PANEL, state.to_string());
        c.clear_history();
    }
    // --- /probability ---
    // --- sheet ---
    crate::sheet::read(document, &mut c)?;
    // Vilkår kan vise til celler, så de kommer sist.
    restore_conditions(&mut c, &document.objects)?;
    // --- dynamics ---
    restore_colors(&mut c, &document.objects)?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use skolecas_expr::{BinaryOp, Expr, Number};
    use skolecas_geo::Definition;

    use crate::Session;

    // Et tre som er dypere enn det som kan leses igjen, kan ikke tastes inn, men lages direkte.
    #[test]
    fn what_cannot_be_read_back_is_not_saved_to_a_file() {
        std::thread::Builder::new().stack_size(64 << 20).spawn(refused).unwrap().join().unwrap();
    }

    fn refused() {
        let path = std::env::temp_dir().join(format!("skolecas-dyp-{}.skcas", std::process::id()));
        let mut session = Session::new();
        session.save_to(path.clone()).unwrap();
        let before = fs::read(&path).unwrap();
        let one = || Expr::Number(Number::from(1));
        let deep = (0..1600).fold(one(), |sum, _| Expr::binary(BinaryOp::Add, sum, one()));
        session.construction.add_named("a", Definition::Expression(deep)).unwrap();
        let error = session.save_to(path.clone()).unwrap_err();
        assert!(error.contains("ikke lagret") && error.contains("«a»"), "{error}");
        assert_eq!(fs::read(&path).unwrap(), before);
        // Sikkerhetskopien skrives likevel, så innholdet finnes på disk.
        assert_eq!(session.to_document().unwrap().objects.len(), 1);
        let _ = fs::remove_file(path);
    }
}
