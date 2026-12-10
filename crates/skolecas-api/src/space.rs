//! 3D-visningen: scenen, draing av punkter, klikkverktøyene og verdiene i algebrafeltet.
//!
//! Trekantnett og polylinjer sendes som base64 av tette tabeller (`f32` og `u32`, minste byte
//! først), så svarene holder seg små også for tette flater.

use crate::base64;
use crate::wire::{arguments, reply};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_geo::{GeoValue, ObjectId, SpaceClick, SpaceToolSession, SpaceValue, ToolOutcome};
use skolecas_space::{AxisOptions, Grid, Item3, Quality, Scene3, Style3, Vec3, ViewBox, axes};

use crate::format::{Value, decimal_text, pixel_decimals};
use crate::toolbox;
use crate::{Session, ToolResult, ValueDto, labels};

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
            SceneQuality::Coarse => (36, 9, 24, 300.0),
            SceneQuality::Fine => (80, 10, 52, 900.0),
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

/// Avrunding av dratte og klikkede koordinater til piksloppløsningen.
fn rounding(units_per_px: f64) -> impl Fn(f64) -> f64 {
    let scale = 10f64.powi(pixel_decimals(units_per_px).into());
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
        scene.items = axes(&view, AxisOptions { axes: true, grid: true, frame: false });
        let mut items = self.surface.construction.space_items(&view, &quality, curve_px);
        self.dress_space_items(&mut items);
        scene.items.extend(items);
        // Punktene et påbegynt verktøy kommer til å lage.
        let pending = self.surface.active.space().into_iter().flat_map(SpaceToolSession::pending);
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
            let Some(found) = object.and_then(|id| self.surface.construction.get(ObjectId(id)))
            else {
                continue;
            };
            if let Some(text) = text {
                *text = labels::text(&self.surface.construction, found);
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
        if !self.surface.construction.is_free_point3(ObjectId(id)) {
            return self.move_point(id, x, y, units_per_px, gesture);
        }
        if ![x, y, z].iter().all(|v| v.is_finite()) {
            return false;
        }
        let round = rounding(units_per_px);
        self.continue_gesture(gesture.map(|g| (id, g)));
        // Raden som viser punktet, får de nye koordinatene.
        self.grouped(|s| {
            let moved = s
                .surface
                .construction
                .drag_point3(ObjectId(id), [round(x), round(y), round(z)])
                .is_ok();
            if moved {
                s.follow_points();
            }
            moved
        })
    }

    /// Et klikk i 3D-visningen med et verktøy valgt. 3D har CAS-loggen ved siden av, så det
    /// verktøyet lager, blir en rad, som i planet.
    pub fn space_tool_click(&mut self, click: &SpaceToolClick) -> ToolResult {
        self.end_gesture();
        let valid = click.units_per_px.is_finite()
            && click.units_per_px > 0.0
            && click.ground.is_none_or(|g| g.iter().all(|v| v.is_finite()));
        let Some(tool) = toolbox::space_tool(&click.tool).filter(|_| valid) else {
            self.surface.active.clear();
            return self.tool_result(Ok(ToolOutcome::Ignored));
        };
        let decimals = pixel_decimals(click.units_per_px);
        self.surface.cas_tool = Some(decimals);
        let round = rounding(click.units_per_px);
        self.as_cas_row(decimals, false, |s| {
            let outcome = s.surface.active.resume_space(tool).click(
                &mut s.surface.construction,
                SpaceClick {
                    target: click.object.map(ObjectId),
                    ground: click.ground.map(|g| g.map(&round)),
                    tolerance: CLOSE_PX * click.units_per_px,
                },
            );
            s.tool_result(outcome)
        })
    }

    /// Tallet et 3D-verktøy venter på. `None` når ingen av dem venter.
    pub(crate) fn space_tool_value(&mut self, text: &str) -> Option<ToolResult> {
        self.surface.active.space().filter(|t| t.awaiting_value())?;
        self.end_gesture();
        let decimals = self.surface.cas_tool.unwrap_or(2);
        Some(self.as_cas_row(decimals, false, |s| {
            let parsed = s.surface.construction.parse(text);
            let outcome = match (s.surface.active.space_mut(), parsed) {
                (Some(session), Ok(expr)) => {
                    session.provide_value(&mut s.surface.construction, expr)
                }
                (None, _) => Err(skolecas_geo::GeoError::NoPendingValue),
                (_, Err(e)) => Err(skolecas_geo::GeoError::InvalidExpression(e.message)),
            };
            s.tool_result(outcome)
        }))
    }
}

