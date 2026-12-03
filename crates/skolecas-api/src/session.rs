//! Tilstanden til ett åpent dokument: en tynn fasade rundt [`Construction`].

// --- ytelse ---
use std::cell::RefCell;
use std::path::{Path, PathBuf};

use skolecas_doc::Document;
use skolecas_expr::{Expr, Span};
use skolecas_geo::{
    Construction, DeferPolicy, GeoError, ObjectId, Point2, SliderSpec, Suggestion, Tool,
    ToolOutcome, ToolSession, WHOLE_LINE,
};

use crate::Cas;
use crate::cas_rows::{self, Row};
use crate::errors::{error, geo_error};
use crate::perf::DrawCache;
use crate::settings::{self, DocSettings};
use crate::{
    CasMode, CasResult, CasRowDto, DocumentState, DrawList, Engines, ErrorDto, InputResult,
    ObjectDto, ObjectPatch, PickDto, SuggestionDto, SuggestionResult, ToolClick, ToolResult,
    ToolStatus, Viewport, document, draw, grid, object,
};

/// Hvor nær pekeren må være et objekt, i piksler.
const HIT_PX: f64 = 10.0;

/// En pågående drabevegelse. Alle stegene i den angres samlet.
struct Gesture {
    /// Objektet og bevegelsens nummer.
    key: (u64, u64),
    /// Forskyvningen som er utført så langt, for objekter som dras.
    applied: (f64, f64),
}

pub struct Session {
    pub(crate) construction: Construction,
    pub(crate) tool: Option<ToolSession>,
    // --- 3d ---
    pub(crate) space_tool: Option<skolecas_geo::SpaceToolSession>,
    gesture: Option<Gesture>,
    /// Nummeret på innholdet slik det sist ble lagret eller åpnet.
    saved_revision: Option<u64>,
    pub(crate) path: Option<PathBuf>,
    /// Tittel, tidsstempler og visningsvalg fra det åpne dokumentet.
    pub(crate) frame: Document,
    engines: Engines,
    // --- settings/export/exam ---
    /// Valgene nye dokumenter får.
    pub(crate) defaults: DocSettings,
    /// Øker når valg i dokumentet endres utenom konstruksjonen.
    pub(crate) frame_revision: u64,
    /// Skiller innholdet fra det forrige, se [`crate::ViewState::generation`].
    pub(crate) generation: u64,
    // --- /settings/export/exam ---
    // --- ytelse ---
    pub(crate) defer: Option<DeferPolicy>,
    draw_cache: RefCell<DrawCache>,
    // --- /ytelse ---
    // --- dynamics ---
    pub(crate) traces: crate::trace::Traces,
    /// Steget i konstruksjonsforklaringen grafikkfeltet viser fram til.
    pub(crate) protocol_step: Option<usize>,
    /// Navngitte perspektiver som hører til dokumentet.
    pub(crate) perspectives: Vec<crate::Perspective>,
    // --- custom tools ---
    pub(crate) tools: crate::custom_tools::Tools,
    // --- utklipp ---
    /// Det som sist ble kopiert i regnearket. Hører ikke til dokumentet, så det overlever «Nytt».
    pub(crate) clipboard: Option<crate::clipboard::Clipboard>,
}

impl Default for Session {
    fn default() -> Self {
        Self::with_engines(Engines::default())
    }
}

fn input_error(e: ErrorDto, text: &str) -> InputResult {
    let e = crate::errors::explained(e, text);
    InputResult::Error {
        code: e.code,
        name: e.name,
        message: e.message,
        start: 0,
        end: text.encode_utf16().count(),
    }
}

fn utf16(text: &str, byte: usize) -> usize {
    text.get(..byte).map_or(0, |s| s.encode_utf16().count())
}

fn input_failure(e: ErrorDto, text: &str) -> CasResult {
    let e = crate::errors::explained(e, text);
    CasResult::Error {
        code: e.code,
        name: e.name,
        message: e.message,
        start: 0,
        end: text.encode_utf16().count(),
    }
}

