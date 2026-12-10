//! Konstruksjonsforklaringen: stegene i avhengighetsrekkefølge, avspilling av konstruksjonen fram
//! til et steg, stoppunkter og eksport som Markdown eller HTML.
//!
//! Stoppunktene er egenskaper ved objektene. Hvilket steg som vises, hører til visningen.

use crate::wire::{arguments, reply};
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_doc::Language;
use skolecas_geo::{ConicDef, Definition, GeoObject, ObjectId, ObjectKind as Kind, ShapeDef};

use crate::{ObjectDto, ObjectKind, ResultLine, ResultSign, Session, ValueDto};

/// Ett steg i konstruksjonen.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolStep {
    /// Nummeret, fra 1.
    pub nr: usize,
    pub id: u64,
    pub name: String,
    pub kind: ObjectKind,
    /// Definisjonen slik den skrives.
    pub definition: String,
    pub latex: String,
    pub value: Option<ResultLine>,
    /// Verktøyet som lager et slikt objekt, til ikonet.
    pub icon: String,
    pub breakpoint: bool,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Protocol {
    pub steps: Vec<ProtocolStep>,
    /// Grafikkfeltet viser konstruksjonen til og med dette steget; `None` viser alt.
    pub current: Option<usize>,
}

/// Formatene forklaringen kan skrives i.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Markdown,
    Html,
}

impl Format {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Format::Markdown => "md",
            Format::Html => "html",
        }
    }
}

/// Verktøyet som svarer til et uttrykk eller en kommando.
fn icon(object: &GeoObject) -> &'static str {
    use Definition as D;
    match &object.definition {
        D::FreePoint { .. } | D::PolygonVertex { .. } => "point",
        D::PointOnObject { .. } => "pointOnObject",
        D::Intersection { .. }
        | D::GraphIntersection { .. }
        | D::Root { .. }
        | D::Extremum { .. }
        | D::YIntercept { .. } => "intersect",
        D::Midpoint { .. } | D::Center { .. } => "midpoint",
        D::PointAtDistance { .. } => "segmentFixed",
        D::LineThrough { .. } => "line",
        D::Segment { .. } => "segment",
        D::Ray { .. } => "ray",
        D::Vector { .. } => "vector",
        D::Parallel { .. } => "parallel",
        D::Perpendicular { .. } => "perpendicular",
        D::PerpendicularBisector { .. } | D::SegmentBisector { .. } => "perpBisector",
        D::AngleBisector { .. } | D::LineBisector { .. } => "angleBisector",
        D::CircleCenterPoint { .. } => "circle",
        D::CircleCenterRadius { .. } => "circleRadius",
        D::CircleThreePoints { .. } => "circle3",
        D::Polygon { .. } => "polygon",
        D::RegularPolygon { .. } => "regularPolygon",
        D::Tangent { .. } => "tangents",
        D::Reflect { .. } => "reflect",
        D::Rotate { .. } => "rotate",
        D::Translate { .. } => "translate",
        D::Dilate { .. } => "dilate",
        D::Distance { .. } => "distance",
        D::Angle { .. } => "angle",
        D::Area { .. } => "area",
        D::Slope { .. } => "slope",
        D::Locus { .. } => "locus",
        D::Shape(shape) => shape_icon(shape),
        D::Conic(ConicDef::Parabola { .. }) => "parabola",
        D::Conic(ConicDef::FivePoints { .. }) => "conic5",
        D::Conic(ConicDef::HyperbolaPoint { .. } | ConicDef::HyperbolaRadius { .. }) => "hyperbola",
        D::Conic(_) => "ellipse",
        D::Expression(_) | D::Inline(_) => by_kind(object),
    }
}

