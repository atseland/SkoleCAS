//! Koblingen til `skolecas-cas`: motoren bak CAS-radene og de eksakte verdiene i algebrafeltet.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

use skolecas_expr::commands::{self, CasOp, Op, Owner};
use skolecas_expr::{Expr, Number, Piece};
use skolecas_geo::angles;
use skolecas_geo::symbolic::{self, Binding, Lookup, Sequence};
use skolecas_geo::{Construction, Definition as Source, GeoObject, ObjectId, ObjectKind};

use crate::{CasMode, ValueDto, cas_rows, format};

/// En brukerdefinisjon: parametre (for funksjoner) og høyreside.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Definition {
    pub params: Option<Vec<String>>,
    /// Høyresiden. En delt forskrift har flere biter, hver med sin betingelse
    /// (`f(x) := …, 0 <= x < 5`). Betingelsene er med i sammenligningen, så et husket svar ikke
    /// overlever at bare mengden endres.
    pub pieces: Vec<Piece>,
    /// Er navnet en rekursiv følge, er det dette som gjelder, og `params` og `pieces` er bare
    /// fyll (`None` og `0`).
    pub sequence: Option<Sequence>,
}

impl Definition {
    pub(crate) fn plain(params: Option<Vec<String>>, value: Expr) -> Self {
        Definition { params, pieces: vec![Piece::plain(value)], sequence: None }
    }

    /// En definisjon med bitene slik brukeren skrev dem.
    pub(crate) fn pieces(params: Option<Vec<String>>, pieces: Vec<Piece>) -> Self {
        Definition { params, pieces, sequence: None }
    }

    pub(crate) fn sequence(sequence: Sequence) -> Self {
        Definition {
            params: None,
            pieces: vec![Piece::plain(Expr::int(0))],
            sequence: Some(sequence),
        }
    }
}

/// Definisjonene i dokumentet, etter navn.
pub(crate) type Definitions = BTreeMap<String, Definition>;

/// Gjeldende siffer i numeriske svar.
pub(crate) const DIGITS: u8 = 10;
/// Svar hukommelsen alltid har plass til.
const CACHE: usize = 1024;
/// Svar hver CAS-rad får plass til: en rad kan stille flere spørsmål til motoren.
const PER_ROW: usize = 4;
/// Svar på samme spørsmål med ulike definisjoner; rader kan se hver sin definisjon av et navn.
const VARIANTS: usize = 4;

type Answer = Result<Expr, Message>;

/// Den symbolske motoren. Radene regnes ut på nytt ved hver endring i dokumentet, så svarene
/// huskes til spørsmålet eller en definisjon svaret bygger på, endrer seg.
#[derive(Default)]
pub(crate) struct SymbolicCas {
    memory: Mutex<Memory>,
}

/// Et husket svar.
struct Remembered {
    /// Navnene motoren slo opp mens den regnet, og det den fikk (`None`: ikke definert).
    looked_up: BTreeMap<String, Option<Definition>>,
    answer: Answer,
    /// Motoren regnet en del av svaret numerisk, se [`skolecas_cas::was_approximated`].
    approximated: bool,
    /// Når svaret sist ble brukt.
    used: u64,
}

impl Remembered {
    /// Ville motoren fått det samme av `definitions`? Da blir svaret det samme.
    fn holds(&self, definitions: &Definitions) -> bool {
        self.looked_up.iter().all(|(name, found)| definitions.get(name) == found.as_ref())
    }
}

#[derive(Default)]
struct Memory {
    /// Etter operasjon og uttrykk.
    questions: HashMap<String, Vec<Remembered>>,
    answers: usize,
    /// Svar det skal være plass til utover [`CACHE`].
    wanted: usize,
    clock: u64,
    /// Utregninger motoren har gjort.
    #[cfg(test)]
    computed: usize,
}

impl Memory {
    fn remember(&mut self, question: String, new: Remembered) {
        let variants = self.questions.entry(question).or_default();
        if variants.len() >= VARIANTS
            && let Some(oldest) = (0..variants.len()).min_by_key(|&i| variants[i].used)
        {
            variants.swap_remove(oldest);
            self.answers -= 1;
        }
        variants.push(new);
        self.answers += 1;
        let capacity = CACHE.max(self.wanted);
        if self.answers > capacity {
            self.forget_oldest(self.answers - capacity / 4 * 3);
        }
    }

