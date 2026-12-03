//! Konstruksjonen: objektene, avhengighetsgrafen, endringer og angrelogg.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

use skolecas_expr::{
    Env, Expr, Number, ParseContext, ParseError, UnaryOp, eval_f64, parse_stored, parse_with,
};
use skolecas_num::Viewport;

use crate::command::{self, command_names};
use crate::compute::{self, analyze};
use crate::defer::{self, DeferPolicy, Deferral};
use crate::expression::{self, CURVE, GeoEnv};
use crate::graph;
use crate::history::{Entry, Snapshot};
use crate::naming::{auto_name, is_valid_name, name_error};
use crate::sheet::{self, SheetData};
use crate::{
    Definition, GeoError, GeoValue, Labeling, ObjectId, ObjectKind, Point2, SliderSpec, Style,
    modes,
};

/// Hvor mange angresteg som tas vare på.
const HISTORY_LIMIT: usize = 200;

/// Et objekt i konstruksjonen. Endres bare gjennom [`Construction`].
#[derive(Debug, Clone, PartialEq)]
pub struct GeoObject {
    pub id: ObjectId,
    pub name: String,
    pub definition: Definition,
    pub kind: ObjectKind,
    pub value: GeoValue,
    pub style: Style,
    /// Hjelpeobjekt: kan skjules i algebrafeltet.
    pub auxiliary: bool,
    pub slider: Option<SliderSpec>,
    pub(crate) parents: Vec<ObjectId>,
    /// Svaret fra den symbolske motoren, for definisjoner med CAS-kommandoer.
    pub(crate) derived: Option<Result<Expr, String>>,
    // --- named ---
    /// Brukeren har gitt likningen eller ulikheten navnet; da skrives den `k: …`.
    pub(crate) named: bool,
    // --- ufullstendige søk ---
    /// Et numerisk søk bak verdien kunne ikke se alle løsningene.
    pub(crate) incomplete: bool,
}

impl GeoObject {
    /// Alle uttrykkene objektet har: i definisjonen, i vilkåret og i fargen.
    pub(crate) fn expressions(&self) -> impl Iterator<Item = &Expr> {
        self.definition.expr().into_iter().chain(self.style.look.expressions())
    }

    // --- ufullstendige søk ---
    /// Verdien kommer fra et numerisk søk på en graf som svinger tettere enn søket kan se, så det
    /// kan mangle løsninger (og numrene på løsningene kan være forskjøvet).
    pub fn search_incomplete(&self) -> bool {
        self.incomplete
    }

    /// Objektene verdien avhenger av direkte.
    pub fn parents(&self) -> &[ObjectId] {
        &self.parents
    }

    /// Uttrykket verdien regnes ut fra: svaret fra den symbolske motoren når definisjonen har
    /// CAS-kommandoer, ellers uttrykket i definisjonen. `None` når kommandoen ikke ga noe svar.
    pub fn effective_expr(&self) -> Option<&Expr> {
        match &self.derived {
            Some(result) => result.as_ref().ok(),
            None => self.definition.expr(),
        }
    }

    /// Svaret fra den symbolske motoren, eller meldingen om hvorfor det mangler.
    pub fn symbolic_result(&self) -> Option<Result<&Expr, &str>> {
        self.derived.as_ref().map(|r| r.as_ref().map_err(String::as_str))
    }

    /// Kan flyttes med [`Construction::drag_point`].
    pub fn is_draggable_point(&self) -> bool {
        !self.style.look.fixed
            && matches!(
                self.definition,
                Definition::FreePoint { .. }
                    | Definition::PointOnObject { .. }
                    | Definition::PointAtDistance { .. }
            )
            // --- inline --- et punkt på en skrevet kurve dras langs den.
            || !self.style.look.fixed
                && matches!(&self.definition, Definition::Inline(d) if d.is_point_on_object())
    }
}

/// En tekstrad som hører til dokumentet uten å være et objekt (en CAS-rad). Den følger med i
/// angreloggen, men konstruksjonen tolker den ikke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRow {
    pub input: String,
    /// Fritt merke fra eieren av raden, f.eks. operasjonen.
    pub tag: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct State {
    /// Delt mellom tilstandene i angreloggen; et objekt kopieres først når det endres.
    pub objects: BTreeMap<ObjectId, Arc<GeoObject>>,
    pub(crate) names: Arc<BTreeMap<String, ObjectId>>,
    /// Navnene på de midlertidige objektene i en kladd (se [`crate::inline`]), holdt utenfor
    /// `names` så kladden deler navnetabellen. Tom ellers.
    pub(crate) temporary_names: BTreeMap<String, ObjectId>,
    pub(crate) rows: Vec<TextRow>,
    /// Vinkelenheten verdiene er regnet ut med.
    pub(crate) degrees: bool,
    /// Regnearket; se [`crate::sheet`].
    pub(crate) sheet: SheetData,
    // --- probability ---
    pub(crate) panels: BTreeMap<String, String>,
    // --- /probability ---
    /// Utsatte symbolske utregninger; ikke en del av innholdet.
    pub(crate) deferred: Deferral,
    // --- locus ---
    /// Hva hvert geometrisk sted sist ble regnet ut av; ikke en del av innholdet.
    pub(crate) loci: BTreeMap<ObjectId, Arc<crate::locus::Memo>>,
}

impl PartialEq for State {
    fn eq(&self, other: &Self) -> bool {
        self.degrees == other.degrees
            && self.objects.len() == other.objects.len()
            && self
                .objects
                .iter()
                .zip(&other.objects)
                .all(|((a, x), (b, y))| a == b && (Arc::ptr_eq(x, y) || x == y))
            && (Arc::ptr_eq(&self.names, &other.names) || self.names == other.names)
            && self.rows == other.rows
            && self.sheet == other.sheet
            && self.panels == other.panels
    }
}

impl State {
    pub fn get(&self, id: ObjectId) -> Result<&GeoObject, GeoError> {
        self.objects.get(&id).map(|o| &**o).ok_or(GeoError::UnknownObject(id))
    }