fn shape_icon(shape: &ShapeDef) -> &'static str {
    use ShapeDef as S;
    match shape {
        S::Centroid { .. } | S::CentroidPolygon { .. } => "centroid",
        S::Median { .. } => "median",
        S::Circumcenter { .. } => "circumcenter",
        S::Incenter { .. } => "incenter",
        S::Incircle { .. } => "incircle",
        S::Arc { .. } => "arc",
        S::ArcThrough { .. } => "arc3",
        S::Sector { .. } => "sector",
        S::SectorThrough { .. } => "sector3",
        S::Semicircle { .. } => "semicircle",
        S::Compass { .. } | S::CompassSegment { .. } => "compass",
    }
}

/// For objekter skrevet inn, ut fra hva de er.
fn by_kind(object: &GeoObject) -> &'static str {
    if object.slider.is_some() {
        return "slider";
    }
    match object.kind {
        Kind::Point | Kind::Point3 => "point",
        Kind::Line | Kind::Line3 => "line",
        Kind::Segment | Kind::Segment3 => "segment",
        Kind::Ray => "ray",
        Kind::Circle | Kind::Circle3 => "circle",
        Kind::Polygon | Kind::Polygon3 => "polygon",
        Kind::Vector | Kind::Vector3 => "vector",
        Kind::Angle => "angle",
        Kind::Conic => "ellipse",
        Kind::Locus => "locus",
        Kind::Arc => "arc",
        Kind::Sector => "sector",
        Kind::Text => "text",
        Kind::Plane => "plane",
        Kind::Sphere => "sphere",
        Kind::Solid => "prism",
        _ => "algebra",
    }
}

/// Den ene linjen forklaringen har plass til: desimalverdien når det eksakte svaret er så
/// uhåndterlig at den står i tillegg, ellers svaret slik algebrafeltet viser det.
fn in_brief(
    mut lines: Vec<ResultLine>,
    exact: Option<ValueDto>,
    decimal: Option<ValueDto>,
) -> Option<ResultLine> {
    // Protokollen har ikke plass til en egen linje for betingelsen; da står hele svaret.
    let whole = |mut line: ResultLine| {
        if line.condition.take().is_some()
            && let Some(exact) = exact.clone()
        {
            line.value = exact;
        }
        line
    };
    if lines.len() > 1 {
        return lines.pop().map(whole);
    }
    // Ja/nei-svar har ingen linje; de står med verdien.
    let value = decimal.or(exact.clone());
    lines.pop().map(whole).or_else(|| value.map(|v| crate::result::line(ResultSign::Equals, v)))
}

/// Overskriftene på språket: tittel, nummer, navn, definisjon og verdi.
fn headings(language: Language) -> [&'static str; 5] {
    language.pick(
        ["Konstruksjonsforklaring", "Nr.", "Navn", "Definisjon", "Verdi"],
        ["Konstruksjonsforklaring", "Nr.", "Namn", "Definisjon", "Verdi"],
        ["Construction protocol", "No.", "Name", "Definition", "Value"],
    )
}

fn markdown_cell(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace('*', "\\*")
        .replace('_', "\\_")
        .replace('<', "&lt;")
        .replace(['\r', '\n'], " ")
}

