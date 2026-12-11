//! De nummererte CAS-radene: `$n`-referanser, definisjoner som senere rader ser, og raden vist i
//! grafikken som et objekt i konstruksjonen.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use skolecas_doc::{AngleUnit, AnswerForm, Interpretation, Language, Rounding};
use skolecas_expr::TopEquality;
use skolecas_expr::commands::{self, MeasureOp, Op, SpaceOp};
use skolecas_expr::{Expr, Param, ParseContext, ParseError, Span, is_builtin_function, parse_with};
use skolecas_expr::{to_latex, to_text};
use skolecas_geo::Sliders;
use skolecas_geo::{Construction, Definition as Built, Dimension, GeoError, ObjectId, ObjectKind};
use skolecas_geo::{angles, symbolic};

use crate::cas_engine::{self, shown};
use crate::cas_engine::{Definition, Definitions, SymbolicCas};
use crate::cas_names::Names;
use crate::cas_sequences;
use crate::format;
use crate::result;
use crate::{CasMode, CasReading, CasRowDto, CasStatus, ErrorDto, InterpretationDto, RowOfferDto};
use crate::{ResultLine, ResultSign, ValueDto};

/// En CAS-rad slik den skrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub input: String,
    pub mode: CasMode,
    /// Objektet raden vises som i grafikken. Raden holder id-en, ikke navnet, så et nytt objekt
    /// som får navnet etter et slettet eller omdøpt objekt, ikke tas over av raden.
    pub graphics: Option<ObjectId>,
    /// Valget mellom definisjon og likning for `a = 3`; uten valg gjelder `reading`.
    pub interpretation: Option<Interpretation>,
    /// Svaret står i den andre formen enn dokumentets svarform.
    pub flipped: bool,
    /// Elevens valg om raden er med i besvarelsen (●/○); `None` gir regelen i
    /// [`crate::answers::included_by_rule`].
    pub included: Option<bool>,
}

impl Row {
    /// Objektet raden viser, hvis det finnes. Et deloppgavemerke viser ingenting, selv når det
    /// holder på et skjult objekt fra definisjonen det ble skrevet over ([`Row::parked`]).
    pub(crate) fn object<'c>(&self, c: &'c Construction) -> Option<&'c skolecas_geo::GeoObject> {
        self.shown_id().and_then(|id| c.get(id))
    }

    /// Id-en til objektet raden viser; `None` for et deloppgavemerke.
    pub(crate) fn shown_id(&self) -> Option<ObjectId> {
        self.graphics.filter(|_| !self.is_marker())
    }

    /// Er raden et deloppgavemerke (`b)`)?
    pub(crate) fn is_marker(&self) -> bool {
        crate::subtasks::marker(&self.input).is_some()
    }

    /// Objektet et merke holder skjult: definisjonen raden var før den ble et merke, som andre
    /// objekter bygger på. Skrives raden tilbake til samme navn, tar den objektet igjen (review
    /// F2); ellers ville det skjulte objektet holdt navnet.
    pub(crate) fn parked(&self) -> Option<ObjectId> {
        self.graphics.filter(|_| self.is_marker())
    }

    /// Navnet på objektet raden viser, hvis det finnes.
    pub(crate) fn shown_name<'c>(&self, c: &'c Construction) -> Option<&'c str> {
        self.object(c).map(|o| o.name.as_str())
    }

    /// Viser raden objektet `name`?
    fn shows(&self, c: &Construction, name: &str) -> bool {
        self.shown_name(c) == Some(name)
    }
}

/// Navnet en `$n`-referanse leses som før den byttes ut.
const PLACEHOLDER: &str = "Zref";
/// Flere noder enn dette gir ikke et svar; referanser kan ellers doble uttrykket for hver rad.
const MAX_NODES: usize = 5_000;

/// Det en rad ser av radene over seg (R-b, brukerens valg 2026-12-09, Q10): navnene de definerer,
/// raden som definerte hvert navn først (R-a), og hvilke objekter som hører til raden selv eller
/// radene under, så et navn som bare er definert lenger ned, er et fritt symbol. Én eier for
/// «hva er definert over raden»: svaret (`compute`), objektet (`graphics_source`) og lesingen av
/// `a = 5` spør her.
#[derive(Debug, Clone, Default)]
pub(crate) struct Locals {
    /// Navnene radene definerer, med om de er funksjoner.
    names: BTreeMap<String, bool>,
    /// Raden (fra 1) som først definerer navnet: teksten, eller objektet raden viser.
    defined_in: BTreeMap<String, usize>,
    /// Navn som følger er delt over flere rader (`a(1) := 1`, `a(n) := …`): én definisjon (R-d).
    sequences: BTreeSet<String>,
    /// Navnene på objektene raden selv og radene under eier; de er ikke definert over raden.
    below: BTreeSet<String>,
    /// Navnene på objektene hver rad eier, i radens rekkefølge.
    owned: std::sync::Arc<Vec<Vec<String>>>,
    /// Navnene i konstruksjonen ([`Construction::parse_context`]), bygget én gang i
    /// [`Locals::start`].
    figure: std::sync::Arc<ParseContext>,
    /// Det en rad tolkes med: `figure` under og `names` over, lagt til etter hvert som radene
    /// gjennomgås.
    context: ParseContext,
}

impl Locals {
    /// Det en første rad ser: ingenting er definert, og alle objekter radene eier, er under.
    pub(crate) fn start(rows: &[Row], c: &Construction) -> Locals {
        Locals::start_with(rows, c, &Groups::new(c, rows))
    }

    /// Som [`Locals::start`], med oppslaget for radene bygget fra før.
    pub(crate) fn start_with(rows: &[Row], c: &Construction, groups: &Groups) -> Locals {
        let owned: Vec<Vec<String>> = rows
            .iter()
            .map(|r| {
                let Some(id) = r.object(c).map(|o| o.id) else { return Vec::new() };
                std::iter::once(id)
                    .chain(groups.of(id))
                    .filter_map(|id| Some(c.get(id)?.name.clone()))
                    .collect()
            })
            .collect();
        let below = owned.iter().flatten().cloned().collect();
        let figure = std::sync::Arc::new(c.parse_context());
        let context = ParseContext::over(std::sync::Arc::clone(&figure));
        Locals { below, owned: std::sync::Arc::new(owned), figure, context, ..Locals::default() }
    }

    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    pub(crate) fn get(&self, name: &str) -> Option<&bool> {
        self.names.get(name)
    }

    /// Raden (fra 1) som først definerer `name`, eller viser objektet med navnet.
    pub(crate) fn defined_at(&self, name: &str) -> Option<usize> {
        self.defined_in.get(name).copied()
    }

    /// Hører objektet `name` til raden selv eller en rad under? Da er navnet ikke definert over.
    pub(crate) fn is_below(&self, name: &str) -> bool {
        self.below.contains(name)
    }

    /// Navnene på objektene rad `row` (fra 1) eier.
    fn owned_by(&self, row: usize) -> &[String] {
        self.owned.get(row.wrapping_sub(1)).map_or(&[], Vec::as_slice)
    }

    /// Raden `saved` (rad `row`) definerer et navn som alt er definert over (R-a): navnet og raden
    /// som definerer det. En følge delt over flere rader er én definisjon (R-d).
    fn redefinition(&self, saved: &Row, expr: &Expr) -> Option<(String, usize)> {
        let (name, _) = defines(&saved.input, saved.mode, expr)?;
        let at = self.defined_at(name)?;
        let sequence = cas_sequences::classify(&saved.input, saved.mode, expr).is_some();
        (!(sequence && self.sequences.contains(name))).then(|| (name.to_owned(), at))
    }

    /// Rad `row` (fra 1) er gjennomgått: navnet den definerer og objektene den eier, er definert
    /// for radene under. `defined` er `None` for en rad som ikke definerer noe, og for en som feiler
    /// på R-a.
    fn pass(&mut self, row: usize, defined: Option<(&str, bool, bool)>) {
        if let Some((name, function, sequence)) = defined {
            self.names.insert(name.to_owned(), function);
            // Siste definisjon gjelder, som i `names`.
            if function {
                self.context.define_function(name);
            } else {
                self.context.define_variable(name);
            }
            if !self.defined_in.contains_key(name) {
                self.defined_in.insert(name.to_owned(), row);
                if sequence {
                    self.sequences.insert(name.to_owned());
                }
            }
        }
        let owned: Vec<String> = self.owned_by(row).to_vec();
        for name in owned {
            self.below.remove(&name);
            self.defined_in.entry(name).or_insert(row);
        }
    }
}

/// Feil ved tolkning av en CAS-rad, med posisjon i byte.
pub(crate) struct RowError {
    pub error: Message,
    pub span: Span,
}

impl RowError {
    fn whole(text: &str, error: Message) -> Self {
        RowError { error, span: Span::new(0, text.len()) }
    }
}

/// Bytt hver `<merke><tall>` med det `replace` gir for tallet.
fn map_marks<E>(
    text: &str,
    mark: char,
    mut replace: impl FnMut(usize) -> Result<String, E>,
) -> Result<String, E> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(mark) {
        out.push_str(&rest[..at]);
        let after = &rest[at + mark.len_utf8()..];
        let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        match after[..digits].parse::<usize>() {
            Ok(n) => {
                out.push_str(&replace(n)?);
                rest = &after[digits..];
            }
            Err(_) => {
                out.push(mark);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// Som [`map_marks`], men hopper over tekst i anførselstegn: `"Pris $2"` har ingen radreferanse.
fn map_marks_outside_text<E>(
    text: &str,
    mark: char,
    mut replace: impl FnMut(usize) -> Result<String, E>,
) -> Result<String, E> {
    let mut out = String::new();
    let mut start = 0;
    let mut quoted = false;
    let mut escaped = false;
    let mut flush = |out: &mut String, part: &str, quoted: bool| -> Result<(), E> {
        if quoted {
            out.push_str(part);
        } else {
            out.push_str(&map_marks(part, mark, &mut replace)?);
        }
        Ok(())
    };
    for (at, ch) in text.char_indices() {
        if quoted && escaped {
            escaped = false;
        } else if quoted && ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            // Selve anførselstegnet hører til teksten.
            if quoted {
                flush(&mut out, &text[start..at + 1], true)?;
                start = at + 1;
            } else {
                flush(&mut out, &text[start..at], false)?;
                start = at;
            }
            quoted = !quoted;
        }
    }
    flush(&mut out, &text[start..], quoted)?;
    Ok(out)
}

/// Bytt `$n` med plassholdernavn. Returnerer teksten og radnumrene som ble brukt.
fn placeholders(text: &str) -> (String, Vec<usize>) {
    let mut refs = Vec::new();
    let out = map_marks::<std::convert::Infallible>(text, '$', |n| {
        refs.push(n);
        Ok(format!(" {PLACEHOLDER}_{n} "))
    });
    (out.unwrap_or_default(), refs)
}

/// Navn som oftest er ukjente i en likning, så `x = 3` ikke uten videre er en definisjon.
const UNKNOWNS: [&str; 3] = ["x", "y", "z"];

/// En rad på formen `navn = høyreside` eller `f(x) = høyreside`, som kan leses som definisjon
/// eller likning. Reglene for hva den er, står bare her.
struct Readable {
    /// Variabelen likningen løses i: navnet selv, eller den første parameteren til en funksjon.
    variable: String,
    /// Reglene uten valget: `Ask` når raden er uklar.
    reading: CasReading,
    /// Hva en uklar rad regnes som til eleven har valgt.
    fallback: Interpretation,
}

/// Er navnet definert over raden: i en tidligere rad, som objektet en tidligere rad viser, eller
/// som et objekt ingen rad eier? Et objekt raden selv eller en rad under eier, er ikke definert
/// over (R-b).
fn known_name(name: &str, c: &Construction, locals: &Locals) -> bool {
    locals.defined_at(name).is_some() || (c.find(name).is_some() && !locals.is_below(name))
}

/// Likhetstegnet raden har på øverste nivå: `=` (definisjon eller likning) eller `==` (sjekken).
/// `None` for en rad med `:=` og for knappene som utfører en kommando; der er `=` det den alltid var.
fn top_equality(saved: &Row) -> Option<TopEquality> {
    if saved.input.contains(":=") || cas_engine::command_of(saved.mode).is_some() {
        return None;
    }
    skolecas_expr::top_level_equality(&saved.input)
}

/// Raden er skrevet med `==`, den boolske sjekken (Q13, brukerens valg 2026-12-09). Den er aldri
/// en definisjon, og den spør ikke.
fn is_check(saved: &Row) -> bool {
    matches!(top_equality(saved), Some(TopEquality::Double(_)))
}

/// Raden `a = 5` der navnet `a` er definert i en rad over (R-a, Q10).
struct Statement {
    name: String,
    /// Raden (fra 1) som definerer navnet.
    row: usize,
    function: bool,
}

/// Raden `a = 5` der `a` er definert i en rad over. Radene som regner `a = 5` som en påstand, er
/// nektet (Q13, brukerens valg 2026-12-09, se [`refusal`]). `f(x) = 2` med f definert over er en
/// likning i x (H2) og leses fortsatt slik, med merknaden «f er definert i rad n».
fn statement_of(saved: &Row, expr: &Expr, locals: &Locals) -> Option<Statement> {
    if saved.input.contains(":=") || cas_engine::command_of(saved.mode).is_some() || is_check(saved)
    {
        return None;
    }
    let (name, rhs, function) = match expr {
        Expr::Equation { lhs, rhs } => match lhs.as_ref() {
            Expr::Symbol(name) => (name, rhs.as_ref(), false),
            Expr::Call { name, args } if args.iter().all(|a| matches!(a, Expr::Symbol(_))) => {
                (name, rhs.as_ref(), true)
            }
            _ => return None,
        },
        // `f(x) = 2` med f definert over: likning i x med den definerte f (H2).
        Expr::Assign { name, params, pieces } => match pieces.as_slice() {
            [skolecas_expr::Piece { value, condition: None }] => (name, value, params.is_some()),
            _ => return None,
        },
        _ => return None,
    };
    if name.starts_with(PLACEHOLDER) || rhs.free_symbols().contains(name) {
        return None;
    }
    // En funksjon regnes som definert over bare når en rad definerer den i tekst. Et objekt en
    // rad ga navnet `f` selv (`x^2 - 4` vist i grafen), er ikke noe eleven har definert (H2,
    // agentens valg).
    if function && !locals.contains_key(name) {
        return None;
    }
    Some(Statement { name: name.clone(), row: locals.defined_at(name)?, function })
}

/// Hvorfor en `=`-rad ikke svarer sann eller usann (Q13, brukerens valg 2026-12-09): `=` definerer
/// eller løser, og `==` sjekker. Raden nektes når den ville ha blitt en påstand: navnet er definert
/// over (`a = 3` etter `a = 5`), eller svaret er sann eller usann (`2a = 10` med a definert,
/// `1/3 + 1/4 = 7/12`; det siste er orkestratorens tolkning). Likninger med frie symboler og `f(x) = 2`
/// med f definert (en likning i x) er som før.
fn refusal(
    saved: &Row,
    expr: &Expr,
    statement: &Option<Statement>,
    outcome: &Outcome,
) -> Option<Message> {
    if outcome.error.is_some() || !is_single_equation(saved, expr) {
        return None;
    }
    // Navnet er tatt uansett svar; ellers nektes raden bare når svaret er sann eller usann.
    name_taken(saved, expr, statement).or_else(|| match (statement, outcome.boolean.is_some()) {
        (Some(s), true) => Some(taken_message(s)),
        (None, true) => Some(msg!("cas.equalsIsNotACheck")),
        _ => None,
    })
}

/// `a = …` skrevet med én `=` på øverste nivå. En definisjon (`p = ErVinkelrett(u, v)`) er ingen
/// sjekk, selv om svaret er sann eller usann.
fn is_single_equation(saved: &Row, expr: &Expr) -> bool {
    matches!(expr, Expr::Equation { .. })
        && matches!(top_equality(saved), Some(TopEquality::Single(_)))
}

fn taken_message(s: &Statement) -> Message {
    msg!("cas.nameTaken", name = s.name.clone(), row = s.row)
}

/// Nektelsen som ikke trenger svaret: `a = 3` der `a` er definert over, uansett hva høyresiden
/// gir. Svar ([`compute`]), grafikk ([`graphics_source`], [`sync`]) og knappen «Sjekk i stedet»
/// bruker denne avgjørelsen, så en nektet rad ikke tegnes og ikke gir radene under noe objekt.
fn name_taken(saved: &Row, expr: &Expr, statement: &Option<Statement>) -> Option<Message> {
    let s = statement.as_ref().filter(|s| !s.function)?;
    is_single_equation(saved, expr).then(|| taken_message(s))
}

/// Er `value` et tall eller et uttrykk i tall? Bare da gir `a = value` mening som likning. Punkter,
/// vektorer, lister, tekst, kommandoer og funksjoner er alltid definisjoner (orkestratorens valg
/// 2026-12-09). Et navn en rad definerer i tekst, regnes som tall når det ikke er en funksjon;
/// at det kan være en liste, ser ikke raden (agentens avgrensning).
fn is_scalar(value: &Expr, c: &Construction, locals: &Locals) -> bool {
    match value {
        Expr::Number(_) | Expr::Constant(_) => true,
        Expr::Symbol(name) => match locals.get(name) {
            Some(function) => !function,
            None => c
                .find(name)
                .and_then(|id| c.get(id))
                .is_none_or(|o| matches!(o.kind, ObjectKind::Number | ObjectKind::Angle)),
        },
        Expr::Unary { expr, .. } => is_scalar(expr, c, locals),
        Expr::Binary { lhs, rhs, .. } => is_scalar(lhs, c, locals) && is_scalar(rhs, c, locals),
        Expr::Call { name, args } => {
            (is_builtin_function(name) || locals.get(name).copied().unwrap_or(false))
                && args.iter().all(|a| is_scalar(a, c, locals))
        }
        _ => false,
    }
}

/// Hvordan raden `expr` leses etter reglene. `None` når den verken er `navn = …` eller
/// `f(x) = …`, når den har `:=` (alltid en definisjon) eller hører til en knapp for en kommando.
///
/// - Definisjon: navnet er nytt, høyresiden bruker det ikke, og verdien er ikke et tall
///   (`A = (1, 2)`, `L = {1, 2}`, `f(x) = 2x + 1`).
/// - Likning: høyresiden bruker navnet (`x = 2x - 3`).
/// - Uklart: navnet er x, y eller z, eller finnes fra før (`a = 5` etter `a = 3`), og reserven er
///   likning; eller navnet er nytt og verdien er et tall (`a = 5`), og reserven er definisjon.
fn readable(saved: &Row, expr: &Expr, c: &Construction, locals: &Locals) -> Option<Readable> {
    if saved.input.contains(":=") || cas_engine::command_of(saved.mode).is_some() || is_check(saved)
    {
        return None;
    }
    let (name, params, value) = match expr {
        Expr::Equation { lhs, rhs } => match lhs.as_ref() {
            Expr::Symbol(name) => (name, None, rhs.as_ref()),
            _ => return None,
        },
        Expr::Assign { name, params, pieces } => {
            let [skolecas_expr::Piece { value, condition: None }] = pieces.as_slice() else {
                return None;
            };
            (name, params.as_ref(), value)
        }
        _ => return None,
    };
    let Some(params) = params else {
        if name.starts_with(PLACEHOLDER) {
            return None;
        }
        let (reading, fallback) =
            if value.free_symbols().contains(name) || statement_of(saved, expr, locals).is_some() {
                (CasReading::Equation, Interpretation::Equation)
            } else if is_coordinate_equation(name, c) {
                // `z = x^2 + y^2` i 3D er en flate og `y = 2x` et plan: koordinatene er ikke navn
                // å definere, så det er ingenting å spørre om (to flater).
                (CasReading::Equation, Interpretation::Equation)
            } else if UNKNOWNS.contains(&name.as_str()) || known_name(name, c, locals) {
                (CasReading::Ask, Interpretation::Equation)
            } else if is_scalar(value, c, locals) {
                // Q11 (brukerens valg 2026-12-09): `a = 5` med nytt a kan også være en likning.
                // Til eleven har valgt, regnes raden som definisjon (Q12), så radene under og
                // filer lagret uten valget har samme verdier som før (orkestratorens valg).
                (CasReading::Ask, Interpretation::Definition)
            } else {
                (CasReading::Definition, Interpretation::Definition)
            };
        return Some(Readable { variable: name.clone(), reading, fallback });
    };
    let variable = params.first()?.clone();
    // Er navnet definert i en rad over, tilbys ikke «Definer» (H2, orkestratorens valg).
    if statement_of(saved, expr, locals).is_some() {
        return Some(Readable {
            variable,
            reading: CasReading::Equation,
            fallback: Interpretation::Equation,
        });
    }
    let constant = params.iter().all(|p| !value.free_symbols().contains(p));
    // Før valget gjelder det motoren alltid har gjort: en funksjon som finnes fra før og får en
    // konstant høyreside, er en likning.
    let (reading, fallback) = if !known_function(name, c, locals) {
        (CasReading::Definition, Interpretation::Definition)
    } else if constant {
        (CasReading::Ask, Interpretation::Equation)
    } else {
        (CasReading::Ask, Interpretation::Definition)
    };
    Some(Readable { variable, reading, fallback })
}

/// Står `name` for en koordinat i rommet konstruksjonen tolker i? I 3D er `x`, `y` og `z` alltid
/// koordinatene til et plan eller en flate; i 2D kan eleven mene en definisjon, så der spør raden.
fn is_coordinate_equation(name: &str, c: &Construction) -> bool {
    c.dimension() == Dimension::Space && UNKNOWNS.contains(&name)
}

fn known_function(name: &str, c: &Construction, locals: &Locals) -> bool {
    locals.get(name).copied().unwrap_or_else(|| {
        !locals.is_below(name)
            && c.find(name).and_then(|id| c.get(id)).is_some_and(|o| o.kind == ObjectKind::Function)
    })
}

/// Raden skrevet som likning eller som definisjon, uten at det eleven tastet endres.
fn as_reading(expr: Expr, to: Interpretation) -> Expr {
    match (expr, to) {
        (Expr::Assign { name, params, pieces }, Interpretation::Equation) => {
            let value = pieces.into_iter().next().map_or_else(|| Expr::int(0), |p| p.value);
            let head = match params {
                Some(params) => Expr::call(name, params.into_iter().map(Expr::symbol).collect()),
                None => Expr::symbol(name),
            };
            Expr::equation(head, value)
        }
        (Expr::Equation { lhs, rhs }, Interpretation::Definition) => match *lhs {
            Expr::Symbol(name) => Expr::assign(name, None, *rhs),
            lhs => Expr::equation(lhs, *rhs),
        },
        (other, _) => other,
    }
}

/// `f(x) = 0` er en likning, ikke en ny definisjon, når raden løses. `:=` definerer alltid.
fn as_equation(saved: &Row, expr: Expr) -> Expr {
    let Expr::Assign { name, params: Some(params), pieces } = &expr else {
        return expr;
    };
    let [skolecas_expr::Piece { value, condition: None }] = pieces.as_slice() else {
        return expr;
    };
    if saved.input.contains(":=") || !matches!(saved.mode, CasMode::Solve | CasMode::NSolve) {
        return expr;
    }
    let head = Expr::call(name.clone(), params.iter().map(|p| Expr::symbol(p.clone())).collect());
    Expr::equation(head, value.clone())
}

/// Raden etter at definisjon eller likning er avgjort, og hva eleven kan velge.
fn interpret(
    saved: &Row,
    expr: Expr,
    c: &Construction,
    locals: &Locals,
) -> (Expr, Option<InterpretationDto>) {
    let Some(found) = readable(saved, &expr, c, locals) else {
        // `$2 = 6` er en likning om svaret i rad 2, aldri en definisjon av «$2».
        let of_row = matches!(&expr, Expr::Assign { name, params: None, .. } if name.starts_with(PLACEHOLDER));
        if of_row && !saved.input.contains(":=") {
            return (as_reading(expr, Interpretation::Equation), None);
        }
        return (as_equation(saved, expr), None);
    };
    // En definisjon som bruker navnet selv, er sirkulær; den kan bare være en likning.
    let chosen = saved.interpretation;
    let reading = match chosen {
        Some(Interpretation::Definition) => CasReading::Definition,
        Some(Interpretation::Equation) => CasReading::Equation,
        None => found.reading,
    };
    let resolved = match reading {
        CasReading::Definition => Interpretation::Definition,
        CasReading::Equation => Interpretation::Equation,
        CasReading::Ask => found.fallback,
    };
    let circular = found.reading == CasReading::Equation;
    let resolved = if circular { Interpretation::Equation } else { resolved };
    let reading = if circular { CasReading::Equation } else { reading };
    let switch = (!circular).then_some(InterpretationDto { reading, variable: found.variable });
    (as_reading(expr, resolved), switch)
}

/// Navnet en uklar rad (`a = 5` etter `a = 3`) bruker som hode, så raden kan stå uløst.
fn unasked_name<'a>(choice: &Option<InterpretationDto>, expr: &'a Expr) -> Option<&'a str> {
    if choice.as_ref()?.reading != CasReading::Ask {
        return None;
    }
    // En funksjon som finnes fra før, regnes ut som før: `f(x) = 2` gir likningen med f utskrevet.
    match expr {
        Expr::Equation { lhs, .. } => match lhs.as_ref() {
            Expr::Symbol(name) => Some(name),
            _ => None,
        },
        _ => None,
    }
}

