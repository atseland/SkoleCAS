//! Universell utforming: beskrivelser av objekter og visninger i vanlig språk, opplest matematikk
//! og verktøyvalg fra en liste i stedet for med pekeren.

// --- conic ---
mod conic;
// --- dynamics ---
mod dynamics;
// --- /dynamics ---
// --- lists ---
mod lists;
// --- /lists ---
mod speech;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::Expr;
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_geo::{
    Click, Construction, Definition, GeoObject, GeoValue, ObjectId, ObjectKind as Kind, Point2,
    SpaceValue, ToolSession,
};
use skolecas_num::{Kind as Extremum, extrema_checked, roots_checked};

use skolecas_expr::format::{Precision, number_text};

use crate::format::decimal_text;
use crate::sheet::{arguments, encode};
use crate::{ObjectKind, Session, SliderDto, ToolResult, Viewport, grid, object};
use skolecas_doc::Language;
use speech::{Spoken, speak, speak_answer};

/// Flest elementer, nullpunkter eller objekter som ramses opp.
const LISTED: usize = 10;
/// Flest nullpunkter og ekstremalpunkter i en funksjonsbeskrivelse.
const FEATURES: usize = 4;
/// Flest objekter i en objektliste.
const OBJECTS: usize = 200;
/// Flest funksjoner som undersøkes numerisk i én visning.
const ANALYSED: usize = 20;

/// Et objekt slik objektlisten i en visning viser det.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct A11yObject {
    pub id: u64,
    pub kind: ObjectKind,
    pub name: String,
    /// Hva objektet er, i vanlig språk.
    pub description: String,
    pub color: String,
    /// Kan flyttes med piltastene.
    pub movable: bool,
    /// Koordinatene til et punkt, i planet eller rommet.
    pub position: Option<Vec<f64>>,
    pub slider: Option<SliderDto>,
}

/// Innholdet i en visning for skjermleser og tastatur.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct A11yView {
    /// Kort oppsummering av hele visningen.
    pub summary: String,
    /// Avstanden mellom rutelinjene; ett steg med piltastene.
    pub step: [f64; 2],
    pub objects: Vec<A11yObject>,
}

fn noun(kind: Kind, slider: bool, lang: Language) -> &'static str {
    let t = |nb, nn, en| lang.pick(nb, nn, en);
    match kind {
        Kind::Point | Kind::Point3 => t("Punkt", "Punkt", "Point"),
        Kind::Line | Kind::Line3 => t("Linje", "Linje", "Line"),
        Kind::Segment | Kind::Segment3 => t("Linjestykke", "Linjestykke", "Segment"),
        Kind::Ray => t("Stråle", "Stråle", "Ray"),
        Kind::Circle | Kind::Circle3 => t("Sirkel", "Sirkel", "Circle"),
        Kind::Polygon | Kind::Polygon3 => t("Mangekant", "Mangekant", "Polygon"),
        Kind::Vector | Kind::Vector3 => t("Vektor", "Vektor", "Vector"),
        Kind::Number if slider => t("Glider", "Glidar", "Slider"),
        Kind::Number => t("Tallet", "Talet", "Number"),
        Kind::Angle => t("Vinkel", "Vinkel", "Angle"),
        Kind::Function => t("Funksjonen", "Funksjonen", "Function"),
        Kind::Equation => t("Likningen", "Likninga", "Equation"),
        Kind::Inequality => t("Ulikheten", "Ulikskapen", "Inequality"),
        Kind::Curve | Kind::Curve3 => t("Kurven", "Kurva", "Curve"),
        Kind::List => t("Listen", "Lista", "List"),
        Kind::Text => t("Teksten", "Teksten", "Text"),
        Kind::Plane => t("Planet", "Planet", "Plane"),
        Kind::Sphere => t("Kulen", "Kula", "Sphere"),
        Kind::Solid => t("Romfiguren", "Romfiguren", "Solid"),
        Kind::Surface => t("Flaten", "Flata", "Surface"),
        // --- conic ---
        Kind::Conic => t("Kjeglesnittet", "Kjeglesnittet", "Conic"),
        // --- matrix ---
        Kind::Matrix => t("Matrisen", "Matrisa", "Matrix"),
        // --- locus ---
        Kind::Locus => t("Det geometriske stedet", "Den geometriske staden", "Locus"),
        // --- dynamics ---
        Kind::Arc => t("Sirkelbuen", "Sirkelbogen", "Arc"),
        Kind::Sector => t("Sektoren", "Sektoren", "Sector"),
    }
}

