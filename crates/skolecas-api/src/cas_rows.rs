//! De nummererte CAS-radene: `$n`-referanser, definisjoner som senere rader ser, og raden vist i
//! grafikken som et objekt i konstruksjonen.

use std::collections::BTreeMap;

use skolecas_expr::{Expr, ParseContext, ParseError, Span, is_builtin_function, parse_with};
use skolecas_expr::{to_latex, to_text};
use skolecas_geo::{Construction, GeoError, GeoValue, ObjectId, ObjectKind, angles, symbolic};

use crate::cas_engine::{self, shown};
use crate::errors::{error, geo_error};
use crate::format::{self, Value};
use crate::result;
use crate::{
    Cas, CasMode, CasRowDto, CasStatus, Definition, Definitions, ErrorDto, ResultLine, ValueDto,
};

/// En CAS-rad slik den skrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub input: String,
    pub mode: CasMode,
    /// Navnet på objektet raden vises som i grafikken.
    pub graphics: Option<String>,
}

/// Navnet en `$n`-referanse leses som før den byttes ut.
const PLACEHOLDER: &str = "Zref";
/// Flere noder enn dette gir ikke et svar; referanser kan ellers doble uttrykket for hver rad.
const MAX_NODES: usize = 5_000;

/// Navnene tidligere rader har definert, med om de er funksjoner.
pub(crate) type Locals = BTreeMap<String, bool>;

/// Feil ved tolkning av en CAS-rad, med posisjon i byte.
pub(crate) struct RowError {
    pub code: String,
    pub name: Option<String>,
    pub message: String,
    pub span: Span,
}