/// Tolk rad `row` (fra 1). Bare tidligere rader kan refereres.
pub(crate) fn parse_row(
    saved: &Row,
    row: usize,
    c: &Construction,
    locals: &Locals,
) -> Result<(Expr, Vec<usize>), RowError> {
    parse_row_read(saved, row, c, locals).map(|(expr, refs, _)| (expr, refs))
}

/// Som [`parse_row`], med hva eleven kan velge når raden både kan være definisjon og likning.
fn parse_row_read(
    saved: &Row,
    row: usize,
    c: &Construction,
    locals: &Locals,
) -> Result<(Expr, Vec<usize>, Option<InterpretationDto>), RowError> {
    let text = saved.input.as_str();
    let (source, refs) = placeholders(text);
    for &n in &refs {
        if n == 0 || n >= row {
            let name = format!("${n}");
            return Err(RowError::whole(text, msg!("unknownRow", name = name)));
        }
    }
    // Konstruksjonens navn og radenes står i `locals`; bare plassholderne for `$n` kommer til.
    let with_refs;
    let ctx = if refs.is_empty() {
        &locals.context
    } else {
        let mut ctx = locals.context.clone();
        for &n in &refs {
            ctx.define_variable(format!("{PLACEHOLDER}_{n}"));
        }
        with_refs = ctx;
        &with_refs
    };
    let expr = parse_with(&source, ctx).map_err(|ParseError { message, span }| {
        // Posisjonene gjelder den omskrevne teksten når raden har referanser.
        let span = if refs.is_empty() { span } else { Span::new(0, text.len()) };
        RowError { error: message, span }
    })?;
    if let Some(message) = crate::errors::ambiguity(&expr) {
        return Err(RowError::whole(text, message));
    }
    let (expr, choice) = interpret(saved, expr, c, locals);
    Ok((expr, refs, choice))
}

/// Navnet raden definerer for senere rader: `a := 3` eller `f(x) = x^2`. Knappene som utfører en
/// kommando definerer ingenting.
fn defines<'a>(text: &str, mode: CasMode, expr: &'a Expr) -> Option<(&'a str, bool)> {
    // `a(1) := 2` er en startverdi i følgen `a`.
    if text.contains(":=")
        && cas_engine::command_of(mode).is_none()
        && let Some((name, _, _)) = skolecas_expr::sequence::start_value(expr)
    {
        return Some((name, true));
    }
    // `a = 3` er allerede skrevet om til en definisjon når eleven eller reglene har valgt det.
    let Expr::Assign { name, params, .. } = expr else { return None };
    cas_engine::command_of(mode).is_none().then_some((name.as_str(), params.is_some()))
}

/// Rad `row` (fra 1), lest som `expr` (`None` når den ikke kan leses), er gjennomgått: det den
/// definerer og eier, er definert for radene under. En rad som definerer et navn som alt er
/// definert over, definerer ingenting (R-a); den gir `Some((navn, raden som definerer det))`.
fn advance(
    locals: &mut Locals,
    saved: &Row,
    row: usize,
    expr: Option<&Expr>,
) -> Option<(String, usize)> {
    let redefined = expr.and_then(|e| locals.redefinition(saved, e));
    let defined = expr.filter(|_| redefined.is_none()).and_then(|e| {
        let (name, function) = defines(&saved.input, saved.mode, e)?;
        let sequence = cas_sequences::classify(&saved.input, saved.mode, e).is_some();
        Some((name, function, sequence))
    });
    locals.pass(row, defined);
    redefined
}

/// Det rad `row` (fra 1) ser av radene over seg.
pub(crate) fn locals_before(rows: &[Row], row: usize, c: &Construction) -> Locals {
    let mut locals = Locals::start(rows, c);
    for (index, saved) in rows.iter().take(row.saturating_sub(1)).enumerate() {
        let parsed = parse_row(saved, index + 1, c, &locals).ok();
        advance(&mut locals, saved, index + 1, parsed.as_ref().map(|(expr, _)| expr));
    }
    locals
}

/// Viser en rad objektet `name`? Da er det objektet, ikke teksten, som gjelder for alt som
/// bygger på navnet.
fn live(rows: &[Row], c: &Construction, name: &str) -> bool {
    rows.iter().any(|r| r.shows(c, name))
}

fn size(expr: &Expr) -> usize {
    1 + expr.children().into_iter().map(size).sum::<usize>()
}

/// Kopi av uttrykket der `f` får bytte ut noder.
fn rewrite(expr: &Expr, f: &dyn Fn(&Expr) -> Option<Expr>) -> Expr {
    if let Some(new) = f(expr) {
        return new;
    }
    let go = |e: &Expr| rewrite(e, f);
    let boxed = |e: &Expr| Box::new(go(e));
    let all = |v: &[Expr]| v.iter().map(go).collect::<Vec<_>>();
    match expr {
        Expr::Number(_) | Expr::Symbol(_) | Expr::Constant(_) | Expr::Text(_) => expr.clone(),
        Expr::Unary { op, expr } => Expr::Unary { op: *op, expr: boxed(expr) },
        Expr::Binary { op, lhs, rhs } => Expr::Binary { op: *op, lhs: boxed(lhs), rhs: boxed(rhs) },
        Expr::Equation { lhs, rhs } => Expr::Equation { lhs: boxed(lhs), rhs: boxed(rhs) },
        Expr::Relation { op, lhs, rhs } => {
            Expr::Relation { op: *op, lhs: boxed(lhs), rhs: boxed(rhs) }
        }
        Expr::Call { name, args } => Expr::Call { name: name.clone(), args: all(args) },
        Expr::List(v) => Expr::List(all(v)),
        Expr::Tuple(v) => Expr::Tuple(all(v)),
        Expr::Assign { name, params, pieces } => Expr::Assign {
            name: name.clone(),
            params: params.clone(),
            pieces: pieces
                .iter()
                .map(|p| skolecas_expr::Piece::new(go(&p.value), p.condition.as_ref().map(go)))
                .collect(),
        },
        Expr::Matrix(rows) => Expr::Matrix(rows.iter().map(|r| all(r)).collect()),
        Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
            start: boxed(start),
            end: boxed(end),
            start_closed: *start_closed,
            end_closed: *end_closed,
        },
    }
}

/// Nummeret i et plassholdernavn.
fn placeholder(name: &str) -> Option<usize> {
    name.strip_prefix(PLACEHOLDER)?.strip_prefix('_')?.parse().ok()
}

/// Sett inn resultatene fra tidligere rader. `None` når en av dem mangler.
fn substitute(expr: &Expr, results: &[Option<Expr>]) -> Option<Expr> {
    let found = |n: usize| n.checked_sub(1).and_then(|i| results.get(i)?.as_ref());
    let mut symbols = expr.free_symbols();
    if let Expr::Assign { pieces, .. } = expr {
        for piece in pieces {
            symbols.extend(piece.value.free_symbols());
        }
    }
    if symbols.iter().filter_map(|s| placeholder(s)).any(|n| found(n).is_none()) {
        return None;
    }
    Some(rewrite(expr, &|e| {
        let Expr::Symbol(name) = e else { return None };
        Some(match found(placeholder(name)?)? {
            Expr::Assign { pieces, .. } => pieces[0].value.clone(),
            other => other.clone(),
        })
    }))
}

fn input_latex(text: &str, expr: &Expr, refs: &[usize]) -> String {
    let mut latex = match skolecas_expr::sequence::parts(expr) {
        // `a(n) := Følge(formel, a(1) = 2; n >= 3)`, ikke formelen i krøllparenteser.
        Some(p) => {
            let head = to_latex(&Expr::call(p.name, vec![Expr::symbol(p.param)]));
            let all = std::iter::once(p.formula).chain(p.starts);
            let all: Vec<String> = all.map(to_latex).collect();
            format!("{head} = {}", all.join(r",\; "))
        }
        // `a == 3` står med ≟ (likhetstegn med spørsmålstegn over), slik `:=` står som ≔. Tegnet
        // skrives som ett tegn: KaTeX gir ugyldig MathML for `\overset{?}{=}`, og
        // WKWebView tegner det som «=?» på en linje (sett i den ekte appen).
        None => match (expr, skolecas_expr::top_level_equality(text)) {
            (Expr::Equation { lhs, rhs }, Some(TopEquality::Double(_))) if !text.contains(":=") => {
                format!("{} ≟ {}", to_latex(lhs), to_latex(rhs))
            }
            _ => to_latex(expr),
        },
    };
    // Høyeste nummer først, så `1` ikke treffer begynnelsen av `12`.
    let mut sorted = refs.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    sorted.dedup();
    for n in sorted {
        let shown = to_latex(&Expr::symbol(format!("{PLACEHOLDER}_{n}")));
        latex = latex.replace(&shown, &format!(r"\$ {n}"));
    }
    let start = skolecas_expr::sequence::start_value(expr).is_some();
    if text.contains(":=") && (matches!(expr, Expr::Assign { .. }) || start) {
        latex = latex.replacen(" = ", r" \coloneqq ", 1);
    }
    latex
}

struct Outcome {
    output: Option<crate::ValueDto>,
    status: CasStatus,
    error: Option<ErrorDto>,
    /// Det senere rader får når de viser til denne.
    result: Option<Expr>,
    lines: Vec<ResultLine>,
    /// Svaret som desimaltall, når det skrives annerledes enn `lines`.
    decimal: Option<Vec<ResultLine>>,
    /// Sammenligningen er avgjort til sann eller usann.
    boolean: Option<bool>,
    note: Option<Message>,
    /// Navnene som ble slått opp i dokumentets definisjoner (og målt mot objekter) for svaret.
    used: Vec<String>,
}

impl Outcome {
    fn failed(error: Message) -> Self {
        Outcome {
            output: None,
            status: CasStatus::Error,
            error: Some(error.into()),
            result: None,
            lines: Vec::new(),
            decimal: None,
            boolean: None,
            note: None,
            used: Vec::new(),
        }
    }

    fn engine(message: Message) -> Self {
        Outcome::failed(message)
    }

    /// En figurrad som er for stor til å skrives ut på nytt (en punktliste fra Python): raden
    /// står som den er, og senere rader kan vise til den.
    fn echo(expr: Expr) -> Self {
        Outcome {
            output: None,
            status: CasStatus::Ok,
            error: None,
            result: Some(expr),
            lines: Vec::new(),
            decimal: None,
            boolean: None,
            note: None,
            used: Vec::new(),
        }
    }
}

/// Målefunksjoner (`x(A)`, `Distance(A, B)`) regnes ut mot konstruksjonen før motoren får se
/// uttrykket.
pub(crate) fn measured(expr: &Expr, c: &Construction, definitions: &Definitions) -> Expr {
    measured_from(expr, c, definitions, &RefCell::default())
}

/// Som [`measured`], og navnene på objektene som ble målt, legges i `used`.
fn measured_from(
    expr: &Expr,
    c: &Construction,
    definitions: &Definitions,
    used: &RefCell<Vec<String>>,
) -> Expr {
    rewrite(expr, &|e| {
        let Expr::Call { name, args } = e else { return None };
        let object = |a: &Expr| matches!(a, Expr::Symbol(s) if c.find(s).is_some());
        let hook = !is_builtin_function(name)
            && !skolecas_cas::is_command(name)
            && !definitions.contains_key(name)
            && c.find(name).is_none()
            && !args.is_empty()
            && args.iter().all(object);
        if !hook {
            return None;
        }
        // Er alt objektene bygger på skrevet inn, regner motoren målingen eksakt i navnene
        // objektene er skrevet med; ellers er det tallet i figuren som måles.
        let value = match exact_measure(name, args, c) {
            Some(exact) => measured_from(&exact, c, definitions, used),
            None => symbolic::number(c.eval(e).ok()?).ok()?,
        };
        used.borrow_mut().extend(args.iter().filter_map(|a| match a {
            Expr::Symbol(s) => Some(s.clone()),
            _ => None,
        }));
        Some(value)
    })
}

/// Objektet som uttrykk motoren kan regne eksakt med: et punkt som tallpar og en mangekant som
/// `Mangekant(hjørner)`. Et fritt punkt står med koordinatene sine; et punkt skrevet som tallpar
/// beholder navnene (glidere) det er skrevet med. `None` når noe av det bygger på er konstruert.
fn exact_form(c: &Construction, id: ObjectId) -> Option<Expr> {
    let object = c.get(id)?;
    if object.kind.is_space() {
        return None;
    }
    match &object.definition {
        Built::FreePoint { x, y } => {
            Some(Expr::Tuple(vec![symbolic::number(*x).ok()?, symbolic::number(*y).ok()?]))
        }
        Built::Expression(pair @ Expr::Tuple(items))
            if items.len() == 2 && cas_engine::written_all_the_way(c, object) =>
        {
            Some(pair.clone())
        }
        Built::Polygon { points } => {
            let corners = points.iter().map(|p| exact_form(c, *p)).collect::<Option<Vec<_>>>()?;
            Some(Expr::call(commands::norwegian(Op::Space(SpaceOp::Polygon)), corners))
        }
        _ => None,
    }
}