fn number(value: f64, lang: Language) -> String {
    lang.number(&decimal_text(value))
}

/// Verdier funnet numerisk sies med to desimaler.
fn short(value: f64, lang: Language) -> String {
    lang.number(&number_text(value, Precision::Decimals(2)))
}

fn point(p: Point2, lang: Language) -> String {
    lang.tuple(&[number(p.x, lang), number(p.y, lang)])
}

fn point3(p: skolecas_space::Point3, lang: Language) -> String {
    lang.tuple(&[number(p.x, lang), number(p.y, lang), number(p.z, lang)])
}

/// Uttrykket til høyre for navnet i en definisjon.
fn body(expr: &Expr) -> &Expr {
    match expr {
        Expr::Assign { value, .. } => value,
        e => e,
    }
}

fn names(c: &Construction, ids: &[ObjectId], lang: Language) -> Option<String> {
    let found: Option<Vec<String>> =
        ids.iter().map(|id| c.get(*id).map(|o| o.name.clone())).collect();
    found.map(|n| lang.series(&n))
}

fn definition(c: &Construction, o: &GeoObject, lang: Language) -> String {
    c.definition_expr(o.id).map_or_else(|_| o.name.clone(), |e| speak(body(&e), lang))
}

/// Nullpunkter, toppunkter og bunnpunkter i utsnittet.
fn features(c: &Construction, o: &GeoObject, range: (f64, f64), lang: Language) -> String {
    let Ok(Expr::Assign { params: Some(params), .. }) = c.definition_expr(o.id) else {
        return String::new();
    };
    let ([variable], Some(expr)) = (params.as_slice(), o.effective_expr()) else {
        return String::new();
    };
    let env = c.env();
    let expr = body(expr);
    let (from, to) = range;
    let mut out = String::new();
    let search = roots_checked(expr, variable, &env, from, to);
    let zeros = search.points;
    if !search.complete {
        out.push_str(&format!(
            "; {}",
            lang.pick(
                "mange nullpunkter i utsnittet",
                "mange nullpunkt i utsnittet",
                "many zeros in view"
            )
        ));
    } else if !zeros.is_empty() && zeros.len() <= FEATURES {
        let found: Vec<String> = zeros.iter().map(|x| short(*x, lang)).collect();
        let word = if found.len() == 1 {
            lang.pick("nullpunkt", "nullpunkt", "zero")
        } else {
            lang.pick("nullpunkter", "nullpunkt", "zeros")
        };
        out.push_str(&format!(
            "; {word} {} {variable} {} {}",
            lang.pick("ved", "ved", "at"),
            lang.pick("lik", "lik", "equal to"),
            lang.series(&found)
        ));
    } else if zeros.len() > FEATURES {
        out.push_str(&format!(
            "; {} {}",
            zeros.len(),
            lang.pick("nullpunkter i utsnittet", "nullpunkt i utsnittet", "zeros in view")
        ));
    }
    let turning = extrema_checked(expr, variable, &env, from, to);
    if !turning.complete {
        out.push_str(&format!(
            "; {}",
            lang.pick(
                "mange topp- og bunnpunkter i utsnittet",
                "mange topp- og botnpunkt i utsnittet",
                "many turning points in view"
            )
        ));
    } else if turning.points.len() <= FEATURES {
        for (x, y, kind) in turning.points {
            let word = match kind {
                Extremum::Max => lang.pick("toppunkt", "toppunkt", "maximum"),
                _ => lang.pick("bunnpunkt", "botnpunkt", "minimum"),
            };
            let at = lang.tuple(&[short(x, lang), short(y, lang)]);
            out.push_str(&format!("; {word} {} {at}", lang.pick("i", "i", "at")));
        }
    }
    out
}

