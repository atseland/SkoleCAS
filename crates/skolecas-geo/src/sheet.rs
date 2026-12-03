//! Regnearket som del av konstruksjonen.
//!
//! Arket ligger i tilstanden sammen med objektene, så det har samme angrelogg og
//! innholdsnummer. Referanser går begge veier: en formel kan bruke objekter (`=a*2`), og et
//! objekt kan bruke celler (`P = (A1, B1)`). Sirkler som går gjennom begge avvises; sirkler
//! innad i arket vises av arket selv. Et navn som `A1` leses som et objekt hvis det finnes et
//! med det navnet, og ellers som cellen.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use skolecas_expr::{Env, Expr, ParseContext};
use skolecas_sheet::{CellRef, Sheet, SheetPatch, Value};

use crate::construction::{State, parse_context};
use crate::expression::{self, GeoEnv};
use crate::text::Renamed;
use crate::{Construction, GeoError, GeoObject, ObjectId, ObjectKind};

/// Flest vekslinger mellom celler og objekter i én omregning.
const MAX_ROUNDS: usize = 64;
/// Smaleste og bredeste kolonne, i piksler.
const WIDTHS: std::ops::RangeInclusive<u16> = 32..=800;

/// Regnearket og det grensesnittet har valgt for det. Delt til det endres, så angreloggen
/// ikke kopierer arket ved hver endring av et objekt.
#[derive(Debug, Clone, Default)]
pub(crate) struct SheetData {
    sheet: Arc<Sheet>,
    /// Kolonne → bredde i piksler, for kolonner brukeren har endret.
    widths: Arc<BTreeMap<u16, u16>>,
    /// Navnene og typene formlene sist ble tolket med; `None` før arket har fått noen.
    names: Option<Arc<Vec<(String, ObjectKind)>>>,
}

impl SheetData {
    pub(crate) fn shared(&self) -> Arc<Sheet> {
        Arc::clone(&self.sheet)
    }

    /// Gjør `self` (tilstanden før et steg) klar for angreloggen: arket byttes mot lappen som
    /// gjør arket i `after` tilbake til det.
    pub(crate) fn detach(&mut self, after: &SheetData) -> Option<SheetPatch> {
        let patch =
            (!Arc::ptr_eq(&self.sheet, &after.sheet)).then(|| after.sheet.patch_to(&self.sheet));
        self.sheet = Arc::default();
        patch
    }

    /// Det motsatte: hent arket fra `current`, bruk lappen og gi lappen tilbake.
    pub(crate) fn attach(
        &mut self,
        current: &mut SheetData,
        patch: Option<SheetPatch>,
    ) -> Option<SheetPatch> {
        let mut sheet = std::mem::take(&mut current.sheet);
        let back = patch.map(|p| Arc::make_mut(&mut sheet).apply_patch(p));
        self.sheet = sheet;
        back
    }
}

impl PartialEq for SheetData {
    fn eq(&self, other: &Self) -> bool {
        self.widths == other.widths
            && (Arc::ptr_eq(&self.sheet, &other.sheet) || self.sheet.same_content(&other.sheet))
    }
}

/// Innholdet i en celle slik det lagres.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetCell {
    pub cell: CellRef,
    pub input: String,
    pub format: skolecas_sheet::CellFormat,
}

impl State {
    /// Har regnearket innhold?
    pub(crate) fn has_cells(&self) -> bool {
        self.sheet.sheet.cells().next().is_some()
    }
}

/// Cellen et navn viser til når ingen objekter heter det.
pub(crate) fn cell_name(name: &str) -> Option<CellRef> {
    CellRef::from_symbol(name)
}

pub(crate) fn refers_to_cell(state: &State, name: &str) -> bool {
    cell_name(name).is_some() && !state.names.contains_key(name)
}

