//! Egendefinerte verktøy: en delkonstruksjon lagret som mal, med inndata som plassholdere.
//!
//! Malen holder definisjonene i avhengighetsrekkefølge på lagringsformen (tekst og variantnavn).
//! Når verktøyet brukes, settes mellomleddene inn i utdataene som skrevne argumenter
//! ([`crate::InlineDef`]), så det ikke lages skjulte objekter. Lar konstruksjonen seg ikke skrive
//! slik (steder, tekster med mellomledd, mellomledd inne i funksjoner), lages mellomleddene som
//! skjulte hjelpeobjekter. Begge veiene gir vanlige objekter: de lagres, angres og tegnes som alle
//! andre, og avhenger ikke av at verktøyet finnes senere.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use skolecas_expr::{Expr, ParseContext, parse_stored, to_text};

use crate::command::{self, EXPRESSION};
use crate::construction::{State, parse_context};
use crate::expression::CURVE;
use crate::tools::{Choice, Pick, Slot, resolve_click, resolve_world};
use crate::{
    Click, Construction, Dash, Definition, GeoError, ObjectId, ObjectKind, Point2, PointStyle,
    Style, ToolOutcome,
};

/// Flest inndata, utdata og ledd i et verktøy.
const MAX_INPUTS: usize = 24;
const MAX_STEPS: usize = 200;
/// Lengste tekst i en mal.
const MAX_TEXT: usize = 4_000;
/// Flest noder i et uttrykk satt sammen av mellomledd; større gir hjelpeobjekter.
const MAX_NODES: usize = 600;
/// Tegnet rundt midlertidige navn. Det er en bokstav, så navnene tolkes inne i tekster også.
const MARK: char = 'ѫ';

/// En inndata: plassholderen i malen og typen objektet må ha.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolInput {
    pub name: String,
    pub kind: ObjectKind,
}

/// Utseendet et ledd får.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ToolStyle {
    pub color: String,
    pub line_thickness: f32,
    pub point_size: f32,
    pub fill_opacity: f32,
    pub label_visible: bool,
    pub layer: u8,
    pub exact: bool,
    pub dash: Dash,
    pub point_style: PointStyle,
}

impl Default for ToolStyle {
    fn default() -> Self {
        ToolStyle::of(&Style::for_kind(ObjectKind::Line, false))
    }
}

impl ToolStyle {
    fn of(s: &Style) -> ToolStyle {
        ToolStyle {
            color: s.color.clone(),
            line_thickness: s.line_thickness,
            point_size: s.point_size,
            fill_opacity: s.fill_opacity,
            label_visible: s.label_visible,
            layer: s.layer,
            exact: s.exact,
            dash: s.look.dash,
            point_style: s.look.point_style,
        }
    }

    fn apply(&self, s: &mut Style) {
        let finite = |v: f32, fallback: f32, max: f32| {
            if v.is_finite() { v.clamp(0.0, max) } else { fallback }
        };
        s.color.clone_from(&self.color);
        s.line_thickness = finite(self.line_thickness, s.line_thickness, 20.0);
        s.point_size = finite(self.point_size, s.point_size, 30.0);
        s.fill_opacity = finite(self.fill_opacity, s.fill_opacity, 1.0);
        s.label_visible = self.label_visible;
        s.layer = self.layer.min(9);
        s.exact = self.exact;
        s.look.dash = self.dash;
        s.look.point_style = self.point_style;
    }
}

/// Ett ledd i malen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStep {
    /// Plassholderen senere ledd viser til.
    pub name: String,
    pub kind: ObjectKind,
    /// Variantnavnet i verktøydefinisjonen; tomt for uttrykk.
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// Definisjonen som tekst; brukes for uttrykk.
    #[serde(default)]
    pub definition: String,
    /// Leddet er en av utdataene.
    #[serde(default)]
    pub output: bool,
    #[serde(default)]
    pub style: ToolStyle,
}

/// Et verktøy brukeren har laget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTool {
    /// Navnet, som også er kommandoen: `MittVerktøy(A, B)`.
    pub name: String,
    #[serde(default)]
    pub help: String,
    /// Navnet på et av grensesnittets ikoner.
    #[serde(default)]
    pub icon: String,
    pub inputs: Vec<ToolInput>,
    pub steps: Vec<ToolStep>,
}

const BROKEN: GeoError = GeoError::InvalidDefinition("verktøyet kan ikke leses");

impl CustomTool {
    pub fn outputs(&self) -> impl Iterator<Item = &ToolStep> {
        self.steps.iter().filter(|s| s.output)
    }

