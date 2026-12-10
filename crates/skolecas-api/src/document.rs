//! Oversettelsen mellom objektmodellen og dokumentet i `.skcas`-filen.

use crate::errors::Reason;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skolecas_doc::{
    AngleUnit, CasOutput, CasRow, Interpretation, LabelMode, LineDash, ObjectRecord,
    PointStyle as DocPoint, Style as DocStyle, SurfaceContent, Task, UnknownFields,
};
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_expr::to_text;
use skolecas_geo::{
    ColorRule, Construction, Dash, LabelContent, Look, ObjectId, ObjectKind, PointStyle, Record,
    SliderSpec, Style, TextRow,
};

use crate::cas_rows::Row;
use crate::settings::DocSettings;
use crate::{CasMode, CasRowDto, SurfaceKind};

/// Geometrikjernens egen del av en objektpost.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct ToolDefinition {
    tool: String,
    args: Vec<String>,
    order: u64,
    exact: bool,
    slider: Option<SliderSpec>,
    /// Likningen til et kjeglesnitt vises på generell form.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    general_form: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    trace: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    breakpoint: bool,
    /// Uttrykkene bak en dynamisk farge.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    color_rule: Vec<String>,
    /// Felt fra nyere underversjoner, se [`crate::preserved`].
    #[serde(flatten)]
    unknown: UnknownFields,
}

/// Verktøyet, argumentene og de ukjente feltene i en lagret verktøydefinisjon.
pub(crate) fn tool_parts(definition: &Value) -> (String, Vec<String>, UnknownFields) {
    let tool = ToolDefinition::deserialize(definition).unwrap_or_default();
    (tool.tool, tool.args, tool.unknown)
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
/// Etter navnet i merket: valget mellom definisjon (`d`) og likning (`e`).
const CHOICE: char = '~';
/// Etter valget: svaret står i den andre formen enn dokumentets svarform.
const FLIP: char = '^';
/// Sist i merket, fulgt av `1` eller `0`: elevens valg om raden er med i besvarelsen (●/○).
const INCLUDE: char = '*';

/// Foran id-en til objektet i merket. Uten står navnet der, slik det er lest fra en fil.
const BY_ID: char = '#';

/// CAS-radene lagres i objektmodellen, så de følger samme angrelogg. Objektet raden viser, står
/// med id-en i merket; navnet hentes først når dokumentet skrives.
pub(crate) fn text_row(row: &Row) -> TextRow {
    tagged(row, row.graphics.map(|id| format!("{BY_ID}{}", id.0)))
}

/// Raden med `shown` (id-en med [`BY_ID`] foran, eller navnet) som objektet den viser.
fn tagged(row: &Row, shown: Option<String>) -> TextRow {
    let mut tag = serde_json::to_value(row.mode)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    if let Some(shown) = shown {
        tag.push(SHOWN);
        tag.push_str(&shown);
    }
    if let Some(choice) = row.interpretation {
        tag.push(CHOICE);
        tag.push(if choice == Interpretation::Definition { 'd' } else { 'e' });
    }
    if row.flipped {
        tag.push(FLIP);
    }
    if let Some(included) = row.included {
        tag.push(INCLUDE);
        tag.push(if included { '1' } else { '0' });
    }
    TextRow { input: row.input.clone(), tag }
}

pub(crate) fn rows(c: &Construction) -> Vec<Row> {
    c.rows()
        .iter()
        .map(|r| {
            let (tag, included) = match r.tag.rsplit_once(INCLUDE) {
                Some((rest, "1")) => (rest, Some(true)),
                Some((rest, "0")) => (rest, Some(false)),
                _ => (r.tag.as_str(), None),
            };
            let (flipped_tag, flipped) = match tag.strip_suffix(FLIP) {
                Some(rest) => (rest, true),
                None => (tag, false),
            };
            let (tag, interpretation) = match flipped_tag.rsplit_once(CHOICE) {
                Some((tag, "d")) => (tag, Some(Interpretation::Definition)),
                Some((tag, "e")) => (tag, Some(Interpretation::Equation)),
                _ => (flipped_tag, None),
            };
            let (mode, graphics) = match tag.split_once(SHOWN) {
                Some((mode, shown)) => {
                    let id = match shown.strip_prefix(BY_ID) {
                        Some(id) => id.parse().ok().map(ObjectId),
                        None => c.find(shown),
                    };
                    (mode, id)
                }
                None => (tag, None),
            };
            Row {
                input: r.input.clone(),
                mode: serde_json::from_value(Value::String(mode.to_owned()))
                    .unwrap_or(CasMode::Exact),
                graphics,
                interpretation,
                flipped,
                included,
            }
        })
        .collect()
}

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
        // Ligger i geometrikjernens del av posten, se [`record`].
        general_form: false,
        // Også der. Fargeuttrykkene tolkes med vilkårene.
        trace: false,
        breakpoint: false,
        color_rule: None,
    }
}

