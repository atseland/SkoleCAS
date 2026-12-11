//! Kommandoformen av definisjonene: `M = Midtpunkt(A, B)`. Den vises i algebrafeltet, kan skrives
//! inn (norske navn med engelske aliaser) og brukes i lagrede filer.

use crate::error::argument_count;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::borrow::Cow;
use std::collections::BTreeMap;

use skolecas_expr::commands::{self, Command, Op, Owner, Param as P};
use skolecas_expr::{EmptyEnv, Expr, eval_f64};

use crate::compute::{analyze, intersect, intersection_count, total};
use crate::conic;
use crate::construction::{State, literal, literal_value};
use crate::distributions;
use crate::expression;
use crate::graph;
use crate::inline::{self, InlineDef};
use crate::search;
use crate::symbolic;
use crate::vectors;
use crate::{Definition, GeoError, ObjectId, ObjectKind};

/// Ett argument i en definisjon.
pub(crate) enum Part {
    Object(ObjectId),
    Index(usize),
    Count(u32),
    Number(f64),
    Expr(Expr),
}

/// En konstruksjonsvariant slik kommandoregisteret ([`skolecas_expr::commands`]) beskriver den.
#[derive(Clone, Copy)]
struct Spec {
    /// Navnet på varianten; brukes i lagrede filer.
    tag: &'static str,
    params: &'static [P],
    row: &'static Command,
}

fn spec(row: &'static Command) -> Option<Spec> {
    match row.op {
        Op::Construction { tag, params } => Some(Spec { tag, params, row }),
        _ => None,
    }
}

/// Variantene i registerets rekkefølge, som avgjør hvilken tolkning som prøves først når flere
/// varianter deler navn.
fn specs() -> impl Iterator<Item = Spec> {
    commands::of(Owner::Construction).filter_map(spec)
}

/// Variantene med dette kommandonavnet.
fn specs_named(name: &str) -> impl Iterator<Item = Spec> {
    commands::named(name).filter_map(spec)
}

fn spec_tagged(tag: &str) -> Option<Spec> {
    specs().find(|s| s.tag == tag)
}

impl Spec {
    /// Skal det stå et objekt på plass nr. `i`?
    fn takes_object(&self, i: usize) -> bool {
        match self.params {
            [P::Objects] => true,
            params => matches!(params.get(i), Some(P::Object)),
        }
    }

    /// Et søk på en graf: registeret gir det et nummer på treffet og et intervall til slutt.
    fn searches_graphs(&self) -> bool {
        self.params.ends_with(&[P::Index, P::Number, P::Number])
    }

    /// Nullpunkt eller ekstremalpunkt skrevet med intervall: den formen er fjernet.
    fn removes_interval(&self, count: usize) -> bool {
        matches!(self.tag, "Root" | "Extremum") && count == self.params.len()
    }

