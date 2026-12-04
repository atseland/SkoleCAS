//! 3D-visningen: scenen, draing av punkter, klikkverktøyene og verdiene i algebrafeltet.
//!
//! Trekantnett og polylinjer sendes som base64 av tette tabeller (`f32` og `u32`, minste byte
//! først), så svarene holder seg små også for tette flater.

use crate::errors::Reason;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_geo::{
    GeoValue, ObjectId, SpaceClick, SpaceTool, SpaceToolSession, SpaceValue, ToolOutcome,
};
use skolecas_space::{AxisOptions, Grid, Item3, Quality, Scene3, Style3, Vec3, ViewBox, axes};

use crate::errors::geo_error;
use crate::format::{Value, decimal_text};
use crate::{Session, ToolResult, ToolStatus, ValueDto, labels};

/// Hvor nær et nytt punkt må være det første for å lukke en grunnflate, i piksler.
const CLOSE_PX: f64 = 10.0;

/// Oppløsningen scenen lages med: grov mens noe dras eller animeres, fin når det står stille.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SceneQuality {
    Coarse,
    #[default]
    Fine,
}

impl SceneQuality {
    fn quality(self) -> (Quality, f64) {
        let (cells, lines, implicit, curve_px) = match self {
            SceneQuality::Coarse => (36, 12, 24, 300.0),
            SceneQuality::Fine => (80, 20, 52, 900.0),
        };
        let quality = Quality {
            surface: Grid { nu: cells, nv: cells, lines },
            implicit_cells: implicit,
            ..Quality::default()
        };
        (quality, curve_px)
    }
}

/// Et klikk i 3D-visningen med et verktøy valgt.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceToolClick {
    pub tool: String,
    /// Objektet under pekeren.
    pub object: Option<u64>,
    /// Der pekerstrålen møter xy-planet.
    pub ground: Option<[f64; 2]>,
    /// Verdensenheter per skjermpiksel der man klikket.
    pub units_per_px: f64,
}

fn tool_named(id: &str) -> Option<SpaceTool> {
    Some(match id {
        "point" => SpaceTool::Point,
        "line" => SpaceTool::Line,
        "plane" => SpaceTool::Plane,
        "sphere" => SpaceTool::Sphere,
        "prism" => SpaceTool::Prism,
        "pyramid" => SpaceTool::Pyramid,
        "intersect" => SpaceTool::Intersect,
        "distance" => SpaceTool::Distance,
        "volume" => SpaceTool::Volume,
        _ => return None,
    })
}

/// Avrunding av dratte og klikkede koordinater til piksloppløsningen.
fn rounding(units_per_px: f64) -> impl Fn(f64) -> f64 {
    let decimals = if units_per_px.is_finite() && units_per_px > 0.0 {
        (-units_per_px.log10()).ceil().clamp(0.0, 12.0) as i32
    } else {
        2
    };
    let scale = 10f64.powi(decimals);
    move |v| (v * scale).round() / scale + 0.0
}

impl Session {
    /// Alt 3D-visningen skal tegne i boksen `view`.
    pub fn scene3(&self, view: ViewBox, quality: SceneQuality) -> Scene3 {
        let mut scene = Scene3::new(view);
        if view.validate().is_err() {
            return scene;
        }
        let (quality, curve_px) = quality.quality();
        scene.items = axes(&view, AxisOptions { axes: true, grid: true, frame: true });
        let mut items = self.construction.space_items(&view, &quality, curve_px);
        self.dress_space_items(&mut items);
        scene.items.extend(items);
        // Punktene et påbegynt verktøy kommer til å lage.
        let pending = self.space_tool.iter().flat_map(SpaceToolSession::pending);
        for [x, y] in pending {
            let style = Style3 { dashed: true, opacity: 0.6, ..Style3::color("--geo-ink") };
            scene.items.extend(skolecas_space::Item3::point(
                Vec3::new(x, y, 0.0),
                style,
                None,
                None,
            ));
        }
        scene
    }

