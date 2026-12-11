//! Konstruksjonen: objektene, avhengighetsgrafen, endringer og angrelogg.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use skolecas_expr::{
    Env, Expr, Number, ParseContext, ParseError, UnaryOp, eval_f64, parse_stored, parse_with,
};
use skolecas_num::Viewport;

use crate::command;
use crate::compute::{self, analyze};
use crate::defer::{self, Deferral};
use crate::expression::{self, GeoEnv, LimitReached};
use crate::graph;
use crate::history::{Entry, Snapshot};
use crate::naming::{auto_name, is_valid_name, name_error, polygon_name};
use crate::object_table::Objects;
use crate::sheet::{self, SheetData};
use crate::{Definition, GeoError, GeoValue, Labeling, ObjectId, ObjectKind, SliderSpec, Style};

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
    pub(crate) derived: Option<Result<Expr, Message>>,
    /// Brukeren har gitt likningen eller ulikheten navnet; da skrives den `k: …`.
    pub(crate) named: bool,
    /// Et numerisk søk bak verdien kunne ikke se alle løsningene.
    pub(crate) incomplete: bool,
    /// Noen av punktene bak verdien er funnet numerisk, ikke eksakt.
    pub(crate) approximate: bool,
}

impl GeoObject {
    /// Alle uttrykkene objektet har: i definisjonen, i vilkåret og i fargen.
    pub(crate) fn expressions(&self) -> impl Iterator<Item = &Expr> {
        self.definition.expr().into_iter().chain(self.style.look.expressions())
    }

    /// Verdien kommer fra et numerisk søk på en graf som svinger tettere enn søket kan se, så det
    /// kan mangle løsninger (og numrene på løsningene kan være forskjøvet).
    pub fn search_incomplete(&self) -> bool {
        self.incomplete
    }