impl RowError {
    fn whole(text: &str, e: ErrorDto) -> Self {
        RowError { code: e.code, name: e.name, message: e.message, span: Span::new(0, text.len()) }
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

/// Bytt `$n` med plassholdernavn. Returnerer teksten og radnumrene som ble brukt.
fn placeholders(text: &str) -> (String, Vec<usize>) {
    let mut refs = Vec::new();
    let out = map_marks::<std::convert::Infallible>(text, '$', |n| {
        refs.push(n);
        Ok(format!(" {PLACEHOLDER}_{n} "))
    });
    (out.unwrap_or_default(), refs)
}

/// `f(x) = 0` er en likning, ikke en ny definisjon, når raden løses eller `f` allerede er en
/// funksjon og høyresiden ikke bruker parameteren. `:=` definerer alltid.
fn as_equation(saved: &Row, expr: Expr, c: &Construction, locals: &Locals) -> Expr {
    let Expr::Assign { name, params: Some(params), value } = &expr else { return expr };
    if saved.input.contains(":=") {
        return expr;
    }
    let solving = matches!(saved.mode, CasMode::Solve | CasMode::NSolve);
    let own = saved.graphics.as_deref() == Some(name.as_str());
    let known = locals.get(name).copied().unwrap_or_else(|| {
        !own && c
            .find(name)
            .and_then(|id| c.get(id))
            .is_some_and(|o| o.kind == ObjectKind::Function)
    });
    let constant = params.iter().all(|p| !value.free_symbols().contains(p));
    if !(solving || known && constant) {
        return expr;
    }
    let head = Expr::call(name.clone(), params.iter().map(|p| Expr::symbol(p.clone())).collect());
    Expr::equation(head, (**value).clone())
}

/// Tolk rad `row` (fra 1). Bare tidligere rader kan refereres.
pub(crate) fn parse_row(
    saved: &Row,
    row: usize,
    c: &Construction,
    locals: &Locals,
) -> Result<(Expr, Vec<usize>), RowError> {
    let text = saved.input.as_str();
    let (source, refs) = placeholders(text);
    let mut ctx: ParseContext = c.parse_context();
    for (name, function) in locals {
        if *function {
            ctx.define_function(name.clone());
        } else {
            ctx.define_variable(name.clone());
        }
    }
    for &n in &refs {
        if n == 0 || n >= row {
            let name = format!("${n}");
            return Err(RowError::whole(text, error("unknownRow", Some(&name))));
        }
        ctx.define_variable(format!("{PLACEHOLDER}_{n}"));
    }
    let expr = parse_with(&source, &ctx).map_err(|ParseError { message, span }| {
        let ErrorDto { code, name, message } = crate::errors::written("parse", message);
        // Posisjonene gjelder den omskrevne teksten når raden har referanser.
        let span = if refs.is_empty() { span } else { Span::new(0, text.len()) };
        RowError { code, name, message, span }
    })?;
    // --- kommandonavn ---
    if let Some(message) = crate::errors::ambiguity(&expr) {
        let error = ErrorDto { code: "parse".to_owned(), name: None, message: message.to_owned() };
        return Err(RowError::whole(text, error));
    }
    Ok((as_equation(saved, expr, c, locals), refs))
}

/// Navnet raden definerer for senere rader: `a := 3` eller `f(x) = x^2`. Knappene som utfører en
/// kommando definerer ingenting.
fn defines<'a>(text: &str, mode: CasMode, expr: &'a Expr) -> Option<(&'a str, bool)> {
    let Expr::Assign { name, params, .. } = expr else { return None };
    let explicit = params.is_some() || text.contains(":=");
    (explicit && cas_engine::command_of(mode).is_none())
        .then_some((name.as_str(), params.is_some()))
}

/// Navnene radene før rad `row` (fra 1) definerer.
pub(crate) fn locals_before(rows: &[Row], row: usize, c: &Construction) -> Locals {
    let mut locals = Locals::new();
    for (index, saved) in rows.iter().take(row.saturating_sub(1)).enumerate() {
        if let Ok((expr, _)) = parse_row(saved, index + 1, c, &locals)
            && let Some((name, function)) = defines(&saved.input, saved.mode, &expr)
        {
            locals.insert(name.to_owned(), function);
        }
    }
    locals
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
        Expr::Assign { name, params, value } => {
            Expr::Assign { name: name.clone(), params: params.clone(), value: boxed(value) }
        }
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
    if let Expr::Assign { value, .. } = expr {
        symbols.extend(value.free_symbols());
    }
    if symbols.iter().filter_map(|s| placeholder(s)).any(|n| found(n).is_none()) {
        return None;
    }
    Some(rewrite(expr, &|e| {
        let Expr::Symbol(name) = e else { return None };
        Some(match found(placeholder(name)?)? {
            Expr::Assign { value, .. } => (**value).clone(),
            other => other.clone(),
        })
    }))
}

fn input_latex(text: &str, expr: &Expr, refs: &[usize]) -> String {
    let mut latex = to_latex(expr);
    // Høyeste nummer først, så `1` ikke treffer begynnelsen av `12`.
    let mut sorted = refs.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    sorted.dedup();
    for n in sorted {
        let shown = to_latex(&Expr::symbol(format!("{PLACEHOLDER}_{n}")));
        latex = latex.replace(&shown, &format!(r"\$ {n}"));
    }
    if text.contains(":=") && matches!(expr, Expr::Assign { .. }) {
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
}

impl Outcome {
    fn failed(error: ErrorDto) -> Self {
        Outcome {
            output: None,
            status: CasStatus::Error,
            error: Some(error),
            result: None,
            lines: Vec::new(),
        }
    }

    fn engine(message: String) -> Self {
        Outcome::failed(ErrorDto { code: "cas".to_owned(), name: None, message })
    }
}

/// Målefunksjoner (`x(A)`, `Distance(A, B)`) regnes ut mot konstruksjonen før motoren får se
/// uttrykket.
pub(crate) fn measured(expr: &Expr, c: &Construction, definitions: &Definitions) -> Expr {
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
        symbolic::number(c.eval(e).ok()?).ok()
    })
}

fn from_geo(value: &GeoValue) -> Value {
    match value {
        GeoValue::Number(n) => Value::Number(*n),
        GeoValue::Point(p) => Value::Tuple(vec![Value::Number(p.x), Value::Number(p.y)]),
        GeoValue::Vector { start, end } => {
            let d = *end - *start;
            Value::Tuple(vec![Value::Number(d.x), Value::Number(d.y)])
        }
        GeoValue::List(items) => Value::List(items.iter().map(from_geo).collect()),
        other => Value::Number(other.as_number().unwrap_or(f64::NAN)),
    }
}