fn row_failure(text: &str, e: cas_rows::RowError) -> Box<CasResult> {
    let (start, end) = (utf16(text, e.span.start), utf16(text, e.span.end));
    let e = ErrorDto { code: e.code, name: e.name, message: e.message };
    let ErrorDto { code, name, message } = crate::errors::explained(e, text);
    Box::new(CasResult::Error { start, end, code, name, message })
}

fn defined_name(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Assign { name, .. } => Some(name),
        _ => None,
    }
}

pub(crate) fn tool_named(id: &str) -> Option<Tool> {
    Some(match id {
        "move" => Tool::Move,
        "point" => Tool::Point,
        "pointOnObject" => Tool::PointOnObject,
        "intersect" => Tool::Intersect,
        "midpoint" => Tool::Midpoint,
        "line" => Tool::Line,
        "segment" => Tool::Segment,
        "segmentFixed" => Tool::SegmentFixedLength,
        "ray" => Tool::Ray,
        "vector" => Tool::Vector,
        "parallel" => Tool::Parallel,
        "perpendicular" => Tool::Perpendicular,
        "perpBisector" => Tool::PerpBisector,
        "angleBisector" => Tool::AngleBisector,
        "tangents" => Tool::Tangents,
        "polygon" => Tool::Polygon,
        "regularPolygon" => Tool::RegularPolygon,
        "circle" => Tool::CircleCenterPoint,
        "circleRadius" => Tool::CircleCenterRadius,
        "circle3" => Tool::Circle3Points,
        "angle" => Tool::Angle,
        "distance" => Tool::Distance,
        "area" => Tool::Area,
        "slope" => Tool::Slope,
        "reflect" => Tool::Reflect,
        "rotate" => Tool::Rotate,
        "translate" => Tool::Translate,
        "dilate" => Tool::Dilate,
        "slider" => Tool::Slider,
        // --- conic ---
        "ellipse" => Tool::Ellipse,
        "hyperbola" => Tool::Hyperbola,
        "parabola" => Tool::Parabola,
        "conic5" => Tool::ConicFivePoints,
        // --- locus ---
        "locus" => Tool::Locus,
        // --- dynamics ---
        "median" => Tool::Median,
        "centroid" => Tool::Centroid,
        "circumcenter" => Tool::Circumcenter,
        "incenter" => Tool::Incenter,
        "incircle" => Tool::Incircle,
        "arc" => Tool::Arc,
        "arc3" => Tool::ArcThrough,
        "sector" => Tool::Sector,
        "sector3" => Tool::SectorThrough,
        "semicircle" => Tool::Semicircle,
        "compass" => Tool::Compass,
        "text" => Tool::Text,
        _ => return None,
    })
}