    /// Kan et objekt av typen `kind` stå som inndata nr. `i`?
    pub fn accepts(&self, i: usize, kind: ObjectKind) -> bool {
        self.inputs.get(i).is_some_and(|input| acceptor(input.kind)(kind))
    }

    /// Sjekk et verktøy lest fra en fil: grensene og at leddene lar seg lage.
    pub fn validate(&self) -> Result<(), GeoError> {
        let sized = !self.inputs.is_empty()
            && self.inputs.len() <= MAX_INPUTS
            && self.steps.len() <= MAX_STEPS
            && self.outputs().next().is_some()
            && self.help.len() <= MAX_TEXT
            && self.icon.len() <= 64;
        if !sized {
            return Err(BROKEN);
        }
        let mut names = BTreeSet::new();
        let all = self
            .inputs
            .iter()
            .map(|i| (&i.name, i.kind))
            .chain(self.steps.iter().map(|s| (&s.name, s.kind)));
        for (name, kind) in all {
            if name.is_empty() || name.len() > 64 || !names.insert(name) || in_space(kind) {
                return Err(BROKEN);
            }
        }
        let short = |t: &String| t.len() <= MAX_TEXT;
        if !self.steps.iter().all(|s| short(&s.definition) && s.args.iter().all(short)) {
            return Err(BROKEN);
        }
        Ok(())
    }
}

fn in_space(kind: ObjectKind) -> bool {
    use ObjectKind as K;
    matches!(
        kind,
        K::Point3
            | K::Vector3
            | K::Line3
            | K::Segment3
            | K::Plane
            | K::Sphere
            | K::Circle3
            | K::Polygon3
            | K::Solid
            | K::Surface
            | K::Curve3
    )
}

/// Typene en inndata av typen `kind` godtar.
fn acceptor(kind: ObjectKind) -> fn(ObjectKind) -> bool {
    use ObjectKind as K;
    match kind {
        K::Point => |k| k == K::Point,
        K::Line => K::is_straight,
        K::Segment => |k| k == K::Segment,
        K::Ray => |k| k == K::Ray,
        K::Circle => |k| k == K::Circle,
        K::Conic => |k| matches!(k, K::Conic | K::Circle),
        K::Polygon => |k| k == K::Polygon,
        K::Vector => |k| k == K::Vector,
        K::Number => K::is_numeric,
        K::Angle => |k| k == K::Angle,
        K::Function => |k| k == K::Function,
        K::Equation => |k| k == K::Equation,
        K::Inequality => |k| k == K::Inequality,
        K::Curve => |k| k == K::Curve,
        K::List => |k| k == K::List,
        K::Text => |k| k == K::Text,
        K::Locus => |k| k == K::Locus,
        K::Arc => |k| k == K::Arc,
        K::Sector => |k| k == K::Sector,
        // 3D-objekter kan ikke være inndata, se `validate`.
        _ => |_| false,
    }
}

// ---- Innsetting -------------------------------------------------------------------------------

fn nodes(expr: &Expr) -> usize {
    1 + match expr {
        Expr::Unary { expr, .. } => nodes(expr),
        Expr::Binary { lhs, rhs, .. }
        | Expr::Relation { lhs, rhs, .. }
        | Expr::Equation { lhs, rhs } => nodes(lhs) + nodes(rhs),
        Expr::Call { args: items, .. } | Expr::Tuple(items) | Expr::List(items) => {
            items.iter().map(nodes).sum()
        }
        Expr::Assign { value, .. } => nodes(value),
        _ => 0,
    }
}

const UNWRITABLE: GeoError = GeoError::InvalidDefinition("mellomleddet kan ikke skrives inn");

