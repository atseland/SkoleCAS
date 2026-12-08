//! Tegnelisten 3D-visningen får, og akser, rutenett og tesselering av gjenkjente objekter.

use serde::{Deserialize, Serialize};
use skolecas_expr::format::nice_step;
use skolecas_expr::format::tick_text;
use skolecas_expr::{Env, Expr, eval_f64};

use crate::{
    Grid, Kind3, Line3, Mesh3, Point3, SpaceError, Vec3, ViewBox, eval_point, function_surface,
    implicit_surface, parametric_curve, parametric_surface, plane_mesh,
};

/// Utseendet til et element i rommet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style3 {
    /// CSS-farge, eller navnet på en CSS-variabel (`--grid`) slik at temaet bestemmer fargen.
    pub color: String,
    /// 0–1.
    pub opacity: f32,
    /// Vis bare strekene i nettet (`edges`).
    pub wireframe: bool,
    /// Strektykkelse i skjermpiksler.
    pub width: f32,
    pub dashed: bool,
    /// Diameter for punkter, skriftstørrelse for tekst, i skjermpiksler.
    pub point_size: f32,
}

impl Default for Style3 {
    fn default() -> Self {
        Style3 {
            color: "#1565c0".into(),
            opacity: 1.0,
            wireframe: false,
            width: 2.0,
            dashed: false,
            point_size: 8.0,
        }
    }
}

impl Style3 {
    pub fn color(color: impl Into<String>) -> Self {
        Style3 { color: color.into(), ..Style3::default() }
    }

    pub fn with_width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

/// Ett element i rommet, i verdenskoordinater med z oppover.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Item3 {
    Mesh {
        mesh: Mesh3,
        style: Style3,
        /// Objektet elementet viser; `None` for akser og rutenett.
        object: Option<u64>,
    },
    Polyline {
        points: Vec<[f32; 3]>,
        style: Style3,
        object: Option<u64>,
    },
    Point {
        pos: [f32; 3],
        style: Style3,
        label: Option<String>,
        object: Option<u64>,
        /// Kan punktet dras med pekeren?
        draggable: bool,
    },
    Label {
        pos: [f32; 3],
        text: String,
        style: Style3,
        object: Option<u64>,
    },
}

impl Item3 {
    pub fn mesh(mesh: Mesh3, style: Style3, object: Option<u64>) -> Self {
        Item3::Mesh { mesh, style, object }
    }

    pub fn polyline(
        points: impl IntoIterator<Item = Point3>,
        style: Style3,
        object: Option<u64>,
    ) -> Self {
        Item3::Polyline { points: points.into_iter().map(Vec3::to_f32).collect(), style, object }
    }

    /// Den synlige delen av en linje.
    pub fn line(line: &Line3, view: &ViewBox, style: Style3, object: Option<u64>) -> Option<Self> {
        view.clip_line(line).map(|s| Item3::polyline([s.a, s.b], style, object))
    }

    /// `None` hvis punktet ikke har endelige koordinater.
    pub fn point(
        pos: Point3,
        style: Style3,
        label: Option<String>,
        object: Option<u64>,
    ) -> Option<Self> {
        pos.is_finite().then(|| Item3::Point {
            pos: pos.to_f32(),
            style,
            label,
            object,
            draggable: false,
        })
    }

