//! Egenskapsdialogen: les og endre utseendet til ett eller flere objekter.

use serde::{Deserialize, Serialize};
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_expr::to_text;
use skolecas_geo::{
    ColorRule, DEPENDENT, Dash, GeoError, INK, LabelContent, ObjectId, PALETTE, Point2, PointStyle,
    SliderSpec, Sliders, long_hex,
};

use crate::errors::geo_error;
use crate::session::input_error;
use crate::{InputResult, ObjectKind, Session};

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
    pub trace: bool,
    pub breakpoint: bool,
    /// Uttrykkene bak en dynamisk farge: fargetonen, eller rødt, grønt og blått. Tom uten.
    pub color_rule: Vec<String>,
}

/// Endringer av objekter. Felter som mangler, beholdes. Navn og definisjon gjelder bare ett objekt.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ObjectPatch {
    pub name: Option<String>,
    pub definition: Option<String>,
    pub caption: Option<String>,
    pub visible: Option<bool>,
    /// Vis verdien eksakt.
    pub exact: Option<bool>,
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
    pub slider_min: Option<f64>,
    pub slider_max: Option<f64>,
    pub slider_step: Option<f64>,
    pub slider_shown: Option<bool>,
    /// Hvor en glider som slås på, legges.
    pub slider_at: Option<[f64; 2]>,
    pub trace: Option<bool>,
    pub breakpoint: Option<bool>,
    /// Tom liste fjerner den dynamiske fargen.
    pub color_rule: Option<Vec<String>>,
    /// En ny definisjon lager glidere for navn som ikke er definert, i stedet for å avvises.
    pub create_sliders: bool,
}

impl ObjectPatch {
    /// Gliderområdet etter endringen. `None` når den ikke gjelder området.
    fn slider_range(&self, current: Option<SliderSpec>) -> Option<Result<SliderSpec, GeoError>> {
        let changed = [self.slider_min, self.slider_max, self.slider_step];
        if changed.iter().all(Option::is_none) {
            return None;
        }
        let spec = current.unwrap_or_default();
        let merged = SliderSpec {
            min: self.slider_min.unwrap_or(spec.min),
            max: self.slider_max.unwrap_or(spec.max),
            step: self.slider_step.unwrap_or(spec.step),
            ..spec
        };
        let valid = current.is_some()
            && [merged.min, merged.max, merged.step].iter().all(|v| v.is_finite())
            && merged.min < merged.max
            && merged.step > 0.0;
        Some(if valid { Ok(merged) } else { Err(invalid(msg!("invalidRange"))) })
    }
}

/// Fargen slik den lagres: et navn fra paletten, eller en egen farge som `#rrggbb`.
fn stored_color(color: &str) -> Option<String> {
    let named = PALETTE.contains(&color) || color == INK || color == DEPENDENT;
    if named { Some(color.to_owned()) } else { long_hex(color) }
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

    /// Endre definisjon, utseende eller innstillinger for objektene, som ett angresteg. Ved feil
    /// endres ingenting. Svaret har med det første objektet.
    pub fn update_objects(&mut self, ids: &[u64], patch: &ObjectPatch) -> InputResult {
        // Radene som viser objektene, følger en ny definisjon, og glidere som lages får rader
        // (`with_rows`). En verdi som flyttes, for eksempel av en ny min, står også i raden (M9).
        self.with_rows(|s| {
            let result = s.update_objects_inner(ids, patch);
            s.follow_points();
            result
        })
    }

    fn update_objects_inner(&mut self, ids: &[u64], patch: &ObjectPatch) -> InputResult {
        self.end_gesture();
        let first = ids.first().map(|&id| ObjectId(id));
        let known = |id: &u64| self.surface.construction.get(ObjectId(*id)).is_some();
        let Some(first) = first.filter(|_| ids.iter().all(known)) else {
            return input_error(msg!("notFound"), "");
        };
        let single = ids.len() == 1;
        let own = self.surface.construction.get(first).filter(|_| single).map(|o| o.name.clone());
        // En feil med en ny definisjon merkes i den; ellers er det ingen tekst å peke i.
        let mut source = "";
        let mut definition = None;
        if single && let Some(text) = &patch.definition {
            let current = self.surface.construction.definition_expr(first).map(|e| to_text(&e));
            if current.ok().as_ref() != Some(text) {
                source = text;
                if let Some(result) = self.reject_custom(text) {
                    return result;
                }
                match self.parse(text) {
                    Ok(expr) => definition = Some(expr),
                    Err(result) => return *result,
                }
            }
        }
        let sliders = if patch.create_sliders { Sliders::Create } else { Sliders::Reject };
        let result = self.surface.construction.transaction(|c| {
            for &raw in ids {
                let id = ObjectId(raw);
                if let Some(expr) = definition.take() {
                    c.edit_input_with(id, expr, sliders)?;
                }
                if single && let Some(name) = &patch.name {
                    let old = c.get(id).map(|o| o.name.clone()).unwrap_or_default();
                    c.rename(id, name)?;
                    // Raden som viser objektet, definerer det nye navnet, og radene som
                    // bruker det, bruker det nye.
                    let mut rows = crate::document::rows(c);
                    if crate::cas_rows::rename_rows(c, &mut rows, id, &old) {
                        c.set_rows(rows.iter().map(crate::document::text_row).collect());
                    }
                }
                let object = c.get(id).ok_or(GeoError::UnknownObject(id))?;
                let mut style = object.style.clone();
                let slider = object.slider;
                style.visible = patch.visible.unwrap_or(style.visible);
                style.exact = patch.exact.unwrap_or(style.exact);
                style.label_visible = patch.label_visible.unwrap_or(style.label_visible);
                if let Some(color) = &patch.color {
                    style.color =
                        stored_color(color).ok_or_else(|| invalid(msg!("prop.colorForm")))?;
                    // En valgt farge erstatter den dynamiske.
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
                look.trace = patch.trace.unwrap_or(look.trace);
                look.breakpoint = patch.breakpoint.unwrap_or(look.breakpoint);
                look.fixed = patch.fixed.unwrap_or(look.fixed);
                look.unselectable = patch.selectable.map_or(look.unselectable, |s| !s);
                c.set_style(id, style)?;
                if let Some(channels) = &patch.color_rule {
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
                    let condition = match text.trim() {
                        "" => None,
                        text => Some(c.parse(text).map_err(|e| invalid(e.message))?),
                    };
                    c.set_condition(id, condition)?;
                }
                if let Some(range) = patch.slider_range(slider) {
                    c.set_slider_range(id, range?)?;
                }
                if let Some(shown) = patch.slider_shown
                    && let Some(spec) = slider
                    && spec.position.is_some() != shown
                {
                    let at =
                        patch.slider_at.map_or(Point2::new(0.0, 0.0), |[x, y]| Point2::new(x, y));
                    c.set_slider_position(id, shown.then_some(at))?;
                }
            }
            Ok(())
        });
        // Et spor som slås av, fjernes; slås det på, begynner det her.
        if result.is_ok() && patch.trace == Some(false) {
            ids.iter().for_each(|id| {
                self.trace_clear(Some(*id));
            });
        }
        self.record_traces();
        match result {
            Ok(()) => self.ok(first),
            Err(e) => input_error(geo_error(&e, own.as_deref()), source),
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
        self.surface.construction.set_slider_position(id_, Some(Point2::new(x, y))).is_ok()
    }
}
