//! Egenskapsdialogen: les og endre utseendet til ett eller flere objekter.

use serde::{Deserialize, Serialize};
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_expr::to_text;
use skolecas_geo::{
    ColorRule, DEPENDENT, Dash, GeoError, INK, LabelContent, ObjectId, PALETTE, Point2, PointStyle,
};

use crate::errors::geo_error;
use crate::{ErrorDto, ObjectKind, Session};

const MAX_LAYER: u8 = 9;
const MAX_CAPTION: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropsDto {
    pub id: u64,
    pub name: String,
    pub kind: ObjectKind,
    pub definition: String,
    pub caption: String,
    pub visible: bool,
    pub label_visible: bool,
    pub label_content: LabelContent,
    pub color: String,
    pub line_width: f32,
    pub dash: Dash,
    pub point_style: PointStyle,
    pub point_size: f32,
    pub fill_opacity: f32,
    pub condition: String,
    pub layer: u8,
    pub fixed: bool,
    pub selectable: bool,
    /// Er objektet et fritt tall med glider?
    pub has_slider: bool,
    /// Vises glideren i grafikkfeltet?
    pub slider_shown: bool,
    // --- dynamics ---
    pub trace: bool,
    pub breakpoint: bool,
    /// Uttrykkene bak en dynamisk farge: fargetonen, eller rødt, grønt og blått. Tom uten.
    pub color_rule: Vec<String>,
}

/// Endringer. Felter som mangler, beholdes. Navn og definisjon gjelder bare ett objekt.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PropsPatch {
    pub name: Option<String>,
    pub definition: Option<String>,
    pub caption: Option<String>,
    pub visible: Option<bool>,
    pub label_visible: Option<bool>,
    pub label_content: Option<LabelContent>,
    pub color: Option<String>,
    pub line_width: Option<f32>,
    pub dash: Option<Dash>,
    pub point_style: Option<PointStyle>,
    pub point_size: Option<f32>,
    pub fill_opacity: Option<f32>,
    /// Tom tekst fjerner vilkåret.
    pub condition: Option<String>,
    pub layer: Option<u8>,
    pub fixed: Option<bool>,
    pub selectable: Option<bool>,
    pub slider_shown: Option<bool>,
    /// Hvor en glider som slås på, legges.
    pub slider_at: Option<[f64; 2]>,
    // --- dynamics ---
    pub trace: Option<bool>,
    pub breakpoint: Option<bool>,
    /// Tom liste fjerner den dynamiske fargen.
    pub color_rule: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum PropsResult {
    Ok,
    Error {
        /// Feltet i dialogen feilen gjelder.
        field: String,
        error: ErrorDto,
    },
}

fn known_color(color: &str) -> bool {
    PALETTE.contains(&color)
        || color == INK
        || color == DEPENDENT
        || (color.len() == 7
            && color.starts_with('#')
            && color.chars().skip(1).all(|c| c.is_ascii_hexdigit()))
}

fn invalid(message: Message) -> GeoError {
    GeoError::InvalidExpression(message)
}

fn clamped(value: Option<f32>, current: f32, low: f32, high: f32) -> f32 {
    value.filter(|v| v.is_finite()).map_or(current, |v| v.clamp(low, high))
}

impl Session {
    pub fn object_props(&self, ids: &[u64]) -> Vec<PropsDto> {
        let c = self.construction();
        ids.iter()
            .filter_map(|&raw| {
                let object = c.get(ObjectId(raw))?;
                let dto = self.object(raw)?;
                let style = &object.style;
                Some(PropsDto {
                    id: raw,
                    name: object.name.clone(),
                    kind: dto.kind,
                    definition: dto.text,
                    caption: style.look.caption.clone(),
                    visible: style.visible,
                    label_visible: style.label_visible,
                    label_content: style.look.label_content,
                    color: style.color.clone(),
                    line_width: style.line_thickness,
                    dash: style.look.dash,
                    point_style: style.look.point_style,
                    point_size: style.point_size,
                    fill_opacity: style.fill_opacity,
                    condition: style.look.condition.as_ref().map(to_text).unwrap_or_default(),
                    layer: style.layer,
                    fixed: style.look.fixed,
                    selectable: !style.look.unselectable,
                    has_slider: object.slider.is_some(),
                    slider_shown: object.slider.is_some_and(|s| s.position.is_some()),
                    // --- dynamics ---
                    trace: style.look.trace,
                    breakpoint: style.look.breakpoint,
                    color_rule: style
                        .look
                        .color_rule
                        .iter()
                        .flat_map(ColorRule::channels)
                        .map(to_text)
                        .collect(),
                })
            })
            .collect()
    }