    pub(crate) fn get_mut(&mut self, id: ObjectId) -> Result<&mut GeoObject, GeoError> {
        self.objects.get_mut(&id).map(Arc::make_mut).ok_or(GeoError::UnknownObject(id))
    }

    pub(crate) fn id_of(&self, name: &str) -> Option<ObjectId> {
        self.names.get(name).or_else(|| self.temporary_names.get(name)).copied()
    }

    pub fn by_name(&self, name: &str) -> Result<&GeoObject, GeoError> {
        self.id_of(name)
            .and_then(|id| self.objects.get(&id))
            .map(|o| &**o)
            .ok_or_else(|| GeoError::UnknownName(name.to_owned()))
    }

    fn children(&self) -> BTreeMap<ObjectId, Vec<ObjectId>> {
        let mut out: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        for o in self.objects.values() {
            for p in &o.parents {
                out.entry(*p).or_default().push(o.id);
            }
        }
        out
    }

    /// `roots` og alt som avhenger av dem.
    pub(crate) fn closure(&self, roots: &[ObjectId]) -> BTreeSet<ObjectId> {
        let children = self.children();
        let mut seen = BTreeSet::new();
        let mut stack = roots.to_vec();
        while let Some(id) = stack.pop() {
            if seen.insert(id) {
                stack.extend(children.get(&id).into_iter().flatten());
            }
        }
        seen
    }

    /// Alle objekter med foreldre foran barn; ellers i opprettelsesrekkefølge.
    pub fn topological_order(&self) -> Vec<ObjectId> {
        let children = self.children();
        let mut waiting: BTreeMap<ObjectId, usize> =
            self.objects.values().map(|o| (o.id, o.parents.len())).collect();
        let mut ready: BTreeSet<ObjectId> =
            waiting.iter().filter(|(_, n)| **n == 0).map(|(id, _)| *id).collect();
        let mut order = Vec::with_capacity(self.objects.len());
        while let Some(id) = ready.pop_first() {
            order.push(id);
            for child in children.get(&id).into_iter().flatten() {
                if let Some(n) = waiting.get_mut(child) {
                    *n -= 1;
                    if *n == 0 {
                        ready.insert(*child);
                    }
                }
            }
        }
        debug_assert_eq!(order.len(), self.objects.len(), "avhengighetsgrafen har en sykel");
        order
    }

    pub(crate) fn ordered(&self, set: &BTreeSet<ObjectId>) -> Vec<ObjectId> {
        self.topological_order().into_iter().filter(|id| set.contains(id)).collect()
    }

    pub(crate) fn refresh(&mut self, id: ObjectId) {
        let Some(object) = self.objects.get(&id).cloned() else { return };
        // --- locus --- samples med egne regler for bildebudsjettet.
        if let Definition::Locus { point, driver } = object.definition {
            drop(object);
            crate::locus::refresh(self, id, point, driver);
            return;
        }
        // Objektet skrives bare når noe er nytt, så uendrede objekter forblir delt.
        let derived = defer::derive(self, &object);
        drop(object);
        if let Some(derived) = derived
            && self.objects.get(&id).is_some_and(|o| o.derived != derived)
            && let Ok(object) = self.get_mut(id)
        {
            object.derived = derived;
        }
        let Some((value, incomplete)) =
            self.objects.get(&id).map(|o| graph::watching(|| compute::evaluate(self, o)))
        else {
            return;
        };
        if self.objects.get(&id).is_some_and(|o| o.value != value || o.incomplete != incomplete)
            && let Ok(object) = self.get_mut(id)
        {
            object.value = value;
            object.incomplete = incomplete;
        }
    }

    /// Regn ut `changed` og alt som avhenger av dem på nytt.
    pub(crate) fn recompute(&mut self, changed: &[ObjectId]) {
        let _searches = graph::SharedSearches::begin();
        for id in self.affected(changed) {
            self.refresh(id);
        }
    }

    /// `roots` og alt som avhenger av dem, med foreldre foran barn. Ser bare på den delen av
    /// grafen som berøres, så et drag ikke sorterer hele konstruksjonen.
    fn affected(&self, roots: &[ObjectId]) -> Vec<ObjectId> {
        let children = self.children();
        let mut set = BTreeSet::new();
        let mut stack = roots.to_vec();
        while let Some(id) = stack.pop() {
            if set.insert(id) {
                stack.extend(children.get(&id).into_iter().flatten());
            }
        }
        let mut waiting: BTreeMap<ObjectId, usize> = set
            .iter()
            .map(|id| {
                let parents =
                    self.objects.get(id).map(|o| o.parents.as_slice()).unwrap_or_default();
                (*id, parents.iter().filter(|p| set.contains(p)).count())
            })
            .collect();
        let mut ready: BTreeSet<ObjectId> =
            waiting.iter().filter(|(_, n)| **n == 0).map(|(id, _)| *id).collect();
        let mut order = Vec::with_capacity(set.len());
        while let Some(id) = ready.pop_first() {
            order.push(id);
            for child in children.get(&id).into_iter().flatten() {
                if let Some(n) = waiting.get_mut(child) {
                    *n -= 1;
                    if *n == 0 {
                        ready.insert(*child);
                    }
                }
            }
        }
        debug_assert_eq!(order.len(), set.len(), "avhengighetsgrafen har en sykel");
        order
    }

    /// Valider definisjonen til `id` på nytt (etter at navn eller typer er endret).
    pub(crate) fn reanalyze(&mut self, id: ObjectId) -> Result<(), GeoError> {
        let analysis = analyze(self, &self.get(id)?.definition)?;
        let object = self.get_mut(id)?;
        object.kind = analysis.kind;
        object.parents = analysis.parents;
        Ok(())
    }