/// `Avstand(A, B)`, `Areal(T)` og `Omkrets(T)` skrevet med [`exact_form`], så motoren regner dem
/// eksakt. `None` for andre målinger og objekter som ikke er skrevet inn hele veien.
fn exact_measure(name: &str, args: &[Expr], c: &Construction) -> Option<Expr> {
    let is = |op: MeasureOp| commands::named(name).any(|row| row.op == Op::Measure(op));
    let forms = args
        .iter()
        .map(|a| match a {
            Expr::Symbol(s) => exact_form(c, c.find(s)?),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let corners = |polygon: &Expr| match polygon {
        Expr::Call { args, .. } => Some(args.clone()),
        _ => None,
    };
    let distance = commands::norwegian(Op::Measure(MeasureOp::Distance));
    match forms.as_slice() {
        [Expr::Tuple(_), Expr::Tuple(_)] if is(MeasureOp::Distance) => {
            Some(Expr::call(name, forms))
        }
        [polygon @ Expr::Call { .. }] if is(MeasureOp::Area) => {
            Some(Expr::call(name, vec![polygon.clone()]))
        }
        // Omkretsen er summen av sidene.
        [polygon @ Expr::Call { .. }] if is(MeasureOp::Perimeter) => {
            let corners = corners(polygon)?;
            let sides = (0..corners.len()).map(|i| {
                let next = corners[(i + 1) % corners.len()].clone();
                Expr::call(distance, vec![corners[i].clone(), next])
            });
            sides.reduce(|sum, side| Expr::binary(skolecas_expr::BinaryOp::Add, sum, side))
        }
        _ => None,
    }
}

fn run(
    mode: CasMode,
    expr: Expr,
    c: &Construction,
    cas: &SymbolicCas,
    definitions: &Definitions,
) -> Outcome {
    if size(&expr) > MAX_NODES {
        return Outcome::failed(msg!("tooLarge"));
    }
    // `read` er svaret slik det leses, `output` teksten raden viser.
    let ok = |read: &Expr, output: ValueDto, result| Outcome {
        lines: result::row(mode, read, output.clone(), c.degrees()),
        decimal: None,
        output: Some(output),
        status: CasStatus::Ok,
        error: None,
        result: Some(result),
        boolean: None,
        note: None,
        used: Vec::new(),
    };
    // Radene regnes i radianer; i gradmodus skrives svaret tilbake i grader.
    let readable = |e: &Expr| if c.degrees() { angles::degree_form(e) } else { e.clone() };
    let display = |e: &Expr| format::rounded_expr(&readable(e));
    if mode == CasMode::Keep {
        let read = readable(&expr);
        return ok(&read, shown(&read), expr);
    }
    let predicate = is_predicate(&expr);
    let measures = RefCell::default();
    let expr = measured_from(&expr, c, definitions, &measures);
    let measured_names = || measures.take();
    if let Some(result) = crate::probability::cas_value(mode, &expr, c) {
        // Fordelingene regnes mot objektene, ikke av motoren.
        let used = expr.free_symbols().into_iter().filter(|n| c.find(n).is_some()).collect();
        let shown_result = shown(&display(&result));
        return Outcome { used, ..ok(&readable(&result), shown_result, result) };
    }
    let (answer, mut used) = cas.evaluate_tracked(mode, &expr, definitions);
    used.extend(measured_names());
    // Brukerens valg 2026-12-07: en rad med desimaltall, direkte eller via en definisjon, har
    // praktiske tall som svaret skal skrives med desimaler. Det samme gjelder når motoren selv
    // har regnet en del numerisk, så en desimalbrøk aldri står som eksakt.
    let decimal_row = mode != CasMode::Numeric
        && (skolecas_cas::was_approximated()
            || skolecas_cas::has_decimal(&expr)
            || used.iter().any(|n| {
                definitions
                    .get(n)
                    .is_some_and(|d| d.pieces.iter().any(|p| skolecas_cas::has_decimal(&p.value)))
            }));
    // Svaret før det ble skrevet med desimaler; en avrundet verdi får `≈`.
    let mut exact_text = None;
    let mut exact_answer = None;
    let answer = answer.map(|result| match decimal_row {
        // Lar motoren svaret eksakt stå når det ikke lar seg skrive som desimaltall.
        true => match skolecas_cas::decimalize(&result, cas_engine::DIGITS) {
            Ok(decimal) => {
                exact_text = Some(skolecas_cas::display_text(&result));
                exact_answer = Some(result.clone());
                decimal
            }
            Err(_) => result,
        },
        false => result,
    });
    match answer {
        Ok(result) => {
            let question = cas_engine::with_command(mode, &expr);
            let question = cas_engine::with_functions(&question, definitions);
            let mut read = angles::read_back(c.degrees(), &question, &result);
            // Desimaltall i gradmodus regnes av det eksakte svaret, så vinklene blir lesbare.
            if c.degrees()
                && mode == CasMode::Numeric
                && let Ok(exact) = cas.evaluate(CasMode::Exact, &expr, definitions)
                && let Some(angles) = skolecas_cas::degree_solutions(&question, &exact)
                && let Ok(decimal) = cas_engine::decimal_of(true, &angles)
            {
                read = decimal;
            }
            let asked = cas_engine::with_command(mode, &expr);
            let note = crate::solve_note::empty_solution(&asked, &result, |complex| {
                cas.evaluate(CasMode::Exact, &complex, definitions).ok()
            });
            let value = shown(&format::rounded_expr(&read));
            let decided = match predicate {
                true => predicate_truth(&result),
                false => decided(mode, &expr, &result),
            };
            let mut outcome = Outcome { note, used, ..ok(&read, value, result) };
            outcome.decimal = result::decimal_lines(mode, &read, &outcome.lines, c.degrees());
            if mode == CasMode::Exact
                && let Some(before) = exact_text
                && let Some(line) = outcome.lines.first_mut()
                && line.sign == ResultSign::Equals
                && line.value.text != before
                // `0.5` er eksakt det samme som `1/2`; bare et avrundet tall får `≈`.
                && !exact_answer.as_ref().is_some_and(|e| result::same_value(e, &line.value.text))
            {
                line.sign = ResultSign::Approx;
            }
            match decided {
                Some(truth) => Outcome { boolean: Some(truth), ..truth_outcome(truth, outcome) },
                None => outcome,
            }
        }
        // Navnene motoren slo opp før den ga opp, følger med (Codex F1).
        Err(message) => Outcome { used, ..Outcome::engine(message) },
    }
}

/// La senere rader se følgen raden definerer eller føyer en startverdi til.
fn define_sequence(
    row: &cas_sequences::Row,
    outcome: Outcome,
    definitions: &mut Definitions,
) -> Outcome {
    if outcome.error.is_some() {
        definitions.remove(row.name());
        return outcome;
    }
    match cas_sequences::define(row, definitions) {
        Ok(()) => outcome,
        Err(message) => Outcome::failed(message),
    }
}

/// Er raden en sammenligning mellom tall (ingen ukjente) som kan avgjøres? En likning med ukjente,
/// `x = 2`, forblir en likning; kommandoer som `Løs(…)` berøres ikke.
fn decided(mode: CasMode, question: &Expr, result: &Expr) -> Option<bool> {
    let logic = matches!(
        question,
        Expr::Relation { .. }
            | Expr::Equation { .. }
            | Expr::Unary { op: skolecas_expr::UnaryOp::Not, .. }
            | Expr::Binary { op: skolecas_expr::BinaryOp::And | skolecas_expr::BinaryOp::Or, .. }
    );
    if !logic || !matches!(mode, CasMode::Exact | CasMode::Numeric) {
        return None;
    }
    skolecas_cas::decide(result)
}

/// Er raden et ja/nei-spørsmål til figuren (`ErVinkelrett(u, v)`, `p = ErParallell(g, h)`)?
/// Figuren svarer med 1 eller 0, som raden skriver «sann» eller «usann», slik objektet gjør.
fn is_predicate(expr: &Expr) -> bool {
    let value = match expr {
        Expr::Assign { params: None, .. } => expr.assigned_value().unwrap_or(expr),
        other => other,
    };
    let Expr::Call { name, .. } = value else { return false };
    commands::named(name)
        .any(|r| matches!(r.op, Op::Measure(MeasureOp::IsParallel | MeasureOp::IsPerpendicular)))
}

/// Svaret 1 eller 0 (også `p = 0`) på et ja/nei-spørsmål som sann eller usann.
#[expect(clippy::float_cmp, reason = "et sannhetssvar regnes ut til nøyaktig 1 eller 0")]
fn predicate_truth(result: &Expr) -> Option<bool> {
    let value = match result {
        Expr::Assign { params: None, .. } => result.assigned_value()?,
        other => other,
    };
    let v = skolecas_expr::eval_f64(value, &skolecas_expr::EmptyEnv).ok()?;
    if v == 1.0 {
        Some(true)
    } else if v == 0.0 {
        Some(false)
    } else {
        None
    }
}

/// Raden med svaret «sann» eller «usann». Teksten er nøytral; grensesnittet bruker `boolean`.
fn truth_outcome(truth: bool, outcome: Outcome) -> Outcome {
    let text = if truth { "true" } else { "false" };
    let value = ValueDto { text: text.to_owned(), latex: format!(r"\text{{{text}}}") };
    Outcome {
        lines: vec![result::line(crate::ResultSign::Gives, value.clone())],
        decimal: None,
        output: Some(value),
        ..outcome
    }
}

/// En funksjonsdefinisjon som bruker glidere (`f(x) := a x^3`), svarer med glidernavnene som
/// symboler, slik Utforsk viste definisjonen (R2, orkestratorens valg 2026-12-09). Bare svaret
/// som vises, endres: det raden gir videre (`result`), har fortsatt verdiene, så `f(2)` og
/// `Løs(…)` regner som før. Andre definisjoner (`b := 2a`) svarer med verdien (agentens forslag).
/// `local` sier om et navn er definert i en rad over uten å være et objekt en rad viser.
fn with_parameters(
    saved: &Row,
    full: &Expr,
    outcome: Outcome,
    local: impl Fn(&str) -> bool,
    c: &Construction,
    cas: &SymbolicCas,
    definitions: &Definitions,
) -> Outcome {
    if outcome.error.is_some() || !matches!(full, Expr::Assign { params: Some(_), .. }) {
        return outcome;
    }
    // Glidere i figuren, også de en rad viser (`a := 2` med glider); et lokalt tall med samme
    // navn er ingen glider.
    let sliders: Vec<String> = full
        .free_symbols()
        .into_iter()
        .filter(|n| c.find(n).and_then(|id| c.get(id)).is_some_and(|o| o.slider.is_some()))
        .filter(|n| !local(n))
        .collect();
    if sliders.is_empty() {
        return outcome;
    }
    let mut without = definitions.clone();
    for name in &sliders {
        without.remove(name);
    }
    let symbolic = run(saved.mode, full.clone(), c, cas, &without);
    if symbolic.error.is_some() || symbolic.output.is_none() {
        return outcome;
    }
    Outcome { lines: symbolic.lines, output: symbolic.output, decimal: symbolic.decimal, ..outcome }
}

/// La senere rader se det raden definerer. En rad uten svar skygger for navnet.
fn define(name: &str, outcome: Outcome, definitions: &mut Definitions) -> Outcome {
    definitions.remove(name);
    let Some(Expr::Assign { params, pieces, .. }) = &outcome.result else { return outcome };
    let mut free = std::collections::BTreeSet::new();
    for piece in pieces {
        free.extend(piece.value.free_symbols());
    }
    for p in params.iter().flatten() {
        free.remove(p);
    }
    if free.contains(name) {
        return Outcome::failed(msg!("circular", name = name));
    }
    let definition = Definition::pieces(params.clone(), pieces.clone());
    definitions.insert(name.to_owned(), definition);
    outcome
}

/// Alle radene regnet ut i rekkefølge mot dokumentet slik det er nå, med resultatet hver rad gir
/// videre. En rad ser bare oppover (R-b, brukerens valg 2026-12-09, Q10): et navn som ikke er
/// definert over raden, er et fritt symbol i den, selv om det defineres lenger ned. Hvert navn
/// har én definisjon (R-a); en rad som definerer det på nytt, gir feil.
#[expect(clippy::expect_used, reason = "pass uten gjenbruk (None) gir alltid Some")]
fn compute(
    rows: &[Row],
    c: &Construction,
    cas: &SymbolicCas,
    form: AnswerForm,
) -> (Vec<CasRowDto>, Vec<Option<Expr>>) {
    let all = pass(rows, c, cas, form, None).expect("uten gjenbruk gir gjennomgangen alltid svar");
    (all.dtos, all.results)
}

/// Det én gjennomgang av radene ga: svarene, det hver rad gir radene under, og det neste
/// gjennomgang trenger for å bruke radene om igjen ([`Reuse`]).
struct Pass {
    dtos: Vec<CasRowDto>,
    results: Vec<Option<Expr>>,
    traces: Vec<Trace>,
    figure_definitions: Definitions,
    owned: std::sync::Arc<Vec<Vec<String>>>,
    /// Hvilke rader som ble regnet ut (ikke spilt av).
    redone: Vec<bool>,
}

/// Som [`compute`]. Med `reuse` spilles radene som ikke kan være endret, av fra forrige
/// gjennomgang i stedet for å regnes ut; `None` når det likevel ikke går, og alt må regnes ut.
fn pass(
    rows: &[Row],
    c: &Construction,
    cas: &SymbolicCas,
    form: AnswerForm,
    reuse: Option<&Reuse>,
) -> Option<Pass> {
    cas.make_room(rows.len());
    let mut results: Vec<Option<Expr>> = Vec::new();
    let mut out = Vec::new();
    let mut traces: Vec<Trace> = Vec::new();
    let mut redone: Vec<bool> = Vec::new();
    let groups = Groups::new(c, rows);
    let mut locals = Locals::start_with(rows, c, &groups);
    // Eier radene andre objekter enn sist, ser radene andre navn over seg.
    if reuse.is_some_and(|r| r.last.owned != locals.owned) {
        return None;
    }
    // Det objektene i figuren er definert med, og det raden ser: definisjonene i rekkefølge. Et
    // objekt en rad eier, ses først av radene etter den (R-b).
    let figure_definitions = cas_engine::definitions(c);
    // Navnene som kan bety noe annet enn sist: objekter som er endret, og navn radene som regnes
    // ut på nytt, definerer (lagt til underveis).
    let mut dirty = reuse.map(|r| r.dirty_names(&figure_definitions)).unwrap_or_default();
    let mut sequential = figure_definitions.clone();
    sequential.retain(|name, _| !locals.is_below(name));
    // Hva hver rad henter fra figuren, så en rad som viser til den med `$n`, kan arve det, og
    // hva et radlokalt navn bygger på.
    let mut marks: Vec<BTreeSet<String>> = Vec::new();
    let mut local_marks: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // Objekter radene selv har vist i grafikken; raden er kilden til dem.
    let shown_by_rows: BTreeSet<&str> = rows.iter().filter_map(|r| r.shown_name(c)).collect();
    let mut listed_points = BTreeSet::new();
    let mut trial = None;
    // Første rad hver deloppgavebokstav står i, i denne loggen.
    let mut markers: BTreeMap<char, usize> = BTreeMap::new();
    for (index, saved) in rows.iter().enumerate() {
        let row = index + 1;
        // Et deloppgavemerke (`b)`) er en overskrift: det tolkes ikke og har ikke svar.
        if let Some(letter) = crate::subtasks::marker(&saved.input) {
            let first = *markers.entry(letter).or_insert(row);
            results.push(None);
            marks.push(BTreeSet::new());
            locals.pass(row, None);
            out.push(marker_row(row, saved, letter, first));
            traces.push(Trace::marker(saved));
            redone.push(false);
            continue;
        }
        let owns: Vec<u64> = saved
            .object(c)
            .map(|o| owned_with(c, &groups, o.id))
            .unwrap_or_default()
            .into_iter()
            .map(|id| id.0)
            .collect();
        if let Some(r) = reuse
            && r.clean(index, saved, &owns, &redone, &dirty)
        {
            // Raden leser ingenting som er endret: svaret og det den gir radene under, er det
            // samme som sist.
            let trace = &r.last.traces[index];
            if let Some((name, ..)) = &trace.passed {
                local_marks.insert(name.clone(), trace.marks.clone());
                match &trace.after {
                    Some(definition) => sequential.insert(name.clone(), definition.clone()),
                    None => sequential.remove(name),
                };
            }
            locals.pass(row, trace.passed.as_ref().map(|(n, f, s)| (n.as_str(), *f, *s)));
            for name in locals.owned_by(row) {
                if !sequential.contains_key(name)
                    && let Some(d) = figure_definitions.get(name)
                {
                    sequential.insert(name.clone(), d.clone());
                }
            }
            results.push(trace.result.clone());
            marks.push(trace.marks.clone());
            listed_points.extend(trace.listed.iter().copied());
            out.push(r.last.dtos[index].clone());
            traces.push(trace.clone());
            redone.push(false);
            continue;
        }
        // Det raden leser: navnene i teksten, i uttrykket, de motoren slo opp, og objektene
        // svaret bygger på.
        let mut reads = words(&saved.input);
        // Alle navnene motoren slår opp for raden, også i utregninger som ikke blir svaret og
        // navn som ikke var definert: får et av dem en definisjon, kan svaret bli et annet
        // (Codex F4).
        let seen = crate::cas_engine::Seen::start();
        let mut after = None;
        let mut defined = None;
        let mut equation = false;
        let mut interpretation = None;
        let mut is_figure = false;
        let mut figure = BTreeSet::new();
        let mut sliders = Vec::new();
        let mut redefined = None;
        let mut statement = None;
        let mut can_check = false;
        let mut passed = None;
        let mut movable = false;
        let definitions = &sequential;
        let (latex, set, outcome) = match parse_row_read(saved, row, c, &locals) {
            Ok((expr, refs, choice)) => {
                reads.extend(names_in(&expr));
                interpretation = choice;
                let references_rows = !refs.is_empty();
                statement = statement_of(saved, &expr, &locals);
                redefined = locals.redefinition(saved, &expr);
                passed = defines(&saved.input, saved.mode, &expr)
                    .filter(|_| redefined.is_none())
                    .map(|(name, function)| {
                        let sequence = cas_sequences::classify(&saved.input, saved.mode, &expr);
                        (name.to_owned(), function, sequence.is_some())
                    });
                sliders = used_sliders(saved, &expr, c, &locals);
                let latex = input_latex(&saved.input, &expr, &refs);
                // Et likningssett og en sjekk (`a == 3`, med ≟) vises som formel over svaret.
                let set = skolecas_expr::is_equation_set(&expr)
                    || (is_check(saved) && matches!(expr, Expr::Equation { .. }));
                // Før svar fra tidligere rader settes inn; de er alt på radianform.
                let asked = if c.degrees() { angles::radian_form(&expr) } else { expr.clone() };
                let full = substitute(&asked, &results);
                // Navnene `$n` setter inn, leses også.
                reads.extend(full.iter().flat_map(Expr::free_symbols));
                // En del av en følgedefinisjon vises som den er; leddene regnes ut når de brukes.
                let sequence = full
                    .as_ref()
                    .and_then(|e| cas_sequences::classify(&saved.input, saved.mode, e));
                let already = redefined
                    .as_ref()
                    .map(|(name, at)| msg!("cas.alreadyDefined", name = name, row = *at));
                // Raden hører til det andre rommet: den regnes ikke ut, men står med tilbudet om å
                // flytte eller skrive den om (`offer`).
                let wrong_room = room_error(c, saved, &expr, &locals);
                if let Some(message) = &wrong_room {
                    // Raden regnes ikke ut, så det er ikke noe valg å ta.
                    interpretation = None;
                    movable = is_space_row(&message.code)
                        && can_move(saved, row, &expr, rows, c, &locals, references_rows);
                }
                let outcome = match (&wrong_room, &already, &full, &sequence) {
                    (Some(message), ..) => Outcome::failed(message.clone()),
                    // Ett navn har én definisjon (R-a): raden regnes ikke ut.
                    (_, Some(message), _, _) => Outcome::failed(message.clone()),
                    (_, _, _, Some(row)) => run(CasMode::Keep, row.echo(), c, cas, definitions),
                    (_, _, Some(full), None)
                        if figure_row(saved, full, c)
                            && !(answered_by_cas(saved, full, c)
                                && run(saved.mode, full.clone(), c, cas, definitions)
                                    .error
                                    .is_none()) =>
                    {
                        is_figure = true;
                        let kept = match size(full) > MAX_NODES {
                            true => Outcome::echo(full.clone()),
                            false => run(CasMode::Keep, full.clone(), c, cas, definitions),
                        };
                        figure_outcome(saved, kept, c, cas, definitions)
                    }
                    (_, _, Some(full), None) => {
                        // En uklar rad står som uløst likning til eleven har valgt: den regnes ikke
                        // ut mot en tidligere definisjon av samme navn.
                        let unasked = unasked_name(&interpretation, full);
                        let outcome = match unasked {
                            Some(name) => {
                                let mut without = definitions.clone();
                                without.remove(name);
                                run(saved.mode, full.clone(), c, cas, &without)
                            }
                            None => run(saved.mode, full.clone(), c, cas, definitions),
                        };
                        let unanswered = outcome
                            .error
                            .as_ref()
                            .is_some_and(|e| FIGURE_ERRORS.contains(&e.code.as_str()))
                            || (outcome.error.is_none() && outcome.result.as_ref() == Some(full));
                        let refused = match unanswered && saved.object(c).is_none() {
                            true => figure_refusal(c, rows, row, full, &mut trial),
                            false => None,
                        };
                        if let Some(message) = refused {
                            Outcome::failed(message)
                        } else if builds_figure(saved, full, &outcome, c, &locals) {
                            is_figure = true;
                            let kept = run(CasMode::Keep, full.clone(), c, cas, definitions);
                            figure_outcome(saved, kept, c, cas, definitions)
                        } else if defines_by_cases(full, &outcome) {
                            run(CasMode::Keep, full.clone(), c, cas, definitions)
                        } else {
                            in_degrees(saved, outcome, c)
                        }
                    }
                    (_, _, None, None) => Outcome::failed(msg!("cas.unknownRowUnnamed")),
                };
                // `=` svarer aldri sann eller usann (Q13): raden nektes, og eleven kan sjekke i stedet.
                let refused = match (is_figure, &sequence) {
                    (false, None) => refusal(saved, &expr, &statement, &outcome),
                    _ => None,
                };
                can_check = refused.is_some();
                reads.extend(outcome.used.iter().cloned());
                let outcome = match refused {
                    Some(message) => Outcome::failed(message),
                    None => outcome,
                };
                if outcome.error.is_none() {
                    for name in &outcome.used {
                        match local_marks.get(name) {
                            Some(inherited) => figure.extend(inherited.iter().cloned()),
                            None if !shown_by_rows.contains(name.as_str()) => {
                                figure.insert(name.clone());
                            }
                            None => {}
                        }
                    }
                    for n in &refs {
                        let inherited = n.checked_sub(1).and_then(|i| marks.get(i));
                        figure.extend(inherited.into_iter().flatten().cloned());
                    }
                }
                let outcome = match (&full, sequence.is_none() && !is_figure) {
                    (Some(full), true) => {
                        let local = |n: &str| locals.contains_key(n) && !live(rows, c, n);
                        with_parameters(saved, full, outcome, local, c, cas, definitions)
                    }
                    _ => outcome,
                };
                let outcome = match &passed {
                    Some((name, _, _)) => {
                        local_marks.insert(name.clone(), figure.clone());
                        let outcome = match &sequence {
                            Some(row) => define_sequence(row, outcome, &mut sequential),
                            None => define(name, outcome, &mut sequential),
                        };
                        after = sequential.get(name).cloned();
                        defined = outcome.error.is_none().then(|| name.clone());
                        outcome
                    }
                    None => outcome,
                };
                // `f(x) = 2` med f definert over raden er en likning i x; raden sier hvor f er
                // definert. (`a = 5` med a definert er nektet og alt en feil.)
                let outcome = match (&statement, outcome.error.is_none()) {
                    (Some(Statement { name, row: at, .. }), true) => Outcome {
                        note: Some(msg!("cas.definedAbove", name = name, row = *at)),
                        ..outcome
                    },
                    _ => outcome,
                };
                // En sjekk som er avgjort (`a == 3` gir usann), er ingen likning å løse: ingen lapp.
                equation = outcome.error.is_none()
                    && outcome.boolean.is_none()
                    && crate::solve_note::unsolved(saved.mode, &expr);
                (latex, set, outcome)
            }
            Err(e) => (String::new(), false, Outcome::failed(e.error)),
        };
        locals.pass(
            row,
            passed.as_ref().map(|(name, function, seq)| (name.as_str(), *function, *seq)),
        );
        // Objektene raden eier, ses av radene under (R-b).
        for name in locals.owned_by(row) {
            if !sequential.contains_key(name)
                && let Some(d) = figure_definitions.get(name)
            {
                sequential.insert(name.clone(), d.clone());
            }
        }
        let shown = saved.object(c).is_some();
        let undefined_names = match outcome.error.is_none() {
            true => wanted_sliders(c, rows, row, &locals, &mut trial),
            false => Vec::new(),
        };
        // Et svar som bare er et tall, gir ingenting å vise i grafikken.
        let number_only = outcome.error.is_none()
            && outcome.boolean.is_none()
            && defined.is_none()
            && !shown
            && !is_figure
            && outcome.result.as_ref().is_some_and(|r| {
                !result::is_statement(r)
                    && r.free_symbols().is_empty()
                    && skolecas_expr::eval_f64(r, &skolecas_expr::EmptyEnv).is_ok()
            });
        let result = outcome.result;
        let conic = match outcome.error {
            None => conic_answer(saved, c, is_figure),
            Some(_) => None,
        };
        // Motoren har regnet eksakt; svarformen avgjør bare hvilke linjer som vises.
        let alternate = outcome.decimal.is_some() && conic.is_none();
        let mut lines = outcome.lines;
        let mut output = outcome.output;
        if let Some(decimal) = outcome.decimal
            && (form == AnswerForm::Decimal) != saved.flipped
        {
            // Opplesing, lagret svar og eksport følger formen raden står i. `$n` og definisjoner
            // bruker fortsatt det eksakte uttrykket (`result`).
            output = decimal.first().map(|l| l.value.clone()).or(output);
            lines = decimal;
        }
        if let Some((equation, sign)) = conic {
            // Bare det som vises; `$n` bruker fortsatt det motoren regnet (`result`).
            lines = vec![result::line(sign, equation.clone())];
            output = Some(equation);
        }
        let from_figure = figure_message(c, cas, &figure);
        let offer = offer_of(outcome.error.as_ref(), movable);
        let mut listed = Vec::new();
        let new_points = new_points(c, saved, &shown_by_rows, &mut listed_points, &mut listed);
        reads.extend(figure.iter().cloned());
        reads.extend(seen.finish());
        let trace = Trace {
            saved: saved.clone(),
            result: result.clone(),
            marks: figure.clone(),
            passed: passed.clone(),
            after,
            listed,
            reads,
            refs: placeholders(&saved.input).1,
        };
        if let Some(r) = reuse {
            // Raden er regnet ut på nytt. Gir den radene under noe annet enn navnene, numrene og
            // punktene den ga sist, kan de ikke brukes om igjen.
            if !r.last.traces[index].same_for_others(&trace) {
                return None;
            }
            if let Some((name, ..)) = &passed {
                dirty.insert(name.clone());
            }
        }
        results.push(result);
        marks.push(figure);
        traces.push(trace);
        redone.push(true);
        let defined_in =
            redefined.as_ref().map(|(_, at)| *at).or(statement.as_ref().map(|s| s.row));
        out.push(CasRowDto {
            row,
            input: saved.input.clone(),
            mode: saved.mode,
            input_display: set.then(|| latex.clone()),
            input_latex: latex,
            output,
            result: lines,
            alternate,
            boolean: outcome.boolean,
            status: outcome.status,
            error: outcome.error,
            shown,
            number_only,
            defines: defined,
            equation,
            interpretation,
            note: outcome.note.map(Into::into),
            from_figure,
            new_points,
            figure: is_figure,
            object: saved.object(c).map(|o| o.id.0),
            owns,
            sliders,
            undefined_names,
            defined_in,
            can_check,
            offer,
            subtask: None,
        });
    }
    Some(Pass { dtos: out, results, figure_definitions, owned: locals.owned, redone, traces })
}

/// Det en rad leste og ga radene under sist den ble regnet ut, så den kan spilles av i stedet
/// for å regnes ut igjen ([`Reuse`]).
#[derive(Clone)]
struct Trace {
    saved: Row,
    /// Det `$n` til raden gir.
    result: Option<Expr>,
    /// Objektene i figuren svaret bygger på (`from_figure`), som radene som bruker den, arver.
    marks: BTreeSet<String>,
    /// Navnet raden definerer for radene under, om det er en funksjon og om det er en følge.
    passed: Option<(String, bool, bool)>,
    /// Definisjonen av `passed` radene under ser etter raden; `None` når navnet er tatt bort.
    after: Option<Definition>,
    /// Punktene raden er den første som nevner som nye (`new_points`).
    listed: Vec<ObjectId>,
    /// Navnene raden leser: i teksten, i uttrykket, dem motoren slo opp og objektene svaret
    /// bygger på.
    reads: BTreeSet<String>,
    /// Radene den viser til med `$n`.
    refs: Vec<usize>,
}

impl Trace {
    fn marker(saved: &Row) -> Trace {
        Trace {
            saved: saved.clone(),
            result: None,
            marks: BTreeSet::new(),
            passed: None,
            after: None,
            listed: Vec::new(),
            reads: BTreeSet::new(),
            refs: Vec::new(),
        }
    }

    /// Gir raden `now` radene under det samme å lese som denne gjorde? Det er navnet den
    /// definerer og punktene den nevner, og når teksten er endret, navnene og radnumrene i den:
    /// andre rader leser teksten selv (`others_build_on`, `graphics_source`). Hva navnet
    /// betyr, sjekkes for hver rad under (`dirty`).
    fn same_for_others(&self, now: &Trace) -> bool {
        self.passed == now.passed
            && self.listed == now.listed
            && (self.saved.input == now.saved.input
                || (words(&self.saved.input) == words(&now.saved.input) && self.refs == now.refs))
    }
}

/// Ordene i teksten som kan være navn: alt mellom tegn som ikke er bokstaver, sifre eller `_`,
/// uten rene tall.
fn words(text: &str) -> BTreeSet<String> {
    text.split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .filter(|w| !w.is_empty() && !w.bytes().all(|b| b.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

/// Kan navnet være en celle i regnearket (`A1`, `BC12`)? Celler er ikke objekter, så en endring
/// i dem synes ikke i objektene en rad leser.
fn cell_like(name: &str) -> bool {
    let letters = name.bytes().take_while(u8::is_ascii_uppercase).count();
    letters > 0 && name.len() > letters && name.bytes().skip(letters).all(|b| b.is_ascii_digit())
}

/// Leser objektet et navn som kan være en celle i regnearket og ikke er et objekt?
fn reads_cells(o: &skolecas_geo::GeoObject) -> bool {
    let expressions = o.definition.expr().into_iter().chain(o.effective_expr());
    expressions.flat_map(Expr::free_symbols).any(|n| cell_like(&n))
}

/// Forrige gjennomgang og det som er endret siden: radene som ikke leser noe av det, spilles av.
///
/// Gjenbruk krever at bare objektene er endret: de samme objektene (id, navn og slag), de samme
/// radene med samme tekst, det samme søkeutsnittet og de samme valgene. Ellers regnes alt ut.
/// Velg heller å regne en rad for mye enn å spille av en som er feil.
pub(crate) struct Reuse<'a> {
    last: &'a Last,
    /// Objektene som er endret siden sist, og alt som bygger på dem.
    changed: HashSet<ObjectId>,
    /// Navnene deres.
    changed_names: BTreeSet<String>,
    /// Plassene i `last.objects` som er endret (uten det som bygger på dem).
    at: Vec<usize>,
}

impl<'a> Reuse<'a> {
    fn new(last: &'a Last, stamp: Stamp, rows: &[Row], c: &Construction) -> Option<Reuse<'a>> {
        if (Stamp { revision: last.stamp.revision, ..stamp }) != last.stamp {
            return None;
        }
        let same_place = |now: &Row, before: &Row| {
            now.graphics == before.graphics
                && now.mode == before.mode
                && now.interpretation == before.interpretation
                && now.flipped == before.flipped
                && now.included == before.included
                && now.is_marker() == before.is_marker()
        };
        if rows.len() != last.traces.len()
            || rows.iter().zip(&last.traces).any(|(now, t)| !same_place(now, &t.saved))
            || c.len() != last.objects.len()
            || c.search_view() != last.view
        {
            return None;
        }
        let mut at = Vec::new();
        let mut changed = HashSet::new();
        // Objektene som selv har en annen verdi enn sist (uten det som bygger på dem).
        let mut moved = HashSet::new();
        for (i, (now, before)) in c.objects().zip(&last.objects).enumerate() {
            if now.id != before.id || now.name != before.name || now.kind != before.kind {
                return None;
            }
            if now != before {
                at.push(i);
                changed.insert(now.id);
                moved.insert(now.id);
            }
            // Et objekt som leser celler i regnearket, kan regne annerledes med samme definisjon
            // og verdi (`f(x) = A1 x`), og cellene er ingen foreldre: det regnes alltid som endret
            // (Codex F2).
            if reads_cells(now) {
                changed.insert(now.id);
            }
        }
        if !changed.is_empty() {
            let mut children: HashMap<ObjectId, Vec<ObjectId>> = HashMap::new();
            for o in c.objects() {
                for parent in o.parents() {
                    children.entry(*parent).or_default().push(o.id);
                }
            }
            let mut queue: Vec<ObjectId> = changed.iter().copied().collect();
            while let Some(id) = queue.pop() {
                for child in children.get(&id).into_iter().flatten() {
                    if changed.insert(*child) {
                        queue.push(*child);
                    }
                }
            }
        }
        // En endret rad kan endre hva radene over og under den svarer på mange måter (navnene
        // under, flyttetilbud, `$n`, deloppgaver); da regnes alt ut (Codex F3, 2026-12-11). Unntaket
        // er raden til et fritt punkt eller en glider som selv er flyttet: teksten er den
        // `follow_points` skriver, og før og nå er bare tallene i verdien ulike (`P = (1, 2)` blir
        // `P = (1.5, 2)`). Den regnes ut på nytt. Et annet navn, en indeks, en eksponent eller noe
        // annet enn tall i verdien gir full utregning (Codex F5).
        let followed = |now: &Row, before: &Row| {
            let Some(object) = now.graphics.and_then(|id| c.get(id)) else { return false };
            let form = |text: &str| number_form(text, &object.name);
            moved.contains(&object.id)
                && Row { input: before.input.clone(), ..now.clone() } == *before
                && PointRow::of(c, now).and_then(|p| p.text(c)).is_some_and(|t| t == now.input)
                && form(&now.input).is_some_and(|f| Some(f) == form(&before.input))
        };
        if rows.iter().zip(&last.traces).any(|(now, t)| *now != t.saved && !followed(now, &t.saved))
        {
            return None;
        }
        let changed_names =
            c.objects().filter(|o| changed.contains(&o.id)).map(|o| o.name.clone()).collect();
        Some(Reuse { last, changed, changed_names, at })
    }

    /// Navnene som kan bety noe annet enn sist: de endrede objektene og definisjonene i figuren
    /// som er andre enn sist.
    fn dirty_names(&self, figure_definitions: &Definitions) -> BTreeSet<String> {
        let mut names = self.changed_names.clone();
        let before = &self.last.figure_definitions;
        for (name, definition) in figure_definitions {
            if before.get(name) != Some(definition) {
                names.insert(name.clone());
            }
        }
        names.extend(before.keys().filter(|n| !figure_definitions.contains_key(*n)).cloned());
        names
    }

    /// Kan rad `index` (fra 0) spilles av? Den er den samme, eier de samme objektene, og leser
    /// ingen navn som kan være endret, ingen celler og ingen rad som er regnet ut på nytt.
    fn clean(
        &self,
        index: usize,
        saved: &Row,
        owns: &[u64],
        redone: &[bool],
        dirty: &BTreeSet<String>,
    ) -> bool {
        let trace = &self.last.traces[index];
        let changed = |id: ObjectId| self.changed.contains(&id);
        // En rad med feil har kanskje ikke fått sett alt den leser (motoren ga opp underveis), så
        // den regnes alltid ut på nytt (Codex F1).
        trace.saved == *saved
            && self.last.dtos[index].error.is_none()
            && self.last.dtos[index].owns == owns
            && !saved.graphics.is_some_and(changed)
            && !owns.iter().any(|id| changed(ObjectId(*id)))
            && !trace
                .refs
                .iter()
                .any(|n| n.checked_sub(1).and_then(|k| redone.get(k)).copied().unwrap_or(false))
            && !trace.reads.iter().any(|n| dirty.contains(n) || cell_like(n))
    }
}

/// Radene slik de sist ble regnet ut, med det som trengs for å bruke dem om igjen.
pub(crate) struct Last {
    stamp: Stamp,
    dtos: Vec<CasRowDto>,
    traces: Vec<Trace>,
    /// Objektene i konstruksjonen, i rekkefølgen [`Construction::objects`] gir dem.
    objects: Vec<skolecas_geo::GeoObject>,
    figure_definitions: Definitions,
    owned: std::sync::Arc<Vec<Vec<String>>>,
    /// Søkeutsnittet ([`Construction::search_view`]); figurrader kan lete i det.
    view: Option<(f64, f64)>,
    names: Names,
}

/// Raden for deloppgavemerket `letter` på rad `row`; `first` er raden bokstaven først står i
/// loggen. Står den alt over, får raden en melding (P3), men den er ingen feilrad.
fn marker_row(row: usize, saved: &Row, letter: char, first: usize) -> CasRowDto {
    let letter = letter.to_string();
    let again =
        (first != row).then(|| msg!("cas.subtaskAgain", letter = letter.clone(), row = first));
    CasRowDto {
        row,
        input: saved.input.clone(),
        mode: saved.mode,
        input_latex: String::new(),
        input_display: None,
        output: None,
        result: Vec::new(),
        alternate: false,
        status: CasStatus::Ok,
        error: None,
        boolean: None,
        shown: false,
        number_only: false,
        defines: None,
        equation: false,
        interpretation: None,
        note: again.map(Into::into),
        from_figure: None,
        new_points: None,
        figure: false,
        object: None,
        owns: Vec::new(),
        sliders: Vec::new(),
        undefined_names: Vec::new(),
        defined_in: None,
        can_check: false,
        offer: None,
        subtask: Some(letter),
    }
}

/// Feilen når raden hører til det andre rommet enn konstruksjonen tolker i (to flater). Raden
/// leses slik knappen ber om den (`Løs`, `Deriver` …), så det som bare regnes ut, går gjennom likt
/// i begge rom (`Løs(x + z = 3; z)`).
///
/// Raden sjekkes slik motoren ser den: et navn raden leser, og som er definert over (`z := 2`,
/// så `y = z x`), er verdien sin og ikke koordinaten `z`, og i en sjekk (`z == 2`) er x, y og z
/// aldri koordinater. Navnene byttes derfor ut før rommet spørres.
fn room_error(c: &Construction, saved: &Row, expr: &Expr, locals: &Locals) -> Option<Message> {
    let check = is_check(saved);
    let bound = |name: &str| UNKNOWNS.contains(&name) && (check || known_name(name, c, locals));
    let seen = rewrite(expr, &|e| match e {
        Expr::Symbol(name) if bound(name) => Some(Expr::symbol(format!("{name}_bound"))),
        _ => None,
    });
    c.check_room(&cas_engine::with_command(saved.mode, &seen)).err().map(|e| e.message())
}

/// Feilkodene til en rad som hører til 3D, og som kan flyttes dit.
fn is_space_row(code: &str) -> bool {
    matches!(code, "plane.spaceValue" | "plane.spaceVector")
}

/// Navnene uttrykket bruker: symbolene og funksjonene det kaller. Parametrene i en definisjon
/// regnes ikke med.
fn names_in(expr: &Expr) -> BTreeSet<String> {
    fn calls(expr: &Expr, out: &mut BTreeSet<String>) {
        if let Expr::Call { name, .. } = expr {
            out.insert(name.clone());
        }
        expr.children().into_iter().for_each(|child| calls(child, out));
    }
    let mut names = expr.free_symbols();
    calls(expr, &mut names);
    names
}

/// Kan rad `row` (fra 1) flyttes fra 2D til 3D uten at noe endrer mening? Den kan ikke
/// - vise til en annen rad med `$n` (nummeret ville peke på en annen rad i 3D),
/// - lese et navn som er definert i 2D (flatene deler ingen navn; i 3D er det noe annet eller
///   ukjent). Innebygde funksjoner og konstanter regnes ikke,
/// - eie objekter andre rader bygger på (de ville gått med når raden fjernes),
/// - ha andre rader som bygger på den: `$n`, eller et navn raden definerer eller eier,
/// - være en rad rommet selv nekter (`Sirkel((0, 0, 0), 2)`: en planfigur).
fn can_move(
    saved: &Row,
    row: usize,
    expr: &Expr,
    rows: &[Row],
    c: &Construction,
    locals: &Locals,
    references_rows: bool,
) -> bool {
    if references_rows || removal(c, rows, row).rows != [row] {
        return false;
    }
    let own = defines(&saved.input, saved.mode, expr).map(|(name, _)| name.to_owned());
    let reads_plane_names =
        names_in(expr).iter().any(|name| Some(name) != own.as_ref() && known_name(name, c, locals));
    if reads_plane_names {
        return false;
    }
    let room = Construction::new_space();
    if room.check_room(&cas_engine::with_command(saved.mode, expr)).is_err() {
        return false;
    }
    let mut mine: BTreeSet<String> = locals.owned_by(row).iter().cloned().collect();
    mine.extend(own);
    !others_build_on(rows, row, c, &mine)
}

/// Bruker en annen rad enn `row` svaret på den (`$row`) eller ett av navnene `names`? Radene leses
/// både som uttrykk og som tekst, så et navn står selv om raden ikke lar seg tolke.
fn others_build_on(rows: &[Row], row: usize, c: &Construction, names: &BTreeSet<String>) -> bool {
    let mut locals = Locals::start(rows, c);
    for (index, other) in rows.iter().enumerate() {
        let n = index + 1;
        let parsed = parse_row(other, n, c, &locals).ok();
        // Overskriften `A)` bruker ikke punktet A.
        if n != row && !other.is_marker() {
            let (source, refs) = placeholders(&other.input);
            if refs.contains(&row) {
                return true;
            }
            let words = source.split(|ch: char| !(ch.is_alphanumeric() || ch == '_'));
            let mut used: BTreeSet<String> = words
                .flat_map(|w| [w, w.trim_start_matches(|ch: char| ch.is_ascii_digit())])
                .map(str::to_owned)
                .collect();
            if let Some((expr, _)) = &parsed {
                used.extend(names_in(expr));
            }
            if used.iter().any(|name| names.contains(name)) {
                return true;
            }
        }
        advance(&mut locals, other, n, parsed.as_ref().map(|(expr, _)| expr));
    }
    false
}

/// Kan raden `saved` stå som ny, siste rad i `rows` på flaten `c`? Radene regnes ut med den, og
/// svaret er feilen den får (rommet nekter den, eller navnet er tatt), uten at noe skrives:
/// `cas_move_to_space` spør før den fjerner raden fra 2D.
pub(crate) fn fits_surface(
    rows: &[Row],
    saved: &Row,
    c: &Construction,
    cas: &SymbolicCas,
    form: AnswerForm,
) -> Result<(), Message> {
    let mut all = rows.to_vec();
    all.push(saved.clone());
    match evaluate(&all, c, cas, form).pop().and_then(|last| last.error) {
        Some(error) => Err(error.into()),
        None => Ok(()),
    }
}

/// Hva eleven kan gjøre med en rad som står på feil flate, utledet av feilen raden har.
/// `movable` sier om en rad med romfeil kan flyttes (se [`can_move`]).
fn offer_of(error: Option<&ErrorDto>, movable: bool) -> Option<RowOfferDto> {
    let error = error?;
    match error.code.as_str() {
        code if is_space_row(code) => movable.then_some(RowOfferDto::MoveToSpace),
        "space.planePoint" => match error.params.get("rewrite") {
            Some(Param::Text(text)) => Some(RowOfferDto::Rewrite { text: text.clone() }),
            _ => None,
        },
        _ => None,
    }
}

/// Navnene som må bli glidere før rad `row` kan vises, eller før objektet til en vist rad som er
/// skrevet om (`f(x) = a x^2`), kan følge teksten. Glidere lages ikke ved Enter (brukerens valg
/// S1, `SLIDERS_ON_ENTER`), så raden spør med «Lag glidere». Visningen prøves på en kopi av
/// konstruksjonen (`trial`, laget første gang den trengs), og bare når raden har et navn som
/// ikke er definert.
fn wanted_sliders(
    c: &Construction,
    rows: &[Row],
    row: usize,
    locals: &Locals,
    trial: &mut Option<Construction>,
) -> Vec<String> {
    let saved = &rows[row - 1];
    let Ok(expr) = c.parse_over(&locals.figure, &saved.input) else { return Vec::new() };
    let params: BTreeSet<&String> = match &expr {
        Expr::Assign { params: Some(p), .. } => p.iter().collect(),
        _ => BTreeSet::new(),
    };
    let unknown = expr.free_symbols().into_iter().any(|n| {
        !matches!(n.as_str(), "x" | "y" | "z")
            && !params.contains(&n)
            && !locals.contains_key(n.as_str())
            && c.find(&n).is_none()
    });
    if !unknown || !may_draw(saved, row, rows, c) {
        return Vec::new();
    }
    let copy = trial.get_or_insert_with(|| c.clone());
    let mut rows = rows.to_vec();
    let tried = copy.transaction(|copy| {
        match rows[row - 1].object(copy).map(|o| o.id) {
            // En vist rad som er skrevet om: prøv å gjøre objektet til det raden sier.
            Some(id) => {
                let expr = graphics_source(&rows, row, copy)?;
                copy.edit_input_with(id, expr, Sliders::Reject)?;
            }
            None => set_shown(copy, &mut rows, row, true, Sliders::Reject)?,
        }
        // Alt prøves bare; kopien rulles tilbake.
        Err::<(), _>(GeoError::Symbolic(msg!("row.noObject")))
    });
    match tried {
        Err(GeoError::UndefinedNames(names)) => names,
        _ => Vec::new(),
    }
}

/// Forklaringen figuren gir når en konstruksjonskommando får argumenter den ikke kan bruke
/// (`Midtpunkt(A, 3, 4)`, `Skjæring(a, y = x)`, `Normal(1, 2)`), slik Utforsk ga den. Motoren
/// har da bare en uklar feil (`cas.notPoint`) eller lar kallet stå uregnet. Kallet prøves på en
/// kopi av konstruksjonen (`trial`), som rulles tilbake. `None` når figuren godtar kallet, eller
/// feilen ikke forklarer argumentene (et navn som ikke er definert, gir «Lag glidere»).
fn figure_refusal(
    c: &Construction,
    rows: &[Row],
    row: usize,
    full: &Expr,
    trial: &mut Option<Construction>,
) -> Option<Message> {
    let value = match full {
        Expr::Assign { params: None, .. } => full.assigned_value().unwrap_or(full),
        other => other,
    };
    let Expr::Call { name, .. } = value else { return None };
    if !commands::named(name).any(|r| r.owner() != commands::Owner::Cas) {
        return None;
    }
    let expr = graphics_source(rows, row, c).ok()?;
    let copy = trial.get_or_insert_with(|| c.clone());
    let mut refused = None;
    let _ = copy.transaction(|copy| {
        if let Err(e) = copy.input_with(expr, Sliders::Reject) {
            refused = Some(e);
        }
        // Alt prøves bare; kopien rulles tilbake.
        Err::<(), _>(GeoError::Symbolic(msg!("row.noObject")))
    });
    match refused? {
        e @ (GeoError::Arguments { .. } | GeoError::WrongType { .. }) => Some(e.message()),
        GeoError::InvalidDefinition(m) | GeoError::InvalidExpression(m) if m.is_sentence() => {
            Some(m)
        }
        _ => None,
    }
}

/// Gliderne raden bruker uten å eie dem: navn i raden som ikke er definert i en tidligere rad,
/// og som er en glider i figuren.
fn used_sliders(saved: &Row, expr: &Expr, c: &Construction, locals: &Locals) -> Vec<u64> {
    let own = saved.graphics;
    let params: BTreeSet<&String> = match expr {
        Expr::Assign { params: Some(p), .. } => p.iter().collect(),
        _ => BTreeSet::new(),
    };
    expr.free_symbols()
        .iter()
        // Gliderne står i rader over (H1), så også navn definert over gjelder, men ikke en glider
        // raden selv eller en rad under eier.
        .filter(|n| !params.contains(n) && !locals.is_below(n.as_str()))
        .filter_map(|n| c.find(n))
        .filter(|id| Some(*id) != own)
        .filter(|id| c.get(*id).is_some_and(|o| o.slider.is_some()))
        .map(|id| id.0)
        .collect()
}

/// «Fra figuren: a = 1, f(x) = x²»: tall med verdi, funksjoner med definisjon og andre objekter
/// med navn. `None` når raden ikke bruker noe fra figuren.
fn figure_message(
    c: &Construction,
    cas: &SymbolicCas,
    names: &BTreeSet<String>,
) -> Option<ErrorDto> {
    let entries: Vec<Message> = names
        .iter()
        .filter_map(|name| {
            let object = c.get(c.find(name)?)?;
            let dto = crate::object::dto(c, object, cas);
            let (text, latex) = match object.kind {
                // Et tall skrevet rett ut («a = 1») har definisjonen som verdi.
                ObjectKind::Number | ObjectKind::Angle => {
                    match dto.decimal_value.or(dto.exact_value) {
                        Some(value) => (
                            format!("{name} = {}", value.text),
                            format!("{name} = {}", value.latex),
                        ),
                        None => (dto.text, dto.latex),
                    }
                }
                ObjectKind::Function => (dto.text, dto.latex),
                _ => (name.clone(), name.clone()),
            };
            Some(msg!("math.value", text = text).with("latex", latex))
        })
        .collect();
    (!entries.is_empty()).then(|| msg!("cas.fromFigure", names = entries).into())
}

pub(crate) fn evaluate(
    rows: &[Row],
    c: &Construction,
    cas: &SymbolicCas,
    form: AnswerForm,
) -> Vec<CasRowDto> {
    compute(rows, c, cas, form).0
}

/// Alt radsvarene regnes ut av.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stamp {
    /// Hvilket dokument; nummeret på innholdet begynner på nytt i et nytt.
    pub generation: u64,
    /// Nummeret på innholdet i konstruksjonen ([`Construction::revision`]).
    pub revision: u64,
    /// Nummeret på det som er felles for flatene (oppgavene og valgene i dokumentet).
    pub frame: u64,
    /// Vinkelenheten i konstruksjonen. Den kan byttes uten at innholdet får nytt nummer.
    pub degrees: bool,
    /// Valgene svarene skrives etter.
    pub rounding: Rounding,
    pub answer_form: AnswerForm,
    pub angle_unit: AngleUnit,
    pub language: Language,
}

/// Radene slik de sist ble regnet ut. Svaret på en endring, øyeblikksbildet etter den og
/// sikkerhetskopien spør alle om de samme radene. Etter en endring regnes bare radene som kan
/// være berørt, ut på nytt ([`Reuse`]).
#[derive(Default)]
pub(crate) struct Memo {
    last: Option<Last>,
    /// Ganger radene er gjennomgått.
    #[cfg(test)]
    pub computed: usize,
    /// Radene som ble regnet ut i siste gjennomgang.
    #[cfg(test)]
    pub redone: usize,
}

impl Memo {
    /// Radene `rows` for innholdet `stamp`, regnet ut når de ikke huskes.
    #[expect(clippy::expect_used, reason = "pass uten gjenbruk (None) gir alltid Some")]
    pub(crate) fn get(
        &mut self,
        stamp: Stamp,
        rows: &[Row],
        c: &Construction,
        cas: &SymbolicCas,
        form: AnswerForm,
    ) -> Vec<CasRowDto> {
        if let Some(last) = &self.last
            && last.stamp == stamp
        {
            return last.dtos.clone();
        }
        let previous = self.last.take();
        let reuse = previous.as_ref().and_then(|last| Reuse::new(last, stamp, rows, c));
        let reused = reuse.as_ref().and_then(|r| pass(rows, c, cas, form, Some(r)));
        let at = reuse.map(|r| r.at);
        let (all, objects, names) = match (reused, previous, at) {
            (Some(all), Some(previous), Some(at)) => {
                // Bare objektene som er endret, kopieres på nytt.
                let mut objects = previous.objects;
                let mut at = at.into_iter().peekable();
                for (i, o) in c.objects().enumerate() {
                    if at.next_if_eq(&i).is_some() {
                        objects[i] = o.clone();
                    }
                }
                #[cfg(debug_assertions)]
                same_as_full(&all, rows, c, form);
                let names = previous.names.kept(&all.redone);
                (all, objects, names)
            }
            _ => {
                let all =
                    pass(rows, c, cas, form, None).expect("uten gjenbruk gir gjennomgangen svar");
                (all, c.objects().cloned().collect(), Names::default())
            }
        };
        #[cfg(test)]
        {
            self.computed += 1;
            self.redone = all.redone.iter().filter(|r| **r).count();
        }
        let dtos = all.dtos.clone();
        self.last = Some(Last {
            stamp,
            dtos: all.dtos,
            traces: all.traces,
            objects,
            figure_definitions: all.figure_definitions,
            owned: all.owned,
            view: c.search_view(),
            names,
        });
        dtos
    }

    /// Det navnene i radene regnes av, for radene [`Memo::get`] sist ga.
    #[expect(clippy::expect_used, reason = "kalles bare etter Memo::get, som setter last")]
    pub(crate) fn names(&mut self) -> &mut Names {
        &mut self.last.as_mut().expect("radene er regnet ut").names
    }
}

/// Radene som er spilt av, er de samme som en ny utregning av alt gir (bare i debug-bygg, så
/// testene og e2e prøver gjenbruken). Utregningen bruker en egen motor uten hukommelse, så et
/// husket svar ikke kan skjule en feil.
#[cfg(debug_assertions)]
#[expect(clippy::expect_used, reason = "pass uten gjenbruk (None) gir alltid Some")]
fn same_as_full(reused: &Pass, rows: &[Row], c: &Construction, form: AnswerForm) {
    let fresh = SymbolicCas::default();
    let full = pass(rows, c, &fresh, form, None).expect("uten gjenbruk gir gjennomgangen svar");
    for (i, (a, b)) in reused.dtos.iter().zip(&full.dtos).enumerate() {
        assert_eq!(a, b, "rad {} brukt om igjen er ikke den samme som utregnet", i + 1);
    }
    assert_eq!(reused.dtos.len(), full.dtos.len());
    assert_eq!(reused.results, full.results, "svarene radene gir videre (`$n`)");
}

/// Bytt `#n` med svaret på rad `n` slik det er nå. I motsetning til `$n` følger det ikke med.
pub(crate) fn copy_outputs(
    text: &str,
    row: usize,
    rows: &[Row],
    c: &Construction,
    cas: &SymbolicCas,
) -> Result<String, RowError> {
    if !text.contains('#') {
        return Ok(text.to_owned());
    }
    let (_, results) =
        compute(&rows[..rows.len().min(row.saturating_sub(1))], c, cas, AnswerForm::Exact);
    map_marks(text, '#', |n| {
        let found = n.checked_sub(1).and_then(|i| results.get(i)?.as_ref());
        let Some(result) = found else {
            let name = format!("#{n}");
            return Err(RowError::whole(text, msg!("unknownRow", name = name)));
        };
        let value = match result {
            Expr::Assign { pieces, .. } => &pieces[0].value,
            other => other,
        };
        let value = &if c.degrees() { angles::degree_form(value) } else { value.clone() };
        let copy = to_text(value);
        let atom = matches!(
            value,
            Expr::Number(_)
                | Expr::Symbol(_)
                | Expr::Constant(_)
                | Expr::List(_)
                | Expr::Tuple(_)
                | Expr::Call { .. }
        );
        Ok(if atom || copy.trim() == text.trim() { copy } else { format!("({copy})") })
    })
}

/// Etter at rad `removed` (fra 1) er fjernet: referansene til radene etter får nye numre, og
/// referanser til den fjernede raden peker ingen steder.
pub(crate) fn renumber(rows: &mut [Row], removed: usize) {
    for row in rows.iter_mut().skip(removed - 1) {
        let renumbered = map_marks_outside_text::<std::convert::Infallible>(&row.input, '$', |n| {
            Ok(match n {
                n if n == removed => "$0".to_owned(),
                n if n > removed => format!("${}", n - 1),
                n => format!("${n}"),
            })
        });
        row.input = renumbered.unwrap_or_default();
    }
}

// Visning i grafikken.

/// En definisjon fra en tidligere rad, satt inn i raden som vises.
#[derive(Clone)]
struct Source {
    name: String,
    params: Option<Vec<String>>,
    value: Expr,
}

/// Er `name` kommandoen for en egen regresjonsmodell (`RegModell`)? Modellen står sist.
fn custom_model(name: &str) -> bool {
    commands::find(commands::Owner::Regression, name)
        .is_some_and(|c| matches!(c.op, Op::Regression(commands::RegressionOp::Custom)))
}

fn inline(expr: &Expr, sources: &[Source]) -> Expr {
    let find = |name: &str| sources.iter().rev().find(|s| s.name == name);
    rewrite(expr, &|e| match e {
        Expr::Symbol(name) => find(name).map(|s| s.value.clone()),
        // `RegModell(data; a x + b)`: navnene i modellen er variabelen og konstantene som
        // tilpasses, ikke definisjonene over raden (docs/regresjon.md).
        Expr::Call { name, args } if find(name).is_none() && custom_model(name) => {
            let (model, data) = args.split_last()?;
            let own = model.free_symbols();
            let kept: Vec<Source> =
                sources.iter().filter(|s| !own.contains(&s.name)).cloned().collect();
            let mut args: Vec<Expr> = data.iter().map(|a| inline(a, sources)).collect();
            args.push(inline(model, &kept));
            Some(Expr::Call { name: name.clone(), args })
        }
        Expr::Call { name, args } => {
            let source = find(name)?;
            let params = source.params.as_ref().filter(|p| p.len() == args.len())?;
            let args: Vec<Expr> = args.iter().map(|a| inline(a, sources)).collect();
            Some(rewrite(&source.value, &|e| {
                let Expr::Symbol(s) = e else { return None };
                params.iter().position(|p| p == s).map(|i| args[i].clone())
            }))
        }
        _ => None,
    })
}

/// Uttrykket objektet for rad `row` (fra 1) skal defineres med: radens egen inntasting med
/// referanser og lokale definisjoner satt inn, så det følger glidere og andre objekter. Navn som
/// selv vises i grafikken, beholdes. Raden ser bare radene over seg (R-b, brukerens valg
/// 2026-12-09, Q10), akkurat som svaret ([`compute`]), og en rad som definerer et navn på nytt
/// (R-a), har ingen kilde.
pub(crate) fn graphics_source(
    rows: &[Row],
    row: usize,
    c: &Construction,
) -> Result<Expr, GeoError> {
    if row == 0 || row > rows.len() {
        return Err(GeoError::Symbolic(msg!("row.missing")));
    }
    let mut sources = graphics_sources(rows, row, c, Locals::start(rows, c));
    sources.pop().unwrap_or_else(|| Err(GeoError::Symbolic(msg!("row.missing"))))
}

/// [`graphics_source`] for rad 1 til `last` (fra 1), i én gjennomgang: det en rad gir radene
/// under, er det samme hvilken rad som spørres. `locals` er [`Locals::start`] for radene.
pub(crate) fn graphics_sources(
    rows: &[Row],
    last: usize,
    c: &Construction,
    mut locals: Locals,
) -> Vec<Result<Expr, GeoError>> {
    let mut sources: Vec<Source> = Vec::new();
    let mut built: Vec<Option<Expr>> = Vec::new();
    let mut answers = Vec::with_capacity(last.min(rows.len()));
    for (index, saved) in rows.iter().take(last).enumerate() {
        // Objektene raden selv og radene under eier, er ikke definert over raden (M1): det som er
        // under nå, og det raden eier som er under før den er gjennomgått.
        let own_below: Vec<String> =
            locals.owned_by(index + 1).iter().filter(|n| locals.is_below(n)).cloned().collect();
        let parsed = parse_row(saved, index + 1, c, &locals);
        let (expr, _) = match parsed {
            Ok(found) => found,
            Err(e) => {
                answers.push(Err(GeoError::Symbolic(e.error)));
                advance(&mut locals, saved, index + 1, None);
                built.push(None);
                continue;
            }
        };
        // En nektet rad (`a = 3` med a definert over, Q13) tegnes ikke og gir ikke radene under
        // noe: som i svaret ([`compute`]) har den ingen kilde.
        let statement = statement_of(saved, &expr, &locals);
        if let Some(message) = name_taken(saved, &expr, &statement) {
            answers.push(Err(GeoError::Symbolic(message)));
            advance(&mut locals, saved, index + 1, Some(&expr));
            built.push(None);
            continue;
        }
        if let Some((name, at)) = advance(&mut locals, saved, index + 1, Some(&expr)) {
            answers.push(Err(GeoError::Symbolic(msg!(
                "cas.alreadyDefined",
                name = name,
                row = at
            ))));
            built.push(None);
            continue;
        }
        let definition = defines(&saved.input, saved.mode, &expr).map(|(n, _)| n.to_owned());
        let full = substitute(&expr, &built).map(|full| match full {
            Expr::Assign { name, params, pieces } => {
                // Parametrene skygger for definisjoner med samme navn.
                let own: Vec<Source> = sources
                    .iter()
                    .filter(|s| params.iter().flatten().all(|p| *p != s.name))
                    .cloned()
                    .collect();
                let pieces: Vec<skolecas_expr::Piece> = pieces
                    .into_iter()
                    .map(|p| skolecas_expr::Piece::new(inline(&p.value, &own), p.condition))
                    .collect();
                match (cas_engine::command_of(saved.mode), pieces.as_slice()) {
                    (Some(_), [only]) => cas_engine::with_command(saved.mode, &only.value),
                    _ => Expr::Assign { name, params, pieces },
                }
            }
            other => cas_engine::with_command(saved.mode, &inline(&other, &sources)),
        });
        let mut answer = full.clone().ok_or_else(|| GeoError::Symbolic(msg!("row.noAnswer")));
        // Grafen binder ikke navn til objekter under raden; svaret har dem som frie symboler.
        if let Ok(shown) = &answer {
            let own = defines(&saved.input, saved.mode, &expr).map(|(n, _)| n.to_owned());
            let params: BTreeSet<String> = match shown {
                Expr::Assign { params: Some(p), .. } => p.iter().cloned().collect(),
                _ => BTreeSet::new(),
            };
            let blocked = |n: &String| locals.is_below(n) || own_below.contains(n);
            let below: Vec<String> = shown
                .free_symbols()
                .into_iter()
                .filter(|n| blocked(n) && !params.contains(n) && Some(n) != own.as_ref())
                .collect();
            if !below.is_empty() {
                answer = Err(GeoError::UndefinedNames(below));
            }
        }
        answers.push(answer);
        if let Some(name) = definition {
            // Viser raden objektet, følger det som bygger på navnet, objektet og ikke teksten.
            let live = saved.shows(c, &name);
            // En følge regnes av motoren, ikke av innsetting av formelen.
            let sequence = cas_sequences::classify(&saved.input, saved.mode, &expr).is_some();
            if let Some(Expr::Assign { params, .. }) = &full
                && let Some(value) = full.as_ref().and_then(Expr::assigned_value)
                && !live
                && !sequence
            {
                sources.push(Source { name, params: params.clone(), value: value.clone() });
            }
        }
        built.push(full);
    }
    answers
}

/// Er objektet rad `row` (fra 1) viser, det raden sier nå? Skrives en vist rad om til noe
/// grafikken avviser (`g(x) := a x^2` uten glider a), står det gamle objektet igjen ([`sync`]).
/// `source` er [`graphics_source`] for raden.
pub(crate) fn follows_text(
    c: &Construction,
    rows: &[Row],
    row: usize,
    source: &Result<Expr, GeoError>,
) -> bool {
    let Some(object) = rows.get(row.wrapping_sub(1)).and_then(|r| r.object(c)) else {
        return false;
    };
    let (Ok(own), Ok(now)) = (source, c.definition_expr(object.id)) else {
        return false;
    };
    // Navnet og `navn =` regnes ikke med; en delt forskrift står som en definisjon uten navn.
    let bare = |e: &Expr| match e {
        Expr::Assign { .. } => e.assigned_value().unwrap_or(e).clone(),
        Expr::Equation { lhs, rhs } if matches!(&**lhs, Expr::Symbol(n) if *n == object.name) => {
            (**rhs).clone()
        }
        other => other.clone(),
    };
    let unnamed = |e: &Expr| match e {
        Expr::Assign { params, pieces, .. } => {
            Expr::Assign { name: String::new(), params: params.clone(), pieces: pieces.clone() }
        }
        other => other.clone(),
    };
    same_expr(&bare(own), &bare(&now)) || same_expr(&unnamed(own), &unnamed(&now))
}

/// Er `a` og `b` det samme uttrykket slik grafikken lagrer det? Tall som er skrevet ulikt
/// (`1.0`, `1/1`, `2 - 1`) er like når verdien er det, en kommando er lagret under navnet til
/// operasjonen den er (`Skjæring(f, l)` som `GrafSkjæring(f, l, 1, -10, 10)`), og løsningsnummer og
/// søkevindu kommer som tall til slutt. Et annet kommandonavn er en annen rad.
fn same_expr(a: &Expr, b: &Expr) -> bool {
    let closed = |e: &Expr| e.free_symbols().is_empty();
    let value = |e: &Expr| skolecas_expr::eval_f64(e, &skolecas_expr::EmptyEnv).ok();
    if closed(a)
        && closed(b)
        && let (Some(x), Some(y)) = (value(a), value(b))
    {
        return (x - y).abs() <= 1e-12 * (1.0 + x.abs().max(y.abs()));
    }
    if let (Expr::Call { name: n1, args: a1 }, Expr::Call { name: n2, args: a2 }) = (a, b) {
        let extra =
            a2.len() > a1.len() && a2[a1.len()..].iter().all(|e| matches!(e, Expr::Number(_)));
        return same_command(n1, n2)
            && (a1.len() == a2.len() || extra)
            && a1.iter().zip(a2).all(|(x, y)| same_expr(x, y));
    }
    let shell = |e: &Expr| e.map_children(|_| Expr::int(0));
    let (ca, cb) = (a.children(), b.children());
    shell(a) == shell(b) && ca.len() == cb.len() && ca.iter().zip(cb).all(|(x, y)| same_expr(x, y))
}

/// Er `a` og `b` samme kommando, skrevet på norsk eller engelsk, eller en kommando og operasjonen
/// grafikken lagrer den som (`Skjæring` og `GrafSkjæring`)?
pub(crate) fn same_command(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let tag = |op: &Op| match op {
        // Samme operasjon i grafen og i planet.
        Op::Construction { tag: "GraphIntersection", .. } => Some("Intersection"),
        Op::Construction { tag, .. } => Some(*tag),
        _ => None,
    };
    commands::named(a).any(|x| {
        commands::named(b).any(|y| x.op == y.op || tag(&x.op).is_some() && tag(&x.op) == tag(&y.op))
    })
}

/// Objektene teksten i raden lager i tillegg til `main`, og som ingen rad viser: sidene i en
/// mangekant, hjørnene til en regulær mangekant eller et bilde (`Hjørne(t', 1)`) og de andre
/// løsningene av samme kall (`Skjæring(c, f, 2)` ved siden av `Skjæring(c, f, 1)`) når raden er
/// skrevet uten indeksen (`Skjæring(c, f)`). De hører til raden og går med den.
///
/// Ett kall bygger oppslaget i [`Groups`]; den som spør for mange rader, bygger det selv én gang.
pub(crate) fn companions(c: &Construction, rows: &[Row], main: ObjectId) -> Vec<ObjectId> {
    // De fleste objekter (punkter, tall, funksjoner) har ingen; da trengs ikke oppslaget.
    let Some(object) = c.get(main) else { return Vec::new() };
    if !matches!(object.definition, Built::Polygon { .. })
        && !matches!(call_value(c, main), Some(Expr::Call { .. }))
    {
        return Vec::new();
    }
    Groups::new(c, rows).of(main)
}

/// Verdien objektet er definert med, uten navnet: `Skjæring(c, f, 1)` for `A = Skjæring(c, f, 1)`.
fn call_value(c: &Construction, id: ObjectId) -> Option<Expr> {
    let name = &c.get(id)?.name;
    let expr = c.definition_expr(id).ok()?;
    Some(value_of(&expr, name).unwrap_or(&expr).clone())
}

/// Oppslaget [`companions`] svarer fra, for én konstruksjon og ett sett rader: verdien til hvert
/// objekt tolkes én gang, og kandidatene til hvert hovedobjekt slås opp i stedet for å letes
/// fram blant alle objektene. Det blir gammelt når konstruksjonen eller radene endres; den som
/// legger til rader underveis, sier fra med [`Groups::add_row`].
pub(crate) struct Groups<'c> {
    c: &'c Construction,
    /// Objektene radene viser (`graphics`, også det et deloppgavemerke holder).
    in_rows: HashSet<ObjectId>,
    /// Inndataen til første rad som viser objektet.
    first_input: HashMap<ObjectId, String>,
    /// Objektene som er definert med et kall: navnet og argumentene.
    calls: HashMap<ObjectId, (String, Vec<Expr>)>,
    /// Objektene med kall, etter navnet på kommandoen, i rekkefølgen objektene har.
    by_command: HashMap<String, Vec<ObjectId>>,
    /// Objektene med kall og bare ett foreldreobjekt, etter forelderen.
    by_parent: HashMap<ObjectId, Vec<ObjectId>>,
    /// Sidene til hver mangekant: linjestykkene den er den siste mangekanten før, med
    /// endepunktene som nabohjørner. En side to mangekanter deler, lages bare med den første.
    sides: HashMap<ObjectId, Vec<ObjectId>>,
}

impl<'c> Groups<'c> {
    pub(crate) fn new(c: &'c Construction, rows: &[Row]) -> Groups<'c> {
        let mut groups = Groups {
            c,
            in_rows: HashSet::new(),
            first_input: HashMap::new(),
            calls: HashMap::new(),
            by_command: HashMap::new(),
            by_parent: HashMap::new(),
            sides: HashMap::new(),
        };
        for r in rows {
            if let Some(id) = r.graphics {
                groups.add_row(id, &r.input);
            }
        }
        // Mangekantene etter nabohjørnene (i begge retninger), etter id. Slås opp per linjestykke,
        // så ingen linjestykker søker gjennom alle mangekantene (Codex F2).
        let pair = |p: ObjectId, q: ObjectId| if p < q { (p, q) } else { (q, p) };
        let mut by_pair: HashMap<(ObjectId, ObjectId), Vec<ObjectId>> = HashMap::new();
        let mut polygon_ids: Vec<ObjectId> = Vec::new();
        for o in c.objects() {
            if let Built::Polygon { points } = &o.definition {
                polygon_ids.push(o.id);
                for i in 0..points.len() {
                    let key = pair(points[i], points[(i + 1) % points.len()]);
                    let list = by_pair.entry(key).or_default();
                    if list.last() != Some(&o.id) {
                        list.push(o.id);
                    }
                }
            }
        }
        debug_assert!(polygon_ids.is_sorted(), "objektene kommer etter id");
        for o in c.objects() {
            if let Built::Segment { a, b } = &o.definition {
                // Som [`side_of`], blant mangekantene alene: den siste foran linjestykket.
                let side_of = by_pair
                    .get(&pair(*a, *b))
                    .and_then(|ids| ids.iter().copied().take_while(|id| *id < o.id).last());
                if let Some(polygon) = side_of {
                    groups.sides.entry(polygon).or_default().push(o.id);
                }
            }
            if let Some(Expr::Call { name, args }) = call_value(c, o.id) {
                groups.by_command.entry(name.clone()).or_default().push(o.id);
                if let [parent] = o.parents() {
                    groups.by_parent.entry(*parent).or_default().push(o.id);
                }
                groups.calls.insert(o.id, (name, args));
            }
        }
        groups
    }

    /// En rad med inndata `input` viser nå `id`.
    pub(crate) fn add_row(&mut self, id: ObjectId, input: &str) {
        self.in_rows.insert(id);
        self.first_input.entry(id).or_insert_with(|| input.to_owned());
    }

    /// Se [`companions`].
    pub(crate) fn of(&self, main: ObjectId) -> Vec<ObjectId> {
        let Some(object) = self.c.get(main) else { return Vec::new() };
        let free = |id: &ObjectId| !self.in_rows.contains(id);
        if matches!(object.definition, Built::Polygon { .. }) {
            let sides = self.sides.get(&main).map_or(&[][..], Vec::as_slice);
            return sides.iter().copied().filter(free).collect();
        }
        let Some((command, args)) = self.calls.get(&main) else { return Vec::new() };
        let symbol = Expr::symbol(object.name.clone());
        // Raden lager de andre løsningene bare når teksten er skrevet uten indeksen
        // (`Skjæring(c, f)`); `Skjæring(c, f, 1)` lager én.
        let written = self.first_input.get(&main).and_then(|input| {
            let expr = skolecas_expr::parse(input).ok()?;
            match expr.assigned_value().unwrap_or(&expr) {
                Expr::Call { args, .. } => Some(args.len()),
                _ => None,
            }
        });
        let all_solutions = written.is_none_or(|n| n < args.len());
        // Samme kall med en annen indeks til slutt.
        let same_call = |other: &[Expr]| {
            all_solutions
                && matches!((args.split_last(), other.split_last()),
                (Some((Expr::Number(_), rest)), Some((Expr::Number(_), others))) if rest == others)
        };
        let corner = |other: &[Expr]| matches!(other, [first, Expr::Number(_)] if *first == symbol);
        let candidates = |list: Option<&Vec<ObjectId>>| -> Vec<ObjectId> {
            list.map_or(&[][..], Vec::as_slice)
                .iter()
                .copied()
                .filter(|id| *id != main && free(id))
                .collect()
        };
        // Bare objekter med ett foreldreobjekt kan være hjørner (`parents == [main]`).
        let mut found: Vec<ObjectId> = candidates(self.by_parent.get(&main))
            .into_iter()
            .filter(|id| self.calls.get(id).is_some_and(|(_, other)| corner(other)))
            .collect();
        if all_solutions && matches!(args.last(), Some(Expr::Number(_))) {
            found.extend(
                candidates(self.by_command.get(command))
                    .into_iter()
                    .filter(|id| self.calls.get(id).is_some_and(|(_, other)| same_call(other))),
            );
        }
        // I rekkefølgen objektene har (etter id), hvert én gang.
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// Mangekanten linjestykket `id` er laget som side i: den siste før linjestykket som har
/// endepunktene som nabohjørner. En side to mangekanter deler, lages bare med den første.
fn side_of(c: &Construction, id: ObjectId) -> Option<ObjectId> {
    let Some(Built::Segment { a, b }) = c.get(id).map(|o| &o.definition) else { return None };
    let neighbours = |points: &[ObjectId]| {
        (0..points.len()).any(|i| {
            let (p, q) = (points[i], points[(i + 1) % points.len()]);
            (p, q) == (*a, *b) || (p, q) == (*b, *a)
        })
    };
    c.objects()
        .filter(|o| o.id < id)
        .filter(|o| matches!(&o.definition, Built::Polygon { points } if neighbours(points)))
        .map(|o| o.id)
        .max()
}

/// Fjern objektet en rad viste, med det teksten laget i tillegg ([`companions`]). Bygger andre
/// objekter på dem, blir de stående skjult.
pub(crate) fn withdraw(c: &mut Construction, rows: &[Row], id: ObjectId) -> Result<(), GeoError> {
    if c.get(id).is_none() {
        return Ok(());
    }
    let group: Vec<ObjectId> = std::iter::once(id).chain(companions(c, rows, id)).collect();
    if c.deletion_set(&group).len() == group.len() {
        return c.delete_many(&group).map(drop);
    }
    group.into_iter().try_for_each(|id| c.set_visible(id, false))
}

/// Et kall til en handling i registeret, som virker på objekter som finnes, i stedet for å lage
/// et.
fn is_action(expr: &Expr) -> bool {
    let value = match expr {
        Expr::Assign { params: None, .. } => expr.assigned_value().unwrap_or(expr),
        other => other,
    };
    let Expr::Call { name, .. } = value else { return false };
    let mut rows = commands::named(name).peekable();
    rows.peek().is_some() && rows.all(|r| r.owner() == commands::Owner::Action)
}

/// Vis rad `row` (fra 1) i grafikken som et nytt objekt, eller fjern det igjen.
pub(crate) fn set_shown(
    c: &mut Construction,
    rows: &mut [Row],
    row: usize,
    on: bool,
    sliders: Sliders,
) -> Result<(), GeoError> {
    let Some(saved) = rows.get(row.wrapping_sub(1)).cloned() else {
        return Err(GeoError::Symbolic(msg!("row.missing")));
    };
    let current = saved.object(c).map(|o| o.id);
    match (on, current) {
        // En vist rad som er skrevet om med navn som ikke er definert, har fortsatt det gamle
        // objektet (`sync` avviser navnene). «Lag glidere» gjør objektet til det raden sier.
        (true, Some(id)) if matches!(sliders, Sliders::Create) => {
            let expr = graphics_source(rows, row, c)?;
            let sides = companions(c, rows, id);
            c.edit_input_with(id, expr, Sliders::Create)?;
            drop_old_sides(c, &sides);
            Ok(())
        }
        (true, Some(_)) => Ok(()),
        (false, None) => {
            rows[row - 1].graphics = None;
            Ok(())
        }
        (false, Some(id)) => {
            rows[row - 1].graphics = None;
            withdraw(c, rows, id)
        }
        (true, None) => {
            let expr = graphics_source(rows, row, c)?;
            // En handling (`Farge(A, "red")`, `Skjul(A)`) gjøres, men raden eier ikke objektet den
            // virker på: å skjule eller slette raden skal ikke ta med seg punktet.
            if is_action(&expr) {
                c.input_with(expr, sliders)?;
                return Ok(());
            }
            // En definisjon skal ikke ta over et objekt som finnes fra før: ett navn har én
            // definisjon (R-a, brukerens valg 2026-12-09, Q10).
            if let Expr::Assign { name, .. } = &expr
                && c.find(name).is_some()
            {
                return Err(GeoError::NameInUse(name.clone()));
            }
            let id: ObjectId = *c
                .input_with(expr, sliders)?
                .first()
                .ok_or_else(|| GeoError::Symbolic(msg!("row.noObject")))?;
            rows[row - 1].graphics = Some(id);
            Ok(())
        }
    }
}

/// Oppdater objektene til radene fra og med rad `from` (fra 1) etter at radene er endret. Gir en
/// rad ikke lenger noe gyldig objekt, beholdes objektet slik det var.
pub(crate) fn sync(c: &mut Construction, rows: &mut [Row], from: usize) {
    sync_where(c, rows, from, |_| true);
}

/// Som [`sync`], men bare for radene som viser til svaret på en annen rad (`$n`): de andre binder
/// seg til objektene og følger dem selv. Til glider- og punktdrag, som skjer mange ganger i
/// sekundet (M2).
pub(crate) fn sync_references(c: &mut Construction, rows: &mut [Row], from: usize) {
    sync_where(c, rows, from, |r| r.input.contains('$'));
}

fn sync_where(c: &mut Construction, rows: &mut [Row], from: usize, only: impl Fn(&Row) -> bool) {
    for row in from.max(1)..=rows.len() {
        if !only(&rows[row - 1]) {
            continue;
        }
        let Some(id) = rows[row - 1].graphics else { continue };
        if c.get(id).is_none() {
            // Objektet er slettet utenfor raden.
            rows[row - 1].graphics = None;
            continue;
        }
        // Et deloppgavemerke viser ingenting; objektet det holder skjult, ble tatt bort da raden
        // ble skrevet om (`write_row`), mens den gamle teksten fortsatt fantes.
        if rows[row - 1].is_marker() {
            continue;
        }
        // En rad som nå definerer et navn som er definert over (en rad over er skrevet om til
        // det, R-a), gir feil og eier ikke lenger objektet.
        let locals = locals_before(rows, row, c);
        // Det samme gjelder en nektet rad (`a = 3` med a definert over, Q13): den tegnes ikke.
        let redefines = parse_row(&rows[row - 1], row, c, &locals).is_ok_and(|(expr, _)| {
            let saved = &rows[row - 1];
            locals.redefinition(saved, &expr).is_some()
                || name_taken(saved, &expr, &statement_of(saved, &expr, &locals)).is_some()
        });
        if redefines {
            let _ = withdraw(c, rows, id);
            rows[row - 1].graphics = None;
            continue;
        }
        let Ok(expr) = graphics_source(rows, row, c) else { continue };
        let sides = companions(c, rows, id);
        if c.edit_input(id, expr.clone()).is_ok() {
            drop_old_sides(c, &sides);
        } else {
            // Raden lager flere løsninger av samme kall (`Skjæring(c, l)` med to punkter): alle
            // oppdateres, ikke bare det første (M5).
            let group: Vec<ObjectId> =
                std::iter::once(id).chain(other_solutions(c, id, &sides)).collect();
            let _ = c.edit_input_all(&group, expr);
        }
    }
}

/// De av `companions` som er andre løsninger av samme kall som `main` (`Skjæring(c, f, 2)` ved
/// siden av `Skjæring(c, f, 1)`), i rekkefølgen av løsningsnummeret.
fn other_solutions(c: &Construction, main: ObjectId, companions: &[ObjectId]) -> Vec<ObjectId> {
    let call = |id: ObjectId| {
        let name = c.get(id)?.name.clone();
        let expr = c.definition_expr(id).ok()?;
        match value_of(&expr, &name).unwrap_or(&expr) {
            Expr::Call { name, args } => Some((name.clone(), args.clone())),
            _ => None,
        }
    };
    let Some((command, _)) = call(main) else { return Vec::new() };
    let index = |args: &[Expr]| match args.last() {
        Some(Expr::Number(n)) => {
            skolecas_expr::eval_f64(&Expr::Number(n.clone()), &skolecas_expr::EmptyEnv)
                .unwrap_or(0.0)
        }
        _ => 0.0,
    };
    let mut found: Vec<(f64, ObjectId)> = companions
        .iter()
        .filter_map(|id| call(*id).filter(|(n, _)| *n == command).map(|(_, a)| (index(&a), *id)))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, id)| id).collect()
}

/// Sidene til en mangekant som har fått andre hjørner, og som ingen mangekant har lenger, går
/// med raden. Bygger noe på en av dem, blir den stående skjult.
fn drop_old_sides(c: &mut Construction, before: &[ObjectId]) {
    let stale: Vec<ObjectId> = before
        .iter()
        .copied()
        .filter(|&id| matches!(c.get(id).map(|o| &o.definition), Some(Built::Segment { .. })))
        .filter(|&id| side_of(c, id).is_none())
        .collect();
    for id in stale {
        let _ = if c.deletion_set(&[id]).len() == 1 {
            c.delete(id).map(drop)
        } else {
            c.set_visible(id, false)
        };
    }
}

/// Definerer raden `row` (fra 1) en funksjon av én variabel (`f(x) := x^2`), og ikke en følge?
fn is_function_row(saved: &Row, row: usize, rows: &[Row], c: &Construction) -> bool {
    let locals = locals_before(rows, row, c);
    let Ok((expr, _)) = parse_row(saved, row, c, &locals) else { return false };
    matches!(&expr, Expr::Assign { params: Some(p), .. } if p.len() == 1)
        && defines(&saved.input, saved.mode, &expr).is_some()
        && cas_sequences::classify(&saved.input, saved.mode, &expr).is_none()
}

/// Gir raden `row` (fra 1) tre koordinater av én variabel (`r(t) := (t, t^2, 3t)`)?
fn is_space_curve(saved: &Row, row: usize, rows: &[Row], c: &Construction) -> bool {
    let locals = locals_before(rows, row, c);
    let Ok((Expr::Assign { pieces, .. }, _)) = parse_row(saved, row, c, &locals) else {
        return false;
    };
    !pieces.is_empty() && pieces.iter().all(|p| matches!(&p.value, Expr::Tuple(v) if v.len() == 3))
}

/// Kan rad `row` (fra 1) tegnes, slik den er skrevet? En funksjon av én variabel kan det. Ellers
/// ikke en knapp for en kommando, en følge, en utregning med en CAS-kommando (`Løs`, `Nullpunkt`)
/// eller en likning uten `y` og `z`: den løses, den tegnes ikke. Om det som lages faktisk kan
/// tegnes, avgjør [`drawable`].
fn may_draw(saved: &Row, row: usize, rows: &[Row], c: &Construction) -> bool {
    let space = c.dimension() == Dimension::Space;
    if is_function_row(saved, row, rows, c) {
        // En funksjon av én variabel er en kurve i planet. I 3D tegnes den bare når den gir et
        // punkt i rommet (`r(t) := (t, t^2, 3t)`, en romkurve); en tallfunksjon regnes ut, men
        // tegnes ikke (to flater, `docs/to-flater.md`).
        return !space || is_space_curve(saved, row, rows, c);
    }
    if cas_engine::command_of(saved.mode).is_some() {
        return false;
    }
    let locals = locals_before(rows, row, c);
    let Ok((expr, _)) = parse_row(saved, row, c, &locals) else { return false };
    if cas_sequences::classify(&saved.input, saved.mode, &expr).is_some() {
        return false;
    }
    let value = match &expr {
        Expr::Assign { params: None, .. } => expr.assigned_value().unwrap_or(&expr),
        Expr::Assign { .. } => return false,
        other => other,
    };
    match value {
        Expr::Equation { .. } | Expr::Relation { .. } => {
            let free = value.free_symbols();
            // I 3D er `x = 3` et plan; i 2D en likning i x som løses.
            free.contains("y") || free.contains("z") || (space && free.contains("x"))
        }
        Expr::Call { name, .. } => {
            drawn_by_cas(name)
                || !commands::named(name).any(|r| r.op.owner() == commands::Owner::Cas)
        }
        _ => true,
    }
}

/// CAS-kommandoene som svarer med løsningene og også tegnes: `Nullpunkt(f)`, `Ekstremalpunkt(f)`
/// og `Tangent(1, f)` (`Skjæring(f, g)` er en konstruksjon og tegnes alltid). Svaret er motorens;
/// punktene eller linjen i grafikken eies av raden.
fn drawn_by_cas(name: &str) -> bool {
    use skolecas_expr::commands::CasOp as C;
    commands::named(name).any(|r| matches!(r.op, Op::Cas(C::Roots | C::Extremum | C::Tangent)))
}

/// Kan objektet tegnes? Tall, matriser, tekst uten plass og lister uten punkter kan ikke; en
/// vinkel bare når den er målt mellom objekter.
pub(crate) fn drawable(o: &skolecas_geo::GeoObject) -> bool {
    use skolecas_geo::GeoValue;
    match o.kind {
        ObjectKind::Number | ObjectKind::Matrix => false,
        ObjectKind::Angle => !o.parents().is_empty(),
        ObjectKind::Text => {
            !matches!(o.definition.expr(), Some(Expr::Text(_)) | None)
                && !matches!(
                    o.definition.expr().and_then(Expr::assigned_value),
                    Some(Expr::Text(_))
                )
        }
        ObjectKind::List => match &o.value {
            GeoValue::List(items) => items.iter().any(|v| {
                !matches!(v, GeoValue::Number(_) | GeoValue::Text(_) | GeoValue::Undefined)
            }),
            _ => false,
        },
        _ => true,
    }
}

/// Glidere ved Enter (Å4) venter på et valg: en glider radene regner med, gjør parametere til
/// tall (`Løs(…; a, b)` med `f(x) := a x^2 + b` slutter å virke), og en glider laget ved Enter
/// kan ikke skilles fra en eleven laget uten et nytt felt i filen. Til da står en rad med navn
/// som ikke er definert, uvist, og øyeknappen spør før den lager glidere.
const SLIDERS_ON_ENTER: Sliders = Sliders::Reject;

/// Vis rad `row` (fra 1) hvis den lager noe som kan tegnes. Ellers rulles alt tilbake, og raden
/// står uvist. `true` når raden ble vist.
fn show_drawable(c: &mut Construction, rows: &mut [Row], row: usize) -> bool {
    if !may_draw(&rows[row - 1], row, rows, c) {
        return false;
    }
    let shown = c.transaction(|c| {
        set_shown(c, rows, row, true, SLIDERS_ON_ENTER)?;
        match rows[row - 1].object(c) {
            Some(o) if drawable(o) => Ok(()),
            // En handling er gjort og står; raden viser ikke noe eget objekt.
            None if graphics_source(rows, row, c).is_ok_and(|e| is_action(&e)) => Ok(()),
            _ => Err(GeoError::Symbolic(msg!("row.noObject"))),
        }
    });
    if shown.is_err() {
        rows[row - 1].graphics = None;
    }
    shown.is_ok()
}

/// Etter at rad `row` (fra 1) er skrevet eller endret: alt som kan tegnes, vises i grafikken med
/// en gang, som om eleven trykket vis, i samme angresteg. Objekter uten navn får navn da. `before` er raden slik den var: ble den ikke vist selv om den
/// kunne, har eleven skjult den, og den blir skjult. Mislykkes visningen, står raden uvist.
pub(crate) fn show_on_enter(
    c: &mut Construction,
    rows: &mut [Row],
    row: usize,
    before: Option<&Row>,
) {
    let Some(saved) = rows.get(row.wrapping_sub(1)).cloned() else { return };
    if saved.object(c).is_some() {
        return;
    }
    if let Some(old) = before
        && old.object(c).is_none()
    {
        // Prøv den gamle raden og rull tilbake: kunne den vises, har eleven skjult den.
        let mut trial = rows.to_vec();
        trial[row - 1] = Row { graphics: None, ..old.clone() };
        let mut could = false;
        let _ = c.transaction(|c| {
            could = show_drawable(c, &mut trial, row);
            Err::<(), _>(GeoError::Symbolic(msg!("row.noObject")))
        });
        if could {
            return;
        }
    }
    show_drawable(c, rows, row);
}

// Objekter laget med verktøy i CAS. Raden eier objektet: teksten er definisjonen, og punktene
// objektet ble laget med, regnes ut av figuren hver gang i stedet for å lagres.

/// Verdien i `navn = verdi` eller `navn := verdi`.
pub(crate) fn value_of<'a>(expr: &'a Expr, name: &str) -> Option<&'a Expr> {
    match expr {
        Expr::Assign { name: n, params: None, .. } if n == name => expr.assigned_value(),
        Expr::Equation { lhs, rhs } if matches!(&**lhs, Expr::Symbol(n) if n == name) => Some(rhs),
        _ => None,
    }
}

/// Objektet slik det vises under en rad: `A = (1, 2)`, `c = Sirkel(A, B)`, som tekst og LaTeX.
fn definition_text(c: &Construction, id: ObjectId) -> Result<(String, String), GeoError> {
    let name = c.get(id).map(|o| o.name.clone()).ok_or(GeoError::UnknownObject(id))?;
    let expr = c.definition_expr(id)?;
    let value = value_of(&expr, &name).unwrap_or(&expr);
    Ok((format!("{name} = {}", to_text(value)), format!("{name} = {}", to_latex(value))))
}

/// `name := value` slik en rad skriver det, så raden leses inn igjen som definisjonen av navnet
/// uansett hvor mange bokstaver det har (`trekant1 := Mangekant(A, B, C)`). En likning får navnet
/// med kolon (`f: y = 1`), og en funksjon står som `f(x) = …`.
fn row_input(name: &str, params: Option<Vec<String>>, value: &Expr) -> String {
    let functional = params.is_some();
    let text = to_text(&Expr::assign(name.to_owned(), params, value.clone()));
    let plain = format!("{} = ", to_text(&Expr::symbol(name)));
    match text.strip_prefix(&plain) {
        Some(rest) if !functional => format!("{} := {rest}", to_text(&Expr::symbol(name))),
        _ => text,
    }
}

/// Objektet skrevet som en rad som lager det igjen: `A := (1, 2)`, `c := Sirkel(A, B)`.
fn object_row_input(c: &Construction, id: ObjectId) -> Result<String, GeoError> {
    let name = c.get(id).map(|o| o.name.clone()).ok_or(GeoError::UnknownObject(id))?;
    let expr = c.definition_expr(id)?;
    Ok(match &expr {
        Expr::Assign { name: n, params, pieces } if *n == name && pieces.len() == 1 => {
            row_input(&name, params.clone(), &pieces[0].value)
        }
        Expr::Assign { .. } => to_text(&expr),
        Expr::Equation { lhs, rhs } if matches!(&**lhs, Expr::Symbol(n) if *n == name) => {
            row_input(&name, None, rhs)
        }
        other => row_input(&name, None, other),
    })
}

/// Raden som viser objektet og definerer det gamle navnet `old`, skrevet med det nye `new`.
fn rename_shown(expr: &Expr, old: &str, new: &str) -> Option<String> {
    match expr {
        Expr::Assign { name, params, pieces } if name == old && pieces.len() == 1 => {
            Some(row_input(new, params.clone(), &pieces[0].value))
        }
        _ => value_of(expr, old).map(|value| row_input(new, None, value)),
    }
}

/// Etter at objektet `id` har fått nytt navn (`old` var det gamle): raden som eier det, definerer
/// det nye navnet, og de andre radene som bruker det gamle, bruker det nye. En parameter med
/// samme navn (`g(a) := a^2`) er ikke objektet og står. Teksten eleven skrev, beholdes når det
/// holder å bytte ordet; ellers skrives raden ut på nytt. `true` når en rad er endret.
pub(crate) fn rename_rows(c: &Construction, rows: &mut [Row], id: ObjectId, old: &str) -> bool {
    let Some(new) = c.get(id).map(|o| o.name.clone()) else { return false };
    let mut changed = false;
    // Radene leses som CAS-raden leser dem, med `$n` (M8).
    let read = |text: &str| -> Option<Expr> {
        let (source, refs) = placeholders(text);
        let mut ctx: ParseContext = c.parse_context();
        for n in refs {
            ctx.define_variable(format!("{PLACEHOLDER}_{n}"));
        }
        parse_with(&source, &ctx).ok()
    };
    let count = rows.len();
    let write = |expr: &Expr| -> String {
        let mut text = to_text(expr);
        // Høyeste nummer først, så `Zref_1` ikke treffer begynnelsen av `Zref_12`.
        for n in (1..=count).rev() {
            text = text.replace(&format!("{PLACEHOLDER}_{n}"), &format!("${n}"));
        }
        text
    };
    for row in rows.iter_mut() {
        let Some(expr) = read(&row.input) else { continue };
        let owner = row.graphics == Some(id);
        let mut renamed = expr.clone();
        if Construction::rename_in(&mut renamed, old, &new).is_err() {
            continue;
        }
        if owner {
            match &mut renamed {
                Expr::Assign { name, .. } if name == old => *name = new.clone(),
                Expr::Equation { lhs, .. } if matches!(&**lhs, Expr::Symbol(n) if n == old) => {
                    **lhs = Expr::Symbol(new.clone());
                }
                // En rad uten navn (`Mangekant(A, B, C)`) får navnet eleven ga, foran, når det
                // ellers står det samme. `Nullpunkt(f)` lager alle løsningene og står som før.
                Expr::Assign { .. } | Expr::Equation { .. } => {}
                _ => {
                    let named = object_row_input(c, id).ok().filter(|text| {
                        c.parse(text).is_ok_and(|e| e.assigned_value() == Some(&expr))
                    });
                    if let Some(text) = named {
                        row.input = text;
                        changed = true;
                    }
                    continue;
                }
            }
        }
        if renamed == expr {
            continue;
        }
        let words = crate::commands_help::rename_words(&row.input, &[(old.into(), new.clone())]);
        row.input = if read(&words).is_some_and(|e| e == renamed) {
            words
        } else if let Some(text) = owner.then(|| rename_shown(&expr, old, &new)).flatten() {
            text
        } else {
            write(&renamed)
        };
        changed = true;
    }
    changed
}

/// Et fritt punkt i planet eller i rommet (`(1, 2, 3)`, laget med punktverktøyet i 3D).
fn is_free_point(c: &Construction, id: ObjectId) -> bool {
    c.get(id).is_some_and(|o| matches!(o.definition, Built::FreePoint { .. }))
        || c.is_free_point3(id)
}

/// De frie punktene objektet er laget av.
fn free_points_of(c: &Construction, id: ObjectId) -> Vec<ObjectId> {
    let parents = c.get(id).map(|o| o.parents().to_vec()).unwrap_or_default();
    parents.into_iter().filter(|p| is_free_point(c, *p)).collect()
}

/// Navnene radene gir en verdi (`A = (1, 2)`, `a := 3`, `f(x) := …`). Et verktøy i CAS gir ikke
/// nye objekter disse navnene, så en rad lenger ned ikke viser til to ting med samme navn.
pub(crate) fn defined_names(rows: &[Row]) -> BTreeSet<String> {
    rows.iter()
        .filter_map(|r| skolecas_expr::parse(&r.input).ok())
        .filter_map(|e| match e {
            Expr::Assign { name, .. } => Some(name),
            Expr::Equation { lhs, .. } => match *lhs {
                Expr::Symbol(name) => Some(name),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Objektene et verktøy har laget i CAS. Hovedobjektet (det første som ikke er et nytt fritt
/// punkt, ellers punktet) blir en ny rad som viser det. Nye frie punkter rundes av til `decimals`
/// desimaler, så raden kan skrive dem. Andre objekter verktøyet laget i tillegg (sidene i en
/// mangekant), fjernes, siden ingen rad viser dem. Gir objektene som står igjen.
/// Et punkt på et objekt fra verktøyet (`PunktPå(c, 0.9292401586969873)`) får så få desimaler i
/// parameteren at det flytter seg mindre enn `tolerance`, så raden kan leses og objektet står der
/// raden sier (V6). Ellers står det som det er.
fn round_parameter(c: &mut Construction, id: ObjectId, tolerance: f64) {
    let point_on = |name: &str| {
        commands::named(name).any(|r| matches!(r.op, Op::Construction { tag: "PointOnObject", .. }))
    };
    let Some(object) = c.get(id) else { return };
    let skolecas_geo::GeoValue::Point(at) = object.value else { return };
    let Ok(expr) = c.definition_expr(id) else { return };
    let Some(Expr::Call { name, args }) = value_of(&expr, &object.name).cloned() else { return };
    let [path, parameter] = args.as_slice() else { return };
    let Ok(t) = skolecas_expr::eval_f64(parameter, &skolecas_expr::EmptyEnv) else { return };
    if !point_on(&name) {
        return;
    }
    for digits in 0..=12 {
        let scale = 10f64.powi(digits);
        let Some(rounded) = written((t * scale).round() / scale + 0.0) else { continue };
        if *parameter == rounded {
            return;
        }
        let call = Expr::call(name.clone(), vec![path.clone(), rounded]);
        let near = c.transaction(|c| {
            c.edit_input(id, call)?;
            match c.get(id).map(|o| &o.value) {
                Some(skolecas_geo::GeoValue::Point(p))
                    if (p.x - at.x).hypot(p.y - at.y) < tolerance =>
                {
                    Ok(())
                }
                _ => Err(GeoError::Symbolic(msg!("row.noObject"))),
            }
        });
        if near.is_ok() {
            return;
        }
    }
}

/// Det `input` lager når det skrives inn, utenom objektet selv: typen og verdien til hvert av de
/// andre objektene. Prøves og rulles tilbake; ingenting endres.
fn made_by_text(c: &mut Construction, input: &str) -> Vec<(ObjectKind, String)> {
    // Konstruksjonen leser navn som `t'` som navn, ikke som en derivert.
    let Ok(expr) = c.parse(input) else { return Vec::new() };
    // Uten navnet, som det objektet har fra før.
    let value = expr.assigned_value().cloned().unwrap_or(expr);
    let mut made = Vec::new();
    let before: BTreeSet<ObjectId> = c.objects().map(|o| o.id).collect();
    let _ = c.transaction(|c| {
        let ids = c.input_with(value, Sliders::Reject)?;
        made = c
            .objects()
            .filter(|o| !before.contains(&o.id) && ids.first() != Some(&o.id))
            .map(|o| (o.kind, format!("{:?}", o.value)))
            .collect();
        Err::<(), _>(GeoError::Symbolic(msg!("row.noObject")))
    });
    made
}

/// Er `created[i]` et punkt et senere objekt fra samme handling bygger på?
fn part_of_later(c: &Construction, created: &[ObjectId], i: usize) -> bool {
    let id = created[i];
    c.get(id).is_some_and(|o| o.kind == ObjectKind::Point)
        && !is_free_point(c, id)
        && created[i + 1..].iter().filter_map(|l| c.get(*l)).any(|l| l.parents().contains(&id))
}

/// Punktene `main` er bygget på, og som bare er en del av det (endepunktet til et linjestykke med
/// fast lengde), settes inn i definisjonen: `Linjestykke(A, PunktIAvstand(A, 3, 0))`. Raden kan da
/// skrives uten dem, og de kan slettes uten å ta `main` med seg (M7).
fn inline_parts(
    c: &mut Construction,
    main: ObjectId,
    created: &[ObjectId],
) -> Result<(), GeoError> {
    let parts: BTreeMap<String, Expr> = created
        .iter()
        .enumerate()
        .filter(|(i, _)| part_of_later(c, created, *i))
        .filter(|(_, id)| c.get(main).is_some_and(|o| o.parents().contains(id)))
        .filter_map(|(_, id)| {
            let name = c.get(*id)?.name.clone();
            let expr = c.definition_expr(*id).ok()?;
            let value = value_of(&expr, &name).unwrap_or(&expr).clone();
            Some((name, value))
        })
        .collect();
    if parts.is_empty() {
        return Ok(());
    }
    let expr = c.definition_expr(main)?;
    let inlined = rewrite(&expr, &|e| match e {
        Expr::Symbol(name) => parts.get(name).cloned(),
        _ => None,
    });
    c.edit_input(main, inlined)
}

/// Verktøyet ga flere løsninger av samme kall (`Skjæring(c, f, 1)` og `Skjæring(c, f, 2)`): raden
/// skrives uten indeksen (`E := Skjæring(c, f)`), så den lager og eier begge (M3). `None` når
/// `main` er alene om kallet.
fn all_solutions_row(c: &Construction, main: ObjectId, created: &[ObjectId]) -> Option<String> {
    let name = c.get(main)?.name.clone();
    let expr = c.definition_expr(main).ok()?;
    let Expr::Call { name: command, args } = value_of(&expr, &name)? else { return None };
    let (Expr::Number(_), rest) = args.split_last()? else { return None };
    let sibling = created.iter().filter(|id| **id != main).any(|id| {
        let Some(object) = c.get(*id) else { return false };
        let Ok(other) = c.definition_expr(*id) else { return false };
        matches!(value_of(&other, &object.name),
            Some(Expr::Call { name: n, args: a })
                if n == command && matches!(a.split_last(), Some((Expr::Number(_), r)) if r == rest))
    });
    sibling.then(|| row_input(&name, None, &Expr::call(command.clone(), rest.to_vec())))
}

pub(crate) fn adopt(
    c: &mut Construction,
    rows: &mut Vec<Row>,
    created: &[ObjectId],
    decimals: u8,
    keep_all: bool,
) -> Result<Vec<ObjectId>, GeoError> {
    // Et punkt verktøyet laget som et senere objekt bygger på (endepunktet til et linjestykke med
    // fast lengde), er en del av det objektet, ikke raden (M7).
    let main = created
        .iter()
        .enumerate()
        .find(|(i, id)| !is_free_point(c, **id) && !part_of_later(c, created, *i))
        .map(|(_, id)| *id)
        .or(created.last().copied());
    let Some(main) = main else { return Ok(Vec::new()) };
    let scale = 10f64.powi(decimals.into());
    // `+ 0.0` gjør -0 til 0.
    let round = |v: f64| (v * scale).round() / scale + 0.0;
    for &id in created {
        if let Some(Built::FreePoint { x, y }) = c.get(id).map(|o| o.definition.clone()) {
            c.drag_point(id, round(x), round(y))?;
        }
    }
    round_parameter(c, main, 0.5 / scale);
    inline_parts(c, main, created)?;
    let input =
        all_solutions_row(c, main, created).map_or_else(|| object_row_input(c, main), Ok)?;
    // Raden skal lage det samme som teksten: det verktøyet laget i tillegg, står bare når teksten
    // også lager det (sidene i en mangekant, hjørnene til en regulær mangekant og et bilde).
    // Med `keep_all` (et eget verktøy) står resten også, og får egne rader etterpå.
    let mut also = made_by_text(c, &input);
    let mut kept = Vec::new();
    for &id in created {
        let Some(object) = c.get(id) else { continue };
        let free = is_free_point(c, id);
        let key = (object.kind, format!("{:?}", object.value));
        // Sidene verktøyet tegnet, er de teksten lager; teksten ser dem som tegnet fra før.
        if free || id == main || side_of(c, id) == Some(main) {
            kept.push(id);
        } else if let Some(i) = also.iter().position(|k| *k == key) {
            also.swap_remove(i);
            kept.push(id);
        } else if keep_all {
            kept.push(id);
        } else {
            c.delete(id)?;
        }
    }
    rows.push(Row {
        input,
        mode: CasMode::Exact,
        graphics: Some(main),
        interpretation: None,
        flipped: false,
        included: None,
    });
    Ok(kept)
}

/// Radene som viser et fritt punkt eller en glider, får verdien objektet har nå, så radene etter
/// regnes med den. Gir den første raden (fra 1) som er endret. En rad uten navn (`(1, 2)`) følger
/// objektet etter id og beholder formen uten navn (M6).
pub(crate) fn follow_points(c: &Construction, rows: &mut [Row]) -> Option<usize> {
    let mut changed = None;
    for (index, row) in rows.iter_mut().enumerate() {
        let Some(point) = PointRow::of(c, row) else { continue };
        if point.holds() {
            continue;
        }
        if let Some(text) = point.text(c) {
            row.input = text;
            changed.get_or_insert(index + 1);
        }
    }
    changed
}

/// En rad som viser et fritt punkt eller en glider med verdien skrevet ut (`P = (1, 2)`, `(1, 2)`,
/// `a = 3`): raden [`follow_points`] skriver om når objektet får en ny verdi.
pub(crate) struct PointRow {
    id: ObjectId,
    /// Raden har navnet (`P = …`, `P := …`).
    named: bool,
    /// Verdiene raden skriver.
    written: Vec<Expr>,
    /// Verdiene objektet har nå.
    now: Vec<f64>,
}

impl PointRow {
    pub(crate) fn of(c: &Construction, row: &Row) -> Option<PointRow> {
        let object = row.object(c)?;
        let now = match object.definition {
            Built::FreePoint { x, y } => vec![x, y],
            _ if c.is_free_point3(object.id) => match &object.value {
                skolecas_geo::GeoValue::Space(skolecas_geo::SpaceValue::Point(p)) => {
                    vec![p.x, p.y, p.z]
                }
                _ => return None,
            },
            _ if object.slider.is_some() => vec![object.value.as_number()?],
            _ => return None,
        };
        let written = skolecas_expr::parse(&row.input).ok()?;
        let named = matches!(written, Expr::Assign { .. } | Expr::Equation { .. });
        let value = match value_of(&written, &object.name) {
            Some(value) => value,
            None if !named => &written,
            None => return None,
        };
        let written = match value {
            Expr::Tuple(items) => items.clone(),
            other => vec![other.clone()],
        };
        Some(PointRow { id: object.id, named, written, now })
    }

    /// Skriver raden verdien objektet har nå?
    fn holds(&self) -> bool {
        let at = |e: &Expr| skolecas_expr::eval_f64(e, &skolecas_expr::EmptyEnv).ok();
        let same =
            |e: &Expr, v: f64| at(e).is_some_and(|w| (w - v).abs() <= 1e-12 * v.abs().max(1.0));
        self.written.len() == self.now.len()
            && self.written.iter().zip(&self.now).all(|(e, &v)| same(e, v))
    }

    /// Raden med verdien objektet har nå, i samme form (med eller uten navn).
    pub(crate) fn text(&self, c: &Construction) -> Option<String> {
        let text = match self.named {
            true => object_row_input(c, self.id),
            false => {
                let name = &c.get(self.id)?.name;
                c.definition_expr(self.id)
                    .map(|expr| to_text(value_of(&expr, name).unwrap_or(&expr)))
            }
        };
        text.ok()
    }
}

/// Formen på raden til et fritt punkt eller en glider når verdien er tall (`P = (1, -2.5)`): alt
/// utenom tallene, og hvor mange det er. To rader med samme form er ulike bare i tallene.
/// `None` når verdien er noe annet enn tall (navn, regning, indekser, eksponenter).
pub(crate) fn number_form(text: &str, name: &str) -> Option<(Expr, usize)> {
    let expr = skolecas_expr::parse(text).ok()?;
    let number = |e: &Expr| match e {
        Expr::Number(_) => true,
        Expr::Unary { op: skolecas_expr::UnaryOp::Neg, expr } => matches!(**expr, Expr::Number(_)),
        _ => false,
    };
    let count = |value: &Expr| match value {
        Expr::Tuple(items) => items.iter().all(number).then_some(items.len()),
        other => number(other).then_some(1),
    };
    let hole = || Expr::Symbol(String::new());
    match expr {
        Expr::Assign { name: n, params: None, mut pieces } if n == name && pieces.len() == 1 => {
            let count = count(&pieces[0].value)?;
            pieces[0].value = hole();
            Some((Expr::Assign { name: n, params: None, pieces }, count))
        }
        Expr::Equation { lhs, rhs } if matches!(&*lhs, Expr::Symbol(n) if n == name) => {
            Some((Expr::Equation { lhs, rhs: Box::new(hole()) }, count(&rhs)?))
        }
        Expr::Assign { .. } | Expr::Equation { .. } => None,
        other => Some((hole(), count(&other)?)),
    }
}

/// Det som går når en rad slettes (C5, som Utforsk slettet): objektet raden viser med det teksten
/// lager i tillegg, alt som bygger på dem, og radene som viser noe av det.
pub(crate) struct Removal {
    /// Radene som slettes (fra 1, stigende); raden det ble bedt om, er alltid med.
    pub rows: Vec<usize>,
    /// Objektet raden viser og det teksten lager i tillegg ([`companions`]); tom uten objekt.
    group: Vec<ObjectId>,
    /// Frie punkter radene som slettes, er laget av; de går også når ingenting annet bruker dem.
    points: Vec<ObjectId>,
    /// Navnet på objektet raden viser; uten objekt er det inntastingen.
    pub name: String,
    /// Navnene på objektene som bygde på det og går med, utenom det raden selv eier.
    pub dependents: Vec<String>,
}

/// Hva som går når rad `row` (fra 1) slettes, se [`Removal`].
pub(crate) fn removal(c: &Construction, rows: &[Row], row: usize) -> Removal {
    let saved = &rows[row - 1];
    let Some(id) = saved.object(c).map(|o| o.id) else {
        let name = saved.input.clone();
        return Removal {
            rows: vec![row],
            group: Vec::new(),
            points: Vec::new(),
            name,
            dependents: Vec::new(),
        };
    };
    let groups = Groups::new(c, rows);
    let mut group: Vec<ObjectId> = std::iter::once(id).chain(groups.of(id)).collect();
    let mut gone = c.deletion_set(&group);
    // Radene som går med, tar det de selv eier (sidene i en mangekant) med seg, også det som ikke
    // bygger på det som slettes (M4). Det kan igjen få flere rader til å gå, så det gjentas.
    loop {
        let doomed_objects: Vec<ObjectId> = (1..=rows.len())
            .filter(|&r| r == row || rows[r - 1].shown_id().is_some_and(|g| gone.contains(&g)))
            .filter_map(|r| rows[r - 1].shown_id())
            .collect();
        let more: Vec<ObjectId> = doomed_objects
            .iter()
            .flat_map(|g| groups.of(*g))
            .filter(|o| !group.contains(o))
            .collect();
        if more.is_empty() {
            break;
        }
        group.extend(more);
        gone = c.deletion_set(&group);
    }
    let doomed: Vec<usize> = (1..=rows.len())
        .filter(|&r| r == row || rows[r - 1].shown_id().is_some_and(|g| gone.contains(&g)))
        .collect();
    // Meldingen nevner objektene som gikk fordi de bygde på det som ble slettet, ikke det raden
    // selv eier (sider, hjørner, nye punkter). Objektet til en rad som går med, nevnes.
    let owned: BTreeSet<ObjectId> = owned_with(c, &groups, id)
        .into_iter()
        .chain(
            doomed
                .iter()
                .filter_map(|&r| rows[r - 1].shown_id())
                .filter(|g| *g != id)
                .flat_map(|g| owned_with(c, &groups, g).into_iter().skip(1)),
        )
        .collect();
    let dependents = gone
        .iter()
        .filter(|o| !owned.contains(o))
        .filter_map(|o| c.get(*o))
        .filter(|o| !o.auxiliary)
        .map(|o| o.name.clone())
        .collect();
    let mut points: Vec<ObjectId> = Vec::new();
    for p in
        doomed.iter().filter_map(|&r| rows[r - 1].shown_id()).flat_map(|g| free_points_of(c, g))
    {
        if !points.contains(&p) {
            points.push(p);
        }
    }
    let name = c.get(id).map(|o| o.name.clone()).unwrap_or_default();
    Removal { rows: doomed, group, points, name, dependents }
}

/// Slett radene og objektene i `removal`. Radene etter får nye numre.
pub(crate) fn remove_rows(
    c: &mut Construction,
    rows: &mut Vec<Row>,
    removal: &Removal,
) -> Result<(), GeoError> {
    for &row in removal.rows.iter().rev() {
        rows.remove(row - 1);
        renumber(rows, row);
    }
    if !removal.group.is_empty() {
        c.delete_many(&removal.group)?;
    }
    drop_unused_points(c, rows, &removal.points)
}

/// Slett de frie punktene i `points` som ingenting annet bruker og ingen av `rows` (radene som
/// er igjen) viser eller regner med.
fn drop_unused_points(
    c: &mut Construction,
    rows: &[Row],
    points: &[ObjectId],
) -> Result<(), GeoError> {
    // En rad som ikke kan leses, kan bruke punktet; da står det igjen.
    let uses = |r: &Row, p: ObjectId, point: &str| {
        r.graphics == Some(p) || skolecas_expr::parse(&r.input).map_or(true, |e| e.mentions(point))
    };
    for &p in points {
        let Some(point) = c.get(p).map(|o| o.name.clone()) else { continue };
        let used = rows.iter().any(|r| uses(r, p, &point));
        if !used && c.deletion_set(&[p]).len() == 1 {
            c.delete(p)?;
        }
    }
    Ok(())
}

// Hvert objekt har en rad.

/// Det raden som viser `id`, eier: objektet, det teksten lager i tillegg ([`companions`]) og de
/// frie punktene det er laget av («Nye punkter»). `groups` er oppslaget for radene.
fn owned_with(c: &Construction, groups: &Groups, id: ObjectId) -> Vec<ObjectId> {
    let mut owned = vec![id];
    owned.extend(groups.of(id));
    owned.extend(free_points_of(c, id));
    owned
}

/// Objektene radene eier, se [`owned_with`].
fn owned(c: &Construction, rows: &[Row], groups: &Groups) -> BTreeSet<ObjectId> {
    let shown: Vec<ObjectId> = rows.iter().filter_map(|r| r.object(c)).map(|o| o.id).collect();
    shown.into_iter().flat_map(|id| owned_with(c, groups, id)).collect()
}

/// Objektene i `made` (laget av Python, regnearket, dupliser, forslag, glidere …) som ingen rad
/// eier, får hver sin figurrad som viser dem, i rekkefølgen de ble laget. Ingenting slettes; et
/// objekt som ikke kan skrives som en rad, står uten.
pub(crate) fn give_rows(c: &Construction, rows: &mut Vec<Row>, made: &[ObjectId]) {
    // Ingenting å gi rader: oppslaget trengs ikke (Codex F2).
    if made.is_empty() {
        return;
    }
    // Oppslaget følger med radene som kommer til; konstruksjonen endres ikke her.
    let mut groups = Groups::new(c, rows);
    let mut owned = owned(c, rows, &groups);
    for &id in made {
        if owned.contains(&id) || c.get(id).is_none() {
            continue;
        }
        let Some(input) = all_solutions_input(c, id).or_else(|| object_row_input(c, id).ok())
        else {
            continue;
        };
        rows.push(Row {
            input,
            mode: CasMode::Exact,
            graphics: Some(id),
            interpretation: None,
            flipped: false,
            included: None,
        });
        groups.add_row(id, &rows[rows.len() - 1].input);
        owned.extend(owned_with(c, &groups, id));
    }
}

/// Objektene i `made` som ingen rad eier, får figurrader rett over rad `row` (fra 1), så raden og
/// radene under ser dem (Q10, H1, orkestratorens valg 2026-12-09). `$n` i radene fra `row` og
/// nedover følger med. Gir antall rader som kom til.
pub(crate) fn give_rows_above(
    c: &Construction,
    rows: &mut Vec<Row>,
    row: usize,
    made: &[ObjectId],
) -> usize {
    let before = rows.len();
    give_rows(c, rows, made);
    let added = rows.len() - before;
    if added == 0 {
        return 0;
    }
    let new: Vec<Row> = rows.split_off(before);
    for later in rows.iter_mut().skip(row - 1) {
        let shifted = map_marks_outside_text::<std::convert::Infallible>(&later.input, '$', |n| {
            Ok(if n >= row { format!("${}", n + added) } else { format!("${n}") })
        });
        later.input = shifted.unwrap_or_default();
    }
    rows.splice(row - 1..row - 1, new);
    added
}

/// Den første av løsningene fra et analyseforslag (`A = Nullpunkt(f, 1)`, `D = GrafSkjæring(f,
/// g, 1)`) skrevet som raden som lager alle: `Nullpunkt(f)`, `Skjæring(f, g)`. Raden svarer med
/// løsningene og eier punktene ([`companions`]). `None` for alt annet.
fn all_solutions_input(c: &Construction, id: ObjectId) -> Option<String> {
    let object = c.get(id)?;
    let expr = c.definition_expr(id).ok()?;
    let Expr::Call { name, args } = value_of(&expr, &object.name)? else { return None };
    let (first, rest) = args.split_last()?;
    if *first != Expr::int(1) {
        return None;
    }
    let tagged = |op: &Op, tag: &str| matches!(op, Op::Construction { tag: t, .. } if *t == tag);
    let call = if drawn_by_cas(name) {
        Expr::call(name.clone(), rest.to_vec())
    } else if commands::named(name).any(|r| tagged(&r.op, "GraphIntersection")) {
        let typed = commands::COMMANDS.iter().find(|r| tagged(&r.op, "Intersection"))?;
        Expr::call(commands::norwegian(typed.op), rest.iter().take(2).cloned().collect())
    } else {
        return None;
    };
    Some(to_text(&call))
}

/// Definisjonene til objektene radene viser, slik de er nå; til [`follow_definitions`].
pub(crate) fn shown_definitions(
    c: &Construction,
    rows: &[Row],
) -> BTreeMap<ObjectId, (Expr, String)> {
    rows.iter()
        .filter_map(|r| Some((r.shown_id()?, r.input.clone())))
        .filter_map(|(id, input)| Some((id, (c.definition_expr(id).ok()?, input))))
        .collect()
}

/// Radene som viser et objekt som har fått en ny definisjon utenfor CAS (Python sender samme
/// serie på nytt, tabellen skriver listen), skrives om, så raden fortsatt er kilden. Bare objekter
/// som er endret siden `before`, og bare når radens tekst er den samme: har eleven skrevet om
/// raden, er det teksten som endret objektet. Er objektet det raden selv sier (en rad over er
/// endret, R-c), står teksten.
pub(crate) fn follow_definitions(
    c: &Construction,
    rows: &mut [Row],
    before: &BTreeMap<ObjectId, (Expr, String)>,
) {
    for index in 0..rows.len() {
        let Some(id) = rows[index].graphics else { continue };
        let Some((old, input)) = before.get(&id) else { continue };
        let Ok(now) = c.definition_expr(id) else { continue };
        // Et nytt navn er ikke en ny definisjon; omdøping skriver radene selv (`rename_rows`).
        let unnamed = |expr: &Expr| match expr {
            Expr::Assign { params, pieces, .. } => {
                Expr::Assign { name: String::new(), params: params.clone(), pieces: pieces.clone() }
            }
            other => other.clone(),
        };
        if *input == rows[index].input
            && unnamed(&now) != unnamed(old)
            && !graphics_source(rows, index + 1, c).is_ok_and(|own| own == now)
            && let Ok(text) = object_row_input(c, id)
        {
            rows[index].input = text;
        }
    }
}

/// «Nye punkter: A = (0, 0), B = (4, 0)» under raden som viser et objekt laget av frie punkter
/// ingen rad viser. Et punkt står under den første raden som bruker det; `listed` er punktene
/// som alt står under en rad.
fn new_points(
    c: &Construction,
    saved: &Row,
    shown_by_rows: &BTreeSet<&str>,
    listed: &mut BTreeSet<ObjectId>,
    added: &mut Vec<ObjectId>,
) -> Option<ErrorDto> {
    let id = saved.object(c)?.id;
    let entries: Vec<Message> = free_points_of(c, id)
        .into_iter()
        .filter(|p| c.get(*p).is_some_and(|o| !shown_by_rows.contains(o.name.as_str())))
        .filter(|p| {
            listed.insert(*p) && {
                added.push(*p);
                true
            }
        })
        .filter_map(|p| definition_text(c, p).ok())
        .map(|(text, latex)| msg!("math.value", text = text).with("latex", latex))
        .collect();
    (!entries.is_empty()).then(|| msg!("cas.newPoints", names = entries).into())
}

/// Feilene motoren gir for en kommando som bygger en figur: den regner ikke med punkter som skal
/// konstrueres, likninger som argument, tekst plassert i figuren eller en regresjon den ikke
/// kjenner.
const FIGURE_ERRORS: [&str; 4] = ["cas.notPoint", "cas.notRelation", "cas.notText", "fit.input"];

/// Motoren kunne ikke regne raden fordi den lager en figur (`Midtpunkt(A, B)`, `Kule(O, 2)`,
/// `Farge(A, "red")`): et kall til en kommando i registeret som ikke bare er en CAS-kommando, med
/// riktig antall argumenter og bare kjente navn. Raden blir en figurrad; en skrivefeil i et navn
/// står fortsatt som feil.
fn builds_figure(
    saved: &Row,
    full: &Expr,
    outcome: &Outcome,
    c: &Construction,
    locals: &Locals,
) -> bool {
    let Some(error) = &outcome.error else { return false };
    if !FIGURE_ERRORS.contains(&error.code.as_str()) {
        return false;
    }
    // Raden viser et objekt (`w = u + v` med vektorer): figuren har det motoren ikke kunne regne.
    if saved.object(c).is_some() {
        return true;
    }
    let value = match full {
        Expr::Assign { params: None, .. } => full.assigned_value().unwrap_or(full),
        other => other,
    };
    let Expr::Call { name, args } = value else { return false };
    commands::named(name).any(|r| r.owner() != commands::Owner::Cas && r.arity.accepts(args.len()))
        && value
            .free_symbols()
            .iter()
            .all(|n| UNKNOWNS.contains(&n.as_str()) || known_name(n, c, locals))
}

/// En rad som viser en vinkel (`α := Vinkel(A, B, C)` fra vinkelverktøyet), svarer i gradmodus
/// med gradtegn: `90°`, som vinkelen i figuren. Et tall skrevet uten objekt (`Vinkel((1, 0),
/// (0, 1))`) svarer fortsatt med tallet.
fn in_degrees(saved: &Row, mut outcome: Outcome, c: &Construction) -> Outcome {
    let angle = saved.object(c).is_some_and(|o| o.kind == ObjectKind::Angle);
    let Some(result) = outcome.result.as_ref().filter(|_| angle && c.degrees()) else {
        return outcome;
    };
    let degrees =
        |e: &Expr| Expr::Unary { op: skolecas_expr::UnaryOp::Degree, expr: Box::new(e.clone()) };
    // Svaret er `α = 90` eller bare `90`.
    let read = match angles::degree_form(result) {
        Expr::Assign { name, params: None, pieces }
            if pieces.len() == 1 && pieces[0].value.free_symbols().is_empty() =>
        {
            Expr::assign(name, None, degrees(&pieces[0].value))
        }
        Expr::Equation { lhs, rhs } if rhs.free_symbols().is_empty() => {
            Expr::Equation { lhs, rhs: Box::new(degrees(&rhs)) }
        }
        number @ Expr::Number(_) => degrees(&number),
        _ => return outcome,
    };
    if outcome.error.is_some() {
        return outcome;
    }
    let value = shown(&read);
    if let Some(line) = outcome.lines.first_mut() {
        line.value = value.clone();
    }
    outcome.output = Some(value);
    outcome
}

/// En funksjon definert med `Hvis` (`h(x) := Hvis(x < 1, x, 2)`): vilkåret kan ikke avgjøres før
/// funksjonen brukes, så definisjonen står som den er skrevet i stedet for som feil. Grenen velges
/// når en senere rad setter inn et tall.
fn defines_by_cases(full: &Expr, outcome: &Outcome) -> bool {
    matches!(full, Expr::Assign { params: Some(_), .. })
        && outcome.error.as_ref().is_some_and(|e| e.code == "cas.ifUndecided")
}

/// Svaret til en figurrad. Raden står som den er skrevet og har ikke noe svar, bortsett fra en
/// sirkel, et plan og en kule, som svarer med likningen sin, og et punkt eller en vektor, som
/// svarer med verdien i figuren.
fn figure_outcome(
    saved: &Row,
    kept: Outcome,
    c: &Construction,
    cas: &SymbolicCas,
    definitions: &Definitions,
) -> Outcome {
    let mut outcome = Outcome { lines: Vec::new(), ..kept };
    let object = saved.object(c);
    if let Some((equation, exact)) = object.and_then(|o| circle_answer(c, o.id, cas, definitions)) {
        let sign = if exact { ResultSign::Gives } else { ResultSign::Approx };
        outcome.lines = vec![result::line(sign, equation.clone())];
        outcome.output = Some(equation);
    } else if let Some((equation, exact)) = object.and_then(|o| crate::space::equation(&o.value)) {
        // Et plan eller en kule svarer med likningen, som sirkelen (R3).
        let sign = if exact { ResultSign::Gives } else { ResultSign::Approx };
        outcome.lines = vec![result::line(sign, equation.clone())];
        outcome.output = Some(equation);
    } else if let Some(o) = object.filter(|o| {
        matches!(o.kind, ObjectKind::Point | ObjectKind::Point3 | ObjectKind::Vector)
            && o.value.is_defined()
    }) && let Some(value) = crate::object::decimal_value(o)
    {
        // `≈` bare når siffer er falt bort, som for andre svar: midtpunktet av (0, 0) og (4, 0)
        // er (2, 0).
        let sign =
            if shows_exactly(&value, &o.value) { ResultSign::Gives } else { ResultSign::Approx };
        outcome.lines = vec![result::line(sign, value.clone())];
        outcome.output = Some(value);
    }
    outcome
}

/// Likningen til kjeglesnittet raden eier, på formen eleven har valgt i radmenyen
/// (`conic_form`, spor M1). En figurrad (`k := Ellipse(F, G, P)`) svarer alltid med likningen,
/// som en sirkel gjør; en likningsrad (`x^2/9 + y^2/4 = 1`) står med motorens svar til eleven
/// velger generell form.
fn conic_answer(saved: &Row, c: &Construction, is_figure: bool) -> Option<(ValueDto, ResultSign)> {
    let object = saved.object(c)?;
    let skolecas_geo::GeoValue::Conic(conic) = &object.value else { return None };
    if !is_figure && !object.style.look.general_form {
        return None;
    }
    match crate::conic::exact(object) {
        Some(equation) => Some((equation, ResultSign::Gives)),
        None => crate::conic::decimal(object, conic).map(|e| (e, ResultSign::Approx)),
    }
}

/// `true` når tallene `value` viser, er koordinatene i figuren, uten avrunding.
fn shows_exactly(value: &ValueDto, figure: &skolecas_geo::GeoValue) -> bool {
    use skolecas_geo::GeoValue as V;
    let coordinates = match figure {
        V::Point(p) => [p.x, p.y],
        V::Vector { start, end } => [end.x - start.x, end.y - start.y],
        _ => return false,
    };
    let Ok(Expr::Tuple(items)) = skolecas_expr::parse(&value.text) else { return false };
    let env = skolecas_expr::EmptyEnv;
    items.len() == 2
        && items.iter().zip(coordinates).all(|(item, exact)| {
            skolecas_expr::eval_f64(item, &env)
                .is_ok_and(|shown| (shown - exact).abs() <= 1e-12 * exact.abs().max(1.0))
        })
}

/// Tallet slik det skrives: heltall som heltall, ellers som desimaltall.
fn written(v: f64) -> Option<Expr> {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return Some(Expr::int(v as i64));
    }
    skolecas_expr::Number::decimal(v).map(Expr::Number)
}

/// Likningen til sirkelen `id`, og om den er eksakt. Er sentrum og punktet (eller radien) skrevet
/// inn eller frie punkter, regner motoren den eksakt, med navnene objektene er skrevet med; ellers
/// er det tallene i figuren, avrundet.
fn circle_answer(
    c: &Construction,
    id: ObjectId,
    cas: &SymbolicCas,
    definitions: &Definitions,
) -> Option<(ValueDto, bool)> {
    use skolecas_expr::BinaryOp::{Add, Pow, Sub};
    let object = c.get(id)?;
    if object.kind != ObjectKind::Circle {
        return None;
    }
    let exact = || {
        let square = |e: Expr| Expr::binary(Pow, e, Expr::int(2));
        // Et punkt skrevet som tallpar, eller et objekt som kan skrives slik.
        let point = |e: &Expr| match e {
            Expr::Tuple(items) if items.len() == 2 => Some(items.clone()),
            Expr::Symbol(s) => match exact_form(c, c.find(s)?)? {
                Expr::Tuple(items) if items.len() == 2 => Some(items),
                _ => None,
            },
            _ => None,
        };
        let object_point = |id: &ObjectId| {
            let object = c.get(*id)?;
            match object.definition {
                // Et fritt punkt står med koordinatene slik de vises (`1.23`), ikke som brøker.
                Built::FreePoint { x, y } => Some(vec![written(x)?, written(y)?]),
                _ => point(&Expr::Symbol(object.name.clone())),
            }
        };
        let (center, second, through) = match &object.definition {
            Built::CircleCenterPoint { center, through } => {
                (object_point(center)?, None, Some(object_point(through)?))
            }
            Built::CircleCenterRadius { center, radius } => {
                (object_point(center)?, Some(radius.clone()), None)
            }
            Built::Inline(def) => {
                let Some(Expr::List(args)) = object.definition.expr() else { return None };
                let center = point(args.first()?)?;
                match def.tool() {
                    "CircleCenterPoint" => (center, None, Some(point(args.get(1)?)?)),
                    "CircleCenterRadius" => (center, Some(args.get(1)?.clone()), None),
                    _ => return None,
                }
            }
            _ => return None,
        };
        let square_of_radius = match (through, second) {
            (Some(b), _) => {
                let side = |i: usize| square(Expr::binary(Sub, b[i].clone(), center[i].clone()));
                Expr::binary(Add, side(0), side(1))
            }
            (None, Some(radius)) => square(radius),
            _ => return None,
        };
        let [cx, cy] = <[Expr; 2]>::try_from(center).ok()?;
        // Som i en vanlig rad: står det desimaltall i spørsmålet, skrives svaret med desimaler.
        let simple = |e: Expr| {
            let e = measured(&e, c, definitions);
            let answer = cas.evaluate(CasMode::Exact, &e, definitions)?;
            Ok::<_, Message>(match skolecas_cas::has_decimal(&e) {
                true => skolecas_cas::decimalize(&answer, cas_engine::DIGITS).unwrap_or(answer),
                false => answer,
            })
        };
        let inner = |name: &str, at: Expr| {
            let symbol = Expr::symbol(name);
            let term = simple(Expr::binary(Sub, symbol.clone(), at)).ok()?;
            Some((term != symbol).then(|| shown(&term)))
        };
        let radius = simple(square_of_radius).ok()?;
        Some(crate::object::circle_form(inner("x", cx)?, inner("y", cy)?, shown(&radius)))
    };
    if let Some(equation) = exact() {
        return Some((equation, true));
    }
    match &object.value {
        skolecas_geo::GeoValue::Circle { center, radius } => {
            Some((crate::object::circle_equation(*center, *radius), false))
        }
        _ => None,
    }
}

/// En rad som viser en figur laget med en konstruksjonskommando (`c = Sirkel(A, B)`). Motoren har
/// ikke noe svar på den, så raden står som den er skrevet.
fn figure_row(saved: &Row, expr: &Expr, c: &Construction) -> bool {
    use ObjectKind as K;
    let Some(object) = saved.object(c) else { return false };
    let (name, kind) = (object.name.as_str(), Some(object.kind));
    let figure = matches!(
        kind,
        Some(
            K::Line
                | K::Segment
                | K::Ray
                | K::Circle
                | K::Polygon
                | K::Conic
                | K::Arc
                | K::Sector
                | K::Locus
        )
    );
    let value = value_of(expr, name).unwrap_or(expr);
    // En punktliste (fra Python, regnearket eller statistikken) står som den er skrevet.
    let points = kind == Some(K::List)
        && matches!(value, Expr::List(items) if items.iter().all(|i| matches!(i, Expr::Tuple(_))));
    points || (figure && matches!(value, Expr::Call { .. }))
}

/// En rad som tegnes av en CAS-kommando ([`drawn_by_cas`]): motoren svarer på den først, og den
/// blir en figurrad bare når motoren ikke kan (`Tangent(C, c, 1)` fra et punkt til en sirkel).
fn answered_by_cas(saved: &Row, full: &Expr, c: &Construction) -> bool {
    let name = saved.shown_name(c).unwrap_or_default();
    matches!(value_of(full, name).unwrap_or(full), Expr::Call { name, .. } if drawn_by_cas(name))
}
