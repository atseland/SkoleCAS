//! Kommandoformen av definisjonene: `M = Midtpunkt(A, B)`. Den vises i algebrafeltet, kan skrives
//! inn (norske navn med engelske aliaser) og brukes i lagrede filer.

use std::borrow::Cow;
use std::collections::BTreeMap;

use skolecas_expr::{EmptyEnv, Expr, eval_f64};

use crate::compute::{analyze, intersect, intersection_count};
// --- conic ---
use crate::conic;
use crate::construction::{State, literal, literal_value};
// --- probability ---
use crate::distributions;
// --- /probability ---
use crate::expression;
use crate::graph;
// --- inline ---
use crate::inline::{self, InlineDef};
use crate::search;
use crate::symbolic;
// --- lists ---
use crate::vectors;
// --- /lists ---
use crate::{Definition, GeoError, ObjectId};

/// Slaget argument en kommando tar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum P {
    Object,
    /// Nummer på en løsning, fra 1 i tekstform.
    Index,
    Count,
    Number,
    Expr,
    /// Resten av argumentene er objekter (minst tre).
    Objects,
}

/// Ett argument i en definisjon.
pub(crate) enum Part {
    Object(ObjectId),
    Index(usize),
    Count(u32),
    Number(f64),
    Expr(Expr),
}

struct Spec {
    /// Navnet på varianten; brukes i lagrede filer.
    tag: &'static str,
    /// Kommandonavnene; det første vises.
    names: &'static [&'static str],
    params: &'static [P],
}

macro_rules! specs {
    ($($tag:ident [$($name:literal),+] ($($p:ident),*);)+) => {
        const SPECS: &[Spec] = &[
            $(Spec { tag: stringify!($tag), names: &[$($name),+], params: &[$(P::$p),*] }),+
        ];
    };
}

// Rekkefølgen avgjør hvilken tolkning som prøves først når flere varianter deler navn.
specs! {
    PointOnObject ["PunktPå", "PointOn"] (Object, Number);
    Intersection ["Skjæring", "Intersect"] (Object, Object, Index);
    GraphIntersection ["GrafSkjæring", "GraphIntersect"] (Object, Object, Index, Number, Number);
    Midpoint ["Midtpunkt", "Midpoint"] (Object, Object);
    Center ["Sentrum", "Center", "Midtpunkt", "Midpoint"] (Object);
    PointAtDistance ["PunktIAvstand", "PointAtDistance"] (Object, Expr, Number);
    LineThrough ["Linje", "Line"] (Object, Object);
    Segment ["Linjestykke", "Segment"] (Object, Object);
    Ray ["Stråle", "Ray"] (Object, Object);
    Vector ["Vektor", "Vector"] (Object, Object);
    Parallel ["Parallell", "Parallel"] (Object, Object);
    Perpendicular ["Vinkelrett", "Normal", "Perpendicular"] (Object, Object);
    PerpendicularBisector ["Midtnormal", "PerpendicularBisector"] (Object, Object);
    SegmentBisector ["Midtnormal", "PerpendicularBisector"] (Object);
    AngleBisector ["Halveringslinje", "AngleBisector"] (Object, Object, Object);
    LineBisector ["Halveringslinje", "AngleBisector"] (Object, Object, Index);
    CircleCenterPoint ["Sirkel", "Circle"] (Object, Object);
    CircleCenterRadius ["Sirkel", "Circle"] (Object, Expr);
    CircleThreePoints ["Sirkel", "Circle", "OmskrevetSirkel", "Circumcircle"] (Object, Object, Object);
    Polygon ["Mangekant", "Polygon"] (Objects);
    RegularPolygon ["RegulærMangekant", "RegularPolygon"] (Object, Object, Count);
    PolygonVertex ["Hjørne", "Vertex"] (Object, Index);
    Tangent ["Tangent"] (Object, Object, Index);
    Reflect ["Speil", "Reflect"] (Object, Object);
    Rotate ["Roter", "Rotate"] (Object, Object, Expr);
    Translate ["Forskyv", "Translate"] (Object, Object);
    Dilate ["Skaler", "Dilate"] (Object, Object, Expr);
    Distance ["Avstand", "Distance"] (Object, Object);
    Angle ["Vinkel", "Angle"] (Object, Object, Object);
    Area ["Areal", "Area"] (Object);
    Slope ["Stigning", "Slope"] (Object);
    Root ["Nullpunkt", "Root"] (Object, Index, Number, Number);
    Extremum ["Ekstremalpunkt", "Extremum"] (Object, Index, Number, Number);
    YIntercept ["SkjæringYAkse", "YIntercept"] (Object);
    // --- conic ---
    EllipsePoint ["Ellipse"] (Object, Object, Object);
    EllipseRadius ["Ellipse"] (Object, Object, Expr);
    HyperbolaPoint ["Hyperbel", "Hyperbola"] (Object, Object, Object);
    HyperbolaRadius ["Hyperbel", "Hyperbola"] (Object, Object, Expr);
    ParabolaFocus ["Parabel", "Parabola"] (Object, Object);
    ConicFivePoints ["Kjeglesnitt", "Conic"] (Object, Object, Object, Object, Object);
    ConicFocus ["Brennpunkt", "Focus"] (Object, Index);
    ConicVertex ["Toppunkt", "Vertex"] (Object, Index);
    ConicAsymptote ["Asymptote"] (Object, Index);
    ConicDirectrix ["Styrelinje", "Directrix"] (Object, Index);
    ConicAxis ["Akse", "Axes", "Axis"] (Object, Index);
    ConicEccentricity ["Eksentrisitet", "Eccentricity"] (Object);
    ConicPolar ["Polarlinje", "Polar"] (Object, Object);
    // --- locus ---
    Locus ["GeometriskSted", "Locus"] (Object, Object);
    // --- dynamics ---
    Centroid ["Tyngdepunkt", "Centroid"] (Object, Object, Object);
    CentroidPolygon ["Tyngdepunkt", "Centroid"] (Object);
    TriangleMedian ["Medianlinje", "TriangleMedian", "Median"] (Object, Object, Object);
    Circumcenter ["Omsenter", "Circumcenter"] (Object, Object, Object);
    Incenter ["Innsenter", "Incenter"] (Object, Object, Object);
    Incircle ["InnskrevetSirkel", "Incircle"] (Object, Object, Object);
    Arc ["Sirkelbue", "CircularArc"] (Object, Object, Object);
    Sector ["Sektor", "CircularSector"] (Object, Object, Object);
    ArcThrough ["BueGjennom", "CircumcircularArc"] (Object, Object, Object);
    SectorThrough ["SektorGjennom", "CircumcircularSector"] (Object, Object, Object);
    Semicircle ["Halvsirkel", "Semicircle"] (Object, Object);
    CompassSegment ["Passer", "Compass"] (Object, Object);
    Compass ["Passer", "Compass"] (Object, Object, Object);
}