/// Verdien av et tall, punkt eller en liste, når det ikke finnes en symbolsk motor.
fn numeric(c: &Construction, expr: &Expr) -> Result<Value, ErrorDto> {
    let all = |items: &[Expr]| items.iter().map(|i| numeric(c, i)).collect::<Result<_, _>>();
    match expr {
        Expr::Tuple(items) => Ok(Value::Tuple(all(items)?)),
        Expr::List(items) => Ok(Value::List(all(items)?)),
        // Vinkler går gjennom evaluatoren, så de får dokumentets vinkelenhet.
        Expr::Symbol(name)
            if c.find(name)
                .and_then(|id| c.value(id))
                .is_some_and(|v| !matches!(v, GeoValue::Angle(_))) =>
        {
            let value = c.find(name).and_then(|id| c.value(id));
            Ok(value.map_or(Value::Number(f64::NAN), from_geo))
        }
        other => c.eval(other).map(Value::Number).map_err(|e| geo_error(&e, None)),
    }
}

fn run(
    mode: CasMode,
    expr: Expr,
    c: &Construction,
    cas: &dyn Cas,
    definitions: &Definitions,
) -> Outcome {
    if size(&expr) > MAX_NODES {
        return Outcome::failed(error("tooLarge", None));
    }
    // `read` er svaret slik det leses, `output` teksten raden viser.
    let ok = |read: &Expr, output: ValueDto, result| Outcome {
        lines: result::row(mode, read, output.clone(), c.degrees()),
        output: Some(output),
        status: CasStatus::Ok,
        error: None,
        result: Some(result),
    };
    // Radene regnes i radianer; i gradmodus skrives svaret tilbake i grader.
    let readable = |e: &Expr| if c.degrees() { angles::degree_form(e) } else { e.clone() };
    let display = |e: &Expr| format::rounded_expr(&readable(e));
    let echo = |expr: Expr| {
        let read = readable(&expr);
        let output = shown(&read);
        Outcome {
            lines: result::row(mode, &read, output.clone(), c.degrees()),
            output: Some(output),
            status: CasStatus::Echo,
            error: None,
            result: Some(expr),
        }
    };
    if mode == CasMode::Keep {
        let read = readable(&expr);
        return ok(&read, shown(&read), expr);
    }
    let expr = measured(&expr, c, definitions);
    // --- probability ---
    if let Some(result) = crate::probability::cas_value(mode, &expr, c) {
        return ok(&readable(&result), shown(&display(&result)), result);
    }
    // --- /probability ---
    let answer = cas
        .eval_command(mode, &expr, definitions)
        .or_else(|| (mode == CasMode::Exact).then(|| cas.simplify(&expr).map(Ok)).flatten());
    match answer {
        Some(Ok(result)) => {
            // --- cas-matrices-series-growth-trig ---
            let question = cas_engine::with_command(mode, &expr);
            // --- ode ---
            let question = cas_engine::with_functions(&question, definitions);
            let mut read = angles::read_back(c.degrees(), &question, &result);
            // Desimaltall i gradmodus regnes av det eksakte svaret, så vinklene blir lesbare.
            if c.degrees()
                && mode == CasMode::Numeric
                && let Some(Ok(exact)) = cas.eval_command(CasMode::Exact, &expr, definitions)
                && let Some(angles) = skolecas_cas::degree_solutions(&question, &exact)
                && let Ok(decimal) = cas_engine::decimal_of(true, &angles)
            {
                read = decimal;
            }
            ok(&read, shown(&format::rounded_expr(&read)), result)
        }
        Some(Err(message)) => Outcome::engine(message),
        None if mode == CasMode::Numeric => {
            let target = match &expr {
                Expr::Assign { params: None, value, .. } => value,
                other => other,
            };
            match numeric(c, target) {
                Ok(value) => {
                    // Senere rader regner videre med full presisjon.
                    let full = format::unrounded(|| value.dto().text);
                    let result = skolecas_expr::parse(&full).unwrap_or_else(|_| target.clone());
                    ok(&readable(&result), value.dto(), result)
                }
                Err(e) => Outcome::failed(e),
            }
        }
        None => echo(expr),
    }
}

/// La senere rader se det raden definerer. En rad uten svar skygger for navnet.
fn define(name: &str, outcome: Outcome, definitions: &mut Definitions) -> Outcome {
    definitions.remove(name);
    let Some(Expr::Assign { params, value, .. }) = &outcome.result else { return outcome };
    let mut free = value.free_symbols();
    for p in params.iter().flatten() {
        free.remove(p);
    }
    if free.contains(name) {
        return Outcome::failed(error("circular", Some(name)));
    }
    let definition = Definition { params: params.clone(), value: (**value).clone() };
    definitions.insert(name.to_owned(), definition);
    outcome
}