    /// Definisjonen slik den skrives: `f(x) = x^2`, `M = Midtpunkt(A, B)`, `y = 2x + 1`.
    pub(crate) fn definition_expr(&self, id: ObjectId) -> Result<Expr, GeoError> {
        let object = self.get(id)?;
        let named = |value: Expr| Expr::Assign {
            name: object.name.clone(),
            params: None,
            value: Box::new(value),
        };
        Ok(match &object.definition {
            Definition::FreePoint { x, y } => named(Expr::Tuple(vec![literal(*x)?, literal(*y)?])),
            Definition::Expression(expr) => match expr {
                Expr::Assign { .. } => expr.clone(),
                // --- named --- likninger og ulikheter uten eget navn står for seg selv.
                other if !object.named && expression::is_region(other) => other.clone(),
                other => named(other.clone()),
            },
            other => named(
                command::describe(self, other)
                    .ok_or(GeoError::InvalidDefinition("definisjonen kan ikke skrives"))?,
            ),
        })
    }
}

fn is_free(def: &Definition) -> bool {
    matches!(def, Definition::FreePoint { .. } | Definition::PointOnObject { .. })
        // --- inline ---
        || matches!(def, Definition::Inline(d) if d.is_point_on_object())
        // --- 3d ---
        || crate::space::is_free_point(def)
}

/// Fjern tilordningshodet fra `navn = verdi`, og gjør et tallpar (`(1, -2)`) til et fritt punkt.
pub(crate) fn normalize(definition: Definition) -> Definition {
    let Definition::Expression(mut expr) = definition else { return definition };
    if let Expr::Assign { params: None, value, .. } = expr {
        expr = *value;
    }
    if let Expr::Tuple(items) = &expr
        && let [x, y] = items.as_slice()
        && let (Some(x), Some(y)) = (literal_value(x), literal_value(y))
    {
        return Definition::FreePoint { x, y };
    }
    Definition::Expression(expr)
}

pub(crate) fn literal_value(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Number(n) => Some(n.to_f64()),
        Expr::Unary { op: UnaryOp::Neg, expr } => literal_value(expr).map(|v| -v),
        _ => None,
    }
}

/// Tallet skrevet slik parseren ville laget det.
pub(crate) fn literal(value: f64) -> Result<Expr, GeoError> {
    if value < 0.0 {
        return Ok(Expr::negate(literal(-value)?));
    }
    if value.fract() == 0.0 && value < 1e15 {
        return Ok(Expr::int(value as i64));
    }
    Number::decimal(value)
        .map(Expr::Number)
        .ok_or(GeoError::InvalidDefinition("tallene må være endelige"))
}

/// En dynamisk konstruksjon.
#[derive(Debug, Clone, Default)]
pub struct Construction {
    pub(crate) state: State,
    /// Økes bare; id-er gjenbrukes aldri, heller ikke etter angring.
    pub(crate) next_id: u64,
    /// Nummeret på gjeldende innhold; angring henter tilbake det gamle nummeret.
    revision: u64,
    last_revision: u64,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    groups: Vec<Snapshot>,
    /// Satt mens et dokument leses inn: ingen angrelogg eller tilbakerulling, siden en feil
    /// forkaster hele konstruksjonen.
    pub(crate) loading: bool,
    /// Dokumentvalg; de angres ikke.
    pub(crate) degrees: bool,
    pub(crate) labeling: Labeling,
}

impl Construction {
    pub fn new() -> Self {
        Self::default()
    }

    /// Nummeret på gjeldende innhold. Det endres ved hver endring og kommer tilbake ved angring,
    /// så eieren kan vite om innholdet er lagret.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Tekstradene i dokumentet.
    pub fn rows(&self) -> &[TextRow] {
        &self.state.rows
    }

    pub fn set_rows(&mut self, rows: Vec<TextRow>) {
        // Radene har ingen krav som kan feile.
        let _ = self.edit(|state| {
            state.rows = rows;
            Ok(())
        });
    }

    /// Definisjonen skrevet som uttrykk, se [`State::definition_expr`].
    pub fn definition_expr(&self, id: ObjectId) -> Result<Expr, GeoError> {
        self.state.definition_expr(id)
    }

    /// Polylinjene som tegner en funksjon, likning, ulikhet eller parameterkurve i utsnittet.
    pub fn curves(&self, id: ObjectId, view: &Viewport) -> Vec<Vec<(f64, f64)>> {
        graph::curves(&self.state, id, view)
    }

    /// Kopi uten historikk, brukt til forhåndsvisning.
    pub(crate) fn scratch(&self) -> Construction {
        Construction {
            state: self.state.clone(),
            next_id: self.next_id,
            degrees: self.degrees,
            labeling: self.labeling,
            ..Construction::default()
        }
    }

    // ---- Oppslag ------------------------------------------------------------------------------

    pub fn len(&self) -> usize {
        self.state.objects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.state.objects.is_empty()
    }

    pub fn get(&self, id: ObjectId) -> Option<&GeoObject> {
        self.state.objects.get(&id).map(|o| &**o)
    }

    pub fn value(&self, id: ObjectId) -> Option<&GeoValue> {
        self.get(id).map(|o| &o.value)
    }

    pub fn find(&self, name: &str) -> Option<ObjectId> {
        self.state.by_name(name).ok().map(|o| o.id)
    }

    /// Objektene i opprettelsesrekkefølge.
    pub fn objects(&self) -> impl Iterator<Item = &GeoObject> {
        self.state.objects.values().map(|o| &**o)
    }

    /// Viser objektet, eller noe det bygger på, et gammelt symbolsk svar?
    pub fn is_pending(&self, id: ObjectId) -> bool {
        let pending = &self.state.deferred.pending;
        if pending.is_empty() {
            return false;
        }
        let mut stack = vec![id];
        let mut seen = BTreeSet::new();
        while let Some(id) = stack.pop() {
            if pending.contains(&id) {
                return true;
            }
            if seen.insert(id) {
                stack.extend(self.state.objects.get(&id).into_iter().flat_map(|o| &o.parents));
            }
        }
        false
    }

    /// Rekkefølgen objektene kan gjenskapes i (foreldre før barn), f.eks. ved lagring.
    pub fn topological_order(&self) -> Vec<ObjectId> {
        self.state.topological_order()
    }