    /// Glem de `count` svarene det er lengst siden ble brukt.
    fn forget_oldest(&mut self, count: usize) {
        let mut used: Vec<u64> = self.questions.values().flatten().map(|r| r.used).collect();
        used.sort_unstable();
        let Some(&last) = used.get(count.saturating_sub(1)) else { return };
        self.questions.retain(|_, variants| {
            variants.retain(|r| r.used > last);
            !variants.is_empty()
        });
        self.answers = self.questions.values().map(Vec::len).sum();
    }
}

/// Definisjonene i en CAS-rad sett fra motoren, med det den har slått opp.
struct Scope<'a> {
    definitions: &'a Definitions,
    looked_up: RefCell<BTreeMap<String, Option<Definition>>>,
}

impl<'a> Scope<'a> {
    fn new(definitions: &'a Definitions) -> Self {
        Scope { definitions, looked_up: RefCell::default() }
    }
}

/// Alt motoren får vite om dokumentet går gjennom `binding`; de andre metodene i [`Lookup`] har
/// standardutgaven, som bygger på den. Det er derfor oppslagene her er hele grunnlaget for svaret.
impl Lookup for Scope<'_> {
    fn binding(&self, name: &str) -> Option<Binding> {
        let found = self.definitions.get(name);
        self.looked_up.borrow_mut().entry(name.to_owned()).or_insert_with(|| found.cloned());
        found.map(|d| match (&d.sequence, &d.params) {
            (Some(sequence), _) => Binding::Sequence(sequence.clone()),
            (None, Some(params)) => {
                Binding::Function { params: params.clone(), pieces: d.pieces.clone() }
            }
            (None, None) => Binding::Value(d.pieces[0].value.clone()),
        })
    }
}

/// Kommandoen en knapp utfører; `None` for knappene som bare regner ut.
pub(crate) fn command_of(mode: CasMode) -> Option<CasOp> {
    Some(match mode {
        CasMode::Solve => CasOp::Solve,
        CasMode::NSolve => CasOp::NumericSolve,
        CasMode::Factor => CasOp::Factor,
        CasMode::Expand => CasOp::Expand,
        CasMode::Derivative => CasOp::Derivative,
        CasMode::Integral => CasOp::Integral,
        CasMode::Exact | CasMode::Numeric | CasMode::Keep => return None,
    })
}

/// Er uttrykket alt et kall av kommandoen `op`, uansett hvilken av skrivemåtene det er?
fn calls(expr: &Expr, op: CasOp) -> bool {
    matches!(expr, Expr::Call { name, .. }
        if commands::find_any_case(Owner::Cas, name).is_some_and(|c| c.op == Op::Cas(op)))
}

/// `a = verdi` skrevet på en rad er en likning når raden skal løses.
fn equation(expr: &Expr) -> Expr {
    match expr {
        Expr::Assign { name, params: None, pieces } => {
            Expr::equation(Expr::symbol(name.clone()), pieces[0].value.clone())
        }
        Expr::List(items) => Expr::List(items.iter().map(equation).collect()),
        other => other.clone(),
    }
}

/// Spørsmålet med definerte funksjoner satt inn, så vinkelsvar kjennes igjen også da.
pub(crate) fn with_functions(question: &Expr, definitions: &Definitions) -> Expr {
    // Svar fra tidligere rader er forenklet til `sin(π·x/180)`; skrevet i grader er det `sin(x)`.
    let scope = Scope::new(definitions);
    let with = angles::degree_form(&symbolic::with_functions(question, &scope));
    saw(scope.looked_up.borrow().keys());
    with
}

/// Desimalformen av et svar skrevet i dokumentets vinkelenhet.
pub(crate) fn decimal_of(degrees: bool, read: &Expr) -> skolecas_cas::Result<Expr> {
    angles::decimal(degrees, read, DIGITS)
}

/// Raden slik knappen gjør den om til en kommando. En definisjon beholder navnet utenpå.
pub(crate) fn with_command(mode: CasMode, expr: &Expr) -> Expr {
    let Some(op) = command_of(mode) else { return expr.clone() };
    // En rad som allerede er kommandoen, pakkes ikke inn to ganger.
    let asked = match expr {
        Expr::Assign { params: None, pieces, .. } => &pieces[0].value,
        other => other,
    };
    if calls(asked, op) {
        return asked.clone();
    }
    let command = commands::norwegian(Op::Cas(op));
    match expr {
        Expr::Assign { params: Some(_), .. } => Expr::call(command, vec![expr.clone()]),
        other if matches!(op, CasOp::Solve | CasOp::NumericSolve) => {
            Expr::call(command, vec![equation(other)])
        }
        Expr::Assign { pieces, .. } => Expr::call(command, vec![pieces[0].value.clone()]),
        other => Expr::call(command, vec![other.clone()]),
    }
}

