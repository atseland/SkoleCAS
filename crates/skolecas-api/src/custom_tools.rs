//! Egendefinerte verktøy: verktøyene i dokumentet og i appens bibliotek, bruk med klikk og som
//! kommando i inntastingen, og verktøyfiler. Selve malen ligger i [`skolecas_geo::CustomTool`].
//!
//! Dokumentets verktøy går foran bibliotekets. Under eksamen er biblioteket skjult og ingen
//! verktøyfiler kan åpnes, siden begge kan bære med seg notater og ferdige konstruksjoner.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skolecas_doc::{Document, MAX_TOOL_BYTES, TOOL_EXTENSION};
use skolecas_geo::{Click, CustomTool, CustomToolSession, ObjectId, Point2, ToolOutcome};

use crate::appdata::AppData;
use crate::errors::{error, geo_error};
use crate::rpc::{FileChooser, lock};
use crate::{ErrorDto, Host, InputResult, ObjectKind, Session, ToolClick, ToolResult, Viewport};

/// Verktøynavn i klikk: `custom:Navn`.
pub(crate) const PREFIX: &str = "custom:";
const COMMANDS: &str = "customtool_";
const LIBRARY_FILE: &str = "tools.json";
const MAX_TOOLS: usize = 100;
const MAX_NAME: usize = 40;
const HIT_PX: f64 = 10.0;
const HIDDEN: &str = "verktøybiblioteket er ikke tilgjengelig i eksamensmodus";

/// Hvor et verktøy er lagret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Document,
    Library,
}

/// En samling verktøy slik den lagres. Verktøy som ikke kan leses, beholdes urørt.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Shelf {
    pub(crate) tools: Vec<CustomTool>,
    unread: Vec<Value>,
}

impl Shelf {
    fn read(value: Option<&Value>) -> Shelf {
        let mut shelf = Shelf::default();
        for raw in value.and_then(Value::as_array).into_iter().flatten() {
            match serde_json::from_value::<CustomTool>(raw.clone()) {
                Ok(tool) if tool.validate().is_ok() && shelf.tools.len() < MAX_TOOLS => {
                    shelf.tools.push(tool);
                }
                _ => shelf.unread.push(raw.clone()),
            }
        }
        shelf
    }

    fn write(&self) -> Result<Option<Value>, String> {
        let mut out = encoded(&self.tools)?;
        out.extend(self.unread.iter().cloned());
        Ok((!out.is_empty()).then_some(Value::Array(out)))
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.tools.iter().position(|t| t.name == name)
    }

    /// Navnene skilles ikke på store og små bokstaver.
    fn taken(&self, name: &str) -> bool {
        let folded = name.to_lowercase();
        self.tools.iter().any(|t| t.name.to_lowercase() == folded)
    }

    /// Legg inn, eller erstatt verktøyet med samme navn.
    fn put(&mut self, tool: CustomTool) -> Result<(), String> {
        match self.position(&tool.name) {
            Some(at) => self.tools[at] = tool,
            None if self.tools.len() >= MAX_TOOLS => {
                return Err(format!("det kan lagres høyst {MAX_TOOLS} verktøy"));
            }
            None => self.tools.push(tool),
        }
        Ok(())
    }
}

fn encoded(tools: &[CustomTool]) -> Result<Vec<Value>, String> {
    tools.iter().map(|t| serde_json::to_value(t).map_err(|e| e.to_string())).collect()
}

/// Verktøyene en økt kjenner.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tools {
    pub(crate) document: Shelf,
    /// Appens bibliotek; tomt under eksamen.
    pub(crate) library: Arc<Vec<CustomTool>>,
    /// Verktøyet som er i bruk med pekeren.
    pub(crate) session: Option<CustomToolSession>,
}

impl Tools {
    /// Verktøyene som kan brukes: dokumentets, og bibliotekets som ikke skjules av dem.
    pub(crate) fn visible(&self) -> impl Iterator<Item = &CustomTool> {
        let own = &self.document.tools;
        own.iter().chain(self.library.iter().filter(|t| own.iter().all(|o| o.name != t.name)))
    }