/// Objektet i vanlig språk. Med `range` beskrives også grafens nullpunkter og topp- og bunnpunkter.
fn describe(c: &Construction, o: &GeoObject, range: Option<(f64, f64)>, lang: Language) -> String {
    // --- dynamics --- spor og dynamisk farge sies etter beskrivelsen.
    describe_value(c, o, range, lang) + &dynamics::suffix(o, lang)
}

fn describe_value(
    c: &Construction,
    o: &GeoObject,
    range: Option<(f64, f64)>,
    lang: Language,
) -> String {
    let t = |nb, nn, en| lang.pick(nb, nn, en);
    let name = &o.name;
    let head = format!("{} {name}", noun(o.kind, o.slider.is_some(), lang));
    let at = t("i", "i", "at");
    let from = t("fra", "frå", "from");
    let to = t("til", "til", "to");
    let parents = |wanted: bool| {
        let ids = o.definition.object_parents();
        (wanted && ids.len() == 2).then(|| names(c, &ids, lang)).flatten()
    };
    // --- lists ---
    if let Some(said) = lists::describe(c, o, range, lang) {
        return said;
    }
    // --- /lists ---
    match &o.value {
        GeoValue::Undefined => {
            format!("{head}, {}", t("ikke definert", "ikkje definert", "undefined"))
        }
        GeoValue::Point(p) => format!("{head} {at} {}", point(*p, lang)),
        GeoValue::Number(v) => {
            let mut out = format!("{head} {} {}", lang.equals(), number(*v, lang));
            if let Some(s) = o.slider {
                out.push_str(&format!(
                    ", {from} {} {to} {}",
                    number(s.min, lang),
                    number(s.max, lang)
                ));
            }
            out
        }
        GeoValue::Angle(a) => format!(
            "{head} {} {} {}",
            t("er", "er", "is"),
            short(a.radians.to_degrees(), lang),
            t("grader", "grader", "degrees")
        ),
        GeoValue::Segment { start, end } => {
            let ends = match (&o.definition, o.definition.object_parents().as_slice()) {
                (Definition::Segment { .. }, [a, b]) => c
                    .get(*a)
                    .zip(c.get(*b))
                    .map(|(a, b)| format!("{from} {} {to} {}", a.name, b.name)),
                _ => None,
            }
            .unwrap_or_else(|| {
                format!("{from} {} {to} {}", point(*start, lang), point(*end, lang))
            });
            format!(
                "{head} {ends}, {} {}",
                t("lengde", "lengd", "length"),
                short(start.distance(*end), lang)
            )
        }
        GeoValue::Line(_) => {
            let shown = object::decimal_value(o)
                .and_then(|v| c.parse(&v.text).ok())
                .map(|e| speak(&e, lang))
                .unwrap_or_else(|| definition(c, o, lang));
            match parents(matches!(o.definition, Definition::LineThrough { .. })) {
                Some(through) => {
                    format!("{head}: {shown}, {} {through}", t("gjennom", "gjennom", "through"))
                }
                None => format!("{head}: {shown}"),
            }
        }
        GeoValue::Ray { origin, dir } => format!(
            "{head} {from} {} {} {}",
            point(*origin, lang),
            t("i retning", "i retning", "in direction"),
            lang.tuple(&[short(dir.x, lang), short(dir.y, lang)])
        ),
        GeoValue::Vector { start, end } => format!(
            "{head} {} {}, {from} {}",
            lang.equals(),
            point(*end - *start, lang),
            point(*start, lang)
        ),
        GeoValue::Circle { center, radius } => format!(
            "{head} {} {} {} radius {}",
            t("med sentrum", "med sentrum", "with centre"),
            point(*center, lang),
            t("og", "og", "and"),
            short(*radius, lang)
        ),
        // --- matrix ---
        GeoValue::Matrix(_) => {
            let said = match o.effective_expr() {
                Some(e) => speak(body(e), lang),
                None => definition(c, o, lang),
            };
            format!("{head}: {said}")
        }
        GeoValue::Polygon(points) => {
            let mut corners: Vec<String> =
                points.iter().take(LISTED).map(|p| point(*p, lang)).collect();
            if points.len() > LISTED {
                corners.push("…".to_owned());
            }
            format!(
                "{head} {} {} {}: {}; {} {}",
                t("med", "med", "with"),
                points.len(),
                t("hjørner", "hjørne", "corners"),
                corners.join(", "),
                t("areal", "areal", "area"),
                short(skolecas_geo::geom::signed_area(points).abs(), lang)
            )
        }
        GeoValue::Function => {
            let spoken = c.definition_expr(o.id).map_or_else(|_| name.clone(), |e| speak(&e, lang));
            let mut out = format!("{} {spoken}", noun(o.kind, false, lang));
            if let Some(range) = range {
                out.push_str(&features(c, o, range, lang));
            }
            out
        }
        GeoValue::List(_) => {
            let expr = c.definition_expr(o.id).ok();
            let spoken = match expr.as_ref().map(body) {
                Some(Expr::List(items)) if items.len() > LISTED => {
                    let shown = Expr::List(items[..LISTED].to_vec());
                    format!(
                        "{}, {} {} {}",
                        speak(&shown, lang),
                        t("og", "og", "and"),
                        items.len() - LISTED,
                        t("til", "til", "more")
                    )
                }
                _ => definition(c, o, lang),
            };
            format!("{head}: {spoken}")
        }
        GeoValue::Text(text) => format!("{head}: {}", crate::templates::render(c, text)),
        GeoValue::Implicit | GeoValue::Curve { .. } => {
            format!("{head}: {}", definition(c, o, lang))
        }
        // --- conic ---
        GeoValue::Conic(shape) => conic::describe(c, o, shape, lang),
        // --- locus ---
        GeoValue::Locus(lines) => dynamics::locus(c, o, &head, lines, lang),
        // --- dynamics ---
        GeoValue::Arc(arc) => dynamics::arc(&head, arc, lang),
        GeoValue::Space(value) => match value {
            SpaceValue::Point(p) => format!("{head} {at} {}", point3(*p, lang)),
            SpaceValue::Sphere(s) => format!(
                "{head} {} {} {} radius {}",
                t("med sentrum", "med sentrum", "with centre"),
                point3(s.center, lang),
                t("og", "og", "and"),
                short(s.radius, lang)
            ),
            SpaceValue::Solid(s) => {
                format!("{head}, {} {}", t("volum", "volum", "volume"), short(s.volume(), lang))
            }
            _ => format!("{head}: {}", definition(c, o, lang)),
        },
    }
}