    /// Alt som forsvinner hvis `ids` slettes (objektene selv og alle avhengige).
    pub fn deletion_set(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let existing: Vec<ObjectId> =
            ids.iter().copied().filter(|id| self.state.objects.contains_key(id)).collect();
        self.state.ordered(&self.state.closure(&existing))
    }

    // ---- Uttrykk ------------------------------------------------------------------------------

    /// Parserkontekst der alle objektnavn, kommandoer og målefunksjoner er kjent. `x(A)` blir et
    /// kall når `A` er et punkt eller en vektor.
    pub fn parse_context(&self) -> ParseContext {
        let mut ctx = parse_context(self.objects().map(|o| (o.name.as_str(), o.kind)));
        // --- lists ---
        define_r_squared(&mut ctx, self.find("R2").is_some());
        ctx
    }

    /// Tolk en inntasting med konstruksjonens navn.
    pub fn parse(&self, text: &str) -> Result<Expr, ParseError> {
        let mut ctx = self.parse_context();
        if let Some(name) = command_head(text) {
            ctx.define_variable(name);
        }
        sheet::define_cells(&mut ctx, text);
        parse_with(text, &ctx)
    }

    /// Tolk kanonisk tekst fra en lagret fil, f.eks. et synlighetsvilkår.
    pub fn parse_stored(&self, text: &str) -> Result<Expr, ParseError> {
        let mut ctx = self.parse_context();
        sheet::define_cells(&mut ctx, text);
        parse_stored(text, &ctx)
    }

    /// Valider og regn ut et tall­uttrykk. `NaN` betyr udefinert.
    pub fn eval(&self, expr: &Expr) -> Result<f64, GeoError> {
        expression::check_numeric(&self.state, expr)?;
        eval_f64(expr, &self.env()).map_err(|e| GeoError::InvalidExpression(e.to_string()))
    }

    /// Verdien til et funksjonsobjekt, f.eks. ved plotting.
    pub fn eval_function(&self, id: ObjectId, args: &[f64]) -> Option<f64> {
        GeoEnv::new(&self.state).function(id, args)
    }