    pub(crate) fn find(&self, name: &str) -> Option<&CustomTool> {
        self.visible().find(|t| t.name == name)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputInfo {
    pub name: String,
    pub kind: ObjectKind,
}

/// Et verktøy slik grensesnittet viser det.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: String,
    pub help: String,
    pub icon: String,
    pub inputs: Vec<InputInfo>,
    pub outputs: Vec<InputInfo>,
    /// `Navn(A, B)`.
    pub signature: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolShelves {
    pub document: Vec<ToolInfo>,
    pub library: Vec<ToolInfo>,
    /// Biblioteket er skjult fordi eksamensmodus er aktiv.
    pub library_hidden: bool,
}

pub(crate) fn kind_dto(kind: skolecas_geo::ObjectKind) -> ObjectKind {
    use skolecas_geo::ObjectKind as K;
    match kind {
        K::Point => ObjectKind::Point,
        K::Line => ObjectKind::Line,
        K::Segment => ObjectKind::Segment,
        K::Ray => ObjectKind::Ray,
        K::Circle => ObjectKind::Circle,
        K::Polygon => ObjectKind::Polygon,
        K::Vector => ObjectKind::Vector,
        K::Number => ObjectKind::Number,
        K::Angle => ObjectKind::Angle,
        K::Function => ObjectKind::Function,
        K::Equation => ObjectKind::Equation,
        K::Inequality => ObjectKind::Inequality,
        K::Curve => ObjectKind::Curve,
        K::List => ObjectKind::List,
        K::Text => ObjectKind::Text,
        K::Point3 => ObjectKind::Point3,
        K::Vector3 => ObjectKind::Vector3,
        K::Line3 => ObjectKind::Line3,
        K::Segment3 => ObjectKind::Segment3,
        K::Plane => ObjectKind::Plane,
        K::Sphere => ObjectKind::Sphere,
        K::Circle3 => ObjectKind::Circle3,
        K::Polygon3 => ObjectKind::Polygon3,
        K::Solid => ObjectKind::Solid,
        K::Surface => ObjectKind::Surface,
        K::Curve3 => ObjectKind::Curve3,
        K::Conic => ObjectKind::Conic,
        K::Locus => ObjectKind::Locus,
        K::Arc => ObjectKind::Arc,
        K::Sector => ObjectKind::Sector,
        K::Matrix => ObjectKind::Matrix,
    }
}

fn info(tool: &CustomTool) -> ToolInfo {
    let names: Vec<&str> = tool.inputs.iter().map(|i| i.name.as_str()).collect();
    ToolInfo {
        name: tool.name.clone(),
        help: tool.help.clone(),
        icon: tool.icon.clone(),
        inputs: tool
            .inputs
            .iter()
            .map(|i| InputInfo { name: i.name.clone(), kind: kind_dto(i.kind) })
            .collect(),
        outputs: tool
            .outputs()
            .map(|o| InputInfo { name: o.name.clone(), kind: kind_dto(o.kind) })
            .collect(),
        signature: format!("{}({})", tool.name, names.join(", ")),
    }
}

/// Et objekt brukeren kan velge som inndata.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: u64,
    pub name: String,
    pub kind: ObjectKind,
    /// Objektet bygger ikke på noe annet.
    pub free: bool,
    pub proposed: bool,
}

/// Kan teksten være navnet på et verktøy, og dermed en kommando?
fn check_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    let shaped = (2..=MAX_NAME).contains(&name.chars().count())
        && name.starts_with(char::is_alphabetic)
        && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    if !shaped {
        return Err(
            "navnet må ha 2–40 tegn, begynne med en bokstav og bare ha bokstaver, tall og _"
                .to_owned(),
        );
    }
    const WORDS: [&str; 10] =
        ["og", "eller", "ikke", "and", "or", "not", "pi", "inf", "uendelig", "ans"];
    let folded = name.to_lowercase();
    let builtin = WORDS.contains(&folded.as_str())
        || crate::commands_help::is_registered(&folded)
        || skolecas_geo::engine_command_names().any(|n| n.to_lowercase() == folded);
    if builtin {
        return Err(format!("«{name}» er allerede en kommando i SkoleCAS"));
    }
    Ok(name.to_owned())
}

fn trimmed(text: &str, max: usize) -> String {
    text.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect()
}

/// Delene av `Navn(a, b)`, med navnet foran `=` hvis det står der.
struct Call<'a> {
    given: Option<&'a str>,
    head: &'a str,
    args: Vec<&'a str>,
}