/// Et punkt på objektet, brukt når et verktøy får objektet fra listen.
fn anchor(c: &Construction, o: &GeoObject, vp: (f64, f64, f64, f64)) -> Point2 {
    let (xmin, xmax, ymin, ymax) = vp;
    let middle = Point2::new((xmin + xmax) / 2.0, (ymin + ymax) / 2.0);
    let between = |a: Point2, b: Point2| Point2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    match &o.value {
        GeoValue::Point(p) => *p,
        GeoValue::Segment { start, end } | GeoValue::Vector { start, end } => between(*start, *end),
        GeoValue::Line(l) => l.origin,
        GeoValue::Ray { origin, dir } => *origin + *dir,
        GeoValue::Circle { center, radius } => Point2::new(center.x + radius, center.y),
        // --- conic ---
        GeoValue::Conic(conic) => conic.point_at(0.0).unwrap_or(middle),
        // --- dynamics ---
        GeoValue::Arc(arc) => arc.at(0.5),
        // --- locus ---
        GeoValue::Locus(lines) => {
            lines.first().and_then(|l| l.get(l.len() / 2)).copied().unwrap_or(middle)
        }
        GeoValue::Polygon(p) if p.len() > 1 => between(p[0], p[1]),
        GeoValue::Angle(a) => a.arc.map_or(middle, |arc| arc.vertex),
        GeoValue::Function => (0..=8)
            .filter_map(|i| {
                // Midten først, så utover.
                let step = f64::from((i + 1) / 2) * if i % 2 == 0 { -1.0 } else { 1.0 };
                let x = middle.x + step * (xmax - xmin) / 10.0;
                let y = c.eval_function(o.id, &[x])?;
                y.is_finite().then(|| Point2::new(x, y))
            })
            .find(|p| p.y >= ymin && p.y <= ymax)
            .unwrap_or(middle),
        GeoValue::Implicit | GeoValue::Curve { .. } => {
            let view = skolecas_num::Viewport {
                xmin,
                xmax,
                ymin,
                ymax,
                px_width: 400.0,
                px_height: 300.0,
            };
            let curves = c.curves(o.id, &view);
            curves
                .first()
                .and_then(|line| line.get(line.len() / 2))
                .map_or(middle, |&(x, y)| Point2::new(x, y))
        }
        _ => middle,
    }
}