impl Spec {
    /// Skal det stå et objekt på plass nr. `i`?
    fn takes_object(&self, i: usize) -> bool {
        match self.params {
            [P::Objects] => true,
            params => matches!(params.get(i), Some(P::Object)),
        }
    }

    /// Et søk på en graf lagret uten intervall.
    fn without_range(&self, count: usize) -> bool {
        matches!(self.tag, "Root" | "Extremum" | "GraphIntersection")
            && count + 2 == self.params.len()
    }

    fn fits(&self, count: usize) -> bool {
        match self.params {
            [P::Objects] => count >= 3,
            params => count == params.len(),
        }
    }

    /// Kan nummeret på løsningen være utelatt?
    fn index_omitted(&self, count: usize) -> bool {
        self.params.last() == Some(&P::Index) && count + 1 == self.params.len()
    }
}

// --- dynamics ---
/// Variantnavnene i [`crate::ShapeDef`].
const SHAPE_TAGS: [&str; 13] = [
    "Centroid",
    "CentroidPolygon",
    "TriangleMedian",
    "Circumcenter",
    "Incenter",
    "Incircle",
    "Arc",
    "Sector",
    "ArcThrough",
    "SectorThrough",
    "Semicircle",
    "Compass",
    "CompassSegment",
];
// --- /dynamics ---

// --- custom tools ---
/// Kommandonavnet en variant skrives med.
pub(crate) fn written_name(tag: &str) -> Option<&'static str> {
    SPECS.iter().find(|s| s.tag == tag).map(|s| s.names[0])
}
// --- /custom tools ---

/// Skal verktøydefinisjonen `tag` ha et objekt på plass nr. `i`?
pub(crate) fn object_slot(tag: &str, i: usize) -> bool {
    SPECS.iter().any(|s| s.tag == tag && s.takes_object(i))
}

/// Varianter uten kommandoform: frie punkter og uttrykk.
const FREE_POINT: &str = "FreePoint";
pub(crate) const EXPRESSION: &str = "Expression";

/// Er navnet en kommando?
pub(crate) fn is_command(name: &str) -> bool {
    SPECS.iter().any(|s| s.names.contains(&name))
}

pub(crate) fn command_names() -> impl Iterator<Item = &'static str> {
    SPECS
        .iter()
        .flat_map(|s| s.names.iter().copied())
        // --- 3d ---
        .chain(crate::space::command_names())
}