/// Tegnekommandoene for differensiallikninger gir en kurve eller et felt, ikke et svar.
fn drawn_only(name: &str) -> bool {
    commands::find_any_case(Owner::NumericOde, name).is_some()
}

fn compute(mode: CasMode, expr: &Expr, scope: &dyn Lookup) -> Answer {
    // Kurver og retningsfelt er tegninger, ikke svar.
    if let Expr::Call { name, .. } = expr
        && drawn_only(name)
    {
        return Err(msg!("tool.drawnInGraphics", name = name));
    }
    let result = symbolic::evaluate(&with_command(mode, expr), scope)?;
    if mode != CasMode::Numeric {
        return Ok(result);
    }
    skolecas_cas::eval_command(
        commands::norwegian(Op::Cas(CasOp::Numeric)),
        &[result],
        skolecas_cas::Mode::Numeric { digits: DIGITS },
    )
    .map_err(|e| e.message())
}

thread_local! {
    /// Alle navnene motoren har slått opp på denne tråden siden [`Seen::start`], også dem uten
    /// definisjon. `None`: ingen ser etter.
    static SEEN: RefCell<Option<BTreeSet<String>>> = const { RefCell::new(None) };
}

/// Ser etter navnene motoren slår opp, med eller uten definisjon, i alle utregningene til den
/// er ferdig ([`Seen::finish`]). Et navn som manglet definisjon, kan få en senere; svaret
/// avhenger av det likevel (Codex F4). Gjenbruken av CAS-rader leser dette.
pub(crate) struct Seen {
    /// Det en ytre [`Seen`] hadde sett; det den indre ser, legges til der også.
    outer: Option<Option<BTreeSet<String>>>,
}

impl Seen {
    pub(crate) fn start() -> Seen {
        Seen { outer: Some(SEEN.with(|s| s.replace(Some(BTreeSet::new())))) }
    }

    /// Navnene som er slått opp siden starten.
    pub(crate) fn finish(mut self) -> BTreeSet<String> {
        self.restore()
    }

    fn restore(&mut self) -> BTreeSet<String> {
        let Some(outer) = self.outer.take() else { return BTreeSet::new() };
        SEEN.with(|s| {
            let mine = s.borrow_mut().take().unwrap_or_default();
            let outer = outer.map(|mut o| {
                o.extend(mine.iter().cloned());
                o
            });
            *s.borrow_mut() = outer;
            mine
        })
    }
}

impl Drop for Seen {
    fn drop(&mut self) {
        self.restore();
    }
}

fn saw<'a>(names: impl Iterator<Item = &'a String>) {
    SEEN.with(|s| {
        if let Some(seen) = s.borrow_mut().as_mut() {
            seen.extend(names.cloned());
        }
    });
}

/// Navnene motoren fikk en definisjon på. Den ukjente i en likning som løses, er slått opp, men
/// ikke brukt.
fn found(
    looked_up: &BTreeMap<String, Option<Definition>>,
    mode: CasMode,
    expr: &Expr,
    definitions: &Definitions,
) -> Vec<String> {
    let unknowns = symbolic::command_unknowns(&with_command(mode, expr), &Scope::new(definitions));
    looked_up
        .iter()
        .filter(|(name, d)| d.is_some() && !unknowns.contains(*name))
        .map(|(name, _)| name.clone())
        .collect()
}

impl SymbolicCas {
    /// Eksakt forenklet form, eller `None` når motoren ikke kan forenkle uttrykket.
    pub(crate) fn simplify(&self, expr: &Expr) -> Option<Expr> {
        skolecas_cas::simplify(expr).ok()
    }

    /// Det skal være plass til svarene til `rows` CAS-rader, så en gjennomregning av alle radene
    /// ikke glemmer dem den nettopp ga.
    pub(crate) fn make_room(&self, rows: usize) {
        self.memory().wanted = rows * PER_ROW;
    }

    fn memory(&self) -> std::sync::MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Utregninger motoren har gjort så langt.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> usize {
        self.memory().computed
    }

    /// Utfør operasjonen til en CAS-rad; `Err` er en feilmelding til brukeren.
    pub(crate) fn evaluate(&self, mode: CasMode, expr: &Expr, definitions: &Definitions) -> Answer {
        self.evaluate_tracked(mode, expr, definitions).0
    }