    /// Endre egenskapene til objektene, som ett angresteg. Ved feil endres ingenting.
    pub fn set_props(&mut self, ids: &[u64], patch: &PropsPatch) -> PropsResult {
        self.end_gesture();
        let single = ids.len() == 1;
        let mut field = "";
        let result = self.construction.transaction(|c| {
            for &raw in ids {
                let id = ObjectId(raw);
                if single && let Some(text) = &patch.definition {
                    field = "definition";
                    let current = c.definition_expr(id).map(|e| to_text(&e))?;
                    if *text != current {
                        let expr = c.parse(text).map_err(|e| invalid(e.message))?;
                        c.edit_input(id, expr)?;
                    }
                }
                if single && let Some(name) = &patch.name {
                    field = "name";
                    c.rename(id, name)?;
                }
                field = "style";
                let object = c.get(id).ok_or(GeoError::UnknownObject(id))?;
                let mut style = object.style.clone();
                let slider = object.slider;
                style.visible = patch.visible.unwrap_or(style.visible);
                style.label_visible = patch.label_visible.unwrap_or(style.label_visible);
                if let Some(color) = &patch.color {
                    if !known_color(color) {
                        field = "color";
                        return Err(invalid(msg!("prop.colorForm")));
                    }
                    style.color = color.clone();
                    // --- dynamics --- en valgt farge erstatter den dynamiske.
                    style.look.color_rule = None;
                }
                style.line_thickness = clamped(patch.line_width, style.line_thickness, 0.5, 12.0);
                style.point_size = clamped(patch.point_size, style.point_size, 1.0, 20.0);
                style.fill_opacity = clamped(patch.fill_opacity, style.fill_opacity, 0.0, 1.0);
                style.layer = patch.layer.map_or(style.layer, |l| l.min(MAX_LAYER));
                let look = &mut style.look;
                look.dash = patch.dash.unwrap_or(look.dash);
                look.point_style = patch.point_style.unwrap_or(look.point_style);
                look.label_content = patch.label_content.unwrap_or(look.label_content);
                if let Some(caption) = &patch.caption {
                    look.caption = caption.chars().take(MAX_CAPTION).collect();
                }
                // --- dynamics ---
                look.trace = patch.trace.unwrap_or(look.trace);
                look.breakpoint = patch.breakpoint.unwrap_or(look.breakpoint);
                look.fixed = patch.fixed.unwrap_or(look.fixed);
                look.unselectable = patch.selectable.map_or(look.unselectable, |s| !s);
                c.set_style(id, style)?;
                // --- dynamics ---
                if let Some(channels) = &patch.color_rule {
                    field = "colorRule";
                    let channels = channels
                        .iter()
                        .map(|t| c.parse(t.trim()).map_err(|e| invalid(e.message)))
                        .collect::<Result<Vec<_>, _>>()?;
                    let given = !channels.is_empty();
                    let rule = ColorRule::from_channels(channels);
                    if given && rule.is_none() {
                        return Err(invalid(msg!("prop.hueOrChannels")));
                    }
                    c.set_color_rule(id, rule)?;
                }
                if let Some(text) = &patch.condition {
                    field = "condition";
                    let condition = match text.trim() {
                        "" => None,
                        text => Some(c.parse(text).map_err(|e| invalid(e.message))?),
                    };
                    c.set_condition(id, condition)?;
                }
                if let Some(shown) = patch.slider_shown
                    && let Some(spec) = slider
                    && spec.position.is_some() != shown
                {
                    field = "slider";
                    let at =
                        patch.slider_at.map_or(Point2::new(0.0, 0.0), |[x, y]| Point2::new(x, y));
                    c.set_slider_position(id, shown.then_some(at))?;
                }
            }
            Ok(())
        });
        // --- dynamics --- et spor som slås av, fjernes; slås det på, begynner det her.
        if result.is_ok() && patch.trace == Some(false) {
            ids.iter().for_each(|id| {
                self.trace_clear(Some(*id));
            });
        }
        self.record_traces();
        match result {
            Ok(()) => PropsResult::Ok,
            Err(e) => {
                PropsResult::Error { field: field.to_owned(), error: geo_error(&e, None).into() }
            }
        }
    }

    /// Flytt en glider i grafikkfeltet. Kall med samme `gesture` angres samlet.
    pub fn move_slider(&mut self, id: u64, x: f64, y: f64, gesture: u64) -> bool {
        let id_ = ObjectId(id);
        let movable = self
            .construction()
            .get(id_)
            .is_some_and(|o| !o.style.look.fixed && o.slider.is_some_and(|s| s.position.is_some()));
        if !movable {
            return false;
        }
        self.continue_gesture(Some((id, gesture)));
        self.construction.set_slider_position(id_, Some(Point2::new(x, y))).is_ok()
    }
}