/// Del opp definisjonen i variantnavn og argumenter.
fn parts(def: &Definition) -> (&'static str, Vec<Part>) {
    use Definition as D;
    use Part::{Count, Expr as E, Index as I, Number as N, Object as O};

    match def {
        D::FreePoint { x, y } => (FREE_POINT, vec![N(*x), N(*y)]),
        D::PointOnObject { object, param } => ("PointOnObject", vec![O(*object), N(*param)]),
        D::Intersection { a, b, index } => ("Intersection", vec![O(*a), O(*b), I(*index)]),
        D::GraphIntersection { a, b, index, from, to } => {
            ("GraphIntersection", ranged(vec![O(*a), O(*b), I(*index)], *from, *to))
        }
        D::Midpoint { a, b } => ("Midpoint", vec![O(*a), O(*b)]),
        D::Center { object } => ("Center", vec![O(*object)]),
        D::PointAtDistance { from, length, angle } => {
            ("PointAtDistance", vec![O(*from), E(length.clone()), N(*angle)])
        }
        D::LineThrough { a, b } => ("LineThrough", vec![O(*a), O(*b)]),
        D::Segment { a, b } => ("Segment", vec![O(*a), O(*b)]),
        D::Ray { start, through } => ("Ray", vec![O(*start), O(*through)]),
        D::Vector { from, to } => ("Vector", vec![O(*from), O(*to)]),
        D::Parallel { line, point } => ("Parallel", vec![O(*line), O(*point)]),
        D::Perpendicular { line, point } => ("Perpendicular", vec![O(*line), O(*point)]),
        D::PerpendicularBisector { a, b } => ("PerpendicularBisector", vec![O(*a), O(*b)]),
        D::SegmentBisector { segment } => ("SegmentBisector", vec![O(*segment)]),
        D::AngleBisector { a, vertex, c } => ("AngleBisector", vec![O(*a), O(*vertex), O(*c)]),
        D::LineBisector { a, b, index } => ("LineBisector", vec![O(*a), O(*b), I(*index)]),
        D::CircleCenterPoint { center, through } => {
            ("CircleCenterPoint", vec![O(*center), O(*through)])
        }
        D::CircleCenterRadius { center, radius } => {
            ("CircleCenterRadius", vec![O(*center), E(radius.clone())])
        }
        D::CircleThreePoints { a, b, c } => ("CircleThreePoints", vec![O(*a), O(*b), O(*c)]),
        D::Polygon { points } => ("Polygon", points.iter().map(|p| O(*p)).collect()),
        D::RegularPolygon { a, b, n } => ("RegularPolygon", vec![O(*a), O(*b), Count(*n)]),
        D::PolygonVertex { polygon, index } => ("PolygonVertex", vec![O(*polygon), I(*index)]),
        D::Tangent { point, circle, index } => ("Tangent", vec![O(*point), O(*circle), I(*index)]),
        D::Reflect { object, mirror } => ("Reflect", vec![O(*object), O(*mirror)]),
        D::Rotate { object, center, angle } => {
            ("Rotate", vec![O(*object), O(*center), E(angle.clone())])
        }
        D::Translate { object, vector } => ("Translate", vec![O(*object), O(*vector)]),
        D::Dilate { object, center, factor } => {
            ("Dilate", vec![O(*object), O(*center), E(factor.clone())])
        }
        D::Distance { a, b } => ("Distance", vec![O(*a), O(*b)]),
        D::Angle { a, vertex, c } => ("Angle", vec![O(*a), O(*vertex), O(*c)]),
        D::Area { object } => ("Area", vec![O(*object)]),
        D::Slope { line } => ("Slope", vec![O(*line)]),
        D::Root { object, index, from, to } => {
            ("Root", ranged(vec![O(*object), I(*index)], *from, *to))
        }
        D::Extremum { object, index, from, to } => {
            ("Extremum", ranged(vec![O(*object), I(*index)], *from, *to))
        }
        D::YIntercept { object } => ("YIntercept", vec![O(*object)]),
        D::Expression(expr) => (EXPRESSION, vec![E(expr.clone())]),
        // --- conic ---
        D::Conic(def) => conic::parts(def),
        // --- locus ---
        D::Locus { point, driver } => ("Locus", vec![O(*point), O(*driver)]),
        // --- dynamics ---
        D::Shape(def) => (def.tag(), def.object_parents().into_iter().map(O).collect()),
        // --- inline --- argumentene står slik de ble skrevet.
        D::Inline(def) => (
            SPECS.iter().find(|s| s.tag == def.tool()).map_or("", |s| s.tag),
            def.arguments().iter().cloned().map(E).collect(),
        ),
    }
}

/// Argumentene til et søk på en graf. Gjelder det hele tallinja, utelates intervallet.
fn ranged(mut parts: Vec<Part>, from: f64, to: f64) -> Vec<Part> {
    if !search::is_whole(from, to) {
        parts.extend([Part::Number(from), Part::Number(to)]);
    }
    parts
}