    pub fn label(pos: Point3, text: impl Into<String>, style: Style3) -> Self {
        Item3::Label { pos: pos.to_f32(), text: text.into(), style, object: None }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene3 {
    pub view: ViewBox,
    pub items: Vec<Item3>,
}

impl Scene3 {
    pub fn new(view: ViewBox) -> Self {
        Scene3 { view, items: Vec::new() }
    }
}

/// Hva [`axes`] tar med.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxisOptions {
    pub axes: bool,
    /// Rutenett i xy-planet.
    pub grid: bool,
    /// Omrisset av boksen.
    pub frame: bool,
}

impl Default for AxisOptions {
    fn default() -> Self {
        AxisOptions { axes: true, grid: true, frame: false }
    }
}

/// Et «pent» mellomrom (1, 2 eller 5 ganger en tierpotens) som deler `span` i omtrent `parts`.
pub fn tick_step(span: f64, parts: f64) -> f64 {
    let raw = span / parts;
    if !(raw.is_finite() && raw > 0.0) {
        return 1.0;
    }
    // Bokser som er en promille over et pent mål, får samme steg.
    nice_step(raw, 0.001)
}

fn ticks(lo: f64, hi: f64, step: f64) -> Vec<f64> {
    let first = (lo / step - 1e-9).ceil();
    let count = ((hi / step + 1e-9).floor() - first).clamp(-1.0, 1000.0) as i64;
    (0..=count).map(|i| (first + i as f64) * step).collect()
}

/// Akser med tall og navn, rutenett i xy-planet og eventuelt omrisset av boksen. Ligger origo
/// utenfor boksen, legges aksene langs nærmeste side.
pub fn axes(view: &ViewBox, options: AxisOptions) -> Vec<Item3> {
    let mut items = Vec::new();
    if view.validate().is_err() {
        return items;
    }
    let origin = Vec3::new(
        0f64.clamp(view.min.x, view.max.x),
        0f64.clamp(view.min.y, view.max.y),
        0f64.clamp(view.min.z, view.max.z),
    );
    let steps: [f64; 3] = std::array::from_fn(|a| tick_step(view.size().get(a), 10.0));
    // Aksene har få merker (omtrent fem på hele lengden), rutenettet ett for hver enhet.
    let mark_steps: [f64; 3] = std::array::from_fn(|a| tick_step(view.size().get(a), 5.0));
    if options.grid {
        let style = Style3::color("--grid").with_width(1.0);
        for (along, across) in [(0, 1), (1, 0)] {
            for t in ticks(view.min.get(across), view.max.get(across), steps[across]) {
                let mut a = origin;
                a.set(across, t);
                let mut b = a;
                a.set(along, view.min.get(along));
                b.set(along, view.max.get(along));
                items.push(Item3::polyline([a, b], style.clone(), None));
            }
        }
    }
    if options.axes {
        let axis = Style3::color("--axis").with_width(1.5);
        let number = Style3 { point_size: 14.0, ..Style3::color("--axis-label") };
        let name = Style3 { point_size: 24.0, ..Style3::color("--axis") };
        for (axis_no, label) in ["x", "y", "z"].into_iter().enumerate() {
            let (mut a, mut b) = (origin, origin);
            a.set(axis_no, view.min.get(axis_no));
            b.set(axis_no, view.max.get(axis_no));
            items.push(Item3::polyline([a, b], axis.clone(), None));
            // Merkestrekene står på tvers av aksen: x og z langs y og x, y langs x.
            let across = if axis_no == 0 { 1 } else { 0 };
            let half = view.size().get(across) * 0.012;
            for t in ticks(view.min.get(axis_no), view.max.get(axis_no), mark_steps[axis_no]) {
                if (t - origin.get(axis_no)).abs() < mark_steps[axis_no] * 1e-6 {
                    continue;
                }
                let mut p = origin;
                p.set(axis_no, t);
                let (mut lo, mut hi) = (p, p);
                lo.set(across, p.get(across) - half);
                hi.set(across, p.get(across) + half);
                items.push(Item3::polyline([lo, hi], axis.clone(), None));
                items.push(Item3::label(p, tick_text(t, mark_steps[axis_no]), number.clone()));
            }
            let mut end = b;
            end.set(axis_no, view.max.get(axis_no) + 0.05 * view.size().get(axis_no));
            items.push(Item3::label(end, label, name.clone()));
        }
    }
    if options.frame {
        let style = Style3::color("--grid").with_width(1.0);
        items.extend(
            view.edges().into_iter().map(|e| Item3::polyline([e.a, e.b], style.clone(), None)),
        );
    }
    items
}

/// Oppløsning og standardområder ved tesselering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    pub surface: Grid,
    /// Ruter per akse for implisitte flater.
    pub implicit_cells: usize,
    /// Parameterområdet til kurver uten oppgitt område.
    pub curve_range: (f64, f64),
    /// Parameterområdene til flater uten oppgitt område.
    pub surface_range: (f64, f64),
}

impl Default for Quality {
    fn default() -> Self {
        Quality {
            surface: Grid::default(),
            implicit_cells: 64,
            curve_range: (-10.0, 10.0),
            surface_range: (-5.0, 5.0),
        }
    }
}

fn range(
    bounds: &Option<[Expr; 2]>,
    fallback: (f64, f64),
    env: &dyn Env,
) -> Result<(f64, f64), SpaceError> {
    Ok(match bounds {
        Some([a, b]) => (eval_f64(a, env)?, eval_f64(b, env)?),
        None => fallback,
    })
}

/// Elementene som tegner et gjenkjent objekt. Tomt hvis objektet ligger utenfor boksen.
pub fn tessellate(
    kind: &Kind3,
    env: &dyn Env,
    view: &ViewBox,
    quality: &Quality,
    style: &Style3,
    object: Option<u64>,
) -> Result<Vec<Item3>, SpaceError> {
    view.validate()?;
    let surface = |mesh: Mesh3| {
        if mesh.is_empty() { Vec::new() } else { vec![Item3::mesh(mesh, style.clone(), object)] }
    };
    Ok(match kind {
        Kind3::Point(components) => {
            let p = eval_point(components, env)?;
            Item3::point(p, style.clone(), None, object).into_iter().collect()
        }
        Kind3::Plane(plane) => surface(plane_mesh(plane, view)),
        Kind3::FunctionSurface { z, vars } => {
            let vars = [vars[0].as_str(), vars[1].as_str()];
            surface(function_surface(z, vars, env, view, quality.surface)?)
        }
        Kind3::ImplicitSurface(f) => {
            surface(implicit_surface(f, ["x", "y", "z"], env, view, quality.implicit_cells)?)
        }
        Kind3::ParametricCurve { components, param, range: bounds } => {
            let r = range(bounds, quality.curve_range, env)?;
            parametric_curve(components, param, r, env, view)?
                .into_iter()
                .map(|line| Item3::polyline(line, style.clone(), object))
                .collect()
        }
        Kind3::ParametricSurface { components, params, ranges } => {
            let [first, second] = match ranges {
                Some([a, b]) => [Some(a.clone()), Some(b.clone())],
                None => [None, None],
            };
            let ranges = [
                range(&first, quality.surface_range, env)?,
                range(&second, quality.surface_range, env)?,
            ];
            let params = [params[0].as_str(), params[1].as_str()];
            surface(parametric_surface(components, params, ranges, env, view, quality.surface)?)
        }
    })
}