    /// Som [`Self::evaluate`], og dessuten navnene motoren fant definert i `definitions` mens den
    /// regnet, også når svaret kommer fra hukommelsen.
    pub(crate) fn evaluate_tracked(
        &self,
        mode: CasMode,
        expr: &Expr,
        definitions: &Definitions,
    ) -> (Answer, Vec<String>) {
        skolecas_cas::clear_approximation();
        if mode == CasMode::Keep {
            return (Ok(expr.clone()), Vec::new());
        }
        let question = format!("{mode:?}|{expr:?}");
        let mut memory = self.memory();
        memory.clock += 1;
        let now = memory.clock;
        let known = memory
            .questions
            .get_mut(&question)
            .and_then(|variants| variants.iter_mut().find(|r| r.holds(definitions)));
        if let Some(known) = known {
            known.used = now;
            skolecas_cas::set_approximation(known.approximated);
            saw(known.looked_up.keys());
            return (known.answer.clone(), found(&known.looked_up, mode, expr, definitions));
        }
        let scope = Scope::new(definitions);
        let answer = skolecas_cas::with_display_order(expr, || compute(mode, expr, &scope));
        let approximated = skolecas_cas::was_approximated();
        #[cfg(test)]
        {
            memory.computed += 1;
        }
        let looked_up = scope.looked_up.into_inner();
        saw(looked_up.keys());
        let names = found(&looked_up, mode, expr, definitions);
        memory.remember(
            question,
            Remembered { looked_up, answer: answer.clone(), approximated, used: now },
        );
        (answer, names)
    }
}

/// Definisjonene i dokumentet, slik CAS-radene og kalkulatoren ser dem.
pub(crate) fn definitions(c: &Construction) -> Definitions {
    let lookup = symbolic::lookup(c);
    // Målefunksjoner inne i definisjonene regnes ut her; motoren kjenner ikke objektene.
    let measured = |e: &Expr| cas_rows::measured(e, c, &Definitions::new());
    c.objects()
        .filter_map(|o| {
            let definition = match lookup.binding(&o.name)? {
                Binding::Function { params, pieces } => Definition::pieces(
                    Some(params),
                    pieces
                        .iter()
                        .map(|p| Piece::new(measured(&p.value), p.condition.clone()))
                        .collect(),
                ),
                Binding::Value(value) => Definition::plain(None, measured(&value)),
                Binding::Unusable | Binding::Sequence(_) => return None,
            };
            Some((o.name.clone(), definition))
        })
        .collect()
}

pub(crate) fn shown(expr: &Expr) -> ValueDto {
    // Betingede løsninger skrives «x = a^2 når a ≥ 0».
    ValueDto { text: skolecas_cas::display_text(expr), latex: skolecas_cas::display_latex(expr) }
}

/// Verdien og alt den bygger på er skrevet inn, så den kan regnes eksakt.
pub(crate) fn written_all_the_way(c: &Construction, object: &GeoObject) -> bool {
    let mut stack: Vec<ObjectId> = object.parents().to_vec();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(parent) = c.get(id) else { return false };
        // Målinger i rommet regnes numerisk.
        if !matches!(parent.definition, Source::Expression(_)) || parent.kind.is_space() {
            return false;
        }
        stack.extend(parent.parents());
    }
    true
}

fn literal(expr: &Expr) -> bool {
    match expr {
        Expr::Number(_) => true,
        Expr::Unary { op: skolecas_expr::UnaryOp::Neg | skolecas_expr::UnaryOp::Degree, expr } => {
            literal(expr)
        }
        Expr::Tuple(v) | Expr::List(v) => v.iter().all(literal),
        _ => false,
    }
}

/// Det symbolske svaret på et objekt definert med kommandoer: eksakt og som desimaltall.
pub(crate) fn answer(
    object: &GeoObject,
    degrees: bool,
) -> Option<Result<(Expr, ValueDto), Message>> {
    let result = match object.symbolic_result()? {
        Ok(result) => result,
        Err(message) => return Some(Err(message.to_owned())),
    };
    // Funksjoner vises uten hodet; det står i definisjonen.
    let result = match result {
        Expr::Assign { pieces, .. } if pieces.len() == 1 => &pieces[0].value,
        other => other,
    };
    // Koeffisientene i en regresjon er flyttall og avrundes i all visning; den full presisjonen
    // beholdes i objektet.
    let rounded = object.is_regression().then(|| format::short_expr(result));
    let result = rounded.as_ref().unwrap_or(result);
    let exact = shown(result);
    let decimal = match object.kind {
        // Funksjoner og linjer vises i den eksakte formen også i desimalvisningen.
        // Matriser får elementene som desimaltall.
        ObjectKind::List | ObjectKind::Matrix => {
            // Svaret står slik det leses i gradmodus;
            // motoren regner i radianer.
            decimal_of(degrees, result)
                .map_or_else(|_| exact.clone(), |e| shown(&format::rounded_expr(&e)))
        }
        _ => exact.clone(),
    };
    Some(Ok((result.clone(), decimal)))
}

