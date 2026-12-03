//! Tilstanden til ett åpent dokument.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use skolecas_expr::{Expr, Span, parse_with, to_latex, to_text};

use crate::format::number_expr;
use crate::store::{
    COORDINATES, Object, PALETTE, Range, StoreEnv, check, context, error, find, is_circular,
    literal,
};
use crate::{
    CasMode, CasResult, CasRowDto, DocumentState, DrawList, Engines, ErrorDto, InputResult,
    ObjectDto, ObjectKind, ObjectPatch, SavedCasRow, SavedDocument, SavedObject, SuggestionDto,
    ToolClick, Viewport, cas_rows, draw, grid,
};

/// Flest angresteg som huskes.
const MAX_UNDO: usize = 200;
/// Navn på funksjoner, i den rekkefølgen de deles ut.
const FUNCTION_NAMES: &str = "fghpqrsuvw";
const POINT_NAMES: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// `e` og `i` er konstanter, `x`, `y`, `z` koordinater.
const NUMBER_NAMES: &str = "abcdkmnt";
const DEFAULT_LINE_WIDTH: f32 = 2.25;

/// Alt som angres og lagres.
#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    objects: Vec<Object>,
    cas: Vec<SavedCasRow>,
}

#[derive(Debug, Clone)]
struct Snapshot {
    state: State,
    /// Skiller innholdet fra andre versjoner, så vi vet om det er lagret.
    version: u64,
}

pub struct Session {
    current: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    saved_version: u64,
    last_version: u64,
    last_id: u64,
    /// Pågående dra-bevegelse: (objekt, bevegelse). Alle stegene i den angres samlet.
    gesture: Option<(u64, u64)>,
    path: Option<PathBuf>,
    engines: Engines,
}

impl Default for Session {
    fn default() -> Self {
        Self::with_engines(Engines::default())
    }
}