/// Alle radene regnet ut i rekkefølge mot dokumentet slik det er nå, med resultatet hver rad gir
/// videre.
fn compute(rows: &[Row], c: &Construction, cas: &dyn Cas) -> (Vec<CasRowDto>, Vec<Option<Expr>>) {
    let mut results: Vec<Option<Expr>> = Vec::new();
    let mut out = Vec::new();
    let mut definitions = cas_engine::definitions(c);
    let mut locals = Locals::new();
    for (index, saved) in rows.iter().enumerate() {
        let row = index + 1;
        // --- flyt ---
        let mut defined = None;
        let (latex, outcome) = match parse_row(saved, row, c, &locals) {
            Ok((expr, refs)) => {
                let latex = input_latex(&saved.input, &expr, &refs);
                // Før svar fra tidligere rader settes inn; de er alt på radianform.
                let asked = if c.degrees() { angles::radian_form(&expr) } else { expr.clone() };
                let outcome = match substitute(&asked, &results) {
                    Some(full) => run(saved.mode, full, c, cas, &definitions),
                    None => Outcome::failed(error("unknownRow", None)),
                };
                let outcome = match defines(&saved.input, saved.mode, &expr) {
                    Some((name, function)) => {
                        locals.insert(name.to_owned(), function);
                        let outcome = define(name, outcome, &mut definitions);
                        defined = outcome.error.is_none().then(|| name.to_owned());
                        outcome
                    }
                    None => outcome,
                };
                (latex, outcome)
            }
            Err(e) => (
                String::new(),
                Outcome::failed(ErrorDto { code: e.code, name: e.name, message: e.message }),
            ),
        };
        results.push(outcome.result);
        out.push(CasRowDto {
            row,
            input: saved.input.clone(),
            mode: saved.mode,
            input_latex: latex,
            output: outcome.output,
            result: outcome.lines,
            status: outcome.status,
            error: outcome.error,
            shown: saved.graphics.as_deref().is_some_and(|n| c.find(n).is_some()),
            defines: defined,
        });
    }
    (out, results)
}

pub(crate) fn evaluate(rows: &[Row], c: &Construction, cas: &dyn Cas) -> Vec<CasRowDto> {
    compute(rows, c, cas).0
}