/// Bygg definisjonen fra variantnavn og argumenter, i den rekkefølgen [`parts`] gir dem.
fn assemble(tag: &str, parts: Vec<Part>) -> Option<Definition> {
    use Definition as D;

    let mut objects = Vec::new();
    let mut indices = Vec::new();
    let mut counts = Vec::new();
    let mut numbers = Vec::new();
    let mut exprs = Vec::new();
    for part in parts {
        match part {
            Part::Object(v) => objects.push(v),
            Part::Index(v) => indices.push(v),
            Part::Count(v) => counts.push(v),
            Part::Number(v) => numbers.push(v),
            Part::Expr(v) => exprs.push(v),
        }
    }
    let o = |i: usize| objects.get(i).copied();
    let index = || indices.first().copied();
    let n = |i: usize| numbers.get(i).copied();
    // Søk uten valgt intervall.
    let from = || n(0).unwrap_or(search::WHOLE_LINE.0);
    let to = || n(1).unwrap_or(search::WHOLE_LINE.1);
    let e = || exprs.first().cloned();
    Some(match tag {
        FREE_POINT => D::FreePoint { x: n(0)?, y: n(1)? },
        "PointOnObject" => D::PointOnObject { object: o(0)?, param: n(0)? },
        "Intersection" => D::Intersection { a: o(0)?, b: o(1)?, index: index()? },
        "GraphIntersection" => {
            D::GraphIntersection { a: o(0)?, b: o(1)?, index: index()?, from: from(), to: to() }
        }
        "Midpoint" => D::Midpoint { a: o(0)?, b: o(1)? },
        "Center" => D::Center { object: o(0)? },
        "PointAtDistance" => D::PointAtDistance { from: o(0)?, length: e()?, angle: n(0)? },
        "LineThrough" => D::LineThrough { a: o(0)?, b: o(1)? },
        "Segment" => D::Segment { a: o(0)?, b: o(1)? },
        "Ray" => D::Ray { start: o(0)?, through: o(1)? },
        "Vector" => D::Vector { from: o(0)?, to: o(1)? },
        "Parallel" => D::Parallel { line: o(0)?, point: o(1)? },
        "Perpendicular" => D::Perpendicular { line: o(0)?, point: o(1)? },
        "PerpendicularBisector" => D::PerpendicularBisector { a: o(0)?, b: o(1)? },
        "SegmentBisector" => D::SegmentBisector { segment: o(0)? },
        "AngleBisector" => D::AngleBisector { a: o(0)?, vertex: o(1)?, c: o(2)? },
        "LineBisector" => D::LineBisector { a: o(0)?, b: o(1)?, index: index()? },
        "CircleCenterPoint" => D::CircleCenterPoint { center: o(0)?, through: o(1)? },
        "CircleCenterRadius" => D::CircleCenterRadius { center: o(0)?, radius: e()? },
        "CircleThreePoints" => D::CircleThreePoints { a: o(0)?, b: o(1)?, c: o(2)? },
        "Polygon" => D::Polygon { points: objects.clone() },
        "RegularPolygon" => D::RegularPolygon { a: o(0)?, b: o(1)?, n: *counts.first()? },
        "PolygonVertex" => D::PolygonVertex { polygon: o(0)?, index: index()? },
        "Tangent" => D::Tangent { point: o(0)?, circle: o(1)?, index: index()? },
        "Reflect" => D::Reflect { object: o(0)?, mirror: o(1)? },
        "Rotate" => D::Rotate { object: o(0)?, center: o(1)?, angle: e()? },
        "Translate" => D::Translate { object: o(0)?, vector: o(1)? },
        "Dilate" => D::Dilate { object: o(0)?, center: o(1)?, factor: e()? },
        "Distance" => D::Distance { a: o(0)?, b: o(1)? },
        "Angle" => D::Angle { a: o(0)?, vertex: o(1)?, c: o(2)? },
        "Area" => D::Area { object: o(0)? },
        "Slope" => D::Slope { line: o(0)? },
        "Root" => D::Root { object: o(0)?, index: index()?, from: from(), to: to() },
        "Extremum" => D::Extremum { object: o(0)?, index: index()?, from: from(), to: to() },
        "YIntercept" => D::YIntercept { object: o(0)? },
        EXPRESSION => D::Expression(e()?),
        // --- locus ---
        "Locus" => D::Locus { point: o(0)?, driver: o(1)? },
        // --- dynamics ---
        shape if SHAPE_TAGS.contains(&shape) => {
            D::Shape(crate::ShapeDef::assemble(shape, &objects)?)
        }
        // --- conic ---
        other => D::Conic(conic::assemble(other, &objects, index(), e())?),
    })
}

/// Variantnavnet og argumentene som uttrykk, der objekter står med navn.
pub(crate) fn encode(
    state: &State,
    def: &Definition,
) -> Result<(&'static str, Vec<Expr>), GeoError> {
    let (tag, parts) = parts(def);
    let args = parts
        .into_iter()
        .map(|p| {
            Ok(match p {
                Part::Object(id) => Expr::symbol(state.get(id)?.name.clone()),
                Part::Index(i) => Expr::int(i as i64 + 1),
                Part::Count(n) => Expr::int(i64::from(n)),
                Part::Number(v) => literal(v)?,
                Part::Expr(e) => e,
            })
        })
        .collect::<Result<_, GeoError>>()?;
    Ok((tag, args))
}

fn number(expr: &Expr) -> Result<f64, GeoError> {
    eval_f64(expr, &EmptyEnv)
        .ok()
        .filter(|v| v.is_finite())
        .ok_or(GeoError::InvalidDefinition("argumentet må være et tall"))
}

fn whole(expr: &Expr, min: f64) -> Result<f64, GeoError> {
    let v = number(expr)?;
    if v.fract() == 0.0 && v >= min && v <= 1e6 {
        Ok(v)
    } else {
        Err(GeoError::InvalidDefinition("argumentet må være et positivt heltall"))
    }
}