fn html_text(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

impl Session {
    /// Hvor mange steg konstruksjonen har.
    fn step_count(&self) -> usize {
        self.surface.construction.len()
    }

    /// Objektene som ikke vises fordi de kommer etter steget som spilles av.
    pub(crate) fn step_hidden(&self) -> BTreeSet<ObjectId> {
        match self.surface.protocol_step {
            Some(step) => {
                self.surface.construction.topological_order().into_iter().skip(step).collect()
            }
            None => BTreeSet::new(),
        }
    }

    /// Vis konstruksjonen til og med steg `step`, eller hele. Gir steget som vises.
    pub fn set_protocol_step(&mut self, step: Option<usize>) -> Option<usize> {
        self.surface.protocol_step = step.map(|s| s.min(self.step_count()));
        self.surface.protocol_step
    }

    pub fn protocol(&self) -> Protocol {
        let _format = self.format_scope();
        let steps = self
            .surface
            .construction
            .topological_order()
            .into_iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let object = self.surface.construction.get(id)?;
                let dto: ObjectDto = self.object(id.0)?;
                let value = in_brief(dto.result, dto.exact_value, dto.decimal_value);
                Some(ProtocolStep {
                    nr: i + 1,
                    id: id.0,
                    name: object.name.clone(),
                    kind: dto.kind,
                    definition: dto.text,
                    latex: dto.latex,
                    value,
                    icon: icon(object).to_owned(),
                    breakpoint: object.style.look.breakpoint,
                    visible: object.style.visible,
                })
            })
            .collect();
        Protocol { steps, current: self.surface.protocol_step.map(|s| s.min(self.step_count())) }
    }

    /// Forklaringen som en Markdown-tabell eller en selvstendig HTML-side.
    pub fn protocol_text(&self, format: Format, language: Language) -> String {
        let [title, nr, name, definition, value] = headings(language);
        let steps = self.protocol().steps;
        let shown = |s: &ProtocolStep| {
            s.value.as_ref().map_or_else(String::new, |v| match v.sign {
                ResultSign::Approx => format!("≈ {}", v.value.text),
                _ => v.value.text.clone(),
            })
        };
        let document = self.document_state().name;
        let heading = match &document {
            Some(document) => format!("{title} – {document}"),
            None => title.to_owned(),
        };
        let mut out = String::new();
        match format {
            Format::Markdown => {
                let _ = writeln!(out, "# {}\n", markdown_cell(&heading));
                let _ = writeln!(out, "| {nr} | {name} | {definition} | {value} |");
                let _ = writeln!(out, "|---:|---|---|---|");
                for s in &steps {
                    let _ = writeln!(
                        out,
                        "| {} | {} | {} | {} |",
                        s.nr,
                        markdown_cell(&s.name),
                        markdown_cell(&s.definition),
                        markdown_cell(&shown(s))
                    );
                }
            }
            Format::Html => {
                let lang = language.code();
                let _ = writeln!(
                    out,
                    "<!doctype html>\n<html lang=\"{lang}\">\n<meta charset=\"utf-8\">\n\
                     <title>{heading}</title>\n<style>\n\
                     body{{font-family:system-ui,sans-serif;margin:2rem;color:{ink}}}\n\
                     table{{border-collapse:collapse}}\n\
                     th,td{{border:1px solid #9aa5b5;padding:4px 10px;text-align:left}}\n\
                     </style>\n<h1>{heading}</h1>\n<table>\n<thead><tr><th scope=\"col\">{nr}</th>\
                     <th scope=\"col\">{name}</th><th scope=\"col\">{definition}</th>\
                     <th scope=\"col\">{value}</th></tr></thead>\n<tbody>",
                    heading = html_text(&heading),
                    ink = crate::svg::INK
                );
                for s in &steps {
                    let _ = writeln!(
                        out,
                        "<tr><td>{}</td><th scope=\"row\">{}</th><td>{}</td><td>{}</td></tr>",
                        s.nr,
                        html_text(&s.name),
                        html_text(&s.definition),
                        html_text(&shown(s))
                    );
                }
                out.push_str("</tbody>\n</table>\n</html>\n");
            }
        }
        out
    }
}

#[derive(Deserialize)]
struct Show {
    step: Option<usize>,
}

pub(crate) fn handles(command: &str) -> bool {
    command == "protocol" || command == "protocol_step"
}