    /// Verdien er funnet numerisk (et nullpunkt, et toppunkt eller en skjæring uten eksakt form).
    pub fn search_approximate(&self) -> bool {
        self.approximate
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
    pub fn symbolic_result(&self) -> Option<Result<&Expr, &Message>> {
        self.derived.as_ref().map(Result::as_ref)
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
            // Et punkt på en skrevet kurve dras langs den.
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
    pub objects: Objects,
    pub(crate) names: Arc<BTreeMap<String, ObjectId>>,
    /// Navnene på de midlertidige objektene i en kladd (se [`crate::inline`]), holdt utenfor
    /// `names` så kladden deler navnetabellen. Tom ellers.
    pub(crate) temporary_names: BTreeMap<String, ObjectId>,
    pub(crate) rows: Vec<TextRow>,
    /// Vinkelenheten verdiene er regnet ut med.
    pub(crate) degrees: bool,
    /// Utsnittet av grafen (`x` fra og til) punkter på grafer uten definisjonsmengde er søkt i;
    /// se [`Construction::set_search_view`]. Ikke en del av innholdet.
    pub(crate) view: Option<(f64, f64)>,
    /// Regnearket; se [`crate::sheet`].
    pub(crate) sheet: SheetData,
    pub(crate) panels: BTreeMap<String, String>,
    /// Utsatte symbolske utregninger; ikke en del av innholdet.
    pub(crate) deferred: Deferral,
    /// Hva hvert geometrisk sted sist ble regnet ut av; ikke en del av innholdet.
    pub(crate) loci: BTreeMap<ObjectId, Arc<crate::locus::Memo>>,
    /// Planet eller rommet; se [`Dimension`]. Fast for konstruksjonen og ikke en del av innholdet.
    /// Står i tilstanden fordi tolkningen av uttrykk bare får denne; angring bytter tilstand med
    /// kopier av samme konstruksjon, så verdien endres aldri.
    pub(crate) dimension: Dimension,
}

impl PartialEq for State {
    fn eq(&self, other: &Self) -> bool {
        self.degrees == other.degrees
            && self.objects.len() == other.objects.len()
            && self
                .objects
                .iter()
                .zip(other.objects.iter())
                .all(|((a, x), (b, y))| a == b && (Arc::ptr_eq(x, y) || x == y))
            && (Arc::ptr_eq(&self.names, &other.names) || self.names == other.names)
            && self.rows == other.rows
            && self.sheet == other.sheet
            && self.panels == other.panels
    }
}

impl State {
    /// En kladd til å regne i: objektene, navnene og arket deles, og det en utregning ikke leser
    /// (tekstrader, paneler og det som huskes om de andre objektene), tas ikke med. Å lage den
    /// koster ikke mer jo flere objekter det er.
    pub(crate) fn draft(&self) -> State {
        State {
            objects: self.objects.clone(),
            names: Arc::clone(&self.names),
            temporary_names: self.temporary_names.clone(),
            degrees: self.degrees,
            view: self.view,
            sheet: self.sheet.clone(),
            deferred: self.deferred.draft(),
            dimension: self.dimension,
            ..State::default()
        }
    }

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

    pub(crate) fn refresh(&mut self, id: ObjectId) {
        let Some(object) = self.objects.get(&id).cloned() else { return };
        // Samples med egne regler for bildebudsjettet.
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
        let Some((value, flags)) =
            self.objects.get(&id).map(|o| graph::watching(|| compute::evaluate(self, o)))
        else {
            return;
        };
        if self.objects.get(&id).is_some_and(|o| {
            o.value != value
                || o.incomplete != flags.incomplete
                || o.approximate != flags.approximate
        }) && let Ok(object) = self.get_mut(id)
        {
            object.value = value;
            object.incomplete = flags.incomplete;
            object.approximate = flags.approximate;
        }
        crate::paths::mark_pending(self, id);
    }

    /// Regn ut `changed` og alt som avhenger av dem på nytt.
    pub(crate) fn recompute(&mut self, changed: &[ObjectId]) {
        let _searches = graph::SharedSearches::begin();
        for id in self.affected(changed) {
            self.refresh(id);
        }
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
        let named = |value: Expr| Expr::assign(object.name.clone(), None, value);
        Ok(match &object.definition {
            Definition::FreePoint { x, y } => named(Expr::Tuple(vec![literal(*x)?, literal(*y)?])),
            Definition::Expression(expr) => match expr {
                Expr::Assign { .. } => expr.clone(),
                // Likninger og ulikheter uten eget navn står for seg selv.
                other if !object.named && expression::is_region(other) => other.clone(),
                other => named(other.clone()),
            },
            other => named(
                command::describe(self, other)
                    .ok_or(GeoError::InvalidDefinition(msg!("geo.unwritableDefinition")))?,
            ),
        })
    }
}

/// Standardutseendet for et nytt eller omdefinert objekt. Et sted fra et uttrykk (`Polylinje`,
/// `NLøsODE` med sluttverdi) er en kurve eleven har skrevet og får kurvefargen; Geometrisk sted
/// beholder blekkfargen.
fn default_style(kind: ObjectKind, definition: &Definition) -> Style {
    let mut style = Style::for_kind(kind, is_free(definition));
    if kind == ObjectKind::Locus && !matches!(definition, Definition::Locus { .. }) {
        style.color = crate::PALETTE[0].to_owned();
    }
    style
}

fn is_free(def: &Definition) -> bool {
    matches!(def, Definition::FreePoint { .. } | Definition::PointOnObject { .. })
        || matches!(def, Definition::Inline(d) if d.is_point_on_object())
        || crate::space::is_free_point(def)
}

/// Fjern tilordningshodet fra `navn = verdi`, og gjør et tallpar (`(1, -2)`) til et fritt punkt.
pub(crate) fn normalize(definition: Definition) -> Definition {
    let Definition::Expression(mut expr) = definition else { return definition };
    if let Expr::Assign { params: None, mut pieces, .. } = expr {
        expr = pieces.remove(0).value;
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
    Number::decimal(value).map(Expr::Number).ok_or(GeoError::InvalidDefinition(msg!("geo.finite")))
}

/// Rommet en konstruksjon tolker rader og objekter i (to flater, brukerens valg 2026-12-10;
/// se `docs/to-flater.md`). Fast for konstruksjonen og angres ikke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dimension {
    /// 2D-flaten: alt tolkes i planet.
    #[default]
    Plane,
    /// 3D-flaten: alt tolkes i rommet.
    Space,
}

/// Første id på 3D-flaten (2^40, godt under det JavaScript regner eksakt). Planets id-er er
/// mindre, i praksis alltid.
pub const SPACE_FIRST_ID: u64 = 1 << 40;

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
    /// Utsnittet av grafen som er synlig akkurat nå. Hører ikke til dokumentet og angres ikke.
    pub(crate) view: Option<(f64, f64)>,
    pub(crate) labeling: Labeling,
    /// Navn som er tatt utenfor konstruksjonen (CAS-rader), og som automatiske navn hopper over.
    /// Hører ikke til dokumentet og angres ikke.
    reserved: BTreeSet<String>,
}

impl Construction {
    pub fn new() -> Self {
        Self::default()
    }