    /// Evaluatormiljø med konstruksjonens tall, funksjoner og målefunksjoner.
    pub fn env(&self) -> impl Env + '_ {
        GeoEnv::new(&self.state)
    }

    // ---- Historikk ----------------------------------------------------------------------------

    fn snapshot(&self) -> Snapshot {
        Snapshot { state: self.state.clone(), revision: self.revision }
    }

    /// Utfør en endring atomisk; ved feil er ingenting endret.
    pub(crate) fn edit<T>(
        &mut self,
        f: impl FnOnce(&mut State) -> Result<T, GeoError>,
    ) -> Result<T, GeoError> {
        if self.loading {
            let value = f(&mut self.state)?;
            self.last_revision += 1;
            self.revision = self.last_revision;
            return Ok(value);
        }
        self.state.deferred.spent = Duration::ZERO;
        let before = self.snapshot();
        // --- skall --- også en panic ruller endringen tilbake, før den går videre.
        let applied = panic::catch_unwind(AssertUnwindSafe(|| {
            let value = f(&mut self.state)?;
            let changed = before.state != self.state;
            if changed {
                // Celler og objekter som viser til hverandre holdes i takt.
                sheet::settle(&before.state, &mut self.state)?;
            }
            Ok((value, changed))
        }));
        match applied {
            Ok(Ok((v, changed))) => {
                if changed {
                    self.last_revision += 1;
                    self.revision = self.last_revision;
                    if self.groups.is_empty() {
                        self.commit(before);
                    }
                }
                Ok(v)
            }
            Ok(Err(e)) => {
                self.state = before.state;
                Err(e)
            }
            Err(payload) => {
                self.state = before.state;
                panic::resume_unwind(payload)
            }
        }
    }

    fn commit(&mut self, before: Snapshot) {
        self.undo.push(Entry::new(before, &self.state));
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Start en gruppe: alle endringer fram til [`Self::end_group`] blir ett angresteg
    /// (brukes f.eks. rundt en hel drabevegelse). Grupper kan nøstes.
    pub fn begin_group(&mut self) {
        self.groups.push(self.snapshot());
    }

    /// Start en interaktiv bevegelse (draing, glider, animasjon): en gruppe der symbolske
    /// utregninger kan utsettes til den avsluttes med [`Self::end_group`].
    pub fn begin_gesture(&mut self, policy: Option<DeferPolicy>) {
        self.begin_group();
        if self.groups.len() == 1 {
            self.state.deferred.active = policy;
        }
    }

    /// Regn ut det som er utsatt uten å avslutte bevegelsen, f.eks. med jevne mellomrom i en
    /// animasjon. `false` hvis ingenting ventet.
    pub fn refresh_pending(&mut self) -> bool {
        if self.state.deferred.pending.is_empty() {
            return false;
        }
        let policy = self.state.deferred.active;
        self.catch_up();
        self.state.deferred.active = policy;
        true
    }

    /// Regn ut det som er utsatt.
    fn catch_up(&mut self) {
        self.state.deferred.active = None;
        let waiting: Vec<ObjectId> =
            std::mem::take(&mut self.state.deferred.pending).into_iter().collect();
        if !waiting.is_empty() {
            // Bare verdier regnes ut, så endringen kan ikke avvises.
            let _ = self.edit(|state| {
                state.recompute(&waiting);
                Ok(())
            });
        }
    }

    pub fn end_group(&mut self) {
        if self.groups.len() == 1 {
            self.catch_up();
        }
        if let Some(before) = self.groups.pop()
            && self.groups.is_empty()
        {
            if before.state == self.state {
                self.revision = before.revision;
            } else {
                self.commit(before);
            }
        }
    }

    /// Forkast endringene i den innerste gruppen. Vinkelenheten hører ikke til endringene og
    /// gjelder fortsatt.
    pub fn cancel_group(&mut self) {
        self.restore_group();
        self.sync_mode();
    }

    /// Gå tilbake til tilstanden den innerste gruppen begynte med, uten å regne noe ut.
    fn restore_group(&mut self) {
        if let Some(before) = self.groups.pop() {
            self.state = before.state;
            self.revision = before.revision;
        }
    }

    // --- skall ---
    /// Forkast alle åpne grupper: tilstanden går tilbake til slik den var da den ytterste
    /// begynte. Til opprydding etter en panic, der gruppene aldri blir avsluttet. Regner ingenting
    /// ut, så den kan ikke feile på det samme en gang til.
    pub fn abandon_groups(&mut self) {
        self.groups.truncate(1);
        self.restore_group();
    }
    // --- /skall ---

    /// Utfør flere endringer som ett angresteg; ved feil er ingenting endret.
    pub fn transaction<T>(
        &mut self,
        f: impl FnOnce(&mut Construction) -> Result<T, GeoError>,
    ) -> Result<T, GeoError> {
        self.begin_group();
        let result = f(self);
        match &result {
            Ok(_) => self.end_group(),
            Err(_) => self.cancel_group(),
        }
        result
    }

    fn close_groups(&mut self) {
        while !self.groups.is_empty() {
            self.end_group();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.groups.first().is_some_and(|s| s.state != self.state)
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Angre siste steg. Åpne grupper avsluttes først.
    pub fn undo(&mut self) -> bool {
        self.close_groups();
        let Some(previous) = self.undo.pop() else { return false };
        // --- skall --- en kopi, så tilstanden står igjen hvis byttet får panic.
        let (state, revision, back) = previous.swap(self.state.clone(), self.revision);
        self.redo.push(back);
        (self.state, self.revision) = (state, revision);
        self.sync_mode();
        true
    }

    pub fn redo(&mut self) -> bool {
        self.close_groups();
        let Some(next) = self.redo.pop() else { return false };
        // --- skall --- en kopi, så tilstanden står igjen hvis byttet får panic.
        let (state, revision, back) = next.swap(self.state.clone(), self.revision);
        self.undo.push(back);
        (self.state, self.revision) = (state, revision);
        self.sync_mode();
        true
    }

    /// Tøm angreloggen, f.eks. etter innlasting av et dokument.
    pub fn clear_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.groups.clear();
    }

    // ---- Opprette og endre --------------------------------------------------------------------

    /// Legg til et objekt med automatisk navn. Et uttrykk skrevet som tilordning (`r = 2`,
    /// `A = (1, 2)`, `f(t) = t^2`) får navnet fra tilordningen.
    pub fn add(&mut self, definition: Definition) -> Result<ObjectId, GeoError> {
        let name = match &definition {
            Definition::Expression(Expr::Assign { name, .. }) => Some(name.clone()),
            _ => None,
        };
        self.insert(name, definition)
    }

    /// Legg til et objekt med et bestemt navn.
    pub fn add_named(&mut self, name: &str, definition: Definition) -> Result<ObjectId, GeoError> {
        self.insert(Some(name.to_owned()), definition)
    }

    pub(crate) fn insert(
        &mut self,
        name: Option<String>,
        definition: Definition,
    ) -> Result<ObjectId, GeoError> {
        let id = ObjectId(self.next_id + 1);
        self.insert_at(id, name, definition)?;
        Ok(id)
    }

    /// Sett inn med en bestemt id, som må være ledig.
    pub(crate) fn insert_at(
        &mut self,
        id: ObjectId,
        name: Option<String>,
        definition: Definition,
    ) -> Result<(), GeoError> {
        let mut definition = normalize(definition);
        let labeling = self.labeling;
        self.edit(|state| {
            if state.objects.contains_key(&id) {
                return Err(GeoError::InvalidDefinition("id-en er allerede i bruk"));
            }
            // Navnesjekk først, slik at en funksjon som viser til sitt eget navn avvises riktig.
            if let Some(name) = &name {
                if !is_valid_name(name) {
                    return Err(name_error(name));
                }
                if state.names.contains_key(name) {
                    return Err(GeoError::NameInUse(name.clone()));
                }
            }
            let analysis = analyze(state, &definition)?;
            let name = name.unwrap_or_else(|| {
                // Bildet av `A` under en avbildning heter `A'` når det er ledig.
                image_name(state, &definition)
                    .unwrap_or_else(|| auto_name(analysis.kind, |n| state.names.contains_key(n)))
            });
            set_function_name(definition.expr_mut(), &name);
            let object = GeoObject {
                id,
                name: name.clone(),
                style: labeling
                    .apply(analysis.kind, Style::for_kind(analysis.kind, is_free(&definition))),
                definition,
                kind: analysis.kind,
                value: GeoValue::Undefined,
                auxiliary: false,
                slider: None,
                parents: analysis.parents,
                derived: None,
                named: false,
                incomplete: false,
            };
            Arc::make_mut(&mut state.names).insert(name, id);
            state.objects.insert(id, Arc::new(object));
            state.refresh(id);
            Ok(())
        })?;
        self.next_id = self.next_id.max(id.0);
        Ok(())
    }

    pub fn add_point(&mut self, x: f64, y: f64) -> Result<ObjectId, GeoError> {
        self.add(Definition::FreePoint { x, y })
    }

    /// Legg til et fritt tall med glider.
    pub fn add_slider(
        &mut self,
        name: Option<&str>,
        value: f64,
        spec: SliderSpec,
    ) -> Result<ObjectId, GeoError> {
        if !spec.is_valid() || !value.is_finite() {
            return Err(GeoError::InvalidDefinition("ugyldige glidergrenser"));
        }
        let definition = Definition::Expression(literal(spec.snap(value))?);
        self.begin_group();
        let result = match name {
            Some(name) => self.add_named(name, definition),
            None => self.add(definition),
        }
        .and_then(|id| self.set_slider(id, Some(spec)).map(|()| id));
        match result {
            Ok(id) => {
                self.end_group();
                Ok(id)
            }
            Err(e) => {
                self.cancel_group();
                Err(e)
            }
        }
    }

    /// Endre grensene til en glider uten å runde verdien til steget; ligger den utenfor, flyttes
    /// den til nærmeste grense.
    pub fn set_slider_range(&mut self, id: ObjectId, spec: SliderSpec) -> Result<(), GeoError> {
        if !spec.is_valid() {
            return Err(GeoError::InvalidDefinition("ugyldige glidergrenser"));
        }
        self.edit(|state| {
            let current = free_number(state, id)?.value.as_number();
            state.get_mut(id)?.slider = Some(spec);
            match current {
                Some(v) if !(spec.min..=spec.max).contains(&v) => {
                    assign_number(state, id, v.clamp(spec.min, spec.max))
                }
                _ => Ok(()),
            }
        })
    }

    /// Gi et fritt tall en glider, eller fjern den. Verdien tilpasses grensene.
    pub fn set_slider(&mut self, id: ObjectId, spec: Option<SliderSpec>) -> Result<(), GeoError> {
        if spec.is_some_and(|s| !s.is_valid()) {
            return Err(GeoError::InvalidDefinition("ugyldige glidergrenser"));
        }
        self.edit(|state| {
            let object = free_number(state, id)?;
            let current = object.value.as_number();
            state.get_mut(id)?.slider = spec;
            match (spec, current) {
                (Some(spec), Some(v)) => assign_number(state, id, spec.snap(v)),
                _ => Ok(()),
            }
        })
    }

    /// Sett verdien til et fritt tall (vinkler i radianer). Glidere holder seg innenfor grensene.
    pub fn set_number(&mut self, id: ObjectId, value: f64) -> Result<(), GeoError> {
        if !value.is_finite() {
            return Err(GeoError::InvalidDefinition("tallene må være endelige"));
        }
        self.edit(|state| {
            let slider = free_number(state, id)?.slider;
            assign_number(state, id, slider.map_or(value, |s| s.snap(value)))
        })
    }

    /// Gi objektet en ny definisjon. Avhengige objekter beholdes og regnes ut på nytt.
    pub fn redefine(&mut self, id: ObjectId, definition: Definition) -> Result<(), GeoError> {
        let mut definition = normalize(definition);
        let labeling = self.labeling;
        self.edit(|state| {
            let old = state.get(id)?;
            let (old_kind, name) = (old.kind, old.name.clone());
            let old_default =
                labeling.apply(old.kind, Style::for_kind(old.kind, is_free(&old.definition)));
            let analysis = analyze(state, &definition)?;
            let downstream = state.closure(&[id]);
            if analysis.parents.iter().any(|p| downstream.contains(p)) {
                return Err(GeoError::Cycle);
            }
            set_function_name(definition.expr_mut(), &name);
            let object = state.get_mut(id)?;
            let new_default =
                labeling.apply(analysis.kind, Style::for_kind(analysis.kind, is_free(&definition)));
            if object.style == old_default {
                let visible = object.style.visible;
                object.style = Style { visible, ..new_default };
            } else if analysis.kind != old_kind {
                // Egne valg beholdes; fyll og etikett følger den nye typen.
                object.style.fill_opacity = new_default.fill_opacity;
            }
            object.definition = definition;
            object.kind = analysis.kind;
            object.parents = analysis.parents;
            if object.kind != ObjectKind::Number && object.kind != ObjectKind::Angle
                || !object.parents.is_empty()
            {
                object.slider = None;
            }
            // Avhengige objekter må fortsatt være gyldige, og kan arve en ny type.
            for dependent in state.ordered(&downstream) {
                if dependent != id {
                    state.reanalyze(dependent)?;
                }
            }
            state.recompute(&[id]);
            Ok(())
        })
    }

    /// Gi nytt navn. Uttrykk som viser til objektet oppdateres.
    pub fn rename(&mut self, id: ObjectId, new: &str) -> Result<(), GeoError> {
        self.edit(|state| {
            let old = state.get(id)?.name.clone();
            if old == new {
                return Ok(());
            }
            if !is_valid_name(new) {
                return Err(name_error(new));
            }
            if state.names.contains_key(new) {
                return Err(GeoError::NameInUse(new.to_owned()));
            }
            let dependents: Vec<ObjectId> =
                state.objects.values().filter(|o| o.parents.contains(&id)).map(|o| o.id).collect();
            for d in &dependents {
                if let Some(expr) = state.get_mut(*d)?.definition.expr_mut() {
                    expression::rename_references(expr, &old, new, &[])?;
                }
            }
            // Vilkår og farger er ikke avhengigheter, så alle objekter må ses gjennom.
            for object in state.objects.values_mut() {
                let look = &object.style.look;
                if look.condition.is_none() && look.color_rule.is_none() {
                    continue;
                }
                for expr in Arc::make_mut(object).style.look.expressions_mut() {
                    expression::rename_references(expr, &old, new, &[])?;
                }
            }
            let names = Arc::make_mut(&mut state.names);
            names.remove(&old);
            names.insert(new.to_owned(), id);
            let object = state.get_mut(id)?;
            object.name = new.to_owned();
            // --- named --- et valgt navn vises også for likninger.
            object.named = true;
            set_function_name(object.definition.expr_mut(), new);
            for d in dependents {
                state.reanalyze(d)?;
            }
            Ok(())
        })
    }

    /// Slett objektet og alt som avhenger av det. Returnerer det som ble fjernet.
    pub fn delete(&mut self, id: ObjectId) -> Result<Vec<ObjectId>, GeoError> {
        self.delete_many(&[id])
    }

    pub fn delete_many(&mut self, ids: &[ObjectId]) -> Result<Vec<ObjectId>, GeoError> {
        self.edit(|state| {
            for id in ids {
                state.get(*id)?;
            }
            let doomed = state.ordered(&state.closure(ids));
            for id in &doomed {
                if let Some(o) = state.objects.remove(id) {
                    Arc::make_mut(&mut state.names).remove(&o.name);
                    state.deferred.pending.remove(id);
                    state.loci.remove(id);
                }
            }
            Ok(doomed)
        })
    }

    pub fn set_style(&mut self, id: ObjectId, style: Style) -> Result<(), GeoError> {
        self.edit(|state| {
            state.get_mut(id)?.style = style;
            Ok(())
        })
    }

    // --- named ---
    /// Navnet er valgt av brukeren, så en likning skrives `k: …`.
    pub(crate) fn mark_named(&mut self, id: ObjectId) -> Result<(), GeoError> {
        let object = self.state.get(id)?;
        let equation =
            matches!(&object.definition, Definition::Expression(e) if expression::is_region(e));
        if object.named || !equation {
            return Ok(());
        }
        self.edit(|state| {
            state.get_mut(id)?.named = true;
            Ok(())
        })
    }

    pub fn set_visible(&mut self, id: ObjectId, visible: bool) -> Result<(), GeoError> {
        self.edit(|state| {
            state.get_mut(id)?.style.visible = visible;
            Ok(())
        })
    }

    pub fn set_auxiliary(&mut self, id: ObjectId, auxiliary: bool) -> Result<(), GeoError> {
        self.edit(|state| {
            state.get_mut(id)?.auxiliary = auxiliary;
            Ok(())
        })
    }

    // ---- Draing -------------------------------------------------------------------------------

    /// Kan objektet flyttes, enten som punkt eller ved å flytte punktene det hviler på?
    pub fn is_movable(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else { return false };
        if object.kind == ObjectKind::Point {
            return object.is_draggable_point();
        }
        if object.kind == ObjectKind::Text {
            return modes::movable_text(object);
        }
        if object.style.look.fixed {
            return false;
        }
        let mut movers = BTreeSet::new();
        collect_movers(&self.state, id, &mut movers) && !movers.is_empty()
    }

    /// Dra et fritt punkt, et punkt på et objekt (projiseres på bæreren) eller endepunktet til et
    /// linjestykke med fast lengde (dreies). Legg hele bevegelsen i en gruppe for ett angresteg.
    pub fn drag_point(&mut self, id: ObjectId, x: f64, y: f64) -> Result<(), GeoError> {
        let target = Point2::new(x, y);
        if !target.is_finite() {
            return Err(GeoError::InvalidDefinition("tallene må være endelige"));
        }
        if self.state.get(id)?.style.look.fixed {
            return Err(GeoError::NotDraggable);
        }
        self.edit(|state| {
            move_point(state, id, target)?;
            state.recompute(&[id]);
            Ok(())
        })
    }

    /// Forskyv et helt objekt ved å flytte de frie punktene det er bygget på. Virker bare når alle
    /// punktene objektet hviler på er frie; ellers [`GeoError::NotDraggable`].
    pub fn drag_object(&mut self, id: ObjectId, dx: f64, dy: f64) -> Result<(), GeoError> {
        let delta = Point2::new(dx, dy);
        if !delta.is_finite() {
            return Err(GeoError::InvalidDefinition("tallene må være endelige"));
        }
        let object = self.state.get(id)?;
        if object.kind == ObjectKind::Point {
            let Some(p) = object.value.as_point().filter(|_| object.is_draggable_point()) else {
                return Err(GeoError::NotDraggable);
            };
            return self.drag_point(id, p.x + dx, p.y + dy);
        }
        if object.kind == ObjectKind::Text {
            return self.edit(|state| modes::move_text(state, id, dx, dy));
        }
        if object.style.look.fixed {
            return Err(GeoError::NotDraggable);
        }
        let mut movers = BTreeSet::new();
        if !collect_movers(&self.state, id, &mut movers) || movers.is_empty() {
            return Err(GeoError::NotDraggable);
        }
        self.edit(|state| {
            let movers: Vec<ObjectId> = movers.into_iter().collect();
            for m in &movers {
                if let Definition::FreePoint { x, y } = &mut state.get_mut(*m)?.definition {
                    *x += dx;
                    *y += dy;
                }
            }
            state.recompute(&movers);
            Ok(())
        })
    }
}

/// Samle de frie punktene som må flyttes for å forskyve `id`. `false` hvis noe holder objektet fast.
fn collect_movers(state: &State, id: ObjectId, movers: &mut BTreeSet<ObjectId>) -> bool {
    let Ok(object) = state.get(id) else { return false };
    if matches!(object.definition, Definition::Expression(_) | Definition::Inline(_)) {
        return false;
    }
    object.definition.object_parents().iter().all(|p| match state.get(*p) {
        Ok(parent) if parent.kind == ObjectKind::Point => collect_point(state, *p, movers),
        Ok(_) => collect_movers(state, *p, movers),
        Err(_) => false,
    })
}

fn collect_point(state: &State, id: ObjectId, movers: &mut BTreeSet<ObjectId>) -> bool {
    if state.get(id).is_ok_and(|o| o.style.look.fixed) {
        return false;
    }
    match state.get(id).map(|o| &o.definition) {
        Ok(Definition::FreePoint { .. }) => {
            movers.insert(id);
            true
        }
        // Endepunktet med fast avstand følger med startpunktet.
        Ok(Definition::PointAtDistance { from, .. }) => collect_point(state, *from, movers),
        _ => false,
    }
}

fn move_point(state: &mut State, id: ObjectId, target: Point2) -> Result<(), GeoError> {
    // --- inline ---
    if let Definition::Inline(def) = &state.get(id)?.definition {
        let moved = crate::inline::dragged(state, def, target).ok_or(GeoError::NotDraggable)?;
        state.get_mut(id)?.definition = Definition::Inline(moved);
        return Ok(());
    }
    let new_param = match &state.get(id)?.definition {
        Definition::FreePoint { .. } => None,
        Definition::PointOnObject { object, .. } => {
            compute::project(&state.get(*object)?.value, target)
        }
        Definition::PointAtDistance { from, angle, .. } => {
            let object = state.get(id)?;
            let anchor = state.get(*from)?.value.as_point();
            let length =
                object.definition.expr().and_then(|e| eval_f64(e, &GeoEnv::new(state)).ok());
            Some(match (anchor, length) {
                (Some(a), Some(len)) if !a.coincides(target) => {
                    let towards = if len < 0.0 { a - target } else { target - a };
                    towards.angle()
                }
                _ => *angle,
            })
        }
        _ => return Err(GeoError::NotDraggable),
    };
    match &mut state.get_mut(id)?.definition {
        Definition::FreePoint { x, y } => (*x, *y) = (target.x, target.y),
        Definition::PointOnObject { param, .. } => *param = new_param.unwrap_or(*param),
        Definition::PointAtDistance { angle, .. } => *angle = new_param.unwrap_or(*angle),
        _ => {}
    }
    Ok(())
}

pub(crate) fn free_number(state: &State, id: ObjectId) -> Result<&GeoObject, GeoError> {
    let o = state.get(id)?;
    let number = matches!(o.kind, ObjectKind::Number | ObjectKind::Angle);
    let written = matches!(o.definition, Definition::Expression(_)) && o.derived.is_none();
    if number && o.parents.is_empty() && written { Ok(o) } else { Err(GeoError::NotFreeNumber) }
}

fn assign_number(state: &mut State, id: ObjectId, value: f64) -> Result<(), GeoError> {
    let expr = if state.get(id)?.kind == ObjectKind::Angle {
        Expr::unary(UnaryOp::Degree, literal(value.to_degrees())?)
    } else {
        literal(value)?
    };
    let object = state.get_mut(id)?;
    // Behold skrivemåten når verdien ikke endres.
    let unchanged = object.value.as_number() == Some(value);
    if !unchanged {
        object.definition = Definition::Expression(expr);
        state.recompute(&[id]);
    }
    Ok(())
}

fn set_function_name(expr: Option<&mut Expr>, new: &str) {
    if let Some(Expr::Assign { name, .. }) = expr {
        *name = new.to_owned();
    }
}

fn image_name(state: &State, def: &Definition) -> Option<String> {
    let source = match def {
        Definition::PolygonVertex { polygon, index } => {
            // Hjørnet i bildet av en mangekant får navnet til det tilsvarende hjørnet med merke.
            let object = image_source(state, &state.get(*polygon).ok()?.definition)?;
            let Definition::Polygon { points } = &state.get(object).ok()?.definition else {
                return None;
            };
            state.get(*points.get(*index)?).ok()?
        }
        other => state.get(image_source(state, other)?).ok()?,
    };
    let name = format!("{}'", source.name);
    (is_valid_name(&name) && !state.names.contains_key(&name)).then_some(name)
}

// --- inline ---
/// Som [`transformed_source`], også når avbildningen har skrevne argumenter, `Speil(A, y = x)`.
pub(crate) fn image_source(state: &State, def: &Definition) -> Option<ObjectId> {
    let Definition::Inline(inline) = def else { return transformed_source(def) };
    if !matches!(inline.tool(), "Reflect" | "Rotate" | "Translate" | "Dilate") {
        return None;
    }
    match inline.arguments().first()? {
        Expr::Symbol(name) => state.by_name(name).ok().map(|o| o.id),
        _ => None,
    }
}
// --- /inline ---

/// Objektet en avbildning lager et bilde av.
pub(crate) fn transformed_source(def: &Definition) -> Option<ObjectId> {
    match def {
        Definition::Reflect { object, .. }
        | Definition::Rotate { object, .. }
        | Definition::Translate { object, .. }
        | Definition::Dilate { object, .. } => Some(*object),
        _ => None,
    }
}

/// Parserkontekst for objekter med gitte navn og typer.
pub(crate) fn parse_context<'a>(
    objects: impl IntoIterator<Item = (&'a str, ObjectKind)>,
) -> ParseContext {
    // --- kommandonavn --- kommandoene kjennes uansett store og små bokstaver.
    let mut ctx = crate::names::command_context();
    // --- ode --- `K0 (1 + r)` er et produkt så lenge `K0` ikke er en funksjon.
    ctx.read_numbered_names_as_factors();
    // --- /ode ---
    // --- probability ---
    crate::distributions::flag_names().for_each(|name| ctx.define_variable(name));
    skolecas_num::distribution_command_names().for_each(|name| ctx.define_function(name));
    // --- /probability ---
    // `x` og `y` utelates: `x(A)` blir et kall når `A` er et punkt, ellers multiplikasjon.
    let hooks = expression::hook_names().filter(|n| !expression::COORDINATES.contains(n));
    // --- ode ---
    crate::ode::names().for_each(|name| ctx.define_function(name));
    // --- /ode ---
    // --- dynamics ---
    crate::actions::names().for_each(|name| ctx.define_function(name));
    for name in hooks.chain(command_names()).chain(CURVE).chain(expression::TEXT) {
        ctx.define_function(name);
    }
    for (name, kind) in objects {
        match kind {
            ObjectKind::Function => ctx.define_function(name),
            ObjectKind::Point | ObjectKind::Vector => ctx.define_point(name),
            // --- 3d ---
            ObjectKind::Point3 | ObjectKind::Vector3 => ctx.define_point(name),
            _ => ctx.define_variable(name),
        }
    }
    ctx
}

// --- lists ---
/// `R2(f)` er forklaringsgraden, ikke cellen R2 ganget med `f`. Regnearket får ikke denne
/// definisjonen, og et objekt med navnet går foran.
pub(crate) fn define_r_squared(ctx: &mut ParseContext, taken: bool) {
    if !taken {
        ctx.define_function("R2");
    }
}
// --- /lists ---

/// Navnet i `navn = Kommando(…)`, så nye navn på flere bokstaver (`poly1`) leses som ett ord.
fn command_head(text: &str) -> Option<&str> {
    let (name, rest) = text.split_once('=')?;
    let name = name.trim();
    let (call, _) = rest.trim_start().split_once('(')?;
    let call = call.trim_end();
    let is_call = crate::names::is_command_in_any_case(call);
    (is_call && is_valid_name(name)).then_some(name)
}

// --- skall ---
#[cfg(test)]
mod panic_tests;
// --- /skall ---