fn part(state: &State, kind: P, expr: &Expr) -> Result<Part, GeoError> {
    Ok(match kind {
        P::Object | P::Objects => match expr {
            Expr::Symbol(name) => Part::Object(state.by_name(name)?.id),
            _ => return Err(GeoError::InvalidDefinition("argumentet må være et objektnavn")),
        },
        P::Index => Part::Index(whole(expr, 1.0)? as usize - 1),
        P::Count => Part::Count(whole(expr, 1.0)? as u32),
        P::Number => Part::Number(number(expr)?),
        P::Expr => Part::Expr(expr.clone()),
    })
}

fn arguments(state: &State, spec: &Spec, args: &[Expr]) -> Result<Vec<Part>, GeoError> {
    let variadic = spec.params == [P::Objects];
    if !spec.fits(args.len()) && !spec.without_range(args.len()) {
        return Err(GeoError::InvalidDefinition("feil antall argumenter til kommandoen"));
    }
    args.iter()
        .enumerate()
        .map(|(i, a)| part(state, if variadic { P::Objects } else { spec.params[i] }, a))
        .collect()
}

/// Definisjonen med et gitt variantnavn og argumenter, slik den er lagret.
pub(crate) fn decode(state: &State, tag: &str, args: &[Expr]) -> Result<Definition, GeoError> {
    const UNKNOWN: GeoError = GeoError::InvalidDefinition("ukjent verktøydefinisjon");
    let parts = match tag {
        FREE_POINT => {
            args.iter().map(|a| part(state, P::Number, a)).collect::<Result<Vec<_>, _>>()?
        }
        _ => {
            let spec = SPECS.iter().find(|s| s.tag == tag).ok_or(UNKNOWN)?;
            // --- inline --- et argument som ikke er et navn, der det skal stå et objekt.
            if args
                .iter()
                .enumerate()
                .any(|(i, a)| spec.takes_object(i) && !matches!(a, Expr::Symbol(_)))
            {
                return Ok(Definition::Inline(InlineDef::new(tag, args.to_vec())));
            }
            arguments(state, spec, args)?
        }
    };
    assemble(tag, parts).ok_or(UNKNOWN)
}

/// Kommandouttrykket for en definisjon, `None` for frie punkter og uttrykk.
pub(crate) fn describe(state: &State, def: &Definition) -> Option<Expr> {
    let (tag, args) = encode(state, def).ok()?;
    let spec = SPECS.iter().find(|s| s.tag == tag)?;
    Some(Expr::call(spec.names[0], args))
}

/// Tolk en skrevet kommando. Utelates løsningsnummeret, fås alle løsningene.
pub(crate) fn interpret(
    state: &State,
    name: &str,
    args: &[Expr],
) -> Result<Vec<Definition>, GeoError> {
    let mut scratch = Cow::Borrowed(state);
    // --- inline --- skrivemåten til de midlertidige objektene, etter navn i kladden.
    let mut written = BTreeMap::new();
    let found = resolve(&mut scratch, name, args, &mut written)?;
    found
        .into_iter()
        .map(|definition| {
            let definition = rewritten(&scratch, definition, &written)?;
            // Foreldre og ringer sjekkes mot den ekte tilstanden.
            if matches!(definition, Definition::Inline(_)) {
                analyze(state, &definition)?;
            }
            Ok(definition)
        })
        .collect()
}

// --- inline ---
/// Definisjonen med de skrevne argumentene satt inn igjen for de midlertidige objektene.
fn rewritten(
    scratch: &State,
    definition: Definition,
    written: &BTreeMap<String, Expr>,
) -> Result<Definition, GeoError> {
    if !definition.object_parents().into_iter().any(inline::is_temporary) {
        return Ok(definition);
    }
    let (tag, args) = encode(scratch, &definition)?;
    let mut used = false;
    let args: Vec<Expr> = args
        .into_iter()
        .map(|a| match &a {
            Expr::Symbol(name) => match written.get(name) {
                Some(original) => {
                    used = true;
                    original.clone()
                }
                None => a,
            },
            _ => a,
        })
        .collect();
    // Midlertidige objekter fra et ytre nivå står igjen med navnet sitt.
    Ok(if used { Definition::Inline(InlineDef::new(tag, args)) } else { definition })
}