    /// En tom konstruksjon for 3D-flaten. Id-ene starter på [`SPACE_FIRST_ID`], så en id aldri
    /// finnes på begge flater.
    pub fn new_space() -> Self {
        let mut c = Self { next_id: SPACE_FIRST_ID, ..Self::default() };
        c.state.dimension = Dimension::Space;
        c
    }

    /// En tom konstruksjon for flaten `dimension`.
    pub fn new_in(dimension: Dimension) -> Self {
        match dimension {
            Dimension::Plane => Self::new(),
            Dimension::Space => Self::new_space(),
        }
    }

    /// En konstruksjon å prøve en inntasting i uten å røre den ekte: kladden til `state`, med
    /// id-er som ikke kolliderer med objektene der.
    pub(crate) fn trial(state: &State) -> Self {
        let next_id = state.objects.keys().map(|id| id.0).max().map_or(0, |id| id + 1);
        Self { state: state.draft(), next_id, ..Self::default() }
    }

    /// Rommet konstruksjonen tolker i.
    pub fn dimension(&self) -> Dimension {
        self.state.dimension
    }

    /// Hører raden `expr` til rommet konstruksjonen tolker i? Det samme som inntastingen sjekker
    /// først ([`crate::space`]), uten å lage noe: en CAS-rad som bare regnes ut og ikke tegnes,
    /// går ellers aldri gjennom grensen. Feilen er `plane.spaceValue`, `plane.spaceVector`,
    /// `space.planePoint` (med `rewrite` når raden kan skrives om) eller `space.planeOnly`.
    pub fn check_room(&self, expr: &Expr) -> Result<(), GeoError> {
        crate::space::gate_row(&self.state, expr)
    }

    /// Navnene automatiske navn ikke skal bruke, i tillegg til objektenes egne.
    pub fn reserve_names(&mut self, names: BTreeSet<String>) {
        self.reserved = names;
    }

    /// Er navnet tatt, av et objekt eller av en CAS-rad (se [`Self::reserve_names`])? Automatiske
    /// navn bruker dette.
    pub fn name_taken(&self, name: &str) -> bool {
        self.find(name).is_some() || self.reserved.contains(name)
    }

    /// Er ingen navn reservert utenfor konstruksjonen akkurat nå?
    pub fn reserved_names_is_empty(&self) -> bool {
        self.reserved.is_empty()
    }