/// Cellen som tall: tomme celler og feil er udefinerte, tekst er ikke et tall.
pub(crate) fn cell_value(state: &State, name: &str) -> Option<f64> {
    match state.sheet.sheet.value(cell_name(name)?) {
        Value::Number(v) => Some(*v),
        Value::Empty | Value::Error(_) => Some(f64::NAN),
        Value::Text(_) => None,
    }
}

/// Gjør cellenavnene i teksten kjent for parseren, så `B12` leses som ett navn.
pub(crate) fn define_cells(ctx: &mut ParseContext, text: &str) {
    let bytes = text.as_bytes();
    let mut previous = ' ';
    for (at, c) in text.char_indices() {
        let starts = c.is_ascii_uppercase() && !(previous.is_alphabetic() || previous == '_');
        previous = c;
        if !starts {
            continue;
        }
        let letters = bytes[at..].iter().take_while(|b| b.is_ascii_uppercase()).count();
        let digits = bytes[at + letters..].iter().take_while(|b| b.is_ascii_digit()).count();
        let end = at + letters + digits;
        let rest = &text[end..];
        let whole = !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '\''));
        let name = &text[at..end];
        if digits > 0 && whole && !rest.trim_start().starts_with('(') && cell_name(name).is_some() {
            ctx.define_variable(name);
        }
    }
}

/// Kan teksten ha cellereferanser? En stor bokstav fulgt av et siffer, uten annet imellom enn
/// flere store bokstaver.
pub(crate) fn may_use_cells(text: &str) -> bool {
    let mut upper = false;
    text.bytes().any(|b| {
        let found = upper && b.is_ascii_digit();
        upper = b.is_ascii_uppercase();
        found
    })
}

/// Cellene et objekt leser direkte.
fn cells_of(state: &State, id: ObjectId) -> Vec<CellRef> {
    let Some(expr) = state.objects.get(&id).and_then(|o| o.definition.expr()) else {
        return Vec::new();
    };
    expression::free_names(expr)
        .iter()
        .filter(|n| !state.names.contains_key(*n))
        .filter_map(|n| cell_name(n))
        .collect()
}

/// Cellene et objekt viser til noe sted: i definisjonen, i en tekst, i vilkåret eller i fargen.
/// Til forskjell fra [`cells_of`] er ikke alle disse avhengigheter, men alle må flyttes med arket.
fn mentioned_cells(state: &State, object: &GeoObject) -> BTreeSet<CellRef> {
    fn collect(expr: &Expr, out: &mut BTreeSet<String>) {
        if let Expr::Text(template) = expr {
            out.extend(crate::text::names(template));
        }
        expr.children().into_iter().for_each(|e| collect(e, out));
    }
    let mut names = BTreeSet::new();
    for expr in object.expressions() {
        names.extend(expression::free_names(expr));
        collect(expr, &mut names);
    }
    names.iter().filter(|n| !state.names.contains_key(*n)).filter_map(|n| cell_name(n)).collect()
}

/// Flytt referansene til cellene i alt et objekt viser til. Et vilkår eller en farge som viser
/// til en slettet celle, faller bort, slik objektet ellers vises når noe vilkåret bruker slettes.
fn shift_object(object: &mut GeoObject, map: &impl Fn(&str) -> Option<Option<CellRef>>) {
    if let Some(expr) = object.definition.expr_mut() {
        shift_references(expr, map);
    }
    let lost =
        |expr: &Expr| expression::free_names(expr).iter().any(|n| matches!(map(n), Some(None)));
    let look = &mut object.style.look;
    if look.condition.as_ref().is_some_and(lost) {
        look.condition = None;
    }
    if look.color_rule.as_ref().is_some_and(|r| r.channels().iter().any(lost)) {
        look.color_rule = None;
    }
    if let Some(condition) = &mut look.condition {
        shift_references(condition, map);
    }
    for channel in look.color_rule.iter_mut().flat_map(|r| r.channels_mut()) {
        shift_references(channel, map);
    }
}