/// Tolkningene av kommandoen i kladden: skrevne argumenter blir midlertidige objekter der, og
/// definisjonene viser til dem med id.
fn resolve(
    scratch: &mut Cow<'_, State>,
    name: &str,
    args: &[Expr],
    written: &mut BTreeMap<String, Expr>,
) -> Result<Vec<Definition>, GeoError> {
    // Hvert skrevet argument lages én gang, uansett hvor mange varianter som prøves.
    let mut made: Vec<Option<Result<String, GeoError>>> = vec![None; args.len()];
    let mut failed_argument = None;
    let mut problem = None;
    for spec in SPECS.iter().filter(|s| s.names.contains(&name)) {
        let optional = spec.index_omitted(args.len());
        if !optional && !spec.fits(args.len()) {
            continue;
        }
        let mut bound = args.to_vec();
        let mut usable = true;
        for (i, slot) in bound.iter_mut().enumerate() {
            if !spec.takes_object(i) || matches!(slot, Expr::Symbol(_)) {
                continue;
            }
            let result = made[i].get_or_insert_with(|| {
                inline::materialize(scratch.to_mut(), &args[i]).map(|(temporary, canonical)| {
                    written.insert(temporary.clone(), canonical);
                    temporary
                })
            });
            match result {
                Ok(temporary) => *slot = Expr::Symbol(temporary.clone()),
                Err(e) => {
                    failed_argument = Some(e.clone());
                    usable = false;
                }
            }
        }
        if !usable {
            continue;
        }
        let state: &State = scratch;
        let attempts: Vec<Vec<Expr>> = if optional {
            // --- conic --- noen egenskaper og skjæringer har inntil fire løsninger.
            (1..=conic::index_limit(spec.tag) as i64)
                .map(|i| bound.iter().cloned().chain([Expr::int(i)]).collect())
                .collect()
        } else {
            vec![bound]
        };
        let mut found = Vec::new();
        for args in attempts {
            let attempt = arguments(state, spec, &args)
                .and_then(|p| {
                    assemble(spec.tag, p)
                        .ok_or(GeoError::InvalidDefinition("kommandoen mangler argumenter"))
                })
                .and_then(|def| analyze(state, &def).map(|_| def));
            match attempt {
                Ok(def) => found.push(def),
                // En feil om typen sier mer enn at et løsningsnummer er for stort.
                Err(e) => {
                    if problem.is_none() || !matches!(e, GeoError::InvalidDefinition(_)) {
                        problem = Some(e);
                    }
                }
            }
        }
        if !found.is_empty() {
            // To rette kurver har bare ett skjæringspunkt.
            if optional
                && spec.tag == "Intersection"
                && let Definition::Intersection { a, b, .. } = found[0]
            {
                found.truncate(intersection_count(state.get(a)?.kind, state.get(b)?.kind));
            }
            // --- conic ---
            if optional {
                trim_solutions(state, &mut found)?;
            }
            return Ok(found);
        }
    }
    // --- lists --- `Normal` med bare tall er nok ment som fordelingen.
    if name == "Normal" && args.iter().all(|a| distributions::is_numeric(scratch, a)) {
        return Err(GeoError::InvalidDefinition(distributions::NORMAL_HINT));
    }
    Err(match (failed_argument, problem) {
        (Some(e), _) => e,
        (None, Some(e)) => explain(scratch, name, e, written),
        (None, None) => GeoError::Arguments {
            command: name.to_owned(),
            expected: expected(name),
            found: match args.len() {
                1 => "ett argument".to_owned(),
                n => format!("{n} argumenter"),
            },
        },
    })
}

/// Si hva kommandoen venter når et argument har feil type.
fn explain(
    state: &State,
    name: &str,
    error: GeoError,
    written: &BTreeMap<String, Expr>,
) -> GeoError {
    let found = match &error {
        GeoError::WrongType { name: object, found } => {
            if written.contains_key(object) || state.by_name(object).is_err() {
                found.to_string()
            } else {
                format!("«{object}», som er {found}")
            }
        }
        GeoError::InvalidDefinition(_) | GeoError::InvalidExpression(_) => return error,
        _ => return error,
    };
    GeoError::Arguments { command: name.to_owned(), expected: expected(name), found }
}

/// Det kommandoen tar, slik det står i feilmeldingene.
fn expected(name: &str) -> &'static str {
    let first = SPECS.iter().find(|s| s.names.contains(&name)).map_or("", |s| s.tag);
    match first {
        "PointOnObject" => "en kurve og et tall",
        "Intersection" => "to objekter som kan skjære hverandre",
        "GraphIntersection" => "to grafer, et nummer og et intervall",
        "Midpoint" => "to punkter, et linjestykke eller en sirkel",
        "Center" => "et linjestykke, en sirkel eller et kjeglesnitt",
        "PointAtDistance" => "et punkt, en lengde og en vinkel",
        "LineThrough" | "Segment" | "Ray" | "Vector" => "to punkter",
        "Parallel" | "Perpendicular" => "en linje og et punkt",
        "PerpendicularBisector" => "to punkter eller et linjestykke",
        "AngleBisector" => "tre punkter eller to rette linjer",
        "CircleCenterPoint" => "et sentrum og et punkt, et sentrum og en radius, eller tre punkter",
        "Polygon" => "minst tre punkter",
        "RegularPolygon" => "to punkter og antall hjørner",
        "PolygonVertex" => "en mangekant og et hjørnenummer",
        "Tangent" => "et punkt og en sirkel eller et kjeglesnitt",
        "Reflect" => "et objekt og et punkt eller en linje å speile om",
        "Rotate" => "et objekt, et sentrum og en vinkel",
        "Translate" => "et objekt og en vektor",
        "Dilate" => "et objekt, et sentrum og en faktor",
        "Distance" => "to punkter, eller et punkt og en linje",
        "Angle" => "tre punkter",
        "Area" => "en mangekant, en sirkel eller et kjeglesnitt",
        "Slope" => "en linje, et linjestykke eller en vektor",
        "Root" | "Extremum" | "YIntercept" => "en graf",
        "EllipsePoint" => "to brennpunkter og et punkt eller en halvakse",
        "HyperbolaPoint" => "to brennpunkter og et punkt eller en halvakse",
        "ParabolaFocus" => "et brennpunkt og en styrelinje",
        "ConicFivePoints" => "fem punkter",
        "ConicPolar" => "et punkt og et kjeglesnitt",
        // --- locus ---
        "Locus" => "et avhengig punkt og punktet eller glideren som flyttes",
        // --- dynamics ---
        "CircleThreePoints" | "Centroid" | "TriangleMedian" | "Circumcenter" | "Incenter"
        | "Incircle" | "ArcThrough" | "SectorThrough" => "tre punkter",
        "Arc" | "Sector" => "sentrum, startpunkt og et punkt i retningen buen ender",
        "Semicircle" => "to punkter",
        "CompassSegment" => "et linjestykke og et sentrum, eller to punkter og et sentrum",
        _ => "et kjeglesnitt",
    }
}