impl Session {
    /// Uttrykk skrevet som tekst, lest opp. Tekst som ikke kan tolkes, gis tilbake uendret.
    pub fn a11y_speech(&self, texts: &[String], lang: Language) -> Vec<String> {
        texts
            .iter()
            .map(|text| {
                let parse = |t: &str| self.construction.parse(t).ok();
                parse(text)
                    .map(|expr| speak(&expr, lang))
                    // --- cas-matrices-series-growth-trig --- svar med «∨», «når» og «k ∈ ℤ».
                    .or_else(|| speak_answer(text, lang, &parse))
                    .unwrap_or_else(|| text.clone())
            })
            .collect()
    }

    /// Beskrivelser av bestemte objekter, f.eks. de et verktøy nettopp laget.
    pub fn a11y_describe(&self, ids: &[u64], lang: Language) -> Vec<String> {
        let _format = self.format_scope();
        let c = &self.construction;
        ids.iter()
            .filter_map(|id| c.get(ObjectId(*id)))
            .map(|o| describe(c, o, None, lang))
            .collect()
    }

    /// Innholdet i en visning: `graphics`, `graphics2` eller `graphics3d`.
    pub fn a11y_view(&self, view: &str, vp: &Viewport, lang: Language) -> A11yView {
        let t = |nb, nn, en| lang.pick(nb, nn, en);
        let _format = self.format_scope();
        let c = &self.construction;
        let space = view == "graphics3d";
        let flat = grid::drawable(vp);
        let range = (flat && !space).then_some((vp.xmin, vp.xmax));
        let mut analysed = 0;
        // --- dynamics --- bare det som spilles av i konstruksjonsforklaringen.
        let hidden = self.step_hidden();
        let objects: Vec<A11yObject> = c
            .objects()
            .filter(|o| !hidden.contains(&o.id))
            .filter(|o| o.style.visible || o.slider.is_some())
            .filter(|o| match o.kind {
                Kind::Number => o.slider.is_some(),
                Kind::Point | Kind::Text | Kind::List => true,
                kind => space == kind_in_space(kind),
            })
            .take(OBJECTS)
            .map(|o| A11yObject {
                id: o.id.0,
                kind: object::kind(o),
                name: o.name.clone(),
                description: {
                    analysed += usize::from(o.kind == Kind::Function);
                    describe(c, o, range.filter(|_| analysed <= ANALYSED), lang)
                },
                color: o.style.color.clone(),
                movable: o.slider.is_none()
                    && (c.is_movable(o.id) || (!o.style.look.fixed && c.is_free_point3(o.id))),
                position: match &o.value {
                    GeoValue::Point(p) => Some(vec![p.x, p.y]),
                    GeoValue::Space(SpaceValue::Point(p)) => Some(vec![p.x, p.y, p.z]),
                    _ => None,
                },
                slider: o.slider.and_then(|s| {
                    let value = o.value.as_number()?;
                    Some(SliderDto { value, min: s.min, max: s.max, step: s.step })
                }),
            })
            .collect();
        let count = match objects.len() {
            0 => t("Ingen objekter", "Ingen objekt", "No objects").to_owned(),
            1 => t("1 objekt", "1 objekt", "1 object").to_owned(),
            n => format!("{n} {}", t("objekter", "objekt", "objects")),
        };
        let mut listed: Vec<String> = c
            .objects()
            .filter(|o| objects.iter().any(|found| found.id == o.id.0))
            .take(LISTED)
            .map(|o| format!("{} {}", noun(o.kind, o.slider.is_some(), lang), o.name))
            .collect();
        if objects.len() > LISTED {
            listed.push("…".to_owned());
        }
        let content =
            if listed.is_empty() { count } else { format!("{count}: {}", listed.join(", ")) };
        let summary = if space {
            format!("{}. {content}.", t("3D-visningen", "3D-visinga", "The 3D view"))
        } else if flat {
            format!(
                "{} x {} {} {} {} {} y {} {} {} {}. {content}.",
                t("Grafikkfeltet viser", "Grafikkfeltet viser", "The graphics view shows"),
                t("fra", "frå", "from"),
                short(vp.xmin, lang),
                t("til", "til", "to"),
                short(vp.xmax, lang),
                t("og", "og", "and"),
                t("fra", "frå", "from"),
                short(vp.ymin, lang),
                t("til", "til", "to"),
                short(vp.ymax, lang),
            )
        } else {
            format!("{content}.")
        };
        let step = if flat { grid::spacing(vp) } else { [1.0, 1.0] };
        A11yView { summary, step, objects }
    }