fn input_error(e: ErrorDto, text: &str) -> InputResult {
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

/// Første ledige navn: en av bokstavene, ellers med indeks (`f_1`).
fn free_name(letters: &str, taken: &BTreeSet<String>) -> String {
    (0..)
        .flat_map(|round| {
            letters.chars().map(move |c| match round {
                0 => c.to_string(),
                _ => format!("{c}_{round}"),
            })
        })
        .find(|name| !taken.contains(name))
        .expect("uendelig mange navn")
}

fn names(objects: &[Object]) -> BTreeSet<String> {
    objects.iter().filter_map(Object::name).map(str::to_owned).collect()
}

/// Gi uttrykk uten navn den formen de lagres i: `x^2` blir `f(x) = x^2`, og `(1, 2)` blir
/// `A = (1, 2)`. `keep` er navnet objektet hadde fra før.
fn normalize(expr: Expr, objects: &[Object], keep: Option<&str>) -> Expr {
    let uses_x = |e: &Expr| e.free_symbols().contains("x") && find(objects, "x").is_none();
    let define = |name: String, params: Option<Vec<String>>, value: Expr| Expr::Assign {
        name,
        params,
        value: Box::new(value),
    };
    let x = || Some(vec!["x".to_owned()]);
    match expr {
        Expr::Assign { name, params: None, value }
            if uses_x(&value)
                && name != "x"
                && !matches!(
                    *value,
                    Expr::Equation { .. } | Expr::Relation { .. } | Expr::Tuple(_) | Expr::List(_)
                ) =>
        {
            define(name, x(), *value)
        }
        e @ (Expr::Assign { .. }
        | Expr::Equation { .. }
        | Expr::Relation { .. }
        | Expr::Text(_)) => e,
        Expr::Tuple(items) if items.len() == 2 => {
            let name = keep.map_or_else(|| free_name(POINT_NAMES, &names(objects)), str::to_owned);
            define(name, None, Expr::Tuple(items))
        }
        e @ (Expr::List(_) | Expr::Tuple(_) | Expr::Matrix(_) | Expr::Interval { .. }) => e,
        e if uses_x(&e) => {
            let name = keep.map_or_else(
                || {
                    let mut taken = names(objects);
                    taken.extend(e.free_symbols());
                    free_name(FUNCTION_NAMES, &taken)
                },
                str::to_owned,
            );
            define(name, x(), e)
        }
        e => e,
    }
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_engines(engines: Engines) -> Self {
        Session {
            current: Snapshot { state: State::default(), version: 0 },
            undo: Vec::new(),
            redo: Vec::new(),
            saved_version: 0,
            last_version: 0,
            last_id: 0,
            gesture: None,
            path: None,
            engines,
        }
    }

    fn objects_ref(&self) -> &[Object] {
        &self.current.state.objects
    }

    /// Ta i bruk en ny tilstand, med ett angresteg per kall eller per dra-bevegelse.
    fn commit(&mut self, state: State, gesture: Option<(u64, u64)>) {
        if state == self.current.state {
            return;
        }
        self.last_version += 1;
        let previous =
            std::mem::replace(&mut self.current, Snapshot { state, version: self.last_version });
        if gesture.is_none() || gesture != self.gesture {
            self.undo.push(previous);
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
        }
        self.gesture = gesture;
        self.redo.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.current, previous));
        self.gesture = None;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.current, next));
        self.gesture = None;
        true
    }

    pub fn document_state(&self) -> DocumentState {
        DocumentState {
            name: self
                .path
                .as_deref()
                .and_then(Path::file_stem)
                .map(|s| s.to_string_lossy().into_owned()),
            dirty: self.current.version != self.saved_version,
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
        }
    }

    fn new_object(&mut self, expr: Expr, objects: &[Object]) -> Object {
        self.last_id += 1;
        let mut object = Object {
            id: self.last_id,
            expr,
            visible: true,
            exact: false,
            color: PALETTE[objects.len() % PALETTE.len()].to_owned(),
            line_width: DEFAULT_LINE_WIDTH,
            range: Range::default(),
        };
        if let Some(value) = object.free_number() {
            object.range.include(value);
        }
        object
    }

    /// Lag en glider med verdien 1 for hvert navn i `expr` som ikke er definert.
    fn add_sliders(&mut self, objects: &mut Vec<Object>, index: usize) {
        let params = objects[index].params().unwrap_or_default().to_vec();
        let own = objects[index].name().map(str::to_owned);
        let missing: Vec<String> = objects[index]
            .expr
            .free_symbols()
            .into_iter()
            .filter(|s| {
                !COORDINATES.contains(&s.as_str())
                    && !params.contains(s)
                    && own.as_ref() != Some(s)
                    && find(objects, s).is_none()
            })
            .collect();
        for (offset, name) in missing.into_iter().enumerate() {
            let expr = Expr::Assign { name, params: None, value: Box::new(Expr::int(1)) };
            let slider = self.new_object(expr, objects);
            objects.insert(index + 1 + offset, slider);
        }
    }

    fn parse_input(&self, text: &str) -> Result<Expr, Box<InputResult>> {
        parse_with(text, &context(self.objects_ref())).map_err(|e| {
            let Span { start, end } = e.span;
            Box::new(InputResult::Error {
                code: "parse".to_owned(),
                name: None,
                message: e.message,
                start: utf16(text, start),
                end: utf16(text, end),
            })
        })
    }

    /// Tolk en inntasting og legg den til. En ny definisjon av et navn erstatter den gamle.
    pub fn eval_input(&mut self, text: &str) -> InputResult {
        let expr = match self.parse_input(text) {
            Ok(expr) => expr,
            Err(result) => return *result,
        };
        let mut state = self.current.state.clone();
        let expr = normalize(expr, &state.objects, None);
        let existing = match &expr {
            Expr::Assign { name, .. } => {
                state.objects.iter().position(|o| o.name() == Some(name.as_str()))
            }
            _ => None,
        };
        let index = match existing {
            Some(index) => {
                let object = &mut state.objects[index];
                object.expr = expr;
                if let Some(value) = object.free_number() {
                    object.range.include(value);
                }
                index
            }
            None => {
                let object = self.new_object(expr, &state.objects);
                state.objects.push(object);
                state.objects.len() - 1
            }
        };
        if is_circular(&state.objects, &state.objects[index]) {
            return input_error(error("circular", state.objects[index].name()), text);
        }
        self.add_sliders(&mut state.objects, index);
        let id = state.objects[index].id;
        self.commit(state, None);
        self.ok(id)
    }

    fn ok(&self, id: u64) -> InputResult {
        match self.object(id) {
            Some(object) => InputResult::Ok { object: Box::new(object) },
            None => input_error(error("notFound", None), ""),
        }
    }

    fn index(&self, id: u64) -> Option<usize> {
        self.objects_ref().iter().position(|o| o.id == id)
    }

    /// Endre definisjon eller innstillinger. Ved feil endres ingenting.
    pub fn update_object(&mut self, id: u64, patch: ObjectPatch) -> InputResult {
        let source = patch.text.as_deref().unwrap_or_default();
        let Some(index) = self.index(id) else {
            return input_error(error("notFound", None), source);
        };
        let mut state = self.current.state.clone();
        if let Some(text) = &patch.text {
            let expr = match self.parse_input(text) {
                Ok(expr) => expr,
                Err(result) => return *result,
            };
            let others: Vec<Object> =
                state.objects.iter().filter(|o| o.id != id).cloned().collect();
            let keep = state.objects[index].name().filter(|n| find(&others, n).is_none());
            let expr = normalize(expr, &others, keep);
            if let Expr::Assign { name, .. } = &expr
                && find(&others, name).is_some()
            {
                return input_error(error("nameTaken", Some(name)), text);
            }
            state.objects[index].expr = expr;
            if is_circular(&state.objects, &state.objects[index]) {
                return input_error(error("circular", state.objects[index].name()), text);
            }
        }
        let object = &mut state.objects[index];
        object.visible = patch.visible.unwrap_or(object.visible);
        object.exact = patch.exact.unwrap_or(object.exact);
        if let Some(color) = patch.color.filter(|c| PALETTE.contains(&c.as_str())) {
            object.color = color;
        }
        if let Some(width) = patch.line_width.filter(|w| w.is_finite()) {
            object.line_width = width.clamp(0.5, 12.0);
        }
        let range = Range {
            min: patch.slider_min.unwrap_or(object.range.min),
            max: patch.slider_max.unwrap_or(object.range.max),
            step: patch.slider_step.unwrap_or(object.range.step),
        };
        if range != object.range {
            if !range.is_valid() {
                return input_error(error("invalidRange", None), source);
            }
            object.range = range;
            if let Some(value) = object.free_number()
                && !(range.min..=range.max).contains(&value)
            {
                set_number(object, value.clamp(range.min, range.max), 12);
            }
        }
        if let Some(value) = object.free_number() {
            object.range.include(value);
        }
        if patch.text.is_some() {
            self.add_sliders(&mut state.objects, index);
        }
        self.commit(state, None);
        self.ok(id)
    }

    pub fn delete_object(&mut self, id: u64) -> bool {
        let Some(index) = self.index(id) else {
            return false;
        };
        let mut state = self.current.state.clone();
        state.objects.remove(index);
        self.commit(state, None);
        true
    }

    /// Kopi av et objekt, med nytt navn.
    pub fn duplicate_object(&mut self, id: u64) -> InputResult {
        let Some(index) = self.index(id) else {
            return input_error(error("notFound", None), "");
        };
        let mut state = self.current.state.clone();
        let mut copy = state.objects[index].clone();
        let letters = match copy.kind() {
            ObjectKind::Function => FUNCTION_NAMES,
            ObjectKind::Point => POINT_NAMES,
            _ => NUMBER_NAMES,
        };
        if let Expr::Assign { name, params, .. } = &mut copy.expr {
            let mut taken = names(&state.objects);
            taken.extend(params.iter().flatten().cloned());
            taken.extend(state.objects[index].expr.free_symbols());
            *name = free_name(letters, &taken);
        }
        self.last_id += 1;
        copy.id = self.last_id;
        copy.color = PALETTE[state.objects.len() % PALETTE.len()].to_owned();
        state.objects.insert(index + 1, copy);
        let id = self.last_id;
        self.commit(state, None);
        self.ok(id)
    }

    /// Flytt en glider. Kall med samme `gesture` angres samlet.
    pub fn set_slider(&mut self, id: u64, value: f64, gesture: Option<u64>) -> bool {
        let Some(index) = self.index(id) else {
            return false;
        };
        if !value.is_finite() || self.objects_ref()[index].free_number().is_none() {
            return false;
        }
        let mut state = self.current.state.clone();
        let object = &mut state.objects[index];
        let snapped = object.range.snap(value);
        let decimals = object.range.decimals();
        set_number(object, snapped, decimals);
        self.commit(state, gesture.map(|g| (id, g)));
        true
    }

    /// Dra et fritt punkt. `units_per_px` bestemmer hvor mange desimaler koordinatene får.
    pub fn move_point(
        &mut self,
        id: u64,
        x: f64,
        y: f64,
        units_per_px: f64,
        gesture: Option<u64>,
    ) -> bool {
        let Some(index) = self.index(id) else {
            return false;
        };
        if !(x.is_finite() && y.is_finite()) || !self.objects_ref()[index].draggable() {
            return false;
        }
        let decimals = if units_per_px.is_finite() && units_per_px > 0.0 {
            (-units_per_px.log10()).ceil().clamp(0.0, 12.0) as usize
        } else {
            2
        };
        let mut state = self.current.state.clone();
        if let Expr::Assign { value, .. } = &mut state.objects[index].expr {
            **value = Expr::Tuple(vec![number_expr(x, decimals), number_expr(y, decimals)]);
        }
        self.commit(state, gesture.map(|g| (id, g)));
        true
    }

    fn dto(&self, object: &Object) -> ObjectDto {
        let all = self.objects_ref();
        let kind = object.kind();
        let mut problem = check(all, object);
        let mut decimal_value = None;
        let numeric = matches!(
            kind,
            ObjectKind::Number | ObjectKind::Point | ObjectKind::List | ObjectKind::Expression
        );
        // Tall som står rett ut i definisjonen trenger ingen verdi ved siden av.
        let written_out = match object.value() {
            Expr::Tuple(v) | Expr::List(v) => v.iter().all(|c| literal(c).is_some()),
            other => literal(other).is_some(),
        };
        if problem.is_none()
            && numeric
            && !written_out
            && !matches!(object.value(), Expr::Relation { .. } | Expr::Matrix(_))
        {
            match StoreEnv::new(all).value(object.value()) {
                Ok(value) => decimal_value = Some(value.dto()),
                Err(e) => problem = Some(crate::store::eval_error(&e)),
            }
        }
        let exact_value = self
            .engines
            .cas
            .simplify(object.value())
            .filter(|simple| simple != object.value())
            .map(|e| crate::ValueDto { text: to_text(&e), latex: to_latex(&e) });
        ObjectDto {
            id: object.id,
            name: object.name().map(str::to_owned),
            kind,
            text: to_text(&object.expr),
            latex: to_latex(&object.expr),
            visible: object.visible,
            color: object.color.clone(),
            line_width: object.line_width,
            exact: object.exact,
            exact_value,
            decimal_value,
            slider: object.slider(),
            error: problem,
        }
    }

    pub fn object(&self, id: u64) -> Option<ObjectDto> {
        self.objects_ref().iter().find(|o| o.id == id).map(|o| self.dto(o))
    }

    pub fn objects(&self) -> Vec<ObjectDto> {
        self.objects_ref().iter().map(|o| self.dto(o)).collect()
    }

    /// Tegnelisten for en visning.
    pub fn draw_list(&self, view: &str, vp: &Viewport) -> DrawList {
        match view {
            "graphics" | "graphics2" => {
                let mut list = grid::grid(vp);
                if !list.items.is_empty() {
                    let sampler = self.engines.sampler.as_ref();
                    list.items.extend(draw::objects(self.objects_ref(), sampler, vp));
                    list.items.extend(self.engines.geometry.draw(vp));
                }
                list
            }
            _ => DrawList::default(),
        }
    }

    pub fn suggestions(&self, id: u64) -> Vec<SuggestionDto> {
        self.objects_ref()
            .iter()
            .find(|o| o.id == id)
            .map(|o| self.engines.analyzer.suggestions(o.kind()))
            .unwrap_or_default()
    }

    pub fn tool_click(&mut self, click: &ToolClick) {
        self.engines.geometry.tool_click(click);
    }

    pub fn cas_rows(&self) -> Vec<CasRowDto> {
        cas_rows::evaluate(&self.current.state.cas, self.objects_ref(), self.engines.cas.as_ref())
    }

    /// Skriv rad `row` (fra 1) og regn den ut. Et nummer etter siste rad legger til en ny.
    pub fn cas_eval(&mut self, row: usize, text: &str, mode: CasMode) -> CasResult {
        let mut state = self.current.state.clone();
        let row = row.clamp(1, state.cas.len() + 1);
        if let Err(e) = cas_rows::parse_row(text, row, &state.objects) {
            return CasResult::Error {
                start: utf16(text, e.span.start),
                end: utf16(text, e.span.end),
                code: e.code,
                name: e.name,
                message: e.message,
            };
        }
        let saved = SavedCasRow { input: text.to_owned(), mode };
        match state.cas.get_mut(row - 1) {
            Some(existing) => *existing = saved,
            None => state.cas.push(saved),
        }
        self.commit(state, None);
        CasResult::Ok { row: Box::new(self.cas_rows().swap_remove(row - 1)) }
    }

    /// Fjern en CAS-rad. Radene etter får nye numre.
    pub fn cas_delete(&mut self, row: usize) -> bool {
        if row == 0 || row > self.current.state.cas.len() {
            return false;
        }
        let mut state = self.current.state.clone();
        state.cas.remove(row - 1);
        self.commit(state, None);
        true
    }

    /// Regn ut uten å lagre noe (kalkulatoren).
    pub fn calculate(&self, text: &str) -> CasResult {
        let rows = [SavedCasRow { input: text.to_owned(), mode: CasMode::Numeric }];
        if let Err(e) = cas_rows::parse_row(text, 1, self.objects_ref()) {
            return CasResult::Error {
                start: utf16(text, e.span.start),
                end: utf16(text, e.span.end),
                code: e.code,
                name: e.name,
                message: e.message,
            };
        }
        let mut result = cas_rows::evaluate(&rows, self.objects_ref(), self.engines.cas.as_ref());
        CasResult::Ok { row: Box::new(result.swap_remove(0)) }
    }

    /// Innholdet i den formen det lagres.
    pub fn export(&self) -> SavedDocument {
        SavedDocument {
            objects: self
                .objects_ref()
                .iter()
                .map(|o| SavedObject {
                    text: to_text(&o.expr),
                    visible: o.visible,
                    exact: o.exact,
                    color: o.color.clone(),
                    line_width: o.line_width,
                    slider: o.slider().map(|s| (s.min, s.max, s.step)),
                })
                .collect(),
            cas: self.current.state.cas.clone(),
        }
    }

    /// Erstatt innholdet med et lagret dokument. Angrehistorikken tømmes.
    pub fn import(&mut self, document: &SavedDocument) -> Result<(), String> {
        let mut state = State { objects: Vec::new(), cas: document.cas.clone() };
        // Første runde finner navnene, slik at andre runde kan lese dem som hele ord.
        let mut ctx = skolecas_expr::ParseContext::new();
        for saved in &document.objects {
            if let Ok(Expr::Assign { name, params, .. }) = parse_with(&saved.text, &ctx) {
                match params {
                    Some(_) => ctx.define_function(name),
                    None => ctx.define_variable(name),
                }
            }
        }
        for saved in &document.objects {
            let expr = parse_with(&saved.text, &ctx).map_err(|e| e.message)?;
            let mut object = self.new_object(expr, &state.objects);
            object.visible = saved.visible;
            object.exact = saved.exact;
            object.color.clone_from(&saved.color);
            object.line_width = saved.line_width;
            if let Some((min, max, step)) = saved.slider {
                let range = Range { min, max, step };
                if range.is_valid() {
                    object.range = range;
                }
            }
            state.objects.push(object);
        }
        self.last_version += 1;
        self.current = Snapshot { state, version: self.last_version };
        self.saved_version = self.last_version;
        self.undo.clear();
        self.redo.clear();
        self.gesture = None;
        Ok(())
    }

    /// Lagre til `path`, eller dit dokumentet sist ble lagret.
    pub fn save(&mut self, path: Option<PathBuf>) -> Result<(), String> {
        let path = path.or_else(|| self.path.clone()).unwrap_or_else(|| "dokument.skcas".into());
        self.engines.storage.save(&path, &self.export())?;
        self.path = Some(path);
        self.saved_version = self.current.version;
        self.gesture = None;
        Ok(())
    }

    pub fn open(&mut self, path: PathBuf) -> Result<(), String> {
        let document = self.engines.storage.load(&path)?;
        self.import(&document)?;
        self.path = Some(path);
        Ok(())
    }
}

fn set_number(object: &mut Object, value: f64, decimals: usize) {
    if let Expr::Assign { value: slot, .. } = &mut object.expr {
        **slot = number_expr(value, decimals);
    }
}

#[cfg(test)]
mod tests;