// Kommandoer.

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
    // Et forsinket 3D-kall etter et flatebytte skal ikke lage eller flytte objekter i 2D.
    if matches!(command, "space_move_point" | "space_tool_click")
        && session.selected_surface() != crate::SurfaceKind::Space
    {
        return Err(msg!("rpc.notSpace"));
    }
    match command {
        "scene3" => arguments::<SceneArgs>(args).and_then(|a| {
            // Etikettene følger dokumentets avrunding.
            let _format = session.format_scope();
            reply(encode(session.scene3(a.view, a.quality)))
        }),
        "space_move_point" => arguments::<MoveArgs>(args)
            .map(|a| json!(session.move_point3(a.id, a.pos, a.units_per_px, a.gesture))),
        "space_tool_click" => {
            arguments::<ClickArgs>(args).and_then(|a| reply(session.space_tool_click(&a.click)))
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

// Pakking.

fn floats(values: &[[f32; 3]]) -> String {
    base64::encode(&values.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())
}

fn indices(values: &[u32]) -> String {
    base64::encode(&values.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())
}

/// Et punkt eller en vektor i rommet: `[x, y, z]`.
pub type Position = [f64; 3];

/// Boksen scenen er klippet mot.
#[derive(Debug, Serialize)]
pub struct SceneBox {
    pub min: Position,
    pub max: Position,
}

/// Et element i scenen slik visningen får det ([`Item3`] med tabellene pakket).
/// Tabellene er base64 av `f32` og `u32`, minste byte først.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SceneItem {
    Mesh {
        positions: String,
        normals: String,
        indices: String,
        edges: String,
        style: Style3,
        object: Option<u64>,
    },
    Polyline {
        points: String,
        style: Style3,
        object: Option<u64>,
    },
    Point {
        pos: [f32; 3],
        style: Style3,
        label: Option<String>,
        object: Option<u64>,
        draggable: bool,
    },
    Label {
        pos: [f32; 3],
        text: String,
        style: Style3,
        object: Option<u64>,
    },
}

/// Svaret på `scene3`.
#[derive(Debug, Serialize)]
pub struct SceneDto {
    pub view: SceneBox,
    pub items: Vec<SceneItem>,
}

impl From<Item3> for SceneItem {
    fn from(item: Item3) -> Self {
        match item {
            Item3::Mesh { mesh, style, object } => SceneItem::Mesh {
                positions: floats(&mesh.positions),
                normals: floats(&mesh.normals),
                indices: indices(&mesh.indices),
                edges: indices(&mesh.edges),
                style,
                object,
            },
            Item3::Polyline { points, style, object } => {
                SceneItem::Polyline { points: floats(&points), style, object }
            }
            Item3::Point { pos, style, label, object, draggable } => {
                SceneItem::Point { pos, style, label, object, draggable }
            }
            Item3::Label { pos, text, style, object } => {
                SceneItem::Label { pos, text, style, object }
            }
        }
    }
}

/// Scenen slik den sendes til visningen.
fn encode(scene: Scene3) -> SceneDto {
    SceneDto {
        view: SceneBox { min: scene.view.min.into(), max: scene.view.max.into() },
        items: scene.items.into_iter().map(SceneItem::from).collect(),
    }
}

// Verdier i algebrafeltet.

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
    (format!("({inner})^2"), format!("{}^{{2}}", skolecas_expr::fenced("(", ")", &inner)))
}

fn plain(text: String) -> ValueDto {
    ValueDto { latex: text.clone(), text }
}

/// Likningen til et plan eller en kule, og om tallene i den står uten avrunding. Svaret til en
/// CAS-rad som viser objektet (R3), slik en sirkel svarer med likningen sin.
pub(crate) fn equation(value: &GeoValue) -> Option<(ValueDto, bool)> {
    let GeoValue::Space(space) = value else { return None };
    let numbers: Vec<f64> = match space {
        SpaceValue::Plane(p) => reduced([p.normal.x, p.normal.y, p.normal.z, p.d]).to_vec(),
        SpaceValue::Sphere(s) => vec![s.center.x, s.center.y, s.center.z, s.radius * s.radius],
        _ => return None,
    };
    let exact = numbers.iter().all(|&v| {
        let shown = skolecas_expr::parse(&decimal_text(v.abs()))
            .ok()
            .and_then(|e| skolecas_expr::eval_f64(&e, &skolecas_expr::EmptyEnv).ok());
        shown.is_some_and(|s| (s - v.abs()).abs() <= 1e-12 * v.abs().max(1.0))
    });
    Some((value_text(value, false)?, exact))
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
    fn plane_equations_read_naturally() {
        assert_eq!(linear([1.0, -2.0, 0.0, 3.0]), "x - 2y = 3");
        assert_eq!(linear([-1.0, 0.0, 1.0, -0.0]), "-x + z = 0");
        assert_eq!(linear(reduced([4.0, 4.0, 4.0, 8.0])), "x + y + z = 2");
        assert_eq!(reduced([0.5, 1.0, 0.0, 2.0]), [0.5, 1.0, 0.0, 2.0]);
    }
}