    /// Gi et verktøy objektet `id`, som om det ble klikket på.
    pub fn a11y_tool_pick(&mut self, tool: &str, id: u64, vp: &Viewport) -> ToolResult {
        self.end_gesture();
        self.space_tool = None;
        let id = ObjectId(id);
        let found = self
            .construction
            .get(id)
            .map(|o| anchor(&self.construction, o, (vp.xmin, vp.xmax, vp.ymin, vp.ymax)));
        // --- custom tools ---
        if tool.starts_with(crate::custom_tools::PREFIX)
            && let Some(at) = found
        {
            return self.custom_pick(tool, id, at, vp);
        }
        self.tools.session = None;
        let (Some(tool), Some(at)) = (crate::session::tool_named(tool), found) else {
            self.tool = None;
            return self.tool_result(Ok(skolecas_geo::ToolOutcome::Ignored));
        };
        let mut session = match self.tool.take() {
            Some(session) if session.tool() == tool => session,
            _ => ToolSession::new(tool),
        };
        session.set_view(vp.xmin, vp.xmax);
        let outcome = session.click(&mut self.construction, Click::on(id, at.x, at.y));
        self.tool = Some(session);
        self.tool_result(outcome)
    }
}

fn kind_in_space(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Point3
            | Kind::Vector3
            | Kind::Line3
            | Kind::Segment3
            | Kind::Plane
            | Kind::Sphere
            | Kind::Circle3
            | Kind::Polygon3
            | Kind::Solid
            | Kind::Surface
            | Kind::Curve3
    )
}

#[derive(Deserialize)]
struct Speech {
    texts: Vec<String>,
    language: Language,
}

#[derive(Deserialize)]
struct Describe {
    ids: Vec<u64>,
    language: Language,
}

#[derive(Deserialize)]
struct Look {
    view: String,
    viewport: Viewport,
    language: Language,
}

#[derive(Deserialize)]
struct Pick {
    tool: String,
    id: u64,
    viewport: Viewport,
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("a11y_")
}