/// Sett inn `map` for plassholderne, alle samtidig: det som settes inn, byttes ikke igjen.
fn substitute(
    expr: &Expr,
    map: &BTreeMap<String, Expr>,
    bound: &[String],
) -> Result<Expr, GeoError> {
    let found = |name: &str| if bound.iter().any(|b| b == name) { None } else { map.get(name) };
    // En innsetting som inneholder en bundet variabel, ville bytte mening.
    let free = |replacement: &Expr| {
        let symbols = replacement.free_symbols();
        match bound.iter().find(|b| symbols.contains(*b)) {
            Some(captured) => Err(GeoError::NameCaptured(captured.clone())),
            None => Ok(replacement.clone()),
        }
    };
    // `f'` følger funksjonen `f`, men bare når den fortsatt har et navn.
    let renamed = |name: &str| -> Result<Option<String>, GeoError> {
        let base = name.trim_end_matches('\'');
        match found(base) {
            Some(Expr::Symbol(new)) => Ok(Some(format!("{new}{}", &name[base.len()..]))),
            Some(_) => Err(UNWRITABLE),
            None => Ok(None),
        }
    };
    let walk = |e: &Expr| substitute(e, map, bound);
    let each = |items: &[Expr]| items.iter().map(walk).collect::<Result<Vec<_>, _>>();
    Ok(match expr {
        Expr::Symbol(s) => match found(s) {
            Some(replacement) => free(replacement)?,
            None => Expr::Symbol(renamed(s)?.unwrap_or_else(|| s.clone())),
        },
        Expr::Call { name, args } => {
            let new = renamed(name)?.unwrap_or_else(|| name.clone());
            let args = if CURVE.contains(&name.as_str()) && args.len() == 5 {
                let mut inner = bound.to_vec();
                if let Expr::Symbol(param) = &args[2] {
                    inner.push(param.clone());
                }
                let mut out = Vec::with_capacity(5);
                for a in &args[..2] {
                    out.push(substitute(a, map, &inner)?);
                }
                out.push(args[2].clone());
                out.extend(each(&args[3..])?);
                out
            } else {
                each(args)?
            };
            Expr::Call { name: new, args }
        }
        Expr::Unary { op, expr } => Expr::Unary { op: *op, expr: Box::new(walk(expr)?) },
        Expr::Binary { op, lhs, rhs } => {
            Expr::Binary { op: *op, lhs: Box::new(walk(lhs)?), rhs: Box::new(walk(rhs)?) }
        }
        Expr::Relation { op, lhs, rhs } => {
            Expr::Relation { op: *op, lhs: Box::new(walk(lhs)?), rhs: Box::new(walk(rhs)?) }
        }
        Expr::Equation { lhs, rhs } => {
            Expr::Equation { lhs: Box::new(walk(lhs)?), rhs: Box::new(walk(rhs)?) }
        }
        Expr::Tuple(items) => Expr::Tuple(each(items)?),
        Expr::List(items) => Expr::List(each(items)?),
        Expr::Assign { name, params, value } => {
            let mut inner = bound.to_vec();
            inner.extend(params.iter().flatten().cloned());
            Expr::Assign {
                name: name.clone(),
                params: params.clone(),
                value: Box::new(substitute(value, map, &inner)?),
            }
        }
        Expr::Text(text) => {
            // Teksten kan bare vise til objekter med navn.
            let mut out = text.clone();
            let mut pending = Vec::new();
            for (i, (placeholder, replacement)) in map.iter().enumerate() {
                let temporary = format!("{MARK}{i}{MARK}");
                let next = crate::text::rename(&out, placeholder, &temporary);
                if next != out {
                    let Expr::Symbol(new) = replacement else { return Err(UNWRITABLE) };
                    pending.push((temporary, new));
                    out = next;
                }
            }
            for (temporary, new) in pending {
                out = crate::text::rename(&out, &temporary, new);
            }
            Expr::Text(out)
        }
        other => other.clone(),
    })
}

/// Leddet tolket med malens navn.
struct Parsed {
    /// Argumentene til en kommando, eller det ene uttrykket.
    exprs: Vec<Expr>,
    command: bool,
}

fn parse_steps(tool: &CustomTool) -> Result<Vec<Parsed>, GeoError> {
    let ctx: ParseContext = parse_context(
        tool.inputs
            .iter()
            .map(|i| (i.name.as_str(), i.kind))
            .chain(tool.steps.iter().map(|s| (s.name.as_str(), s.kind))),
    );
    tool.steps
        .iter()
        .map(|step| {
            let parse = |text: &str| {
                let mut own = ctx.clone();
                crate::sheet::define_cells(&mut own, text);
                parse_stored(text, &own).map_err(|_| BROKEN)
            };
            if step.tool.is_empty() || step.tool == EXPRESSION {
                let expr = match parse(&step.definition)? {
                    Expr::Assign { params: None, value, .. } => *value,
                    other => other,
                };
                Ok(Parsed { exprs: vec![expr], command: false })
            } else {
                let exprs = step.args.iter().map(|a| parse(a)).collect::<Result<_, _>>()?;
                Ok(Parsed { exprs, command: true })
            }
        })
        .collect()
}

fn definition(
    state: &State,
    tag: &str,
    parsed: &Parsed,
    exprs: Vec<Expr>,
) -> Result<Definition, GeoError> {
    if parsed.command {
        command::decode(state, tag, &exprs)
    } else {
        exprs.into_iter().next().map(Definition::Expression).ok_or(BROKEN)
    }
}