    /// Etikettene etter valget i egenskapene, og ingen kobling til objekter som ikke kan velges.
    fn dress_space_items(&self, items: &mut [Item3]) {
        for item in items {
            let (object, text) = match item {
                Item3::Point { object, label, .. } => (object, label.as_mut()),
                Item3::Label { object, text, .. } => (object, Some(text)),
                Item3::Mesh { object, .. } | Item3::Polyline { object, .. } => (object, None),
            };
            let Some(found) = object.and_then(|id| self.construction.get(ObjectId(id))) else {
                continue;
            };
            if let Some(text) = text {
                *text = labels::text(&self.construction, found);
            }
            if found.style.look.unselectable {
                *object = None;
            }
        }
    }

    /// Dra et punkt i 3D-visningen. Punkter i planet blir liggende i xy-planet. Kall med samme
    /// `gesture` angres samlet.
    pub fn move_point3(
        &mut self,
        id: u64,
        [x, y, z]: [f64; 3],
        units_per_px: f64,
        gesture: Option<u64>,
    ) -> bool {
        if !self.construction.is_free_point3(ObjectId(id)) {
            return self.move_point(id, x, y, units_per_px, gesture);
        }
        if ![x, y, z].iter().all(|v| v.is_finite()) {
            return false;
        }
        let round = rounding(units_per_px);
        self.continue_gesture(gesture.map(|g| (id, g)));
        self.construction.drag_point3(ObjectId(id), [round(x), round(y), round(z)]).is_ok()
    }

    fn space_result(&self, outcome: Result<ToolOutcome, skolecas_geo::GeoError>) -> ToolResult {
        let mut result = ToolResult {
            status: ToolStatus::Ignored,
            selected: self
                .space_tool
                .iter()
                .flat_map(SpaceToolSession::selected)
                .map(|id| id.0)
                .collect(),
            picks: self.space_tool.as_ref().map_or(0, SpaceToolSession::pick_count),
            created: Vec::new(),
            error: None,
        };
        match outcome {
            Ok(ToolOutcome::Ignored) => {}
            Ok(ToolOutcome::Pending) => result.status = ToolStatus::Pending,
            Ok(ToolOutcome::NeedsValue) => result.status = ToolStatus::NeedsValue,
            Ok(ToolOutcome::Created(ids)) => {
                result.status = ToolStatus::Created;
                result.created = ids.iter().map(|id| id.0).collect();
            }
            Err(e) => {
                result.status = ToolStatus::Error;
                result.error = Some(geo_error(&e, None).into());
            }
        }
        result
    }

    /// Et klikk i 3D-visningen med et verktøy valgt.
    pub fn space_tool_click(&mut self, click: &SpaceToolClick) -> ToolResult {
        self.end_gesture();
        self.tool = None;
        let valid = click.units_per_px.is_finite()
            && click.units_per_px > 0.0
            && click.ground.is_none_or(|g| g.iter().all(|v| v.is_finite()));
        let Some(tool) = tool_named(&click.tool).filter(|_| valid) else {
            self.space_tool = None;
            return self.space_result(Ok(ToolOutcome::Ignored));
        };
        let mut session = match self.space_tool.take() {
            Some(session) if session.tool() == tool => session,
            _ => SpaceToolSession::new(tool),
        };
        let round = rounding(click.units_per_px);
        let outcome = session.click(
            &mut self.construction,
            SpaceClick {
                target: click.object.map(ObjectId),
                ground: click.ground.map(|g| g.map(&round)),
                tolerance: CLOSE_PX * click.units_per_px,
            },
        );
        self.space_tool = Some(session);
        self.space_result(outcome)
    }

    /// Tallet et 3D-verktøy venter på. `None` når ingen av dem venter.
    pub(crate) fn space_tool_value(&mut self, text: &str) -> Option<ToolResult> {
        self.space_tool.as_ref().filter(|t| t.awaiting_value())?;
        self.end_gesture();
        let mut session = self.space_tool.take()?;
        let outcome = match self.construction.parse(text) {
            Ok(expr) => session.provide_value(&mut self.construction, expr),
            Err(e) => Err(skolecas_geo::GeoError::InvalidExpression(e.message)),
        };
        self.space_tool = Some(session);
        Some(self.space_result(outcome))
    }