/// Bytt `#n` med svaret på rad `n` slik det er nå. I motsetning til `$n` følger det ikke med.
pub(crate) fn copy_outputs(
    text: &str,
    row: usize,
    rows: &[Row],
    c: &Construction,
    cas: &dyn Cas,
) -> Result<String, RowError> {
    if !text.contains('#') {
        return Ok(text.to_owned());
    }
    let (_, results) = compute(&rows[..rows.len().min(row.saturating_sub(1))], c, cas);
    map_marks(text, '#', |n| {
        let found = n.checked_sub(1).and_then(|i| results.get(i)?.as_ref());
        let Some(result) = found else {
            let name = format!("#{n}");
            return Err(RowError::whole(text, error("unknownRow", Some(&name))));
        };
        let value = match result {
            Expr::Assign { value, .. } => value,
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
        let renumbered = map_marks::<std::convert::Infallible>(&row.input, '$', |n| {
            Ok(match n {
                n if n == removed => "$0".to_owned(),
                n if n > removed => format!("${}", n - 1),
                n => format!("${n}"),
            })
        });
        row.input = renumbered.unwrap_or_default();
    }
}

// ---- Visning i grafikken ---------------------------------------------------------------------

/// En definisjon fra en tidligere rad, satt inn i raden som vises.
#[derive(Clone)]
struct Source {
    name: String,
    params: Option<Vec<String>>,
    value: Expr,
}

fn inline(expr: &Expr, sources: &[Source]) -> Expr {
    let find = |name: &str| sources.iter().rev().find(|s| s.name == name);
    rewrite(expr, &|e| match e {
        Expr::Symbol(name) => find(name).map(|s| s.value.clone()),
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
/// selv vises i grafikken, beholdes.
fn graphics_source(rows: &[Row], row: usize, c: &Construction) -> Result<Expr, GeoError> {
    let mut locals = Locals::new();
    let mut sources: Vec<Source> = Vec::new();
    let mut built: Vec<Option<Expr>> = Vec::new();
    for (index, saved) in rows.iter().take(row).enumerate() {
        let current = index + 1 == row;
        let parsed = parse_row(saved, index + 1, c, &locals);
        let (expr, _) = match parsed {
            Ok(found) => found,
            Err(e) if current => return Err(GeoError::Symbolic(e.message)),
            Err(_) => {
                built.push(None);
                continue;
            }
        };
        let definition = defines(&saved.input, saved.mode, &expr).map(|(n, f)| (n.to_owned(), f));
        let full = substitute(&expr, &built).map(|full| match full {
            Expr::Assign { name, params, value } => {
                // Parametrene skygger for definisjoner med samme navn.
                let own: Vec<Source> = sources
                    .iter()
                    .filter(|s| params.iter().flatten().all(|p| *p != s.name))
                    .cloned()
                    .collect();
                let value = inline(&value, &own);
                match cas_engine::command_of(saved.mode) {
                    Some(_) => cas_engine::with_command(saved.mode, &value),
                    None => Expr::Assign { name, params, value: Box::new(value) },
                }
            }
            other => cas_engine::with_command(saved.mode, &inline(&other, &sources)),
        });
        if current {
            return full
                .ok_or_else(|| GeoError::Symbolic("Raden viser til en rad uten svar.".to_owned()));
        }
        if let Some((name, function)) = definition {
            locals.insert(name.clone(), function);
            sources.retain(|s| s.name != name);
            let live = saved.graphics.as_deref() == Some(name.as_str()) && c.find(&name).is_some();
            if let Some(Expr::Assign { params, value, .. }) = &full
                && !live
            {
                sources.push(Source { name, params: params.clone(), value: (**value).clone() });
            }
        }
        built.push(full);
    }
    Err(GeoError::Symbolic("Raden finnes ikke.".to_owned()))
}

/// Fjern objektet en rad viste. Bygger andre objekter på det, blir det stående skjult.
pub(crate) fn withdraw(c: &mut Construction, name: &str) -> Result<(), GeoError> {
    let Some(id) = c.find(name) else { return Ok(()) };
    if c.deletion_set(&[id]).len() == 1 { c.delete(id).map(drop) } else { c.set_visible(id, false) }
}

/// Vis rad `row` (fra 1) i grafikken som et nytt objekt, eller fjern det igjen.
pub(crate) fn set_shown(
    c: &mut Construction,
    rows: &mut [Row],
    row: usize,
    on: bool,
) -> Result<(), GeoError> {
    let Some(saved) = rows.get(row.wrapping_sub(1)).cloned() else {
        return Err(GeoError::Symbolic("Raden finnes ikke.".to_owned()));
    };
    let current = saved.graphics.as_deref().filter(|n| c.find(n).is_some()).map(str::to_owned);
    match (on, current) {
        (true, Some(_)) => Ok(()),
        (false, None) => {
            rows[row - 1].graphics = None;
            Ok(())
        }
        (false, Some(name)) => {
            rows[row - 1].graphics = None;
            withdraw(c, &name)
        }
        (true, None) => {
            let expr = graphics_source(rows, row, c)?;
            // En definisjon skal ikke ta over et objekt brukeren har laget fra før.
            if let Expr::Assign { name, .. } = &expr
                && c.find(name).is_some()
            {
                return Err(GeoError::NameInUse(name.clone()));
            }
            let id: ObjectId = *c
                .input(expr)?
                .first()
                .ok_or_else(|| GeoError::Symbolic("Raden ga ikke noe objekt.".to_owned()))?;
            rows[row - 1].graphics = c.get(id).map(|o| o.name.clone());
            Ok(())
        }
    }
}

/// Oppdater objektene til radene fra og med rad `from` (fra 1) etter at radene er endret. Gir en
/// rad ikke lenger noe gyldig objekt, beholdes objektet slik det var.
pub(crate) fn sync(c: &mut Construction, rows: &mut [Row], from: usize) {
    for row in from.max(1)..=rows.len() {
        let Some(name) = rows[row - 1].graphics.clone() else { continue };
        let Some(id) = c.find(&name) else {
            // Objektet er slettet i algebrafeltet.
            rows[row - 1].graphics = None;
            continue;
        };
        let Ok(expr) = graphics_source(rows, row, c) else { continue };
        if c.edit_input(id, expr).is_ok() {
            rows[row - 1].graphics = c.get(id).map(|o| o.name.clone());
        }
    }
}