fn restore_conditions(c: &mut Construction, objects: &[ObjectRecord]) -> Result<(), Message> {
    for object in objects {
        let Some(text) = &object.style.condition else { continue };
        let broken = |e: Message| msg!("file.condition", name = &object.name, reason = e);
        let Some(id) = c.find(&object.name) else { continue };
        let condition = c.parse_stored(text).map_err(|e| broken(e.message))?;
        let mut style = c
            .get(id)
            .map(|o| o.style.clone())
            .unwrap_or_else(|| Style::for_kind(skolecas_geo::ObjectKind::Number, false));
        style.look.condition = Some(condition);
        c.set_style(id, style).map_err(|e| broken(e.message()))?;
    }
    c.clear_history();
    Ok(())
}

/// Dynamiske farger kan vise til alle objekter, så de tolkes etter at objektene er laget.
fn restore_colors(c: &mut Construction, objects: &[ObjectRecord]) -> Result<(), Message> {
    for object in objects {
        let Some(tool) = &object.tool_definition else { continue };
        let Ok(tool) = serde_json::from_value::<ToolDefinition>(tool.clone()) else { continue };
        if tool.color_rule.is_empty() {
            continue;
        }
        let broken = |e: Message| msg!("file.color", name = &object.name, reason = e);
        let Some(id) = c.find(&object.name) else { continue };
        let channels = tool
            .color_rule
            .iter()
            .map(|t| c.parse_stored(t).map_err(|e| broken(e.message)))
            .collect::<Result<Vec<_>, _>>()?;
        let Some(mut style) = c.get(id).map(|o| o.style.clone()) else { continue };
        // Uttrykk som viser til noe som ikke finnes mer, beholdes: fargen virker ikke da.
        style.look.color_rule = ColorRule::from_channels(channels);
        c.set_style(id, style).map_err(|e| broken(e.message()))?;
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
        general_form: record.style.look.general_form,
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
        unknown: UnknownFields::new(),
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
            unknown: UnknownFields::new(),
        },
        caption: Some(look.caption).filter(|c| !c.is_empty()),
        unknown: UnknownFields::new(),
    }
}

/// Innholdet til flaten `kind` i dokumentet.
pub(crate) fn content(document: &Task, kind: SurfaceKind) -> &SurfaceContent {
    match kind {
        SurfaceKind::Plane => &document.plane,
        SurfaceKind::Space => &document.space,
    }
}

pub(crate) fn content_mut(document: &mut Task, kind: SurfaceKind) -> &mut SurfaceContent {
    match kind {
        SurfaceKind::Plane => &mut document.plane,
        SurfaceKind::Space => &mut document.space,
    }
}

/// Fyll flaten med innholdet i konstruksjonen. `results` er svarene på CAS-radene.
pub(crate) fn write(
    c: &Construction,
    results: &[CasRowDto],
    surface: &mut SurfaceContent,
) -> Result<(), Message> {
    let records = c.export().map_err(Reason::reason)?;
    surface.objects = records.into_iter().map(object_record).collect();
    surface.cas_rows = rows(c)
        .into_iter()
        .zip(results)
        .map(|(row, result)| CasRow {
            // Med objektet et merke holder skjult (`Row::parked`), så koblingen følger fila.
            graphics: row.graphics.and_then(|id| c.get(id)).map(|o| o.name.clone()),
            input: row.input,
            mode: doc_mode(row.mode),
            interpretation: row.interpretation,
            flipped: row.flipped,
            included: row.included,
            output: result.output.as_ref().map(|o| CasOutput {
                text: o.text.clone(),
                latex: Some(o.latex.clone()),
                unknown: UnknownFields::new(),
            }),
            unknown: UnknownFields::new(),
        })
        .collect();
    Ok(())
}

/// Regnearket og sannsynlighetspanelet, som hører til planet.
pub(crate) fn write_panels(plane: &Construction, document: &mut Task) -> Result<(), Message> {
    crate::sheet::write(plane, document)?;
    document.probability =
        plane.panel_state(crate::probability::PANEL).and_then(|s| serde_json::from_str(s).ok());
    Ok(())
}

fn record(object: &ObjectRecord) -> Result<Record, Message> {
    let tool: ToolDefinition = match &object.tool_definition {
        Some(value) => serde_json::from_value(value.clone()).map_err(|e| {
            msg!("file.toolDefinition", name = &object.name, reason = e.to_string())
        })?,
        None => ToolDefinition::default(),
    };
    let kind: ObjectKind = serde_json::from_value(Value::String(object.kind.clone()))
        .map_err(|_| msg!("file.unknownKind", name = &object.name, kind = &object.kind))?;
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
            look: Look {
                general_form: tool.general_form,
                trace: tool.trace,
                breakpoint: tool.breakpoint,
                ..look(object)
            },
        },
        auxiliary: s.auxiliary,
        slider: tool.slider,
    })
}

fn unsaveable(reason: Message) -> Message {
    msg!("file.unsaveable", reason = reason)
}

/// Kan tekstene i konstruksjonen leses igjen? Sjekkes ved lagring til fil, så en fil aldri
/// erstattes av en som ikke kan åpnes.
pub(crate) fn check_saveable(c: &Construction) -> Result<(), Message> {
    let records = c.export().map_err(Reason::reason)?;
    Construction::check_records(&records).map_err(|e| unsaveable(e.message()))?;
    check_looks(c, &records).map_err(unsaveable)
}