    /// Avbryt 3D-verktøyet. `true` hvis det var noe å avbryte.
    pub(crate) fn space_tool_cancel(&mut self) -> bool {
        self.space_tool.take().is_some_and(|t| t.pick_count() > 0)
    }
}

// ---- Kommandoer -------------------------------------------------------------------------------

fn arguments<T: serde::de::DeserializeOwned>(args: Json) -> Result<T, Message> {
    serde_json::from_value(args).map_err(|e| msg!("rpc.arguments", reason = e.to_string()))
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command == "scene3" || command.starts_with("space_")
}

/// Kommandoene til 3D-visningen.
pub(crate) fn rpc(session: &mut Session, command: &str, args: Json) -> Result<Json, Message> {
    #[derive(Deserialize)]
    struct SceneArgs {
        view: ViewBox,
        #[serde(default)]
        quality: SceneQuality,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct MoveArgs {
        id: u64,
        pos: [f64; 3],
        units_per_px: f64,
        gesture: Option<u64>,
    }
    #[derive(Deserialize)]
    struct ClickArgs {
        click: SpaceToolClick,
    }
    match command {
        "scene3" => arguments::<SceneArgs>(args).map(|a| {
            // Etikettene følger dokumentets avrunding.
            let _format = session.format_scope();
            encode(&session.scene3(a.view, a.quality))
        }),
        "space_move_point" => arguments::<MoveArgs>(args)
            .map(|a| json!(session.move_point3(a.id, a.pos, a.units_per_px, a.gesture))),
        "space_tool_click" => arguments::<ClickArgs>(args).and_then(|a| {
            serde_json::to_value(session.space_tool_click(&a.click)).map_err(Reason::reason)
        }),
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

// ---- Pakking ----------------------------------------------------------------------------------

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut block = [0u8; 3];
        block[..chunk.len()].copy_from_slice(chunk);
        let n = u32::from_be_bytes([0, block[0], block[1], block[2]]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn floats(values: &[[f32; 3]]) -> String {
    base64(&values.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())
}

fn indices(values: &[u32]) -> String {
    base64(&values.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())
}

/// Scenen slik den sendes til visningen.
fn encode(scene: &Scene3) -> Json {
    let items: Vec<Json> = scene
        .items
        .iter()
        .map(|item| match item {
            Item3::Mesh { mesh, style, object } => json!({
                "type": "mesh",
                "positions": floats(&mesh.positions),
                "normals": floats(&mesh.normals),
                "indices": indices(&mesh.indices),
                "edges": indices(&mesh.edges),
                "style": style,
                "object": object,
            }),
            Item3::Polyline { points, style, object } => json!({
                "type": "polyline",
                "points": floats(points),
                "style": style,
                "object": object,
            }),
            other => json!(other),
        })
        .collect();
    json!({ "view": scene.view, "items": items })
}

// ---- Verdier i algebrafeltet ------------------------------------------------------------------

fn tuple(v: Vec3) -> Value {
    Value::Tuple(vec![Value::Number(v.x), Value::Number(v.y), Value::Number(v.z)])
}

/// Heltallskoeffisienter forkortes med største felles faktor.
fn reduced(k: [f64; 4]) -> [f64; 4] {
    if !k.iter().all(|v| v.fract() == 0.0 && v.abs() < 1e12) {
        return k;
    }
    let gcd = k.iter().fold(0u64, |mut a, v| {
        let mut b = v.abs() as u64;
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    });
    if gcd > 1 { k.map(|v| v / gcd as f64) } else { k }
}

/// `ax + by + cz = d`, uten ledd med koeffisient null.
fn linear([a, b, c, d]: [f64; 4]) -> String {
    let coefficients = [a, b, c];
    let mut out = String::new();
    for (k, name) in coefficients.into_iter().zip(["x", "y", "z"]) {
        if k.abs() < 1e-12 {
            continue;
        }
        let size = match decimal_text(k.abs()).as_str() {
            "1" => String::new(),
            other => other.to_owned(),
        };
        let sign = match (out.is_empty(), k < 0.0) {
            (true, false) => "",
            (true, true) => "-",
            (false, false) => " + ",
            (false, true) => " - ",
        };
        out.push_str(&format!("{sign}{size}{name}"));
    }
    format!("{out} = {}", decimal_text(d + 0.0))
}

/// `(x - 1)^2` i tekst og LaTeX.
fn square(name: char, center: f64) -> (String, String) {
    if center.abs() < 1e-12 {
        return (format!("{name}^2"), format!("{name}^{{2}}"));
    }
    let sign = if center < 0.0 { '+' } else { '-' };
    let inner = format!("{name} {sign} {}", decimal_text(center.abs()));
    (format!("({inner})^2"), format!(r"\left({inner}\right)^{{2}}"))
}

fn plain(text: String) -> ValueDto {
    ValueDto { latex: text.clone(), text }
}

/// Det som vises under definisjonen til et 3D-objekt. `typed` er sant når definisjonen selv er
/// en likning.
pub(crate) fn value_text(value: &GeoValue, typed: bool) -> Option<ValueDto> {
    let GeoValue::Space(value) = value else { return None };
    Some(match value {
        SpaceValue::Point(p) => tuple(*p).dto(),
        SpaceValue::Vector { start, end } => tuple(*end - *start).dto(),
        SpaceValue::Segment { a, b } => Value::Number(a.distance(*b)).dto(),
        SpaceValue::Line(l) => {
            let (p, d) = (tuple(l.point).dto(), tuple(l.dir).dto());
            ValueDto {
                text: format!("{} + t·{}", p.text, d.text),
                latex: format!(r"{} + t \cdot {}", p.latex, d.latex),
            }
        }
        SpaceValue::Plane(_) | SpaceValue::Surface | SpaceValue::Curve if typed => return None,
        SpaceValue::Plane(p) => {
            let n = p.normal;
            plain(linear(reduced([n.x, n.y, n.z, p.d])))
        }
        SpaceValue::Sphere(s) => {
            let c = s.center;
            let parts = [square('x', c.x), square('y', c.y), square('z', c.z)];
            let r = decimal_text(s.radius * s.radius);
            ValueDto {
                text: format!("{} + {} + {} = {r}", parts[0].0, parts[1].0, parts[2].0),
                latex: format!("{} + {} + {} = {r}", parts[0].1, parts[1].1, parts[2].1),
            }
        }
        SpaceValue::Circle(c) => {
            let m = tuple(c.center).dto();
            let r = decimal_text(c.radius);
            ValueDto {
                text: format!("M = {}, r = {r}", m.text),
                latex: format!("M = {},\\ r = {r}", m.latex),
            }
        }
        SpaceValue::Polygon(points) => {
            let area = skolecas_space::Polygon3::new(points.clone()).map(|p| p.area());
            Value::Number(area.unwrap_or(f64::NAN)).dto()
        }
        SpaceValue::Solid(s) => Value::Number(s.volume()).dto(),
        SpaceValue::Surface | SpaceValue::Curve => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_pads_like_the_standard() {
        for (bytes, text) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foobar", "Zm9vYmFy"),
            (&[0xfb, 0xff, 0xfe], "+//+"),
        ] {
            assert_eq!(base64(bytes), text);
        }
    }

    #[test]
    fn plane_equations_read_naturally() {
        assert_eq!(linear([1.0, -2.0, 0.0, 3.0]), "x - 2y = 3");
        assert_eq!(linear([-1.0, 0.0, 1.0, -0.0]), "-x + z = 0");
        assert_eq!(linear(reduced([4.0, 4.0, 4.0, 8.0])), "x + y + z = 2");
        assert_eq!(reduced([0.5, 1.0, 0.0, 2.0]), [0.5, 1.0, 0.0, 2.0]);
    }
}
