//! Tilstanden til ett åpent dokument: en tynn fasade rundt [`Construction`].

use crate::errors::Reason;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::path::{Path, PathBuf};

use skolecas_doc::{Interpretation, Task};
use skolecas_expr::{Expr, Span};
use skolecas_geo::{
    Construction, DeferPolicy, GeoError, ObjectId, Point2, Sliders, Suggestion, Tool, ToolOutcome,
    ToolSession, WHOLE_LINE,
};

use crate::cas_engine::SymbolicCas;
use crate::cas_names;
use crate::cas_rows::{self, Row};
use crate::errors::geo_error;
use crate::format::pixel_decimals;
use crate::perf::DrawCache;
use crate::preserved::Preserved;
use crate::settings::{self, DocSettings};
use crate::{
    CasMode, CasResult, CasRowDto, DocumentState, DrawList, InputResult, NextPickDto, ObjectDto,
    PickDto, SuggestionDto, SuggestionResult, ToolClick, ToolResult, ToolStatus, Viewport,
    document, draw, grid, object,
};
pub use slider::SweepPhase;
use storage::FileStatus;
pub use surface::SurfaceKind;
pub(crate) use surface::{Gesture, Surface};
pub(crate) use tools::Pointed;

/// Hvor nær pekeren må være et objekt, i piksler.
const HIT_PX: f64 = 10.0;

/// Det som hører til hele dokumentet, står her; det som hører til én flate, i [`Surface`].
pub struct Session {
    /// Flaten som er valgt (`selected`). Alle kommandoer virker på den.
    pub(crate) surface: Surface,
    /// Den andre flaten, parkert til `set_surface` bytter dem.
    parked: Surface,
    selected: SurfaceKind,
    /// Filen dokumentet hører til, og hva som er lagret.
    file: FileStatus,
    /// Tittel, tidsstempler og visningsvalg fra det åpne dokumentet.
    pub(crate) frame: Task,
    /// Filformatet oppgaven ble lest fra; det nåværende for en ny.
    pub(crate) format: skolecas_doc::FormatVersion,
    cas: SymbolicCas,
    /// Felt fra nyere filformater i det som skrives på nytt av konstruksjonene.
    preserved: Preserved,
    /// Valgene nye dokumenter får.
    pub(crate) defaults: DocSettings,
    /// Øker når valg i dokumentet endres utenom konstruksjonene.
    pub(crate) frame_revision: u64,
    /// Skiller dokumentet fra det forrige; nytt bare når dokumentet byttes ut (`Ny`, `Åpne`,
    /// gjenoppretting), ikke ved flatebytte. Utsnitt- og oppsettoppdateringer og «Lagre som»
    /// sjekkes mot denne. Flatenes egen `generation` gjelder innholdet.
    pub(crate) document_generation: u64,
    pub(crate) defer: Option<DeferPolicy>,
    /// Navngitte perspektiver som hører til dokumentet.
    pub(crate) perspectives: Vec<crate::Perspective>,
    pub(crate) tools: crate::custom_tools::Tools,
    /// Utklippet i regnearket.
    pub(crate) clipboard: crate::sheet::clipboard::Clipboard,
    /// Grensesnittets språk, til tekstene motoren skriver. Hører ikke til dokumentet.
    pub(crate) language: skolecas_doc::Language,
}

pub(crate) fn input_error(e: Message, text: &str) -> InputResult {
    let error = crate::errors::explained(e, text).into();
    InputResult::Error { error, start: 0, end: text.encode_utf16().count() }
}

fn utf16(text: &str, byte: usize) -> usize {
    text.get(..byte).map_or(0, |s| s.encode_utf16().count())
}

fn input_failure(e: Message, text: &str) -> CasResult {
    let error = crate::errors::explained(e, text).into();
    CasResult::Error { error, start: 0, end: text.encode_utf16().count() }
}

fn row_failure(text: &str, e: cas_rows::RowError) -> Box<CasResult> {
    let (start, end) = (utf16(text, e.span.start), utf16(text, e.span.end));
    let error = crate::errors::explained(e.error, text).into();
    Box::new(CasResult::Error { error, start, end })
}