/// Tolkes kallet av konstruksjonen her, og ikke av rommet eller fordelingene?
pub(crate) fn takes(state: &State, name: &str, args: &[Expr]) -> bool {
    is_command(name)
        // --- dynamics ---
        && !crate::shapes::declines(state, name, args)
        // --- probability ---
        && !distributions::claims(state, name, args)
        // --- lists ---
        && !vectors::is_call(state, name, args)
        // --- /probability ---
        // --- 3d ---
        && !crate::space::claims(state, name, args)
}

/// Kan kallet også leses som et vanlig uttrykk (en målefunksjon eller en CAS-kommando)?
pub(crate) fn also_expression(state: &State, name: &str, args: &[Expr]) -> bool {
    expression::is_hook(name) || symbolic::takes_over(state, name, args)
}

/// En kommando skrevet inne i en annen, tolket i kladden: den ene definisjonen den står for, og
/// skrivemåten med alle argumentene, også løsningsnummeret.
pub(crate) fn nested(
    scratch: &mut State,
    name: &str,
    args: &[Expr],
) -> Result<(Definition, Expr), GeoError> {
    let mut written = BTreeMap::new();
    let mut working = Cow::Owned(std::mem::take(scratch));
    let found = nested_definitions(&mut working, name, args, &mut written);
    *scratch = working.into_owned();
    let mut found = found?;
    let several = || {
        GeoError::InvalidExpression(format!(
            "«{name}» inne i en annen kommando kan ha flere løsninger; skriv hvilken du mener \
             som siste argument, for eksempel {name}(…, 1)"
        ))
    };
    if found.len() != 1 {
        return Err(several());
    }
    let definition = found.remove(0);
    let (tag, encoded) = encode(scratch, &definition)?;
    let encoded = encoded
        .into_iter()
        .map(|a| match &a {
            Expr::Symbol(s) => written.get(s).cloned().unwrap_or(a),
            _ => a,
        })
        .collect();
    let spec = SPECS.iter().find(|s| s.tag == tag).ok_or_else(several)?;
    Ok((definition, Expr::call(spec.names[0], encoded)))
}

fn nested_definitions(
    scratch: &mut Cow<'_, State>,
    name: &str,
    args: &[Expr],
    written: &mut BTreeMap<String, Expr>,
) -> Result<Vec<Definition>, GeoError> {
    if let Some(found) = numbered_search(scratch, name, args, written) {
        return Ok(vec![found]);
    }
    if let Some(found) = graph_search(scratch, name, args, written) {
        return found;
    }
    resolve(scratch, name, args, written)
}

/// `Skjæring(f, y = 2)` og lignende der minst én av kurvene er en graf: ett punkt per løsning i
/// kladden. `None` når kallet ikke er en slik grafkommando.
fn graph_search(
    scratch: &mut Cow<'_, State>,
    name: &str,
    args: &[Expr],
    written: &mut BTreeMap<String, Expr>,
) -> Option<Result<Vec<Definition>, GeoError>> {
    let intersection = matches!(name, "Skjæring" | "Intersect") && args.len() == 2;
    let simple = args.iter().all(|a| matches!(a, Expr::Symbol(_)));
    // Nullpunkter og ekstremalpunkter av et skrevet uttrykk hører til CAS.
    if !simple && !intersection {
        return None;
    }
    let (kind, ids) = graph_arguments(scratch, name, args, written)?;
    Some(Ok(graph::definitions(scratch, kind, &ids, search::WHOLE_LINE.0, search::WHOLE_LINE.1)))
}