fn readers(state: &State) -> HashMap<ObjectId, Vec<CellRef>> {
    state
        .objects
        .keys()
        .filter_map(|&id| {
            let cells = cells_of(state, id);
            (!cells.is_empty()).then_some((id, cells))
        })
        .collect()
}

/// Et objekt med et cellenavn kan ikke overta navnet mens andre objekter leser cellen.
pub(crate) fn check_names(state: &State) -> Result<(), GeoError> {
    let named: Vec<(&String, ObjectId)> = state
        .names
        .iter()
        .filter(|(n, _)| cell_name(n).is_some())
        .map(|(n, id)| (n, *id))
        .collect();
    for (name, id) in named {
        let stale = state.objects.values().any(|o| {
            !o.parents.contains(&id)
                && o.definition.expr().is_some_and(|e| expression::free_names(e).contains(name))
        });
        if stale {
            return Err(GeoError::NameInUse(name.clone()));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Node {
    Object(ObjectId),
    Cell(CellRef),
}

fn successors(state: &State, node: Node) -> Vec<Node> {
    match node {
        Node::Object(id) => {
            let parents = state.objects.get(&id).map(|o| o.parents.as_slice()).unwrap_or_default();
            parents
                .iter()
                .map(|p| Node::Object(*p))
                .chain(cells_of(state, id).into_iter().map(Node::Cell))
                .collect()
        }
        Node::Cell(c) => {
            let sheet = &state.sheet.sheet;
            let Some((cells, ranges, external)) = sheet.precedents(c) else { return Vec::new() };
            let mut out: Vec<Node> = cells.iter().map(|c| Node::Cell(*c)).collect();
            if !ranges.is_empty() {
                out.extend(
                    sheet.cells().filter(|c| ranges.iter().any(|r| r.contains(*c))).map(Node::Cell),
                );
            }
            out.extend(
                external.iter().filter_map(|n| state.names.get(n)).map(|id| Node::Object(*id)),
            );
            out
        }
    }
}

/// Går det en sirkel gjennom både objekter og celler? Tarjans algoritme uten rekursjon.
fn mixed_cycle(state: &State, roots: impl IntoIterator<Item = ObjectId>) -> bool {
    struct Visit {
        node: usize,
        next: usize,
    }
    let mut index: HashMap<Node, usize> = HashMap::new();
    let mut nodes: Vec<Node> = Vec::new();
    let mut edges: Vec<Vec<Node>> = Vec::new();
    let mut low: Vec<usize> = Vec::new();
    let mut on_stack: Vec<bool> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for root in roots {
        let mut pending = Some(Node::Object(root));
        let mut path: Vec<Visit> = Vec::new();
        loop {
            if let Some(node) = pending.take()
                && !index.contains_key(&node)
            {
                let n = nodes.len();
                index.insert(node, n);
                nodes.push(node);
                edges.push(successors(state, node));
                low.push(n);
                on_stack.push(true);
                stack.push(n);
                path.push(Visit { node: n, next: 0 });
            }
            let Some(visit) = path.last_mut() else { break };
            let v = visit.node;
            if let Some(&to) = edges[v].get(visit.next) {
                visit.next += 1;
                match index.get(&to) {
                    Some(&w) if on_stack[w] => low[v] = low[v].min(w),
                    Some(_) => {}
                    None => pending = Some(to),
                }
                continue;
            }
            path.pop();
            if let Some(parent) = path.last() {
                let p = parent.node;
                low[p] = low[p].min(low[v]);
            }
            if low[v] == v {
                let (mut objects, mut cells) = (false, false);
                while let Some(w) = stack.pop() {
                    on_stack[w] = false;
                    match nodes[w] {
                        Node::Object(_) => objects = true,
                        Node::Cell(_) => cells = true,
                    }
                    if w == v {
                        break;
                    }
                }
                if objects && cells {
                    return true;
                }
            }
        }
    }
    false
}

/// Kan endringen ha laget en ny sirkel? Nye verdier alene kan ikke det, så draing av glidere
/// slipper å gå gjennom grafen.
fn references_changed(before: &State, after: &State) -> bool {
    before.sheet != after.sheet
        || before.objects.len() != after.objects.len()
        || after.objects.values().any(|o| {
            before.objects.get(&o.id).is_none_or(|old| {
                if Arc::ptr_eq(old, o) {
                    return false;
                }
                old.name != o.name
                    || old.kind != o.kind
                    || old.parents != o.parents
                    || old.definition != o.definition
                        && cells_of(before, o.id) != cells_of(after, o.id)
            })
        })
}

fn names_and_kinds(state: &State) -> Vec<(String, ObjectKind)> {
    state.objects.values().map(|o| (o.name.clone(), o.kind)).collect()
}

/// Har arket allerede navnene og typene i `state`?
fn names_current(state: &State) -> bool {
    state.sheet.names.as_deref().is_some_and(|known| {
        known.len() == state.objects.len()
            && known
                .iter()
                .zip(state.objects.values())
                .all(|((n, k), o)| *n == o.name && *k == o.kind)
    })
}

/// Regn om arket med objektene i `state` som eksterne navn.
fn with_sheet<T>(state: &mut State, f: impl FnOnce(&mut Sheet, &dyn Env) -> T) -> T {
    // Funksjoner kan lese celler under utregningen; de ser arket slik det var.
    let mut next = Arc::clone(&state.sheet.sheet);
    let out = f(Arc::make_mut(&mut next), &GeoEnv::new(state));
    state.sheet.sheet = next;
    out
}

/// Tolk formlene på nytt hvis objektnavnene eller typene er endret. Også et tomt ark må få
/// navnene, så den første formelen som skrives, tolkes med dem.
fn sync_names(state: &mut State) {
    if names_current(state) {
        return;
    }
    let names = names_and_kinds(state);
    let context = parse_context(names.iter().map(|(n, k)| (n.as_str(), *k)));
    with_sheet(state, |sheet, env| {
        sheet.set_parse_context(context, env);
    });
    state.sheet.names = Some(Arc::new(names));
}

fn changed_cells(before: &Sheet, after: &Sheet) -> BTreeSet<CellRef> {
    before.cells().chain(after.cells()).filter(|c| before.value(*c) != after.value(*c)).collect()
}

/// Navnene på objekter som er laget, endret eller fjernet, og alt som bygger på dem.
fn changed_names(before: &State, after: &State) -> BTreeSet<String> {
    let mut changed = Vec::new();
    let mut names = BTreeSet::new();
    for o in after.objects.values() {
        match before.objects.get(&o.id) {
            Some(old) if Arc::ptr_eq(old, o) => {}
            Some(old) if old.name == o.name && old.value == o.value => {
                if old.definition != o.definition {
                    changed.push(o.id);
                }
            }
            old => {
                changed.push(o.id);
                names.extend(old.map(|o| o.name.clone()));
            }
        }
    }
    for old in before.objects.values() {
        if !after.objects.contains_key(&old.id) {
            names.insert(old.name.clone());
        }
    }
    names.extend(
        after
            .closure(&changed)
            .iter()
            .filter_map(|id| after.objects.get(id))
            .map(|o| o.name.clone()),
    );
    names
}

/// Etter en endring: regn om celler og objekter som viser til hverandre til alt stemmer.
pub(crate) fn settle(before: &State, after: &mut State) -> Result<(), GeoError> {
    check_names(after)?;
    let empty = |s: &State| s.sheet.sheet.cells().next().is_none();
    if empty(before) && empty(after) {
        return Ok(());
    }
    let rewired = references_changed(before, after);
    sync_names(after);
    // Hvilke objekter som leser celler, trengs ikke før noe krever det.
    let mut reading: Option<HashMap<ObjectId, Vec<CellRef>>> = None;
    if rewired
        && !after.sheet.sheet.external_names().is_empty()
        && mixed_cycle(after, reading.insert(readers(after)).keys().copied())
    {
        return Err(GeoError::Cycle);
    }
    // Uten navn utenfor arket kan ingen objekter påvirke cellene.
    let mut names = match after.sheet.sheet.external_names().is_empty() {
        true => BTreeSet::new(),
        false => changed_names(before, after),
    };
    let mut seen = Arc::clone(&before.sheet.sheet);
    for _ in 0..MAX_ROUNDS {
        let used: Vec<&str> = {
            let external = after.sheet.sheet.external_names();
            names.iter().map(String::as_str).filter(|n| external.contains(n)).collect()
        };
        if !used.is_empty() {
            with_sheet(after, |sheet, env| {
                sheet.recalculate_external(used, env);
            });
        }
        if Arc::ptr_eq(&seen, &after.sheet.sheet) {
            break;
        }
        let reading = reading.get_or_insert_with(|| readers(after));
        if reading.is_empty() {
            break;
        }
        let dirty = changed_cells(&seen, &after.sheet.sheet);
        seen = Arc::clone(&after.sheet.sheet);
        let affected: Vec<ObjectId> = reading
            .iter()
            .filter(|(_, cells)| cells.iter().any(|c| dirty.contains(c)))
            .map(|(id, _)| *id)
            .collect();
        if affected.is_empty() {
            break;
        }
        let closure = after.closure(&affected);
        names = BTreeSet::new();
        for id in after.ordered(&closure) {
            after.refresh(id);
            names.extend(after.objects.get(&id).map(|o| o.name.clone()));
        }
    }
    Ok(())
}

/// Etter at vinkelenheten er byttet: regn om celler og objekter til de stemmer overens.
pub(crate) fn recalculate(state: &mut State) {
    for _ in 0..MAX_ROUNDS {
        let before = Arc::clone(&state.sheet.sheet);
        with_sheet(state, |sheet, env| {
            sheet.recalculate(env);
        });
        for id in state.topological_order() {
            state.refresh(id);
        }
        if changed_cells(&before, &state.sheet.sheet).is_empty() {
            break;
        }
    }
}

/// Hvor en celle havner når rader eller kolonner settes inn eller slettes.
fn shifted(cell: CellRef, rows: bool, delete: bool, at: u16, count: u16) -> Option<CellRef> {
    let index = if rows { cell.row() } else { cell.col() };
    let moved = if index < at {
        index
    } else if !delete {
        index.checked_add(count)?
    } else if index < at.saturating_add(count) {
        return None;
    } else {
        index - count
    };
    if rows { CellRef::new(cell.col(), moved) } else { CellRef::new(moved, cell.row()) }
}

/// Flytt cellereferansene i et objektuttrykk. En referanse til en slettet celle blir udefinert.
fn shift_references(expr: &mut Expr, map: &impl Fn(&str) -> Option<Option<CellRef>>) {
    match expr {
        Expr::Symbol(name) => match map(name) {
            Some(Some(cell)) => *name = cell.to_string(),
            Some(None) => {
                *expr = Expr::binary(skolecas_expr::BinaryOp::Div, Expr::int(0), Expr::int(0));
            }
            None => {}
        },
        Expr::Text(template) => {
            *template = crate::text::rewrite_names(template, &|name| match map(name) {
                Some(Some(cell)) => Renamed::To(cell.to_string()),
                Some(None) => Renamed::Gone,
                None => Renamed::Keep,
            });
        }
        other => other.children_mut().into_iter().for_each(|e| shift_references(e, map)),
    }
}

impl Construction {
    /// Regnearket i dokumentet.
    pub fn sheet(&self) -> &Sheet {
        &self.state.sheet.sheet
    }

    /// Kolonnene med annen bredde enn standard, i piksler.
    pub fn column_widths(&self) -> &BTreeMap<u16, u16> {
        &self.state.sheet.widths
    }

    /// Endre arket, med objektene som eksterne navn. Ett angresteg; ved feil endres ingenting.
    pub fn edit_sheet<T>(
        &mut self,
        f: impl FnOnce(&mut Sheet, &dyn Env) -> Result<T, GeoError>,
    ) -> Result<T, GeoError> {
        self.edit(|state| {
            sync_names(state);
            with_sheet(state, f)
        })
    }

    pub fn set_column_width(&mut self, col: u16, width: Option<u16>) -> Result<(), GeoError> {
        self.edit(|state| {
            let widths = Arc::make_mut(&mut state.sheet.widths);
            match width {
                Some(w) => widths.insert(col, w.clamp(*WIDTHS.start(), *WIDTHS.end())),
                None => widths.remove(&col),
            };
            Ok(())
        })
    }

    /// Sett inn eller slett rader (`rows`) eller kolonner. Formler og objekter som viser til
    /// cellene følger med.
    pub fn shift_sheet(
        &mut self,
        rows: bool,
        delete: bool,
        at: u16,
        count: u16,
    ) -> Result<(), GeoError> {
        self.edit(|state| {
            sync_names(state);
            // Objektene må flyttes før arket regnes om, mens referansene ennå er kjent.
            let reading = readers(state);
            let mentions: Vec<(ObjectId, BTreeSet<CellRef>)> = state
                .objects
                .values()
                .map(|o| (o.id, mentioned_cells(state, o)))
                .filter(|(_, cells)| !cells.is_empty())
                .collect();
            with_sheet(state, |sheet, env| match (rows, delete) {
                (true, false) => sheet.insert_rows(at, count, env),
                (true, true) => sheet.delete_rows(at, count, env),
                (false, false) => sheet.insert_cols(at, count, env),
                (false, true) => sheet.delete_cols(at, count, env),
            })
            .map_err(|_| GeoError::InvalidDefinition("innholdet får ikke plass i regnearket"))?;
            if !rows {
                let widths = std::mem::take(Arc::make_mut(&mut state.sheet.widths));
                let moved = widths.into_iter().filter_map(|(col, w)| {
                    let to = shifted(CellRef::new(col, 0)?, false, delete, at, count)?;
                    Some((to.col(), w))
                });
                state.sheet.widths = Arc::new(moved.collect());
            }
            for (id, cells) in &mentions {
                let map = |name: &str| {
                    let cell = cell_name(name).filter(|c| cells.contains(c))?;
                    Some(shifted(cell, rows, delete, at, count))
                };
                shift_object(state.get_mut(*id)?, &map);
            }
            let ids: Vec<ObjectId> = reading.keys().copied().collect();
            for id in state.ordered(&state.closure(&ids)) {
                state.refresh(id);
            }
            Ok(())
        })
    }

    /// Cellene i arket på lagringsform.
    pub fn export_sheet(&self) -> Vec<SheetCell> {
        let sheet = self.sheet();
        sheet
            .cells()
            .map(|cell| SheetCell {
                cell,
                input: sheet.input(cell).to_owned(),
                format: sheet.format(cell),
            })
            .collect()
    }

    /// Fyll arket etter lasting av objektene. Angreloggen tømmes.
    pub fn import_sheet(
        &mut self,
        cells: Vec<SheetCell>,
        widths: BTreeMap<u16, u16>,
    ) -> Result<(), GeoError> {
        for (col, width) in widths {
            self.set_column_width(col, Some(width))?;
        }
        self.edit_sheet(|sheet, env| {
            for c in &cells {
                sheet.set_format(c.cell, c.format);
            }
            sheet.set_many(cells.iter().map(|c| (c.cell, c.input.as_str())), env);
            Ok(())
        })?;
        self.clear_history();
        Ok(())
    }
}