impl Construction {
    /// Objektene utdataene bygger på, i avhengighetsrekkefølge: det som kan velges som inndata.
    pub fn tool_ancestors(&self, outputs: &[ObjectId]) -> Vec<ObjectId> {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<ObjectId> = outputs.to_vec();
        while let Some(id) = stack.pop() {
            for parent in self.get(id).map(|o| o.parents()).unwrap_or_default() {
                if seen.insert(*parent) {
                    stack.push(*parent);
                }
            }
        }
        for id in outputs {
            seen.remove(id);
        }
        self.topological_order().into_iter().filter(|id| seen.contains(id)).collect()
    }

    /// Forslaget til inndata: de frie objektene utdataene bygger på.
    pub fn tool_inputs(&self, outputs: &[ObjectId]) -> Vec<ObjectId> {
        let mut free: Vec<ObjectId> = self
            .tool_ancestors(outputs)
            .into_iter()
            .filter(|id| self.get(*id).is_some_and(|o| o.parents().is_empty()))
            .collect();
        // Rekkefølgen objektene ble laget i, er rekkefølgen brukeren venter å klikke.
        free.sort();
        free
    }

    /// Lag en mal av veien fra `inputs` til `outputs`. Navn, hjelpetekst og ikon settes av den
    /// som kaller.
    pub fn capture_tool(
        &self,
        inputs: &[ObjectId],
        outputs: &[ObjectId],
    ) -> Result<CustomTool, GeoError> {
        let fail = |m: &'static str| Err(GeoError::InvalidDefinition(m));
        let chosen: BTreeSet<ObjectId> = inputs.iter().copied().collect();
        let wanted: BTreeSet<ObjectId> = outputs.iter().copied().collect();
        if inputs.is_empty() || outputs.is_empty() {
            return fail("verktøyet må ha både inndata og utdata");
        }
        if chosen.len() != inputs.len() || inputs.len() > MAX_INPUTS || !chosen.is_disjoint(&wanted)
        {
            return fail("et objekt kan bare velges én gang, som inndata eller utdata");
        }
        for id in chosen.iter().chain(&wanted) {
            let object = self.state.get(*id)?;
            if in_space(object.kind) {
                return fail("egne verktøy virker bare på objekter i planet");
            }
        }
        // Alt mellom utdataene og inndataene.
        let mut needed = BTreeSet::new();
        let mut used = BTreeSet::new();
        for output in &wanted {
            let mut reaches = false;
            let mut seen = BTreeSet::new();
            let mut stack = vec![*output];
            while let Some(id) = stack.pop() {
                if chosen.contains(&id) {
                    used.insert(id);
                    reaches = true;
                    continue;
                }
                if !seen.insert(id) {
                    continue;
                }
                needed.insert(id);
                let object = self.state.get(id)?;
                if crate::sheet::cell_name(&object.name).is_some() {
                    return fail("regnearkceller må velges som inndata");
                }
                if object.parents().is_empty() && object.kind == ObjectKind::Point {
                    return Err(GeoError::ToolInput(object.name.clone()));
                }
                stack.extend(object.parents());
            }
            if !reaches {
                return fail("alle utdata må bygge på minst én av inndataene");
            }
        }
        if used.len() != chosen.len() {
            return fail("alle inndata må brukes av utdataene");
        }
        if needed.len() > MAX_STEPS {
            return fail("konstruksjonen er for stor for ett verktøy");
        }
        let input = |id: &ObjectId| {
            let o = self.state.get(*id)?;
            Ok(ToolInput { name: o.name.clone(), kind: o.kind })
        };
        let steps = self
            .topological_order()
            .into_iter()
            .filter(|id| needed.contains(id))
            .map(|id| {
                let object = self.state.get(id)?;
                let (tag, args) = command::encode(&self.state, &object.definition)?;
                let expression = tag == EXPRESSION || command::written_name(tag).is_none();
                Ok(ToolStep {
                    name: object.name.clone(),
                    kind: object.kind,
                    tool: if expression { String::new() } else { tag.to_owned() },
                    args: if expression { Vec::new() } else { args.iter().map(to_text).collect() },
                    definition: to_text(&self.state.definition_expr(id)?),
                    output: wanted.contains(&id),
                    style: ToolStyle::of(&object.style),
                })
            })
            .collect::<Result<Vec<_>, GeoError>>()?;
        let tool = CustomTool {
            name: String::new(),
            help: String::new(),
            icon: String::new(),
            inputs: inputs.iter().map(input).collect::<Result<_, GeoError>>()?,
            steps,
        };
        tool.validate()?;
        // Malen må gi det samme som originalen på sine egne inndata.
        let mut scratch = self.scratch();
        let made = scratch.apply_tool(&tool, inputs, None)?;
        let originals = tool.outputs().filter_map(|s| self.find(&s.name));
        let same = originals.zip(&made).all(|(old, new)| {
            // Punktene i et geometrisk sted avhenger av hvor lang tid samplingen får, og en tekst
            // viser til hjelpeobjektene med de nye navnene.
            self.get(old).is_some_and(|o| matches!(o.kind, ObjectKind::Locus | ObjectKind::Text))
                || format!("{:?}", self.value(old)) == format!("{:?}", scratch.value(*new))
        });
        if !same {
            return fail("verktøyet gir ikke det samme som konstruksjonen");
        }
        Ok(tool)
    }