fn has_decimal(expr: &Expr) -> bool {
    matches!(expr, Expr::Number(Number::Decimal { .. }))
        || expr.children().into_iter().any(has_decimal)
}

/// Den eksakte, forenklede formen av et inntastet objekt, når den skiller seg fra definisjonen.
pub(crate) fn exact_value(c: &Construction, object: &GeoObject, cas: &SymbolicCas) -> Option<Expr> {
    // Objekter i rommet har bare tallverdien.
    if object.kind.is_space() {
        return None;
    }
    let Source::Expression(e) = &object.definition else { return None };
    let value = match e {
        Expr::Assign { .. } => e.assigned_value()?,
        other => other,
    };
    if literal(value) || matches!(object.kind, ObjectKind::Angle | ObjectKind::Text) {
        return None;
    }
    // Vektorer og regnede punkter har tallparet som verdi.
    if object.kind == ObjectKind::Vector
        || object.kind == ObjectKind::Point && !matches!(value, Expr::Tuple(_))
    {
        return None;
    }
    let value = &*c.scalar_form(value);
    let asked = if c.degrees() { angles::radian_form(value) } else { value.clone() };
    let source = if object.kind == ObjectKind::Number {
        if !object.value.is_defined() || !written_all_the_way(c, object) {
            return None;
        }
        symbolic::expand(&asked, &symbolic::lookup(c)).ok()?
    } else {
        asked
    };
    // Desimaltall i et uttrykk med ukjente (en regresjonsmodell, `y = 1.99x`) står slik de er;
    // omskrevet til brøker sier de ingenting mer.
    if has_decimal(&source) && !source.free_symbols().is_empty() {
        return None;
    }
    let simple = cas.simplify(&source)?;
    let simple = if c.degrees() { angles::degree_form(&simple) } else { simple };
    (simple != *value).then_some(simple)
}

#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::{parse, to_text};

    fn definition(value: &str) -> Definition {
        Definition::plain(None, parse(value).unwrap())
    }

    /// Bare definisjonene svaret bygger på, avgjør om det huskes; også gjennom andre.
    #[test]
    fn only_definitions_the_answer_reads_are_part_of_the_question() {
        let cas = SymbolicCas::default();
        let expr = parse("a + 1").unwrap();
        let mut d = Definitions::new();
        d.insert("a".into(), definition("2 b"));
        d.insert("b".into(), definition("3"));
        let run = |d: &Definitions| to_text(&cas.evaluate(CasMode::Exact, &expr, d).unwrap());
        assert_eq!((run(&d), cas.computed()), ("7".into(), 1));
        d.insert("c".into(), definition("100"));
        assert_eq!((run(&d), cas.computed()), ("7".into(), 1));
        d.insert("b".into(), definition("4"));
        assert_eq!((run(&d), cas.computed()), ("9".into(), 2));
        // Begge utgavene huskes.
        d.insert("b".into(), definition("3"));
        assert_eq!((run(&d), cas.computed()), ("7".into(), 2));
        d.remove("b");
        assert_eq!((run(&d), cas.computed()), ("2*b + 1".into(), 3));
    }

    /// Hukommelsen glemmer de eldste svarene, ikke alt, og har plass til alle radene.
    #[test]
    fn the_memory_forgets_the_oldest_answers() {
        let cas = SymbolicCas::default();
        let d = Definitions::new();
        let ask = |n: usize| cas.evaluate(CasMode::Exact, &parse(&format!("{n} + 1")).unwrap(), &d);
        (0..=CACHE).for_each(|n| _ = ask(n));
        let before = cas.computed();
        ask(CACHE).unwrap();
        ask(CACHE - 100).unwrap();
        assert_eq!(cas.computed(), before);
        ask(0).unwrap();
        assert_eq!(cas.computed(), before + 1);
        let rows = CACHE;
        cas.make_room(rows);
        (0..2 * CACHE).for_each(|n| _ = ask(n));
        let before = cas.computed();
        (0..2 * CACHE).for_each(|n| _ = ask(n));
        assert_eq!(cas.computed(), before);
    }

    #[test]
    fn answers_depend_on_definitions() {
        let cas = SymbolicCas::default();
        let expr = parse("a + 1").unwrap();
        let mut definitions = Definitions::new();
        let run = |d: &Definitions| to_text(&cas.evaluate(CasMode::Exact, &expr, d).unwrap());
        assert_eq!(run(&definitions), "a + 1");
        definitions.insert("a".into(), Definition::plain(None, parse("2").unwrap()));
        assert_eq!(run(&definitions), "3");
    }
}