const SUGGESTIONS: [(Suggestion, &str); 4] = [
    (Suggestion::Roots, "roots"),
    (Suggestion::Extrema, "extrema"),
    (Suggestion::YIntercept, "yIntercept"),
    (Suggestion::Intersections, "intersections"),
];

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_engines(engines: Engines) -> Self {
        let construction = Construction::new();
        let defaults = DocSettings::default();
        Session {
            saved_revision: Some(construction.revision()),
            construction,
            tool: None,
            space_tool: None,
            gesture: None,
            path: None,
            frame: settings::fresh_document(&defaults),
            engines,
            defaults,
            frame_revision: 0,
            generation: settings::next_generation(),
            // --- ytelse ---
            defer: None,
            draw_cache: RefCell::default(),
            // --- /ytelse ---
            // --- dynamics ---
            traces: Default::default(),
            protocol_step: None,
            perspectives: Vec::new(),
            // --- custom tools ---
            tools: Default::default(),
            // --- utklipp ---
            clipboard: None,
        }
    }

    /// Objektene i dokumentet.
    pub fn construction(&self) -> &Construction {
        &self.construction
    }

    // --- sheet ---
    /// Objektene, for endringer fra funksjoner i egne filer. En pågående drabevegelse avsluttes.
    pub(crate) fn construction_mut(&mut self) -> &mut Construction {
        self.end_gesture();
        &mut self.construction
    }

    // --- ytelse ---
    /// Nummeret på bevegelsen som pågår.
    pub(crate) fn gesture_number(&self) -> Option<u64> {
        self.gesture.as_ref().map(|g| g.key.1)
    }
    // --- /ytelse ---

    /// Avslutt en pågående drabevegelse før noe annet skjer.
    pub(crate) fn end_gesture(&mut self) {
        if self.gesture.take().is_some() {
            self.construction.end_group();
        }
    }

    pub(crate) fn continue_gesture(&mut self, key: Option<(u64, u64)>) {
        if self.gesture.as_ref().map(|g| g.key) == key {
            return;
        }
        self.end_gesture();
        if let Some(key) = key {
            self.construction.begin_gesture(self.defer);
            self.gesture = Some(Gesture { key, applied: (0.0, 0.0) });
        }
    }

    // --- probability ---
    /// Konstruksjonen, klar for en endring i panelets tilstand.
    pub(crate) fn panel_construction(&mut self) -> &mut Construction {
        self.end_gesture();
        &mut self.construction
    }
    // --- /probability ---

    // --- skall ---
    /// Rydd etter en panic: alt som varer lenger enn én endring, forkastes. En bevegelse som
    /// pågikk, går tilbake til der den begynte.
    pub(crate) fn recover_after_panic(&mut self) {
        self.gesture = None;
        self.construction.abandon_groups();
        self.tool = None;
        self.space_tool = None;
        self.tools.session = None;
        self.protocol_step = None;
        *self.draw_cache.get_mut() = DrawCache::default();
    }
    // --- /skall ---

    pub fn undo(&mut self) -> bool {
        self.end_gesture();
        self.construction.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.end_gesture();
        self.construction.redo()
    }

    pub fn dirty(&self) -> bool {
        self.saved_revision != Some(self.revision())
    }

    /// Nummeret på gjeldende innhold.
    pub fn revision(&self) -> u64 {
        // Endrede innstillinger teller i de øverste bitene.
        self.construction.revision() + (self.frame_revision << 40)
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn document_state(&self) -> DocumentState {
        let from_path = self
            .path
            .as_deref()
            .and_then(Path::file_stem)
            .map(|s| s.to_string_lossy().into_owned());
        let from_title = Some(self.frame.metadata.title.clone()).filter(|t| !t.is_empty());
        DocumentState {
            name: from_path.or(from_title),
            dirty: self.dirty(),
            can_undo: self.construction.can_undo(),
            can_redo: self.construction.can_redo(),
            // --- flyt ---
            generation: self.generation,
            revision: self.step(),
        }
    }

    fn dto(&self, id: ObjectId) -> Option<ObjectDto> {
        let _format = self.format_scope();
        let o = self.construction.get(id)?;
        Some(object::dto(&self.construction, o, self.engines.cas.as_ref()))
    }

    pub fn object(&self, id: u64) -> Option<ObjectDto> {
        self.dto(ObjectId(id))
    }

    pub fn objects(&self) -> Vec<ObjectDto> {
        let _format = self.format_scope();
        let cas = self.engines.cas.as_ref();
        self.construction.objects().map(|o| object::dto(&self.construction, o, cas)).collect()
    }

    fn ok(&self, id: ObjectId) -> InputResult {
        match self.dto(id) {
            Some(object) => InputResult::Ok { object: Box::new(object) },
            None => input_error(error("notFound", None), ""),
        }
    }

    fn parse(&self, text: &str) -> Result<Expr, Box<InputResult>> {
        let parsed = self.construction.parse(text).and_then(|expr| {
            // --- kommandonavn ---
            match crate::errors::ambiguity(&expr) {
                Some(message) => Err(skolecas_expr::ParseError {
                    message: message.to_owned(),
                    span: Span::new(0, text.len()),
                }),
                None => Ok(expr),
            }
        });
        parsed.map_err(|e| {
            let Span { start, end } = e.span;
            let ErrorDto { code, name, message } = crate::errors::written("parse", e.message);
            Box::new(InputResult::Error {
                code,
                name,
                message,
                start: utf16(text, start),
                end: utf16(text, end),
            })
        })
    }

    /// Tolk en inntasting og legg den til. En ny definisjon av et navn erstatter den gamle.
    pub fn eval_input(&mut self, text: &str) -> InputResult {
        self.end_gesture();
        // --- custom tools ---
        if let Some(result) = self.eval_custom(text) {
            return result;
        }
        let expr = match self.parse(text) {
            Ok(expr) => expr,
            Err(result) => return *result,
        };
        let own = defined_name(&expr).map(str::to_owned);
        // --- dynamics --- spor følger også verdier som settes ved inntasting.
        self.protocol_step = None;
        self.record_traces();
        let result = self.construction.input(expr);
        self.record_traces();
        match result {
            Ok(ids) => match ids.first() {
                Some(id) => self.ok(*id),
                None => input_error(error("notFound", None), text),
            },
            Err(e) => input_error(geo_error(&e, own.as_deref()), text),
        }
    }

    /// Endre definisjon eller innstillinger. Ved feil endres ingenting.
    pub fn update_object(&mut self, id: u64, patch: ObjectPatch) -> InputResult {
        self.end_gesture();
        let id = ObjectId(id);
        let source = patch.text.clone().unwrap_or_default();
        let Some(current) = self.construction.get(id) else {
            return input_error(error("notFound", None), &source);
        };
        let own = current.name.clone();
        // --- custom tools ---
        if let Some(result) = patch.text.as_deref().and_then(|t| self.reject_custom(t)) {
            return result;
        }
        let expr = match &patch.text {
            Some(text) => match self.parse(text) {
                Ok(expr) => Some(expr),
                Err(result) => return *result,
            },
            None => None,
        };
        let range = [patch.slider_min, patch.slider_max, patch.slider_step];
        if range.iter().any(Option::is_some) {
            let spec = current.slider.unwrap_or_default();
            let merged = SliderSpec {
                min: patch.slider_min.unwrap_or(spec.min),
                max: patch.slider_max.unwrap_or(spec.max),
                step: patch.slider_step.unwrap_or(spec.step),
                ..spec
            };
            let valid = merged.min.is_finite()
                && merged.max.is_finite()
                && merged.step.is_finite()
                && merged.min < merged.max
                && merged.step > 0.0;
            if !valid || current.slider.is_none() {
                return input_error(error("invalidRange", None), &source);
            }
        }
        let result = self.construction.transaction(|c| {
            if let Some(expr) = expr {
                c.edit_input(id, expr)?;
            }
            let object = c.get(id).ok_or(GeoError::UnknownObject(id))?;
            let mut style = object.style.clone();
            let slider = object.slider;
            style.visible = patch.visible.unwrap_or(style.visible);
            style.exact = patch.exact.unwrap_or(style.exact);
            if let Some(color) = patch.color.filter(|c| skolecas_geo::PALETTE.contains(&c.as_str()))
            {
                style.color = color;
            }
            if let Some(width) = patch.line_width.filter(|w| w.is_finite()) {
                style.line_thickness = width.clamp(0.5, 12.0);
            }
            c.set_style(id, style)?;
            if range.iter().any(Option::is_some)
                && let Some(spec) = slider
            {
                c.set_slider_range(
                    id,
                    SliderSpec {
                        min: patch.slider_min.unwrap_or(spec.min),
                        max: patch.slider_max.unwrap_or(spec.max),
                        step: patch.slider_step.unwrap_or(spec.step),
                        ..spec
                    },
                )?;
            }
            Ok(())
        });
        match result {
            Ok(()) => self.ok(id),
            Err(e) => input_error(geo_error(&e, Some(&own)), &source),
        }
    }

    /// Slett objektet og alt som avhenger av det.
    pub fn delete_object(&mut self, id: u64) -> bool {
        self.end_gesture();
        self.construction.delete(ObjectId(id)).is_ok()
    }

    /// Kopi av et objekt, med nytt navn.
    pub fn duplicate_object(&mut self, id: u64) -> InputResult {
        self.end_gesture();
        match self.construction.duplicate(ObjectId(id)) {
            Ok(copy) => self.ok(copy),
            Err(e) => input_error(geo_error(&e, None), ""),
        }
    }

    /// Flytt en glider. Kall med samme `gesture` angres samlet.
    pub fn set_slider(&mut self, id: u64, value: f64, gesture: Option<u64>) -> bool {
        if self.construction.get(ObjectId(id)).is_none_or(|o| o.slider.is_none()) {
            return false;
        }
        self.continue_gesture(gesture.map(|g| (id, g)));
        // --- dynamics ---
        self.record_traces();
        let moved = self.construction.set_number(ObjectId(id), value).is_ok();
        self.record_traces();
        moved
    }

    /// Dra et punkt. `units_per_px` bestemmer hvor mange desimaler frie koordinater får.
    pub fn move_point(
        &mut self,
        id: u64,
        x: f64,
        y: f64,
        units_per_px: f64,
        gesture: Option<u64>,
    ) -> bool {
        let Some(object) = self.construction.get(ObjectId(id)) else {
            return false;
        };
        if !(x.is_finite() && y.is_finite()) || !object.is_draggable_point() {
            return false;
        }
        let decimals = if units_per_px.is_finite() && units_per_px > 0.0 {
            (-units_per_px.log10()).ceil().clamp(0.0, 12.0) as i32
        } else {
            2
        };
        let scale = 10f64.powi(decimals);
        let round = |v: f64| (v * scale).round() / scale;
        self.continue_gesture(gesture.map(|g| (id, g)));
        // --- dynamics ---
        self.record_traces();
        let moved = self.construction.drag_point(ObjectId(id), round(x), round(y)).is_ok();
        self.record_traces();
        moved
    }

    /// Forskyv et objekt til `(dx, dy)` fra der drabevegelsen begynte.
    pub fn drag_object(&mut self, id: u64, dx: f64, dy: f64, gesture: u64) -> bool {
        if !(dx.is_finite() && dy.is_finite()) || !self.construction.is_movable(ObjectId(id)) {
            return false;
        }
        self.continue_gesture(Some((id, gesture)));
        let applied = self.gesture.as_ref().map_or((0.0, 0.0), |g| g.applied);
        // --- dynamics ---
        self.record_traces();
        let moved =
            self.construction.drag_object(ObjectId(id), dx - applied.0, dy - applied.1).is_ok();
        self.record_traces();
        if moved && let Some(g) = &mut self.gesture {
            g.applied = (dx, dy);
        }
        moved
    }

    /// Objektet nærmest punktet, innenfor pekerens rekkevidde.
    pub fn pick(&self, x: f64, y: f64, units_per_px: f64) -> Option<PickDto> {
        let c = &self.construction;
        // --- dynamics --- steg som ikke spilles av ennå, kan ikke treffes.
        let hidden = self.step_hidden();
        let id = *c.hit_test(x, y, HIT_PX * units_per_px).iter().find(|id| !hidden.contains(id))?;
        let object = c.get(id)?;
        Some(PickDto {
            id: id.0,
            point: object.kind == skolecas_geo::ObjectKind::Point,
            draggable: c.is_movable(id),
        })
    }

    /// Tegnelisten for en visning.
    pub fn draw_list(&self, view: &str, vp: &Viewport) -> DrawList {
        let options = match view {
            "graphics" => &self.frame.views.graphics,
            "graphics2" => &self.frame.views.graphics2,
            _ => return DrawList::default(),
        };
        if !grid::drawable(vp) {
            return DrawList::default();
        }
        let _format = self.format_scope();
        let mut list = grid::grid_with(vp, options);
        // --- dynamics --- sporene ligger under objektene.
        if view == "graphics" {
            self.traces.note_viewport(vp);
        }
        let hidden = self.step_hidden();
        let visible = |id| !hidden.contains(&id);
        list.items.extend(self.traces.items(&self.construction, vp, visible));
        // --- ytelse ---
        let mut cache = self.draw_cache.borrow_mut();
        let mut cache = cache.view(&self.construction, view);
        list.items.extend(draw::objects(&self.construction, vp, &mut cache, visible));
        list
    }

    // ---- Forslag ------------------------------------------------------------------------------

    pub fn suggestions(&self, id: u64) -> Vec<SuggestionDto> {
        self.construction
            .suggestions(ObjectId(id))
            .into_iter()
            .filter_map(|s| SUGGESTIONS.iter().find(|(k, _)| *k == s))
            .map(|(_, key)| SuggestionDto { key: (*key).to_owned(), available: true })
            .collect()
    }

    /// Lag punktene et forslag gir; søket er det samme som den tilsvarende kommandoen gjør.
    pub fn apply_suggestion(&mut self, id: u64, key: &str) -> Result<SuggestionResult, String> {
        self.end_gesture();
        let (suggestion, _) = SUGGESTIONS
            .iter()
            .find(|(_, k)| *k == key)
            .ok_or_else(|| format!("ukjent forslag «{key}»"))?;
        let id = ObjectId(id);
        let (from, to) = WHOLE_LINE;
        let created = self
            .construction
            .apply_suggestion(id, *suggestion, from, to)
            .map_err(|e| e.to_string())?
            .len();
        let (found, incomplete) = self.construction.suggestion_count_checked(id, *suggestion);
        Ok(SuggestionResult {
            created,
            found,
            searched: self.construction.suggestion_limit(id, *suggestion),
            incomplete,
        })
    }

    // ---- Verktøy ------------------------------------------------------------------------------

    pub(crate) fn tool_result(&self, outcome: Result<ToolOutcome, GeoError>) -> ToolResult {
        let mut result = ToolResult {
            status: ToolStatus::Ignored,
            selected: self
                .tool
                .as_ref()
                .map(|t| t.selected().iter().map(|id| id.0).collect())
                .unwrap_or_default(),
            picks: self.tool.as_ref().map_or(0, |t| t.pick_count()),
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
                result.error = Some(geo_error(&e, None));
            }
        }
        result
    }

    /// Et klikk med et verktøy valgt.
    pub fn tool_click(&mut self, click: &ToolClick) -> ToolResult {
        self.end_gesture();
        // --- dynamics --- verktøy virker på hele konstruksjonen.
        self.protocol_step = None;
        // --- 3d ---
        self.space_tool = None;
        // --- custom tools ---
        if click.tool.starts_with(crate::custom_tools::PREFIX) {
            return self.custom_click(click);
        }
        self.tools.session = None;
        let valid = click.x.is_finite() && click.y.is_finite() && click.units_per_px > 0.0;
        let Some(tool) = tool_named(&click.tool).filter(|_| valid) else {
            self.tool = None;
            return self.tool_result(Ok(ToolOutcome::Ignored));
        };
        let mut session = match self.tool.take() {
            Some(session) if session.tool() == tool => session,
            _ => ToolSession::new(tool),
        };
        if let Some([from, to]) = click.x_range {
            session.set_view(from, to);
        }
        let outcome = session.click_world(
            &mut self.construction,
            Point2::new(click.x, click.y),
            HIT_PX * click.units_per_px,
        );
        self.tool = Some(session);
        self.tool_result(outcome)
    }

    /// Oppgi tallet et verktøy venter på.
    pub fn tool_value(&mut self, text: &str) -> ToolResult {
        // --- 3d ---
        if let Some(result) = self.space_tool_value(text) {
            return result;
        }
        self.end_gesture();
        // --- dynamics --- tekstverktøyet tar teksten slik den er skrevet.
        let parsed = match &self.tool {
            Some(tool) if tool.tool() == Tool::Text => Ok(Expr::Text(text.to_owned())),
            _ => self.construction.parse(text),
        };
        let outcome = match (&mut self.tool, parsed) {
            (Some(tool), Ok(expr)) => tool.provide_value(&mut self.construction, expr),
            (None, _) => Err(GeoError::NoPendingValue),
            (_, Err(e)) => Err(GeoError::InvalidExpression(e.message)),
        };
        self.tool_result(outcome)
    }

    /// Avbryt verktøyet. `true` hvis det var noe å avbryte.
    pub fn tool_cancel(&mut self) -> bool {
        // --- 3d ---
        let space = self.space_tool_cancel();
        // --- custom tools ---
        let custom = self.custom_cancel();
        self.tool.take().is_some_and(|t| t.pick_count() > 0) || space || custom
    }

    /// Gummistrikken: det verktøyet ville laget hvis det ble klikket i `(x, y)`.
    pub fn tool_preview(&self, tool: &str, vp: &Viewport, x: f64, y: f64) -> DrawList {
        let Some(tool) = tool_named(tool).filter(|t| *t != Tool::Move) else {
            return DrawList::default();
        };
        if !(x.is_finite() && y.is_finite() && vp.width_px >= 1.0 && vp.height_px >= 1.0) {
            return DrawList::default();
        }
        let fresh;
        let session = match &self.tool {
            Some(session) if session.tool() == tool => session,
            _ => {
                fresh = ToolSession::new(tool);
                &fresh
            }
        };
        let tolerance = HIT_PX * (vp.xmax - vp.xmin) / vp.width_px;
        let primitives = session.preview(&self.construction, Point2::new(x, y), tolerance);
        DrawList { items: draw::preview(&primitives, vp) }
    }

    /// Den symbolske motoren økten bruker.
    pub(crate) fn cas(&self) -> &dyn Cas {
        self.engines.cas.as_ref()
    }

    // ---- CAS ----------------------------------------------------------------------------------

    pub fn cas_rows(&self) -> Vec<CasRowDto> {
        let _format = self.format_scope();
        let rows = document::rows(&self.construction);
        cas_rows::evaluate(&rows, &self.construction, self.engines.cas.as_ref())
    }

    /// Endre radene og objektene de viser, som ett angresteg.
    fn change_rows(
        &mut self,
        mut rows: Vec<Row>,
        f: impl FnOnce(&mut Construction, &mut Vec<Row>) -> Result<(), GeoError>,
    ) -> Result<(), GeoError> {
        self.construction.transaction(|c| {
            // Radene lagres først, så objektene bygges mot den nye teksten.
            f(c, &mut rows)?;
            c.set_rows(rows.iter().map(document::text_row).collect());
            Ok(())
        })
    }

    fn check_row(&self, saved: &Row, row: usize, rows: &[Row]) -> Result<(), Box<CasResult>> {
        let locals = cas_rows::locals_before(rows, row, &self.construction);
        cas_rows::parse_row(saved, row, &self.construction, &locals)
            .map(drop)
            .map_err(|e| row_failure(&saved.input, e))
    }

    fn row_result(&self, row: usize) -> CasResult {
        CasResult::Ok { row: Box::new(self.cas_rows().swap_remove(row - 1)) }
    }

    /// Skriv rad `row` (fra 1) og regn den ut. Et nummer etter siste rad legger til en ny.
    pub fn cas_eval(&mut self, row: usize, text: &str, mode: CasMode) -> CasResult {
        self.end_gesture();
        let mut rows = document::rows(&self.construction);
        let row = row.clamp(1, rows.len() + 1);
        let text = match cas_rows::copy_outputs(text, row, &rows, &self.construction, self.cas()) {
            Ok(text) => text,
            Err(e) => return *row_failure(text, e),
        };
        let graphics = rows.get(row - 1).and_then(|r| r.graphics.clone());
        let saved = Row { input: text.clone(), mode, graphics };
        if let Err(result) = self.check_row(&saved, row, &rows) {
            return *result;
        }
        match rows.get_mut(row - 1) {
            Some(existing) => *existing = saved,
            None => rows.push(saved),
        }
        let stored = self.change_rows(rows, |c, rows| {
            cas_rows::sync(c, rows, row);
            Ok(())
        });
        match stored {
            Ok(()) => self.row_result(row),
            Err(e) => input_failure(geo_error(&e, None), &text),
        }
    }

    /// Vis en CAS-rad i grafikken, eller fjern den derfra.
    pub fn cas_show(&mut self, row: usize, shown: bool) -> CasResult {
        self.end_gesture();
        let rows = document::rows(&self.construction);
        if row == 0 || row > rows.len() {
            return input_failure(error("unknownRow", None), "");
        }
        let text = rows[row - 1].input.clone();
        match self.change_rows(rows, |c, rows| cas_rows::set_shown(c, rows, row, shown)) {
            Ok(()) => self.row_result(row),
            Err(e) => input_failure(geo_error(&e, None), &text),
        }
    }

    /// Fjern en CAS-rad. Radene etter får nye numre.
    pub fn cas_delete(&mut self, row: usize) -> bool {
        self.end_gesture();
        let mut rows = document::rows(&self.construction);
        if row == 0 || row > rows.len() {
            return false;
        }
        let removed = rows.remove(row - 1);
        cas_rows::renumber(&mut rows, row);
        self.change_rows(rows, |c, rows| {
            if let Some(name) = &removed.graphics {
                cas_rows::withdraw(c, name)?;
            }
            cas_rows::sync(c, rows, row);
            Ok(())
        })
        .is_ok()
    }

    // ---- Dokument -----------------------------------------------------------------------------

    /// Innholdet i den formen det lagres.
    pub fn to_document(&self) -> Result<Document, String> {
        let mut out = self.frame.clone();
        if let Some(name) = self.document_state().name {
            out.metadata.title = name;
        }
        document::write(&self.construction, &self.cas_rows(), &mut out)?;
        // --- dynamics ---
        self.write_dynamics(&mut out)?;
        // --- custom tools ---
        self.write_custom_tools(&mut out)?;
        out.touch();
        Ok(out)
    }

    /// Erstatt innholdet med et dokument. Angrehistorikken tømmes, og dokumentet regnes som lagret
    /// uten fil. Ved feil endres ingenting.
    pub fn load_document(&mut self, source: &Document) -> Result<(), String> {
        // --- kommandonavn --- objekter med navnet til en kommando får nytt navn.
        let mut frame = crate::legacy_names::repaired(source).into_owned();
        // Filer uten egne valg får appens, så de ikke bytter avrunding eller vinkelenhet.
        if !frame.settings.chosen {
            self.defaults.write(&mut frame);
        }
        let construction = document::read(&frame)?;
        frame.objects.clear();
        frame.cas_rows.clear();
        self.construction = construction;
        // --- ytelse ---
        self.draw_cache.get_mut().clear();
        // --- dynamics ---
        self.read_dynamics(&frame);
        // --- custom tools ---
        self.read_custom_tools(&frame);
        frame.custom_tools = None;
        self.protocol_step = None;
        self.frame = frame;
        self.saved_revision = Some(self.revision());
        self.generation = settings::next_generation();
        self.tool = None;
        self.space_tool = None;
        self.gesture = None;
        self.path = None;
        Ok(())
    }

    /// Merk innholdet som ulagret, f.eks. etter gjenoppretting.
    pub fn mark_unsaved(&mut self) {
        self.saved_revision = None;
    }

    /// Tomt dokument.
    pub fn new_document(&mut self) {
        let mut construction = Construction::new();
        self.defaults.configure(&mut construction);
        self.construction = construction;
        // --- ytelse ---
        self.draw_cache.get_mut().clear();
        self.frame = settings::fresh_document(&self.defaults);
        // --- dynamics ---
        self.read_dynamics(&Document::default());
        // --- custom tools ---
        self.read_custom_tools(&Document::default());
        self.protocol_step = None;
        self.saved_revision = Some(self.revision());
        self.generation = settings::next_generation();
        self.tool = None;
        self.space_tool = None;
        self.gesture = None;
        self.path = None;
    }

    /// Lagre til en fil brukeren har valgt.
    pub fn save_to(&mut self, path: PathBuf) -> Result<(), String> {
        self.end_gesture();
        // --- filer ---
        document::check_saveable(&self.construction)?;
        let mut out = self.to_document()?;
        if let Some(stem) = path.file_stem() {
            out.metadata.title = stem.to_string_lossy().into_owned();
        }
        skolecas_doc::save(&out, &path).map_err(|e| e.to_string())?;
        self.frame.metadata = out.metadata;
        self.path = Some(path);
        self.saved_revision = Some(self.revision());
        Ok(())
    }

    pub fn open(&mut self, path: PathBuf) -> Result<(), String> {
        let source = skolecas_doc::load(&path).map_err(|e| e.to_string())?;
        self.load_document(&source)?;
        self.path = Some(path);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