    /// Bruk verktøyet på objektene `args`, i inndataenes rekkefølge. Gir utdataene; det første
    /// får navnet `name`. Alt blir ett angresteg.
    pub fn apply_tool(
        &mut self,
        tool: &CustomTool,
        args: &[ObjectId],
        name: Option<&str>,
    ) -> Result<Vec<ObjectId>, GeoError> {
        tool.validate()?;
        if args.len() != tool.inputs.len() {
            return Err(GeoError::InvalidDefinition("feil antall argumenter til verktøyet"));
        }
        let mut map = BTreeMap::new();
        for (i, (input, id)) in tool.inputs.iter().zip(args).enumerate() {
            let object = self.state.get(*id)?;
            if !tool.accepts(i, object.kind) {
                return Err(GeoError::WrongType { name: object.name.clone(), found: object.kind });
            }
            map.insert(input.name.clone(), Expr::symbol(object.name.clone()));
        }
        let steps = parse_steps(tool)?;
        // Fasiten: alle ledd som egne objekter, prøvd i en kladd.
        let mut scratch = self.scratch();
        let reference = scratch.replay(tool, &steps, map.clone(), name)?;
        let expected: Vec<String> =
            reference.iter().map(|id| format!("{:?}", scratch.value(*id))).collect();
        self.transaction(|c| {
            c.begin_group();
            let written = c.written(tool, &steps, map.clone(), name).ok().filter(|made| {
                made.iter().zip(&expected).all(|(id, e)| format!("{:?}", c.value(*id)) == *e)
            });
            match written {
                Some(made) => {
                    c.end_group();
                    Ok(made)
                }
                None => {
                    c.cancel_group();
                    c.replay(tool, &steps, map, name)
                }
            }
        })
    }

    /// Utdataene med mellomleddene skrevet inn i dem.
    fn written(
        &mut self,
        tool: &CustomTool,
        steps: &[Parsed],
        mut map: BTreeMap<String, Expr>,
        name: Option<&str>,
    ) -> Result<Vec<ObjectId>, GeoError> {
        let mut made = Vec::new();
        for (step, parsed) in tool.steps.iter().zip(steps) {
            let exprs = parsed
                .exprs
                .iter()
                .map(|e| substitute(e, &map, &[]))
                .collect::<Result<Vec<_>, _>>()?;
            if exprs.iter().map(nodes).sum::<usize>() > MAX_NODES {
                return Err(UNWRITABLE);
            }
            if step.output {
                let definition = definition(&self.state, &step.tool, parsed, exprs)?;
                let id = self.add_output(step, definition, name.filter(|_| made.is_empty()))?;
                let own = self.state.get(id)?.name.clone();
                map.insert(step.name.clone(), Expr::symbol(own));
                made.push(id);
            } else {
                let written = if parsed.command {
                    let command = command::written_name(&step.tool).ok_or(BROKEN)?;
                    Expr::call(command, exprs)
                } else {
                    match exprs.into_iter().next() {
                        // En funksjon eller tekst har ingen skrivemåte som argument.
                        Some(Expr::Assign { .. } | Expr::Text(_)) | None => return Err(UNWRITABLE),
                        Some(expr) => expr,
                    }
                };
                map.insert(step.name.clone(), written);
            }
        }
        Ok(made)
    }

    /// Alle leddene som egne objekter; mellomleddene er skjulte hjelpeobjekter.
    fn replay(
        &mut self,
        tool: &CustomTool,
        steps: &[Parsed],
        mut map: BTreeMap<String, Expr>,
        name: Option<&str>,
    ) -> Result<Vec<ObjectId>, GeoError> {
        self.transaction(|c| {
            let mut made = Vec::new();
            for (step, parsed) in tool.steps.iter().zip(steps) {
                let exprs = parsed
                    .exprs
                    .iter()
                    .map(|e| substitute(e, &map, &[]))
                    .collect::<Result<Vec<_>, _>>()?;
                let definition = definition(&c.state, &step.tool, parsed, exprs)?;
                let id = if step.output {
                    let id = c.add_output(step, definition, name.filter(|_| made.is_empty()))?;
                    made.push(id);
                    id
                } else {
                    let id = c.insert(None, definition)?;
                    c.edit(|state| {
                        let object = state.get_mut(id)?;
                        step.style.apply(&mut object.style);
                        object.style.visible = false;
                        object.auxiliary = true;
                        Ok(())
                    })?;
                    id
                };
                let own = c.state.get(id)?.name.clone();
                map.insert(step.name.clone(), Expr::symbol(own));
            }
            Ok(made)
        })
    }