fn identifier(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

/// Teksten lest som ett kall på øverste nivå.
fn read_call(text: &str) -> Option<Call<'_>> {
    let text = text.trim();
    let open = text.find('(')?;
    let before = text[..open].trim_end();
    let (given, head) = match before.rsplit_once('=') {
        Some((given, head)) => {
            let given = given.trim_end().trim_end_matches(':').trim();
            if given.is_empty() || !given.chars().all(identifier) {
                return None;
            }
            (Some(given), head.trim())
        }
        None => (None, before),
    };
    if head.is_empty() || !head.chars().all(identifier) {
        return None;
    }
    let inner = text[open + 1..].strip_suffix(')')?;
    let mut args = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, c) in inner.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            ',' if depth == 0 => {
                args.push(inner[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim());
    (depth == 0).then_some(Call { given, head, args })
}

/// Står `name(` et sted i teksten, utenfor anførselstegn?
fn calls(text: &str, name: &str) -> bool {
    let unquoted: String = text.split('"').step_by(2).collect::<Vec<_>>().join("\u{1}");
    unquoted.match_indices(name).any(|(at, _)| {
        !unquoted[..at].chars().next_back().is_some_and(identifier)
            && unquoted[at + name.len()..].trim_start().starts_with('(')
    })
}

fn invalid(message: String, text: &str) -> InputResult {
    InputResult::Error {
        code: "invalid".to_owned(),
        name: None,
        message,
        start: 0,
        end: text.encode_utf16().count(),
    }
}

fn failed(e: ErrorDto, text: &str) -> InputResult {
    InputResult::Error {
        code: e.code,
        name: e.name,
        message: e.message,
        start: 0,
        end: text.encode_utf16().count(),
    }
}

impl Session {
    /// Inntasting som bruker et eget verktøy. `None` når teksten ikke gjør det.
    pub(crate) fn eval_custom(&mut self, text: &str) -> Option<InputResult> {
        // Et objekt med samme navn går foran: da er `Navn(…)` et vanlig uttrykk.
        let known = |name: &&CustomTool| self.construction.find(&name.name).is_none();
        let used: Vec<&CustomTool> =
            self.tools.visible().filter(known).filter(|t| calls(text, &t.name)).collect();
        if used.is_empty() {
            return None;
        }
        let call = read_call(text).filter(|c| used.iter().any(|t| t.name == c.head));
        let Some(call) = call else {
            let name = &used[0].name;
            return Some(invalid(
                format!(
                    "Verktøyet «{name}» må stå alene, f.eks. «M = {}».",
                    info(used[0]).signature
                ),
                text,
            ));
        };
        let tool = used.iter().find(|t| t.name == call.head).map(|t| (*t).clone())?;
        if call.args.len() != tool.inputs.len() {
            return Some(invalid(format!("Skriv {}.", info(&tool).signature), text));
        }
        let mut args = Vec::with_capacity(call.args.len());
        for arg in &call.args {
            match self.construction.find(arg) {
                Some(id) => args.push(id),
                None => {
                    return Some(invalid(
                        format!("Argumentene til «{}» må være navn på objekter.", tool.name),
                        text,
                    ));
                }
            }
        }
        self.protocol_step = None;
        let made = self.construction.apply_tool(&tool, &args, call.given);
        Some(match made {
            Ok(ids) => match ids.first().and_then(|id| self.object(id.0)) {
                Some(object) => InputResult::Ok { object: Box::new(object) },
                None => failed(error("notFound", None), text),
            },
            Err(e) => failed(geo_error(&e, call.given), text),
        })
    }

    /// En redigert rad kan ikke bli til et verktøykall.
    pub(crate) fn reject_custom(&self, text: &str) -> Option<InputResult> {
        let tool = self
            .tools
            .visible()
            .find(|t| self.construction.find(&t.name).is_none() && calls(text, &t.name))?;
        Some(invalid(
            format!(
                "Verktøyet «{}» lager nye objekter og kan bare skrives i inntastingen.",
                tool.name
            ),
            text,
        ))
    }

    fn custom_session(&mut self, tool: &str) -> Option<CustomToolSession> {
        let found = tool.strip_prefix(PREFIX).and_then(|name| self.tools.find(name))?.clone();
        let session = match self.tools.session.take() {
            Some(session) if *session.tool() == found => session,
            _ => CustomToolSession::new(found),
        };
        Some(session)
    }

    fn custom_outcome(
        &mut self,
        session: CustomToolSession,
        outcome: Result<ToolOutcome, skolecas_geo::GeoError>,
    ) -> ToolResult {
        let selected = session.selected().iter().map(|id| id.0).collect();
        let picks = session.pick_count();
        self.tools.session = Some(session);
        self.tool = None;
        let mut result = self.tool_result(outcome);
        result.selected = selected;
        result.picks = picks;
        result
    }

    /// Et klikk med et eget verktøy valgt.
    pub(crate) fn custom_click(&mut self, click: &ToolClick) -> ToolResult {
        let valid = click.x.is_finite() && click.y.is_finite() && click.units_per_px > 0.0;
        let Some(mut session) = self.custom_session(&click.tool).filter(|_| valid) else {
            self.tool = None;
            return self.tool_result(Ok(ToolOutcome::Ignored));
        };
        if let Some([from, to]) = click.x_range {
            session.set_view(from, to);
        }
        let outcome = session.click_world(
            &mut self.construction,
            Point2::new(click.x, click.y),
            HIT_PX * click.units_per_px,
        );
        self.custom_outcome(session, outcome)
    }

    /// Et objekt valgt fra objektlisten, gitt til et eget verktøy.
    pub(crate) fn custom_pick(
        &mut self,
        tool: &str,
        id: ObjectId,
        at: Point2,
        vp: &Viewport,
    ) -> ToolResult {
        let Some(mut session) = self.custom_session(tool) else {
            self.tool = None;
            return self.tool_result(Ok(ToolOutcome::Ignored));
        };
        session.set_view(vp.xmin, vp.xmax);
        let outcome = session.click(&mut self.construction, Click::on(id, at.x, at.y));
        self.custom_outcome(session, outcome)
    }

    /// Avbryt det egne verktøyet. `true` hvis noe var valgt.
    pub(crate) fn custom_cancel(&mut self) -> bool {
        self.tools.session.take().is_some_and(|s| s.pick_count() > 0)
    }

    pub(crate) fn read_custom_tools(&mut self, document: &Document) {
        self.tools.document = Shelf::read(document.custom_tools.as_ref());
        self.tools.session = None;
    }

    pub(crate) fn write_custom_tools(&self, document: &mut Document) -> Result<(), String> {
        document.custom_tools = self.tools.document.write()?;
        Ok(())
    }

    fn change_document_tools(
        &mut self,
        f: impl FnOnce(&mut Shelf) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut next = self.tools.document.clone();
        f(&mut next)?;
        if next != self.tools.document {
            self.tools.document = next;
            self.tools.session = None;
            self.frame_revision += 1;
        }
        Ok(())
    }
}

/// Appens bibliotek i datamappen.
pub(crate) fn load_library(dir: &Path, files: &mut AppData) -> Shelf {
    // En liste; verktøy i den som ikke kan leses, beholdes urørt av [`Shelf`].
    let found: Option<Vec<Value>> = files.read(dir, LIBRARY_FILE);
    Shelf::read(found.map(Value::Array).as_ref())
}

impl Host {
    /// Gi økten bibliotekets verktøy; under eksamen får den ingen.
    pub(crate) fn sync_library(&mut self) {
        let tools = if self.exam_active() { Vec::new() } else { self.library.tools.clone() };
        self.session.tools.library = Arc::new(tools);
        self.session.tools.session = None;
    }

    pub fn custom_tools(&self) -> ToolShelves {
        let hidden = self.exam_active();
        ToolShelves {
            document: self.session.tools.document.tools.iter().map(info).collect(),
            library: self.session.tools.library.iter().map(info).collect(),
            library_hidden: hidden,
        }
    }

    fn shelf(&self, scope: Scope) -> Result<&Shelf, String> {
        match scope {
            Scope::Document => Ok(&self.session.tools.document),
            Scope::Library if self.exam_active() => Err(HIDDEN.to_owned()),
            Scope::Library => Ok(&self.library),
        }
    }

    fn change(
        &mut self,
        scope: Scope,
        f: impl FnOnce(&mut Shelf) -> Result<(), String>,
    ) -> Result<(), String> {
        match scope {
            Scope::Document => self.session.change_document_tools(f),
            Scope::Library => {
                if self.exam_active() {
                    return Err(HIDDEN.to_owned());
                }
                let mut next = self.library.clone();
                f(&mut next)?;
                if let Some(dir) = &self.dir {
                    let value = next.write()?.unwrap_or_else(|| json!([]));
                    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
                    self.files.store(dir, LIBRARY_FILE, &bytes)?;
                }
                self.library = next;
                self.sync_library();
                Ok(())
            }
        }
    }

    /// Navnet må kunne skrives som kommando og ikke tilhøre et objekt.
    fn free_name(
        &self,
        scope: Scope,
        name: &str,
        replacing: Option<&str>,
    ) -> Result<String, String> {
        let name = check_name(name)?;
        if replacing != Some(name.as_str()) {
            let same_but_case = replacing.is_some_and(|r| r.to_lowercase() == name.to_lowercase());
            if !same_but_case && self.shelf(scope)?.taken(&name) {
                return Err(format!("det finnes allerede et verktøy som heter «{name}»"));
            }
            if self.session.construction().find(&name).is_some() {
                return Err(format!("«{name}» er navnet på et objekt i dokumentet"));
            }
        }
        Ok(name)
    }

    fn tool(&self, scope: Scope, name: &str) -> Result<CustomTool, String> {
        let shelf = self.shelf(scope)?;
        shelf
            .position(name)
            .map(|at| shelf.tools[at].clone())
            .ok_or_else(|| format!("fant ikke verktøyet «{name}»"))
    }

    fn create(&mut self, a: Create) -> Result<(), String> {
        let name = self.free_name(Scope::Document, &a.name, None)?;
        if a.library {
            self.free_name(Scope::Library, &name, None)?;
        }
        let ids = |v: &[u64]| v.iter().map(|id| ObjectId(*id)).collect::<Vec<_>>();
        let mut tool = self
            .session
            .construction()
            .capture_tool(&ids(&a.inputs), &ids(&a.outputs))
            .map_err(|e| geo_error(&e, None).message)?;
        tool.name = name;
        tool.help = trimmed(&a.help, 500);
        tool.icon = trimmed(&a.icon, 64);
        if a.library {
            self.change(Scope::Library, |s| s.put(tool.clone()))?;
        }
        self.change(Scope::Document, |s| s.put(tool))
    }

    fn update(&mut self, a: Update) -> Result<(), String> {
        let mut tool = self.tool(a.scope, &a.name)?;
        if let Some(new) = &a.new_name {
            tool.name = self.free_name(a.scope, new, Some(&a.name))?;
        }
        if let Some(help) = &a.help {
            tool.help = trimmed(help, 500);
        }
        if let Some(icon) = &a.icon {
            tool.icon = trimmed(icon, 64);
        }
        self.change(a.scope, |s| {
            let at = s.position(&a.name).ok_or("fant ikke verktøyet")?;
            s.tools[at] = tool;
            Ok(())
        })
    }

    fn reorder(&mut self, a: Move) -> Result<(), String> {
        self.change(a.scope, |s| {
            let at = s.position(&a.name).ok_or("fant ikke verktøyet")?;
            let to = at.saturating_add_signed(a.delta.signum() as isize).min(s.tools.len() - 1);
            s.tools.swap(at, to);
            Ok(())
        })
    }

    /// Kopier et verktøy til den andre samlingen; et med samme navn der erstattes.
    fn copy(&mut self, a: Named) -> Result<(), String> {
        let tool = self.tool(a.scope, &a.name)?;
        let target = match a.scope {
            Scope::Document => Scope::Library,
            Scope::Library => Scope::Document,
        };
        self.change(target, |s| s.put(tool))
    }

    /// Innholdet i en verktøyfil med verktøyene `names`.
    fn tool_file(&self, scope: Scope, names: &[String]) -> Result<Vec<u8>, String> {
        let tools = names.iter().map(|n| self.tool(scope, n)).collect::<Result<Vec<_>, _>>()?;
        if tools.is_empty() {
            return Err("velg minst ett verktøy".to_owned());
        }
        skolecas_doc::tools_to_bytes(&encoded(&tools)?).map_err(|e| e.to_string())
    }

    /// Legg inn verktøyene i en fil. Navn som er opptatt, får et nummer.
    fn import_tools(&mut self, scope: Scope, bytes: &[u8]) -> Result<Imported, String> {
        if self.exam_active() {
            return Err(crate::exam_policy::NO_OPENING.to_owned());
        }
        let found = skolecas_doc::tools_from_bytes(bytes).map_err(|e| e.to_string())?;
        let mut next = self.shelf(scope)?.clone();
        let mut out = Imported::default();
        for raw in found {
            let tool = serde_json::from_value::<CustomTool>(raw)
                .ok()
                .filter(|t| t.validate().is_ok() && check_name(&t.name).is_ok());
            let Some(mut tool) = tool else {
                out.skipped += 1;
                continue;
            };
            tool.help = trimmed(&tool.help, 500);
            // Samme verktøy om igjen legges ikke inn to ganger.
            if next.tools.contains(&tool) {
                continue;
            }
            let base: String = tool.name.chars().take(MAX_NAME - 4).collect();
            let mut number = 1;
            while next.taken(&tool.name) || self.session.construction().find(&tool.name).is_some() {
                number += 1;
                tool.name = format!("{base}_{number}");
            }
            if next.tools.len() >= MAX_TOOLS {
                out.skipped += 1;
                continue;
            }
            out.added.push(tool.name.clone());
            next.tools.push(tool);
        }
        self.change(scope, |s| {
            *s = next;
            Ok(())
        })?;
        Ok(out)
    }
}

#[derive(Debug, Default)]
struct Imported {
    added: Vec<String>,
    skipped: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Outputs {
    outputs: Vec<u64>,
}

#[derive(Deserialize)]
struct Create {
    name: String,
    #[serde(default)]
    help: String,
    #[serde(default)]
    icon: String,
    inputs: Vec<u64>,
    outputs: Vec<u64>,
    /// Lagre også i appens bibliotek.
    #[serde(default)]
    library: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Update {
    scope: Scope,
    name: String,
    new_name: Option<String>,
    help: Option<String>,
    icon: Option<String>,
}

#[derive(Deserialize)]
struct Move {
    scope: Scope,
    name: String,
    delta: i64,
}

#[derive(Deserialize)]
struct Named {
    scope: Scope,
    name: String,
}

#[derive(Deserialize)]
struct Export {
    scope: Scope,
    names: Vec<String>,
}

#[derive(Deserialize)]
struct Import {
    scope: Scope,
}

fn arguments<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("ugyldige argumenter: {e}"))
}

fn reply(value: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

pub(crate) fn handles(command: &str) -> bool {
    command.starts_with(COMMANDS)
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, String> {
    match command {
        "customtool_list" => {}
        "customtool_candidates" => {
            let a: Outputs = arguments(args)?;
            let c = host.session.construction();
            let outputs: Vec<ObjectId> = a.outputs.iter().map(|id| ObjectId(*id)).collect();
            let proposed = c.tool_inputs(&outputs);
            let found: Vec<Candidate> = c
                .tool_ancestors(&outputs)
                .into_iter()
                .filter_map(|id| c.get(id))
                .map(|o| Candidate {
                    id: o.id.0,
                    name: o.name.clone(),
                    kind: crate::object::kind(o),
                    free: o.parents().is_empty(),
                    proposed: proposed.contains(&o.id),
                })
                .collect();
            return reply(found);
        }
        "customtool_create" => {
            host.session.end_gesture();
            host.create(arguments(args)?)?;
        }
        "customtool_update" => host.update(arguments(args)?)?,
        "customtool_move" => host.reorder(arguments(args)?)?,
        "customtool_copy" => host.copy(arguments(args)?)?,
        "customtool_delete" => {
            let a: Named = arguments(args)?;
            host.change(a.scope, |s| {
                s.tools.retain(|t| t.name != a.name);
                Ok(())
            })?;
        }
        other => return Err(format!("ukjent kommando «{other}»")),
    }
    reply(host.custom_tools())
}

pub(crate) fn handles_file(command: &str) -> bool {
    matches!(command, "customtool_export" | "customtool_import")
}

pub(crate) fn call_file(
    host: &Mutex<Host>,
    command: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, String> {
    if command == "customtool_export" {
        let a: Export = arguments(args)?;
        // Innholdet lages før filvelgeren vises, og låsen holdes ikke mens den er framme.
        let bytes = lock(host).tool_file(a.scope, &a.names)?;
        let stem = match a.names.as_slice() {
            [one] => one.as_str(),
            _ => "verktøy",
        };
        let Some(path) = chooser.save_tools_path(&format!("{stem}.{TOOL_EXTENSION}")) else {
            return Ok(json!({ "done": false }));
        };
        crate::appdata::write(&path, &bytes)?;
        return Ok(json!({ "done": true }));
    }
    let a: Import = arguments(args)?;
    let document = lock(host).document();
    let Some(path) = chooser.open_tools_path() else { return Ok(json!({ "done": false })) };
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_TOOL_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    let imported = {
        let mut host = lock(host);
        host.same_document(document)?;
        host.import_tools(a.scope, &bytes)?
    };
    Ok(json!({ "done": true, "added": imported.added, "skipped": imported.skipped }))
}

#[cfg(test)]
mod tests;