pub(crate) fn rpc(session: &mut Session, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "protocol" => reply(session.protocol()),
        "protocol_step" => {
            let a: Show = arguments(args)?;
            reply(session.set_protocol_step(a.step))
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DrawItem, InputResult, ObjectPatch, Viewport};

    const VIEW: Viewport = Viewport {
        xmin: -6.0,
        xmax: 6.0,
        ymin: -4.0,
        ymax: 4.0,
        width_px: 600.0,
        height_px: 400.0,
    };

    fn input(s: &mut Session, text: &str) -> u64 {
        match s.eval_input(text) {
            InputResult::Ok { object } => object.id,
            other => panic!("{text}: {other:?}"),
        }
    }

    fn drawn(s: &Session) -> BTreeSet<u64> {
        s.draw_list("graphics", &VIEW)
            .items
            .iter()
            .filter_map(|i| match i {
                DrawItem::Point { object, .. } | DrawItem::Polyline { object, .. } => *object,
                _ => None,
            })
            .collect()
    }

    #[test]
    fn steps_follow_dependencies_and_playback_hides_later_ones() {
        let mut s = Session::new();
        let a = input(&mut s, "A = (0, 0)");
        let b = input(&mut s, "B = (4, 2)");
        let m = input(&mut s, "M = Midtpunkt(A, B)");
        let g = input(&mut s, "g = Linje(A, B)");
        // Omdefinert til å bygge på et nyere objekt: rekkefølgen følger avhengighetene.
        let c = input(&mut s, "C = (1, 1)");
        let patch = ObjectPatch {
            definition: Some("M = Midtpunkt(A, C)".to_owned()),
            ..Default::default()
        };
        assert!(matches!(s.update_objects(&[m], &patch), InputResult::Ok { .. }));
        let found = s.protocol();
        let order: Vec<u64> = found.steps.iter().map(|x| x.id).collect();
        assert_eq!(order, [a, b, g, c, m]);
        assert_eq!(found.steps[4].icon, "midpoint");
        assert_eq!(found.steps[4].value.as_ref().unwrap().value.text, "(0.5, 0.5)");
        assert_eq!(drawn(&s), BTreeSet::from([a, b, g, c, m]));
        assert_eq!(s.set_protocol_step(Some(2)), Some(2));
        assert_eq!(drawn(&s), BTreeSet::from([a, b]));
        assert!(s.pick(0.5, 0.5, 0.02).is_none_or(|p| p.id != m && p.id != g));
        assert_eq!(s.set_protocol_step(Some(99)), Some(5));
        assert_eq!(s.set_protocol_step(None), None);
        assert_eq!(drawn(&s).len(), 5);
        // Ny inntasting viser alt igjen.
        s.set_protocol_step(Some(1));
        input(&mut s, "D = (2, 2)");
        assert_eq!(s.protocol().current, None);
    }

    #[test]
    fn a_tool_pick_from_the_object_list_shows_everything_again() {
        let mut s = Session::new();
        let a = input(&mut s, "A = (0, 0)");
        let b = input(&mut s, "B = (4, 2)");
        s.set_protocol_step(Some(1));
        assert_eq!(s.a11y_tool_pick("", "segment", a, &VIEW).status, crate::ToolStatus::Pending);
        assert_eq!(s.protocol().current, None);
        assert_eq!(drawn(&s), BTreeSet::from([a, b]));
        assert_eq!(s.a11y_tool_pick("", "segment", b, &VIEW).status, crate::ToolStatus::Created);
    }

    #[test]
    fn export_escapes_and_breakpoints_are_saved() {
        let mut s = Session::new();
        let a = input(&mut s, "a = 2");
        input(&mut s, "f(x) = |x| + a");
        input(&mut s, "\"<b>\"");
        let patch = ObjectPatch { breakpoint: Some(true), ..Default::default() };
        s.update_objects(&[a], &patch);
        let markdown = s.protocol_text(Format::Markdown, Language::Nb);
        assert!(markdown.starts_with("# Konstruksjonsforklaring"), "{markdown}");
        assert!(markdown.contains("| 1 | a | a = 2 |"), "{markdown}");
        assert!(!markdown.contains("<b>"), "{markdown}");
        let html = s.protocol_text(Format::Html, Language::En);
        assert!(html.contains("<th scope=\"col\">Definition</th>"), "{html}");
        // Skriften har temaets blekkfarge, som igjen holdes mot stilarket (se `svg`).
        assert!(html.contains(&format!("color:{}}}", crate::svg::INK)), "{html}");
        assert!(html.contains("&lt;b&gt;") && !html.contains("<b>"), "{html}");
        let mut other = Session::new();
        other.load_document(&s.to_document().unwrap()).unwrap();
        assert!(other.protocol().steps[0].breakpoint);
    }
}