    fn add_output(
        &mut self,
        step: &ToolStep,
        definition: Definition,
        name: Option<&str>,
    ) -> Result<ObjectId, GeoError> {
        let id = self.insert(name.map(str::to_owned), definition)?;
        self.edit(|state| {
            let object = state.get_mut(id)?;
            step.style.apply(&mut object.style);
            Ok(())
        })?;
        Ok(id)
    }
}

// ---- Klikk ------------------------------------------------------------------------------------

/// Et verktøy brukeren har laget, i bruk: inndataene velges i rekkefølge, og nye punkter lages
/// først når alle er valgt.
#[derive(Debug, Clone)]
pub struct CustomToolSession {
    tool: CustomTool,
    picks: Vec<Pick>,
    view: (f64, f64),
}

impl CustomToolSession {
    pub fn new(tool: CustomTool) -> Self {
        CustomToolSession { tool, picks: Vec::new(), view: (-50.0, 50.0) }
    }

    pub fn tool(&self) -> &CustomTool {
        &self.tool
    }

    pub fn pick_count(&self) -> usize {
        self.picks.len()
    }

    pub fn set_view(&mut self, from: f64, to: f64) {
        if from.is_finite() && to.is_finite() && from < to {
            self.view = (from, to);
        }
    }

    /// Eksisterende objekter som er valgt så langt.
    pub fn selected(&self) -> Vec<ObjectId> {
        self.picks
            .iter()
            .filter_map(|p| match p.choice {
                Choice::Existing(id) => Some(id),
                Choice::New(_) => None,
            })
            .collect()
    }

    fn slot(&mut self, c: &Construction) -> Option<Slot> {
        let alive = |p: &Pick| match &p.choice {
            Choice::Existing(id) => c.get(*id).is_some(),
            Choice::New(def) => def.object_parents().iter().all(|id| c.get(*id).is_some()),
        };
        if !self.picks.iter().all(alive) {
            self.picks.clear();
        }
        let input = self.tool.inputs.get(self.picks.len())?;
        Some(match input.kind {
            ObjectKind::Point => Slot::Point,
            kind => Slot::Object(acceptor(kind)),
        })
    }

    /// Et klikk der kalleren har bestemt målet.
    pub fn click(&mut self, c: &mut Construction, click: Click) -> Result<ToolOutcome, GeoError> {
        let Some(slot) = self.slot(c) else { return Ok(ToolOutcome::Ignored) };
        match resolve_click(c, slot, click) {
            Some(pick) => self.accept(c, pick, 1e-9),
            None => Ok(ToolOutcome::Ignored),
        }
    }

    /// Et klikk i verdenskoordinater; `tolerance` er treffradien.
    pub fn click_world(
        &mut self,
        c: &mut Construction,
        position: Point2,
        tolerance: f64,
    ) -> Result<ToolOutcome, GeoError> {
        let Some(slot) = self.slot(c) else { return Ok(ToolOutcome::Ignored) };
        match resolve_world(c, slot, position, tolerance, self.view) {
            Some(pick) => self.accept(c, pick, tolerance),
            None => Ok(ToolOutcome::Ignored),
        }
    }