/// Vilkår og fargeuttrykk tolkes også på nytt ved åpning.
fn check_looks(c: &Construction, records: &[Record]) -> Result<(), Message> {
    for record in records {
        let look = &record.style.look;
        let colors = look.color_rule.iter().flat_map(ColorRule::channels);
        for expr in look.condition.iter().chain(colors) {
            c.parse_stored(&to_text(expr))
                .map_err(|e| msg!("file.look", name = &record.name, reason = e.message))?;
        }
    }
    Ok(())
}

/// Gjenskap konstruksjonen til flaten `kind` i en oppgave lest fra en fil i `format`.
pub(crate) fn read(
    document: &Task,
    kind: SurfaceKind,
    format: skolecas_doc::FormatVersion,
) -> Result<Construction, Message> {
    read_content(document, kind).map_err(|reason| match format {
        newer if newer.minor_is_newer() => {
            msg!("file.newerContent", format = newer.to_string(), reason = reason)
        }
        _ => reason,
    })
}

fn read_content(document: &Task, kind: SurfaceKind) -> Result<Construction, Message> {
    let surface = content(document, kind);
    let records = surface.objects.iter().map(record).collect::<Result<Vec<_>, _>>()?;
    let rows = surface
        .cas_rows
        .iter()
        .map(|r| {
            let row = Row {
                input: r.input.clone(),
                mode: api_mode(r.mode),
                graphics: None,
                interpretation: r.interpretation,
                flipped: r.flipped,
                included: r.included,
            };
            tagged(&row, r.graphics.clone())
        })
        .collect();
    let settings = DocSettings::of(document);
    let degrees = document.settings.angle_unit == AngleUnit::Degrees;
    let mut c = Construction::import_in(kind.dimension(), &records, rows, degrees)
        .map_err(Reason::reason)?;
    // Filen viser til objektene med navn; i minnet holder radene id-en.
    let by_id = self::rows(&c).iter().map(text_row).collect();
    c.set_rows(by_id);
    c.clear_history();
    settings.configure(&mut c);
    // Regneark og sannsynlighet hører til planet.
    if kind == SurfaceKind::Plane {
        if let Some(state) = &document.probability {
            let state = crate::probability::with_points(state.clone());
            c.set_panel_state(crate::probability::PANEL, state.to_string());
            c.clear_history();
        }
        crate::sheet::read(document, &mut c)?;
    }
    // Vilkår kan vise til celler, så de kommer sist.
    restore_conditions(&mut c, &surface.objects)?;
    restore_colors(&mut c, &surface.objects)?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use skolecas_expr::{BinaryOp, Expr, Number};
    use skolecas_geo::Definition;

    /// Hvert valg på raden (vist, d/e, byttet form, ●/○) leses tilbake slik det ble skrevet, i alle
    /// kombinasjoner.
    #[test]
    fn every_row_choice_survives_the_tag() {
        use super::*;
        let mut c = Construction::new();
        let shown = c.add_named("f", Definition::Expression(Expr::Number(Number::from(1)))).ok();
        let mut written = Vec::new();
        for graphics in [None, shown] {
            for interpretation in
                [None, Some(Interpretation::Definition), Some(Interpretation::Equation)]
            {
                for flipped in [false, true] {
                    for included in [None, Some(true), Some(false)] {
                        written.push(Row {
                            input: "x".to_owned(),
                            mode: CasMode::Numeric,
                            graphics,
                            interpretation,
                            flipped,
                            included,
                        });
                    }
                }
            }
        }
        c.set_rows(written.iter().map(text_row).collect());
        assert_eq!(rows(&c), written);
    }

    // Et tre som er dypere enn det som kan leses igjen, kan ikke tastes inn, men lages direkte.
    #[test]
    fn what_cannot_be_read_back_is_not_saved_to_a_file() {
        std::thread::Builder::new().stack_size(64 << 20).spawn(refused).unwrap().join().unwrap();
    }

    fn refused() {
        let path = std::env::temp_dir().join(format!("skolecas-dyp-{}.skcas", std::process::id()));
        let mut host = crate::Host::new(None);
        host.save_to(path.clone()).unwrap();
        let before = fs::read(&path).unwrap();
        let one = || Expr::Number(Number::from(1));
        let deep = (0..1600).fold(one(), |sum, _| Expr::binary(BinaryOp::Add, sum, one()));
        host.session.surface.construction.add_named("a", Definition::Expression(deep)).unwrap();
        let error = host.save_to(path.clone()).unwrap_err().to_string();
        assert!(error.contains("ikke lagret") && error.contains("«a»"), "{error}");
        assert_eq!(fs::read(&path).unwrap(), before);
        // Sikkerhetskopien skrives likevel, så innholdet finnes på disk.
        assert_eq!(host.to_document().unwrap().tasks[0].plane.objects.len(), 1);
        let _ = fs::remove_file(path);
    }
}