    /// Et søk på en graf lagret uten intervall.
    fn without_range(&self, count: usize) -> bool {
        self.searches_graphs() && count + 2 == self.params.len()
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

/// Er varianten et søk på en graf, der de to siste argumentene er intervallet det søkes i?
pub(crate) fn is_graph_search(tag: &str) -> bool {
    ranged_length(tag).is_some()
}

/// Antall argumenter et grafsøk har når intervallet er med. `None` for andre varianter.
pub(crate) fn ranged_length(tag: &str) -> Option<usize> {
    spec_tagged(tag).filter(Spec::searches_graphs).map(|s| s.params.len())
}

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

/// Kommandonavnet en variant skrives med.
pub(crate) fn written_name(tag: &str) -> Option<&'static str> {
    spec_tagged(tag).map(|s| s.row.name())
}

/// Skal verktøydefinisjonen `tag` ha et objekt på plass nr. `i`?
pub(crate) fn object_slot(tag: &str, i: usize) -> bool {
    specs().any(|s| s.tag == tag && s.takes_object(i))
}

/// Varianter uten kommandoform: frie punkter og uttrykk.
const FREE_POINT: &str = "FreePoint";
pub(crate) const EXPRESSION: &str = "Expression";

/// Er navnet en kommando?
pub(crate) fn is_command(name: &str) -> bool {
    commands::find(Owner::Construction, name).is_some()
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
        D::Conic(def) => conic::parts(def),
        D::Locus { point, driver } => ("Locus", vec![O(*point), O(*driver)]),
        D::Shape(def) => (def.tag(), def.object_parents().into_iter().map(O).collect()),
        // Argumentene står slik de ble skrevet.
        D::Inline(def) => (
            spec_tagged(def.tool()).map_or("", |s| s.tag),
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
        "Locus" => D::Locus { point: o(0)?, driver: o(1)? },
        shape if SHAPE_TAGS.contains(&shape) => {
            D::Shape(crate::ShapeDef::assemble(shape, &objects)?)
        }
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
        .ok_or(GeoError::InvalidDefinition(msg!("geo.argumentNumber")))
}

fn whole(expr: &Expr, min: f64) -> Result<f64, GeoError> {
    let v = number(expr)?;
    if v.fract() == 0.0 && v >= min && v <= 1e6 {
        Ok(v)
    } else {
        Err(GeoError::InvalidDefinition(msg!("geo.argumentPositiveInteger")))
    }
}

fn part(state: &State, kind: P, expr: &Expr) -> Result<Part, GeoError> {
    Ok(match kind {
        P::Object | P::Objects => match expr {
            Expr::Symbol(name) => Part::Object(state.by_name(name)?.id),
            _ => return Err(GeoError::InvalidDefinition(msg!("geo.argumentName"))),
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
        return Err(GeoError::InvalidDefinition(msg!("geo.commandArity")));
    }
    args.iter()
        .enumerate()
        .map(|(i, a)| part(state, if variadic { P::Objects } else { spec.params[i] }, a))
        .collect()
}

/// Definisjonen med et gitt variantnavn og argumenter, slik den er lagret.
pub(crate) fn decode(state: &State, tag: &str, args: &[Expr]) -> Result<Definition, GeoError> {
    const UNKNOWN: GeoError = GeoError::InvalidDefinition(msg!("geo.unknownTool"));
    let parts = match tag {
        FREE_POINT => {
            args.iter().map(|a| part(state, P::Number, a)).collect::<Result<Vec<_>, _>>()?
        }
        _ => {
            let spec = &spec_tagged(tag).ok_or(UNKNOWN)?;
            // Et argument som ikke er et navn, der det skal stå et objekt.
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
    let spec = spec_tagged(tag)?;
    Some(Expr::call(spec.row.name(), args))
}

/// Tolk en skrevet kommando. Utelates løsningsnummeret, fås alle løsningene.
pub(crate) fn interpret(
    state: &State,
    name: &str,
    args: &[Expr],
) -> Result<Vec<Definition>, GeoError> {
    let mut scratch = Cow::Borrowed(state);
    // Skrivemåten til de midlertidige objektene, etter navn i kladden.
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
    for spec in specs_named(name) {
        if spec.removes_interval(args.len()) {
            return Err(GeoError::InvalidDefinition(msg!("cas.intervalRemoved")));
        }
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
            // Noen egenskaper og skjæringer har inntil fire løsninger.
            (1..=attempt_limit(state, spec.tag, &bound) as i64)
                .map(|i| bound.iter().cloned().chain([Expr::int(i)]).collect())
                .collect()
        } else {
            vec![bound]
        };
        let mut found = Vec::new();
        for args in attempts {
            let attempt = arguments(state, &spec, &args)
                .and_then(|p| {
                    assemble(spec.tag, p)
                        .ok_or(GeoError::InvalidDefinition(msg!("geo.missingArguments")))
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
            if optional {
                trim_solutions(state, &mut found)?;
            }
            return Ok(found);
        }
    }
    // `Normal` med bare tall er nok ment som fordelingen.
    if commands::find(Owner::Distribution, name).is_some()
        && args.iter().all(|a| distributions::is_numeric(scratch, a))
    {
        return Err(GeoError::InvalidDefinition(msg!("geo.normalHint")));
    }
    if failed_argument.is_none()
        && problem.is_none()
        && let Some(e) = unfit_curve(scratch, name, args, written)
    {
        problem = Some(e);
    }
    Err(match (failed_argument, problem) {
        (Some(e), _) => e,
        (None, Some(e)) => explain(scratch, name, e, written),
        (None, None) => GeoError::Arguments {
            command: name.to_owned(),
            expected: expected(name),
            found: argument_count(args.len()),
        },
    })
}

/// `GrafSkjæring(f, 2)` og `GrafSkjæring(f, 1, 2)` har et antall skjæringer kan ha, men en av
/// kurvene møter ingen graf.
fn unfit_curve(
    scratch: &mut Cow<'_, State>,
    name: &str,
    args: &[Expr],
    written: &mut BTreeMap<String, Expr>,
) -> Option<GeoError> {
    if !intersects(name) || !matches!(args.len(), 2 | 3) {
        return None;
    }
    args[..2].iter().find_map(|arg| {
        let known = match arg {
            Expr::Symbol(s) => s.clone(),
            _ => {
                let (temporary, canonical) = inline::materialize(scratch.to_mut(), arg).ok()?;
                written.insert(temporary.clone(), canonical);
                temporary
            }
        };
        let object = scratch.by_name(&known).ok()?;
        (!graph::meets_graphs(object))
            .then(|| GeoError::WrongType { name: object.name.clone(), found: object.kind })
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
                found.description()
            } else {
                msg!("found.named", name = object, kind = found.description())
            }
        }
        GeoError::InvalidDefinition(_) | GeoError::InvalidExpression(_) => return error,
        _ => return error,
    };
    GeoError::Arguments { command: name.to_owned(), expected: expected(name), found }
}

/// Det kommandoen tar, slik det står i feilmeldingene.
fn expected(name: &str) -> Message {
    let first = specs_named(name).next().map_or("", |s| s.tag);
    match first {
        "PointOnObject" => msg!("expect.pointOnObject"),
        "Intersection" => msg!("expect.intersection"),
        "GraphIntersection" => msg!("expect.graphIntersection"),
        "Midpoint" => msg!("expect.midpoint"),
        "Center" => msg!("expect.center"),
        "PointAtDistance" => msg!("expect.pointAtDistance"),
        "LineThrough" | "Segment" | "Ray" | "Vector" => msg!("expect.twoPoints"),
        "Parallel" | "Perpendicular" => msg!("expect.lineAndPoint"),
        "PerpendicularBisector" => msg!("expect.twoPointsOrSegment"),
        "AngleBisector" => msg!("expect.angleBisector"),
        "CircleCenterPoint" => msg!("expect.circle"),
        "Polygon" => msg!("expect.polygon"),
        "RegularPolygon" => msg!("expect.regularPolygon"),
        "PolygonVertex" => msg!("expect.polygonVertex"),
        "Tangent" => msg!("expect.tangent"),
        "Reflect" => msg!("expect.reflect"),
        "Rotate" => msg!("expect.rotate"),
        "Translate" => msg!("expect.translate"),
        "Dilate" => msg!("expect.dilate"),
        "Distance" => msg!("expect.distance"),
        "Angle" => msg!("expect.threePoints"),
        "Area" => msg!("expect.area"),
        "Slope" => msg!("expect.slope"),
        "Root" | "Extremum" | "YIntercept" => msg!("expect.graph"),
        "EllipsePoint" => msg!("expect.focal"),
        "HyperbolaPoint" => msg!("expect.focal"),
        "ParabolaFocus" => msg!("expect.parabola"),
        "ConicFivePoints" => msg!("expect.fivePoints"),
        "ConicPolar" => msg!("expect.polar"),
        "Locus" => msg!("expect.locus"),
        "CircleThreePoints" | "Centroid" | "TriangleMedian" | "Circumcenter" | "Incenter"
        | "Incircle" | "ArcThrough" | "SectorThrough" => msg!("expect.threePoints"),
        "Arc" | "Sector" => msg!("expect.arc"),
        "Semicircle" => msg!("expect.twoPoints"),
        "CompassSegment" => msg!("expect.compass"),
        _ => msg!("expect.conic"),
    }
}

/// Tolkes kallet av konstruksjonen her?
pub(crate) fn takes(state: &State, name: &str, args: &[Expr]) -> bool {
    is_command(name) && reaches(Owner::Construction, state, name, args)
}

/// Når kallet fram til `owner`? Noen navn deles av flere eiere; de som står foran i
/// [`commands::PRECEDENCE`], får kallet når de kjenner det igjen på argumentene. Alle valg mellom
/// delte navn går gjennom her.
pub(crate) fn reaches(owner: Owner, state: &State, name: &str, args: &[Expr]) -> bool {
    !commands::ahead_of(owner, name).any(|ahead| claims(ahead, state, name, args))
}

/// Kjenner `owner` kallet som sitt?
fn claims(owner: Owner, state: &State, name: &str, args: &[Expr]) -> bool {
    match owner {
        // Handlingene utføres før kallet tolkes.
        Owner::Action => true,
        Owner::Space => crate::space::claims(state, name, args),
        Owner::Distribution => distributions::claims(state, name, args),
        Owner::Vector => vectors::is_call(state, name, args),
        // Listekommandoene deler ikke navn med konstruksjonen.
        Owner::List => true,
        // Står etter konstruksjonen og spørres derfor aldri.
        Owner::Cas
        | Owner::Construction
        | Owner::Surface
        | Owner::Curve
        | Owner::NumericOde
        | Owner::Text
        | Owner::Measure
        | Owner::Path
        | Owner::Series
        | Owner::Regression
        | Owner::Sheet => false,
    }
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
    let several = || GeoError::InvalidExpression(msg!("geo.nestedAmbiguous", name = name));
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
    let spec = spec_tagged(tag).ok_or_else(several)?;
    Ok((definition, Expr::call(spec.row.name(), encoded)))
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
    let intersection = intersects(name) && args.len() == 2;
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
    if !(simple || (intersects(name) && rest.len() == 2)) {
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

/// Hvor mange løsningsnumre som prøves når nummeret er utelatt. Et sted kan skjæres mange ganger.
fn attempt_limit(state: &State, tag: &str, args: &[Expr]) -> usize {
    let is_locus = |e: &Expr| match e {
        Expr::Symbol(name) => {
            state.objects.values().any(|o| &o.name == name && o.kind == ObjectKind::Locus)
        }
        _ => false,
    };
    if tag == "Intersection" && args.iter().any(is_locus) {
        crate::polyline::MAX_INTERSECTIONS
    } else {
        conic::index_limit(tag)
    }
}

/// Behold så mange løsninger som finnes akkurat nå: brennpunkter og toppunkter etter undertypen,
/// skjæringer mellom to krumme kurver, og én tangent når punktet ligger på kjeglesnittet.
fn trim_solutions(state: &State, found: &mut Vec<Definition>) -> Result<(), GeoError> {
    match found.first() {
        Some(Definition::Conic(def)) => {
            if let Some(count) = conic::solution_count(state, def) {
                if count == 0 {
                    return Err(GeoError::InvalidDefinition(msg!("geo.noSolutionsNow")));
                }
                found.truncate(count);
            }
        }
        Some(&Definition::Intersection { a, b, .. }) => {
            let (first, second) = (state.get(a)?, state.get(b)?);
            if first.kind == ObjectKind::Locus || second.kind == ObjectKind::Locus {
                let count = total(&first.value, first.kind, &second.value, second.kind);
                if count == 0 {
                    return Err(GeoError::InvalidDefinition(msg!("geo.noSolutionsNow")));
                }
                found.truncate(count);
            } else if intersection_count(first.kind, second.kind) == 4 {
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

/// Er dette et kall som skjærer grafer: `Skjæring(f, g)` uten nummer og intervall?
pub(crate) fn graph_command(
    state: &State,
    name: &str,
    args: &[Expr],
) -> Option<(Kind, Vec<ObjectId>)> {
    let kind = match tag_of(name)? {
        "Intersection" | "GraphIntersection" if args.len() == 2 => Kind::Intersections,
        "Root" if args.len() == 1 => Kind::Roots,
        "Extremum" if args.len() == 1 => Kind::Extrema,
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
    // Et tall eller et punkt møter ingen graf: da er kallet galt, ikke søket uten treff.
    let meets = objects.iter().all(|o| graph::meets_graphs(o));
    (sampled && meets && objects.iter().any(|o| graph::is_graph(o))).then_some((kind, ids))
}

/// Er det en skjæringskommando? `GrafSkjæring` er formen skjæringer med grafer vises og lagres
/// med, så den tar de samme skrevne argumentene som `Skjæring`.
fn intersects(name: &str) -> bool {
    matches!(tag_of(name), Some("Intersection" | "GraphIntersection"))
}

/// Varianten kommandonavnet først og fremst står for.
fn tag_of(name: &str) -> Option<&'static str> {
    specs_named(name).next().map(|s| s.tag)
}

/// Det en grafkommando uten intervall skal finne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Intersections,
    Roots,
    Extrema,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Søkene på grafer leses av parametrene i registeret.
    #[test]
    fn graph_searches_are_read_from_the_registry() {
        let found: Vec<&str> = specs().map(|s| s.tag).filter(|t| is_graph_search(t)).collect();
        assert_eq!(found, ["GraphIntersection", "Root", "Extremum"]);
        assert_eq!(ranged_length("Root"), Some(4));
        assert_eq!(ranged_length("GraphIntersection"), Some(5));
        assert_eq!(ranged_length("Midpoint"), None);
    }
}