fn defined_name(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Assign { name, .. } => Some(name),
        _ => None,
    }
}

const SUGGESTIONS: [(Suggestion, &str); 4] = [
    (Suggestion::Roots, "roots"),
    (Suggestion::Extrema, "extrema"),
    (Suggestion::YIntercept, "yIntercept"),
    (Suggestion::Intersections, "intersections"),
];

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        let defaults = DocSettings::default();
        let mut session = Session {
            file: FileStatus::untouched(0),
            surface: Surface::new(SurfaceKind::Plane),
            parked: Surface::new(SurfaceKind::Space),
            selected: SurfaceKind::Plane,
            frame: settings::fresh_document(&defaults),
            format: skolecas_doc::FormatVersion::CURRENT,
            cas: SymbolicCas::default(),
            preserved: Preserved::default(),
            defaults,
            frame_revision: 0,
            document_generation: settings::next_generation(),
            defer: None,
            perspectives: Vec::new(),
            tools: Default::default(),
            clipboard: Default::default(),
            language: Default::default(),
        };
        session.file = FileStatus::untouched(session.document_revision());
        session.sync_search_view();
        session
    }

    /// Flaten som er valgt.
    pub fn selected_surface(&self) -> SurfaceKind {
        self.selected
    }

    /// Velg flaten alle kommandoene virker på. Bevegelsen som pågikk, avsluttes først. `true` når
    /// valget endret noe.
    pub fn set_surface(&mut self, kind: SurfaceKind) -> bool {
        if kind == self.selected {
            return false;
        }
        self.end_gesture();
        self.swap_surface(kind);
        true
    }

    /// Bytter flate uten å avslutte bevegelsen. Brukes når en 2D-kommando skal virke på planet
    /// mens 3D er valgt (`rpc::owning_rows`); en bevegelse i 3D skal overleve det.
    pub(crate) fn swap_surface(&mut self, kind: SurfaceKind) {
        if kind != self.selected {
            std::mem::swap(&mut self.surface, &mut self.parked);
            self.selected = kind;
        }
    }

    /// Flaten `kind`, den valgte eller den parkerte.
    pub(crate) fn surface_of(&self, kind: SurfaceKind) -> &Surface {
        if kind == self.selected { &self.surface } else { &self.parked }
    }

    /// Kjør `work` med planet valgt, og la valget stå som det var etterpå, også etter en panic.
    /// Regneark, Python, statistikk og tabellen hører til 2D, uansett hvilken flate som er valgt.
    pub(crate) fn on_plane<R>(&mut self, work: impl FnOnce(&mut Session) -> R) -> R {
        self.on_surface(SurfaceKind::Plane, work)
    }

    /// Som [`Self::on_plane`] for flaten `kind`.
    pub(crate) fn on_surface<R>(
        &mut self,
        kind: SurfaceKind,
        work: impl FnOnce(&mut Session) -> R,
    ) -> R {
        let chosen = self.selected;
        self.swap_surface(kind);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(self)));
        self.swap_surface(chosen);
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }

    pub(crate) fn surface_mut_of(&mut self, kind: SurfaceKind) -> &mut Surface {
        if kind == self.selected { &mut self.surface } else { &mut self.parked }
    }

    /// Begge flatene, for det som gjelder hele dokumentet.
    pub(crate) fn surfaces_mut(&mut self) -> [&mut Surface; 2] {
        [&mut self.surface, &mut self.parked]
    }

    /// Objektene på flaten `kind`.
    pub fn construction_of(&self, kind: SurfaceKind) -> &Construction {
        &self.surface_of(kind).construction
    }

    /// Skriv svar, eksporter og filer på dette språket.
    pub fn set_language(&mut self, language: skolecas_doc::Language) {
        if language != self.language {
            self.language = language;
            // Etikettene i tegnelisten kan ha ord i seg.
            for surface in self.surfaces_mut() {
                surface.draw_cache.get_mut().clear();
            }
        }
    }

    /// Objektene i dokumentet.
    pub fn construction(&self) -> &Construction {
        &self.surface.construction
    }

    /// Objektene, for endringer fra funksjoner i egne filer. En pågående drabevegelse avsluttes.
    pub(crate) fn construction_mut(&mut self) -> &mut Construction {
        self.end_gesture();
        &mut self.surface.construction
    }

    /// Nummeret på bevegelsen som pågår.
    pub(crate) fn gesture_number(&self) -> Option<u64> {
        self.surface.gesture.as_ref().map(|g| g.key.1)
    }

    /// Avslutt en pågående drabevegelse før noe annet skjer.
    pub(crate) fn end_gesture(&mut self) {
        if self.surface.gesture.take().is_some() {
            self.surface.construction.end_group();
        }
    }

    /// Gjør `act` som ett angresteg også uten en pågående gest: verdien og radene som følger den,
    /// angres sammen (M11). Med en gest er alt alt ett steg.
    pub(crate) fn grouped<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let own = self.surface.gesture.is_none();
        if own {
            self.surface.construction.begin_group();
        }
        let out = act(self);
        if own {
            self.surface.construction.end_group();
        }
        out
    }

    pub(crate) fn continue_gesture(&mut self, key: Option<(u64, u64)>) {
        if self.surface.gesture.as_ref().map(|g| g.key) == key {
            return;
        }
        self.end_gesture();
        if let Some(key) = key {
            self.surface.construction.begin_gesture(self.defer);
            self.surface.gesture = Some(Gesture { key, applied: (0.0, 0.0) });
        }
    }

    /// Konstruksjonen, klar for en endring i panelets tilstand.
    pub(crate) fn panel_construction(&mut self) -> &mut Construction {
        self.end_gesture();
        &mut self.surface.construction
    }

    /// Rydd etter en panic: alt som varer lenger enn én endring, forkastes. En bevegelse som
    /// pågikk, går tilbake til der den begynte.
    pub(crate) fn recover_after_panic(&mut self) {
        for surface in self.surfaces_mut() {
            surface.gesture = None;
            surface.construction.abandon_groups();
            surface.active.clear();
            surface.protocol_step = None;
            *surface.draw_cache.get_mut() = DrawCache::default();
            *surface.row_memo.get_mut() = cas_rows::Memo::default();
        }
    }

    pub fn undo(&mut self) -> bool {
        self.end_gesture();
        self.surface.history_moves += 1;
        self.surface.construction.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.end_gesture();
        self.surface.history_moves += 1;
        self.surface.construction.redo()
    }

    pub fn dirty(&self) -> bool {
        !self.file.holds(self.document_revision())
    }

    /// Nummeret på gjeldende innhold på den valgte flaten.
    pub fn revision(&self) -> u64 {
        // Endrede innstillinger teller i de øverste bitene.
        self.surface.construction.revision() + (self.frame_revision << 40)
    }

    /// Nummeret på hele dokumentets innhold: begge flatene og valgene. Er det samme nummer, er
    /// innholdet det samme. Lagring og sikkerhetskopi bruker dette, ikke [`Self::revision`].
    pub fn document_revision(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        let plane = self.construction_of(SurfaceKind::Plane).revision();
        let space = self.construction_of(SurfaceKind::Space).revision();
        (plane, space, self.frame_revision).hash(&mut hasher);
        hasher.finish()
    }

    pub fn path(&self) -> Option<&Path> {
        self.file.path()
    }

    /// Tilstanden til denne oppgaven. Navnet er filens; [`crate::Host::document_state`] gir hele
    /// dokumentets navn og om noen av oppgavene er ulagret.
    pub fn document_state(&self) -> DocumentState {
        let name = self.path().and_then(Path::file_stem).map(|s| s.to_string_lossy().into_owned());
        DocumentState {
            name,
            dirty: self.dirty(),
            can_undo: self.surface.construction.can_undo(),
            can_redo: self.surface.construction.can_redo(),
            generation: self.surface.generation,
            document_generation: self.document_generation,
            revision: self.step(),
            surface: self.selected,
        }
    }

    fn dto(&self, id: ObjectId) -> Option<ObjectDto> {
        let _format = self.format_scope();
        let o = self.surface.construction.get(id)?;
        Some(object::dto(&self.surface.construction, o, &self.cas))
    }

    pub fn object(&self, id: u64) -> Option<ObjectDto> {
        self.dto(ObjectId(id))
    }

    pub fn objects(&self) -> Vec<ObjectDto> {
        let _format = self.format_scope();
        let cas = &self.cas;
        self.surface
            .construction
            .objects()
            .map(|o| object::dto(&self.surface.construction, o, cas))
            .collect()
    }

    pub(crate) fn ok(&self, id: ObjectId) -> InputResult {
        match self.dto(id) {
            Some(object) => InputResult::Ok { object: Box::new(object) },
            None => input_error(msg!("notFound"), ""),
        }
    }

    pub(crate) fn parse(&self, text: &str) -> Result<Expr, Box<InputResult>> {
        let parsed = self.surface.construction.parse(text).and_then(|expr| {
            match crate::errors::ambiguity(&expr) {
                Some(message) => {
                    Err(skolecas_expr::ParseError { message, span: Span::new(0, text.len()) })
                }
                None => Ok(expr),
            }
        });
        parsed.map_err(|e| {
            let Span { start, end } = e.span;
            Box::new(InputResult::Error {
                error: e.message.into(),
                start: utf16(text, start),
                end: utf16(text, end),
            })
        })
    }

    /// Tolk en inntasting og legg den til. En ny definisjon av et navn erstatter den gamle. Navn
    /// som ikke er definert, avvises og navngis i feilen.
    pub fn eval_input(&mut self, text: &str) -> InputResult {
        self.eval_input_with(text, Sliders::Reject)
    }

    /// Som [`Self::eval_input`], men navn som ikke er definert, blir glidere hvis `sliders`
    /// sier det. Det er det knappen i feilen ber om.
    pub fn eval_input_with(&mut self, text: &str, sliders: Sliders) -> InputResult {
        self.end_gesture();
        if let Some(result) = self.eval_custom(text) {
            return result;
        }
        let expr = match self.parse(text) {
            Ok(expr) => expr,
            Err(result) => return *result,
        };
        let own = defined_name(&expr).map(str::to_owned);
        // Spor følger også verdier som settes ved inntasting.
        self.surface.protocol_step = None;
        self.record_traces();
        let result = self.avoiding_row_names(|s| s.surface.construction.input_with(expr, sliders));
        self.record_traces();
        match result {
            Ok(ids) => match ids.first() {
                Some(id) => self.ok(*id),
                None => input_error(msg!("notFound"), text),
            },
            Err(e) => input_error(geo_error(&e, own.as_deref()), text),
        }
    }

    /// Slett objektet og alt som avhenger av det.
    pub fn delete_object(&mut self, id: u64) -> bool {
        self.end_gesture();
        self.surface.construction.delete(ObjectId(id)).is_ok()
    }

    /// Kopi av et objekt, med nytt navn.
    pub fn duplicate_object(&mut self, id: u64) -> InputResult {
        self.end_gesture();
        match self.surface.construction.duplicate(ObjectId(id)) {
            Ok(copy) => self.ok(copy),
            Err(e) => input_error(geo_error(&e, None), ""),
        }
    }

    /// Flytt en glider. Kall med samme `gesture` angres samlet.
    pub fn set_slider(&mut self, id: u64, value: f64, gesture: Option<u64>) -> bool {
        if self.surface.construction.get(ObjectId(id)).is_none_or(|o| o.slider.is_none()) {
            return false;
        }
        self.continue_gesture(gesture.map(|g| (id, g)));
        self.record_traces();
        let moved = self.grouped(|s| {
            let moved = s.surface.construction.set_number(ObjectId(id), value).is_ok();
            if moved {
                s.follow_points();
            }
            moved
        });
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
        let Some(object) = self.surface.construction.get(ObjectId(id)) else {
            return false;
        };
        if !(x.is_finite() && y.is_finite()) || !object.is_draggable_point() {
            return false;
        }
        let scale = 10f64.powi(pixel_decimals(units_per_px).into());
        let round = |v: f64| (v * scale).round() / scale;
        self.continue_gesture(gesture.map(|g| (id, g)));
        self.record_traces();
        let moved = self.grouped(|s| {
            let moved = s.surface.construction.drag_point(ObjectId(id), round(x), round(y)).is_ok();
            if moved {
                s.follow_points();
            }
            moved
        });
        self.record_traces();
        moved
    }

    /// Forskyv et objekt til `(dx, dy)` fra der drabevegelsen begynte.
    pub fn drag_object(&mut self, id: u64, dx: f64, dy: f64, gesture: u64) -> bool {
        if !(dx.is_finite() && dy.is_finite())
            || !self.surface.construction.is_movable(ObjectId(id))
        {
            return false;
        }
        self.continue_gesture(Some((id, gesture)));
        let applied = self.surface.gesture.as_ref().map_or((0.0, 0.0), |g| g.applied);
        self.record_traces();
        let moved = self
            .surface
            .construction
            .drag_object(ObjectId(id), dx - applied.0, dy - applied.1)
            .is_ok();
        if moved {
            self.follow_points();
        }
        self.record_traces();
        if moved && let Some(g) = &mut self.surface.gesture {
            g.applied = (dx, dy);
        }
        moved
    }

    /// Objektet nærmest punktet, innenfor pekerens rekkevidde.
    pub fn pick(&self, x: f64, y: f64, units_per_px: f64) -> Option<PickDto> {
        let c = &self.surface.construction;
        // Steg som ikke spilles av ennå, kan ikke treffes.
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
        // Sporene ligger under objektene.
        if view == "graphics" {
            self.surface.traces.note_viewport(vp);
        }
        let hidden = self.step_hidden();
        let visible = |id| !hidden.contains(&id);
        list.items.extend(self.surface.traces.items(&self.surface.construction, vp, visible));
        let mut cache = self.surface.draw_cache.borrow_mut();
        let mut cache = cache.view(&self.surface.construction, view);
        list.items.extend(draw::objects(&self.surface.construction, vp, &mut cache, visible));
        list
    }

    // Forslag.

    pub fn suggestions(&self, id: u64) -> Vec<SuggestionDto> {
        self.surface
            .construction
            .suggestions(ObjectId(id))
            .into_iter()
            .filter_map(|s| SUGGESTIONS.iter().find(|(k, _)| *k == s))
            .map(|(_, key)| SuggestionDto { key: (*key).to_owned(), available: true })
            .collect()
    }

    /// Lag punktene et forslag gir; søket er det samme som den tilsvarende kommandoen gjør.
    pub fn apply_suggestion(&mut self, id: u64, key: &str) -> Result<SuggestionResult, Message> {
        self.end_gesture();
        let (suggestion, _) = SUGGESTIONS
            .iter()
            .find(|(_, k)| *k == key)
            .ok_or_else(|| msg!("rpc.unknownSuggestion", name = key))?;
        let id = ObjectId(id);
        let (from, to) = WHOLE_LINE;
        let created = self
            .surface
            .construction
            .apply_suggestion(id, *suggestion, from, to)
            .map_err(Reason::reason)?
            .len();
        let (found, incomplete) =
            self.surface.construction.suggestion_count_checked(id, *suggestion);
        Ok(SuggestionResult {
            created,
            found,
            searched: self.surface.construction.suggestion_limit(id, *suggestion),
            incomplete,
        })
    }

    /// Den symbolske motoren økten bruker.
    pub(crate) fn cas(&self) -> &SymbolicCas {
        &self.cas
    }
}

mod active;
mod owned;
pub(crate) use owned::MAKES_OBJECTS;
mod rows;
mod slider;
mod storage;
mod surface;
#[cfg(test)]
pub(crate) mod tests;
mod tools;