/// Objektene en grafkommando virker på; skrevne uttrykk blir midlertidige objekter i kladden,
/// som bare beholdes når kallet er en grafkommando.
fn graph_arguments(
    scratch: &mut Cow<'_, State>,
    name: &str,
    args: &[Expr],
    written: &mut BTreeMap<String, Expr>,
) -> Option<(Kind, Vec<ObjectId>)> {
    let mut bound = args.to_vec();
    let mut made = BTreeMap::new();
    let mut working = None;
    if !args.iter().all(|a| matches!(a, Expr::Symbol(_))) {
        let mut copy = (**scratch).clone();
        for slot in &mut bound {
            if matches!(slot, Expr::Symbol(_)) {
                continue;
            }
            // Feilen meldes av den vanlige tolkningen.
            let (temporary, canonical) = inline::materialize(&mut copy, slot).ok()?;
            made.insert(temporary.clone(), canonical);
            *slot = Expr::Symbol(temporary);
        }
        working = Some(copy);
    }
    let found = graph_command(working.as_ref().unwrap_or(scratch), name, &bound)?;
    if let Some(copy) = working {
        *scratch = Cow::Owned(copy);
    }
    written.append(&mut made);
    Some(found)
}

/// `Nullpunkt(f, 2)` inne i en annen kommando, slik den skrives tilbake: den ene løsningen med
/// nummeret, også når den ikke finnes akkurat nå.
fn numbered_search(
    scratch: &mut Cow<'_, State>,
    name: &str,
    args: &[Expr],
    written: &mut BTreeMap<String, Expr>,
) -> Option<Definition> {
    let [rest @ .., number] = args else { return None };
    let index = literal_value(number).filter(|v| v.fract() == 0.0 && *v >= 1.0)? as usize;
    // Med skrevne uttrykk hører bare skjæringer til geometrien.
    let simple = rest.iter().all(|a| matches!(a, Expr::Symbol(_)));
    if !simple && !(matches!(name, "Skjæring" | "Intersect") && rest.len() == 2) {
        return None;
    }
    let (kind, ids) = graph_arguments(scratch, name, rest, written)?;
    graph::definition(scratch, kind, &ids, index - 1, search::WHOLE_LINE)
}

/// Punktene en grafkommando med skrevne argumenter lager. `None` for andre kall.
pub(crate) fn inline_graph_command(
    state: &State,
    name: &str,
    args: &[Expr],
) -> Option<Result<Vec<Definition>, GeoError>> {
    if args.iter().all(|a| matches!(a, Expr::Symbol(_))) {
        return None;
    }
    let mut scratch = Cow::Borrowed(state);
    let mut written = BTreeMap::new();
    let found = graph_search(&mut scratch, name, args, &mut written)?;
    Some(
        found.and_then(|found| {
            found.into_iter().map(|d| rewritten(&scratch, d, &written)).collect()
        }),
    )
}
// --- /inline ---

// --- conic ---
/// Behold så mange løsninger som finnes akkurat nå: brennpunkter og toppunkter etter undertypen,
/// skjæringer mellom to krumme kurver, og én tangent når punktet ligger på kjeglesnittet.
fn trim_solutions(state: &State, found: &mut Vec<Definition>) -> Result<(), GeoError> {
    match found.first() {
        Some(Definition::Conic(def)) => {
            if let Some(count) = conic::solution_count(state, def) {
                if count == 0 {
                    return Err(GeoError::InvalidDefinition(
                        "kjeglesnittet har ingen slike akkurat nå",
                    ));
                }
                found.truncate(count);
            }
        }
        Some(&Definition::Intersection { a, b, .. }) => {
            let (first, second) = (state.get(a)?, state.get(b)?);
            if intersection_count(first.kind, second.kind) == 4 {
                let count =
                    (0..4).filter(|i| intersect(&first.value, &second.value, *i).is_some()).count();
                found.truncate(if count == 0 { 2 } else { count });
            }
        }
        Some(&Definition::Tangent { point, circle, .. }) => {
            found.truncate(conic::tangent_count(state, point, circle));
        }
        _ => {}
    }
    Ok(())
}
// --- /conic ---

/// Er dette et kall som skjærer grafer: `Skjæring(f, g)` uten nummer og intervall?
pub(crate) fn graph_command(
    state: &State,
    name: &str,
    args: &[Expr],
) -> Option<(Kind, Vec<ObjectId>)> {
    let kind = match name {
        "Skjæring" | "Intersect" | "GrafSkjæring" | "GraphIntersect" if args.len() == 2 => {
            Kind::Intersections
        }
        "Nullpunkt" | "Root" if args.len() == 1 => Kind::Roots,
        "Ekstremalpunkt" | "Extremum" if args.len() == 1 => Kind::Extrema,
        _ => return None,
    };
    let ids = args
        .iter()
        .map(|a| match a {
            Expr::Symbol(s) => state.by_name(s).ok().map(|o| o.id),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let objects: Vec<_> = ids.iter().filter_map(|id| state.get(*id).ok()).collect();
    let sampled = objects.iter().any(|o| o.kind.may_be_graph());
    (sampled && objects.iter().any(|o| graph::is_graph(o))).then_some((kind, ids))
}

/// Det en grafkommando uten intervall skal finne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Intersections,
    Roots,
    Extrema,
}