pub(crate) fn rpc(session: &mut Session, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "a11y_speech" => {
            let a: Speech = arguments(args)?;
            encode(session.a11y_speech(&a.texts, a.language))
        }
        "a11y_describe" => {
            let a: Describe = arguments(args)?;
            encode(session.a11y_describe(&a.ids, a.language))
        }
        "a11y_view" => {
            let a: Look = arguments(args)?;
            encode(session.a11y_view(&a.view, &a.viewport, a.language))
        }
        "a11y_tool_pick" => {
            let a: Pick = arguments(args)?;
            encode(session.a11y_tool_pick(&a.tool, a.id, &a.viewport))
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Viewport = Viewport {
        xmin: -6.0,
        xmax: 6.0,
        ymin: -4.0,
        ymax: 4.0,
        width_px: 720.0,
        height_px: 480.0,
    };

    // --- named ---
    #[test]
    fn named_equations_are_read_with_their_name_once() {
        let s = session(&[]);
        let texts = ["k: x = 1".to_owned(), "u: y < 2".to_owned()];
        assert_eq!(s.a11y_speech(&texts, Language::Nb), ["k: x er lik 1", "u: y er mindre enn 2"]);
    }

    fn session(lines: &[&str]) -> Session {
        let mut s = Session::new();
        for line in lines {
            s.eval_input(line);
        }
        s
    }

    fn described(s: &Session, name: &str, language: Language) -> String {
        s.a11y_view("graphics", &VIEW, language)
            .objects
            .into_iter()
            .find(|o| o.name == name)
            .unwrap()
            .description
    }

    #[test]
    fn beskriver_punkt_funksjon_og_utsnitt() {
        let s = session(&["A = (2, 3)", "f(x) = x^3 - 3x"]);
        assert_eq!(described(&s, "A", Language::Nb), "Punkt A i (2, 3)");
        assert_eq!(
            described(&s, "f", Language::Nb),
            "Funksjonen f av x er lik x i tredje minus 3 x; nullpunkter ved x lik minus 1.73, 0 \
             og 1.73; toppunkt i (minus 1, 2); bunnpunkt i (1, minus 2)"
        );
        let view = s.a11y_view("graphics", &VIEW, Language::Nb);
        assert!(
            view.summary.starts_with(
                "Grafikkfeltet viser x fra minus 6 til 6 og y fra minus 4 til 4. 2 objekter"
            ),
            "{}",
            view.summary
        );
        assert_eq!(view.step, [2.0, 2.0]);
        assert_eq!(described(&s, "A", Language::En), "Point A at (2, 3)");
    }

    #[test]
    fn sier_fra_nar_nullpunktene_ikke_kan_telles() {
        let s = session(&["f(x) = sin(1000000x)"]);
        let said = described(&s, "f", Language::Nb);
        assert!(said.contains("; mange nullpunkter i utsnittet"), "{said}");
    }

    #[test]
    fn beskriver_konstruksjoner_og_glidere() {
        let s = session(&[
            "A = (0, 0)",
            "B = (3, 4)",
            "s = Linjestykke(A, B)",
            "c = Sirkel(A, 2)",
            "a = 2",
        ]);
        assert_eq!(described(&s, "s", Language::Nb), "Linjestykke s fra A til B, lengde 5");
        assert_eq!(described(&s, "c", Language::Nn), "Sirkel c med sentrum (0, 0) og radius 2");
        let slider = s.a11y_view("graphics", &VIEW, Language::Nb);
        let a = slider.objects.iter().find(|o| o.name == "a").unwrap();
        assert!(a.slider.is_some(), "{a:?}");
    }

    #[test]
    fn frie_punkter_kan_flyttes_ogsa_i_rommet() {
        let s = session(&["P = (1, 1, 0)", "A = (0, 0)"]);
        let view = s.a11y_view("graphics3d", &VIEW, Language::Nb);
        assert!(view.objects.iter().all(|o| o.movable), "{:?}", view.objects);
    }

    #[test]
    fn verktoy_kan_fa_objekter_fra_listen() {
        let mut s = session(&["A = (0, 0)", "B = (3, 4)"]);
        let ids: Vec<u64> = s.objects().iter().map(|o| o.id).collect();
        s.a11y_tool_pick("segment", ids[0], &VIEW);
        let made = s.a11y_tool_pick("segment", ids[1], &VIEW);
        assert_eq!(made.created.len(), 1);
        assert!(s.a11y_describe(&made.created, Language::Nb)[0].contains("fra A til B"));
    }

    #[test]
    fn leser_opp_tekst_og_lar_resten_sta() {
        let s = Session::new();
        let said = s.a11y_speech(&["x^2".to_owned(), "((".to_owned()], Language::Nb);
        assert_eq!(said, ["x i andre", "(("]);
    }
}