    fn accept(
        &mut self,
        c: &mut Construction,
        pick: Pick,
        tolerance: f64,
    ) -> Result<ToolOutcome, GeoError> {
        let repeated = self.picks.iter().any(|p| match (&p.choice, &pick.choice) {
            (Choice::Existing(a), Choice::Existing(b)) => a == b,
            (Choice::New(_), Choice::New(_)) => p.position.distance(pick.position) <= tolerance,
            _ => false,
        });
        if repeated {
            return Ok(ToolOutcome::Ignored);
        }
        self.picks.push(pick);
        if self.picks.len() < self.tool.inputs.len() {
            return Ok(ToolOutcome::Pending);
        }
        let result = c.transaction(|c| {
            let mut created = Vec::new();
            let mut args = Vec::new();
            for pick in &self.picks {
                args.push(match &pick.choice {
                    Choice::Existing(id) => *id,
                    Choice::New(def) => {
                        let id = c.add(def.clone())?;
                        created.push(id);
                        id
                    }
                });
            }
            created.extend(c.apply_tool(&self.tool, &args, None)?);
            Ok(created)
        });
        self.picks.clear();
        result.map(ToolOutcome::Created)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn construction(lines: &[&str]) -> Construction {
        let mut c = Construction::new();
        for line in lines {
            let expr = c.parse(line).unwrap_or_else(|e| panic!("{line}: {e:?}"));
            c.input(expr).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        c
    }

    fn id(c: &Construction, name: &str) -> ObjectId {
        c.find(name).unwrap_or_else(|| panic!("mangler {name}"))
    }

    fn text(c: &Construction, id: ObjectId) -> String {
        to_text(&c.definition_expr(id).unwrap())
    }

    fn reload(c: &Construction) -> Construction {
        Construction::import(&c.export().unwrap(), Vec::new()).unwrap()
    }

    /// Midtnormalen laget som med passer: to sirkler og linjen gjennom skjæringspunktene.
    const BISECTOR: [&str; 7] = [
        "A = (0, 0)",
        "B = (4, 0)",
        "c = Sirkel(A, B)",
        "d = Sirkel(B, A)",
        "P = Skjæring(c, d, 1)",
        "Q = Skjæring(c, d, 2)",
        "g = Linje(P, Q)",
    ];

    fn bisector() -> (Construction, CustomTool) {
        let c = construction(&BISECTOR);
        let g = id(&c, "g");
        let inputs = c.tool_inputs(&[g]);
        assert_eq!(inputs, [id(&c, "A"), id(&c, "B")]);
        let mut tool = c.capture_tool(&inputs, &[g]).unwrap();
        tool.name = "Passer".to_owned();
        (c, tool)
    }

    fn line_x(c: &Construction, id: ObjectId) -> f64 {
        match c.value(id) {
            Some(crate::GeoValue::Line(l)) => {
                assert!(l.b.abs() < 1e-9, "linjen er ikke loddrett: {l:?}");
                -l.c / l.a
            }
            other => panic!("ikke en linje: {other:?}"),
        }
    }

    #[test]
    fn outputs_are_written_without_helpers_and_follow_the_inputs() {
        let (mut c, tool) = bisector();
        assert_eq!(tool.steps.len(), 5);
        for line in ["C = (10, 1)", "D = (16, 1)"] {
            let e = c.parse(line).unwrap();
            c.input(e).unwrap();
        }
        let before = c.len();
        let (cc, d) = (id(&c, "C"), id(&c, "D"));
        let made = c.apply_tool(&tool, &[cc, d], Some("m")).unwrap();
        assert_eq!(c.len(), before + 1, "ingen hjelpeobjekter: {}", text(&c, made[0]));
        assert!((line_x(&c, made[0]) - 13.0).abs() < 1e-9);
        c.drag_point(d, 20.0, 1.0).unwrap();
        assert!((line_x(&c, made[0]) - 15.0).abs() < 1e-9);
        let again = reload(&c);
        assert!((line_x(&again, id(&again, "m")) - 15.0).abs() < 1e-9);
        assert!(c.undo() && c.undo());
        assert!(c.find("m").is_none());
        assert_eq!(c.len(), before);
    }

    #[test]
    fn inputs_may_be_swapped_among_the_template_names() {
        // Nye punkter med malens egne navn i omvendt rekkefølge.
        let c = construction(&[
            "A = (0, 0)",
            "B = (4, 0)",
            "M = Midtpunkt(A, B)",
            "N = Midtpunkt(A, M)",
        ]);
        let n = id(&c, "N");
        let tool = c.capture_tool(&c.tool_inputs(&[n]), &[n]).unwrap();
        let mut other = construction(&["A = (8, 0)", "B = (0, 0)"]);
        let (a, b) = (id(&other, "A"), id(&other, "B"));
        let made = other.apply_tool(&tool, &[b, a], None).unwrap();
        // Første inndata er B = (0, 0): kvartveien mot A.
        assert_eq!(other.value(made[0]).unwrap().as_point(), Some(Point2::new(2.0, 0.0)));
    }

    #[test]
    fn several_outputs_expressions_and_constants() {
        let c = construction(&[
            "A = (0, 0)",
            "B = (4, 0)",
            "k = 2",
            "r = Avstand(A, B) / k",
            "c = Sirkel(A, r)",
            "M = Midtpunkt(A, B)",
            "s = Linjestykke(M, B)",
        ]);
        let outputs = [id(&c, "c"), id(&c, "s")];
        let inputs = [id(&c, "A"), id(&c, "B")];
        let tool = c.capture_tool(&inputs, &outputs).unwrap();
        let mut other = construction(&["P = (1, 1)", "Q = (1, 7)"]);
        let args = [id(&other, "P"), id(&other, "Q")];
        let made = other.apply_tool(&tool, &args, None).unwrap();
        assert_eq!(made.len(), 2);
        match other.value(made[0]) {
            Some(crate::GeoValue::Circle { radius, .. }) => assert!((radius - 3.0).abs() < 1e-9),
            value => panic!("{value:?}"),
        }
        let again = reload(&other);
        assert_eq!(again.len(), other.len());
    }

    #[test]
    fn a_construction_that_cannot_be_written_uses_hidden_helpers() {
        let c =
            construction(&["A = (0, 0)", "B = (4, 0)", "M = Midtpunkt(A, B)", "f(x) = x + x(M)"]);
        let f = id(&c, "f");
        let tool = c.capture_tool(&c.tool_inputs(&[f]), &[f]).unwrap();
        let mut other = construction(&["P = (2, 0)", "Q = (6, 0)"]);
        let args = [id(&other, "P"), id(&other, "Q")];
        let made = other.apply_tool(&tool, &args, None).unwrap();
        assert_eq!(other.eval_function(made[0], &[1.0]), Some(5.0));
        let helpers: Vec<_> = other.objects().filter(|o| o.auxiliary).collect();
        assert_eq!(helpers.len(), 1);
        assert!(!helpers[0].style.visible);
        assert_eq!(reload(&other).len(), other.len());
        assert!(other.undo());
        assert_eq!(other.len(), 2);
    }

    #[test]
    fn inputs_must_cut_the_construction() {
        let (c, _) = bisector();
        let g = id(&c, "g");
        assert!(
            matches!(c.capture_tool(&[id(&c, "A")], &[g]), Err(GeoError::ToolInput(n)) if n == "B")
        );
        // Skjæringspunktene alene bestemmer linjen.
        let cut = [id(&c, "P"), id(&c, "Q")];
        let tool = c.capture_tool(&cut, &[g]).unwrap();
        assert_eq!(tool.steps.len(), 1);
        assert!(c.capture_tool(&[id(&c, "A"), id(&c, "B")], &[id(&c, "A")]).is_err());
        assert!(c.capture_tool(&[], &[g]).is_err());
        let ancestors = c.tool_ancestors(&[g]);
        assert_eq!(ancestors.len(), 6);
    }

    #[test]
    fn clicking_creates_points_and_outputs_in_one_step() {
        let (mut c, tool) = bisector();
        let before = c.len();
        let mut session = CustomToolSession::new(tool.clone());
        let first = session.click_world(&mut c, Point2::new(10.0, 10.0), 0.1).unwrap();
        assert_eq!(first, ToolOutcome::Pending);
        let second = session.click_world(&mut c, Point2::new(14.0, 10.0), 0.1).unwrap();
        let ToolOutcome::Created(made) = second else { panic!("{second:?}") };
        assert_eq!(made.len(), 3);
        assert!(c.undo());
        assert_eq!(c.len(), before);
        // Samme punkt to ganger regnes ikke.
        let p = id(&c, "A");
        assert_eq!(session.click(&mut c, Click::on(p, 0.0, 0.0)).unwrap(), ToolOutcome::Pending);
        assert_eq!(session.click(&mut c, Click::on(p, 0.0, 0.0)).unwrap(), ToolOutcome::Ignored);
    }

    #[test]
    fn loci_polygons_and_texts_can_be_outputs() {
        let c = construction(&[
            "O = (0, 0)",
            "A = (2, 0)",
            "k = Sirkel(O, A)",
            "P = PunktPå(k, 1)",
            "M = Midtpunkt(P, A)",
            "s = GeometriskSted(M, P)",
            "p = RegulærMangekant(O, A, 5)",
            "N = Midtpunkt(O, A)",
            r#"t = "Midt: %N""#,
        ]);
        let outputs = [id(&c, "s"), id(&c, "p"), id(&c, "t")];
        let inputs = [id(&c, "O"), id(&c, "A")];
        let tool = c.capture_tool(&inputs, &outputs).unwrap();
        let mut other = construction(&["B = (1, 1)", "C = (5, 1)"]);
        let args = [id(&other, "B"), id(&other, "C")];
        let made = other.apply_tool(&tool, &args, None).unwrap();
        let kinds: Vec<_> = made.iter().map(|m| other.get(*m).unwrap().kind).collect();
        assert_eq!(kinds, [ObjectKind::Locus, ObjectKind::Polygon, ObjectKind::Text]);
        let again = reload(&other);
        assert_eq!(again.len(), other.len());
    }

    #[test]
    fn templates_survive_json() {
        let (_, tool) = bisector();
        assert!(tool.validate().is_ok());
        assert!(CustomTool { inputs: Vec::new(), ..tool.clone() }.validate().is_err());
    }
}