    pub(crate) fn reserved_names(&self) -> impl Iterator<Item = &String> {
        self.reserved.iter()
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

    /// Endene av bitene til en funksjon med definisjonsmengde eller delt forskrift, som ringer på
    /// grafen: fylt der funksjonen har verdien, åpen der grafen bare nærmer seg.
    pub fn graph_ends(&self, id: ObjectId, view: &Viewport) -> Vec<graph::GraphEnd> {
        graph::ends(&self.state, id, view)
    }

    /// Kopi uten historikk, brukt til forhåndsvisning.
    pub(crate) fn scratch(&self) -> Construction {
        Construction {
            state: self.state.clone(),
            next_id: self.next_id,
            degrees: self.degrees,
            view: self.view,
            labeling: self.labeling,
            reserved: self.reserved.clone(),
            ..Construction::default()
        }
    }

    // Oppslag.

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

    /// `ids` og alt de bygger på, med foreldre foran barn. Figuren til en deloppgave i
    /// besvarelsen viser dette (docs/besvarelse.md, K-figur).
    pub fn lineage(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let (mut seen, mut out) = (BTreeSet::new(), Vec::new());
        for id in ids {
            self.state.lineage(*id, &mut seen, &mut out);
        }
        out
    }

    /// Alt som forsvinner hvis `ids` slettes (objektene selv og alle avhengige).
    pub fn deletion_set(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let existing: Vec<ObjectId> =
            ids.iter().copied().filter(|id| self.state.objects.contains_key(id)).collect();
        self.state.ordered(&self.state.closure(&existing))
    }

    // Uttrykk.

    /// Parserkontekst der alle objektnavn, kommandoer og målefunksjoner er kjent. `x(A)` blir et
    /// kall når `A` er et punkt eller en vektor.
    pub fn parse_context(&self) -> ParseContext {
        let mut ctx = parse_context(self.objects().map(|o| (o.name.as_str(), o.kind)));
        define_cell_commands(&mut ctx);
        ctx
    }

    /// Tolk en inntasting med konstruksjonens navn.
    pub fn parse(&self, text: &str) -> Result<Expr, ParseError> {
        self.parse_over(&Arc::new(self.parse_context()), text)
    }

    /// Som [`Construction::parse`], med `base` fra [`Construction::parse_context`] bygget fra før.
    /// Den koster like mye som antall objekter, så den som tolker mange tekster, bygger den én gang.
    pub fn parse_over(&self, base: &Arc<ParseContext>, text: &str) -> Result<Expr, ParseError> {
        let mut ctx = ParseContext::over(Arc::clone(base));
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
        eval_f64(expr, &self.env()).map_err(|e| GeoError::InvalidExpression(e.message()))
    }

    /// Verdien til et funksjonsobjekt, f.eks. ved plotting.
    pub fn eval_function(&self, id: ObjectId, args: &[f64]) -> Option<f64> {
        self.eval_function_checked(id, args).unwrap_or(Some(f64::NAN))
    }

    /// Som [`Construction::eval_function`], men sier fra når utregningen nådde taket for dybde
    /// eller antall kall, i stedet for å svare `NaN`.
    pub fn eval_function_checked(
        &self,
        id: ObjectId,
        args: &[f64],
    ) -> Result<Option<f64>, LimitReached> {
        let env = GeoEnv::new(&self.state);
        let value = env.function(id, args);
        if env.limit_reached() { Err(LimitReached) } else { Ok(value) }
    }

    /// Evaluatormiljø med konstruksjonens tall, funksjoner og målefunksjoner.
    pub fn env(&self) -> impl Env + '_ {
        GeoEnv::new(&self.state)
    }

    // Opprette og endre.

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
        let reserved = self.reserved.clone();
        self.edit(|state| {
            if state.objects.contains_key(&id) {
                return Err(GeoError::InvalidDefinition(msg!("geo.idInUse")));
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
                image_name(state, &definition).unwrap_or_else(|| {
                    let taken = |n: &str| state.names.contains_key(n) || reserved.contains(n);
                    match &definition {
                        Definition::Polygon { points } => polygon_name(points.len(), taken),
                        _ => auto_name(analysis.kind, taken),
                    }
                })
            });
            set_function_name(definition.expr_mut(), &name);
            let object = GeoObject {
                id,
                name: name.clone(),
                style: labeling.apply(analysis.kind, default_style(analysis.kind, &definition)),
                definition,
                kind: analysis.kind,
                value: GeoValue::Undefined,
                auxiliary: false,
                slider: None,
                parents: analysis.parents,
                derived: None,
                named: false,
                incomplete: false,
                approximate: false,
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
            return Err(GeoError::InvalidDefinition(msg!("geo.sliderBounds")));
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
            return Err(GeoError::InvalidDefinition(msg!("geo.sliderBounds")));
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
            return Err(GeoError::InvalidDefinition(msg!("geo.sliderBounds")));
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
            return Err(GeoError::InvalidDefinition(msg!("geo.finite")));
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
            let old_default = labeling.apply(old.kind, default_style(old.kind, &old.definition));
            let analysis = analyze(state, &definition)?;
            let downstream = state.closure(&[id]);
            if analysis.parents.iter().any(|p| downstream.contains(p)) {
                return Err(GeoError::Cycle);
            }
            set_function_name(definition.expr_mut(), &name);
            let object = state.get_mut(id)?;
            let new_default =
                labeling.apply(analysis.kind, default_style(analysis.kind, &definition));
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
            // Et valgt navn vises også for likninger.
            object.named = true;
            set_function_name(object.definition.expr_mut(), new);
            for d in dependents {
                state.reanalyze(d)?;
            }
            Ok(())
        })
    }

    /// Bytt `old` med `new` i et uttrykk utenfor konstruksjonen (en CAS-rad), slik `rename` gjør i
    /// definisjonene: `f'` følger `f`, og bundne variabler (`a` i `g(a) := a^2`) røres ikke.
    pub fn rename_in(expr: &mut Expr, old: &str, new: &str) -> Result<(), GeoError> {
        expression::rename_references(expr, old, new, &[])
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
    // Kommandoene kjennes uansett store og små bokstaver.
    let mut ctx = crate::names::command_context();
    // `K0 (1 + r)` er et produkt så lenge `K0` ikke er en funksjon.
    ctx.read_numbered_names_as_factors();
    crate::distributions::flag_names().for_each(|name| ctx.define_variable(name));
    // Kommandoene og målefunksjonene leses som kall. `x` og `y` utelates: `x(A)` blir et kall når
    // `A` er et punkt, ellers multiplikasjon.
    crate::names::function_names()
        .filter(|n| !expression::COORDINATES.contains(n))
        .for_each(|name| ctx.define_function(name));
    for (name, kind) in objects {
        match kind {
            ObjectKind::Function => ctx.define_function(name),
            ObjectKind::Point | ObjectKind::Vector => ctx.define_point(name),
            ObjectKind::Point3 | ObjectKind::Vector3 => ctx.define_point(name),
            _ => ctx.define_variable(name),
        }
    }
    ctx
}

/// `R2(f)` er forklaringsgraden, ikke cellen R2 ganget med `f`. Regnearket får ikke denne
/// definisjonen.
pub(crate) fn define_cell_commands(ctx: &mut ParseContext) {
    crate::names::numbered_command_names().for_each(|name| ctx.define_cell_command(name));
}

/// Navnet i `navn = Kommando(…)`, så nye navn på flere bokstaver (`poly1`) leses som ett ord.
fn command_head(text: &str) -> Option<&str> {
    let (name, rest) = text.split_once('=')?;
    let name = name.trim();
    let (call, _) = rest.trim_start().split_once('(')?;
    let call = call.trim_end();
    let is_call = crate::names::is_command_in_any_case(call);
    (is_call && is_valid_name(name)).then_some(name)
}

mod drag;
mod history;
#[cfg(test)]
mod panic_tests;
