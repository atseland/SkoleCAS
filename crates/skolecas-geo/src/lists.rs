//! Listekommandoene: `Element`, `Sorter`, `Snu`, `Unik`, `Filtrer`, `Del`, `Kombiner`, `Punkter`
//! og oppsummeringene `Lengde`, `Sum`, `Produkt`, `Min`, `Maks`, `Snitt`, `Median`,
//! `Standardavvik` og `Varians`.
//!
//! En listekommando virker på **leddene som uttrykk**: `Snu({A, B})` gir leddene `B, A`. Dermed
//! følger lister av punkter og andre objekter med når objektene flyttes, og den symbolske motoren
//! kan bruke de samme reglene eksakt. En liste kan holde tall, punkter og andre objekter i planet;
//! sortering, oppsummering og regresjon krever tall eller punkter.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::collections::BTreeSet;

use skolecas_cas as cas;
use skolecas_expr::commands::{self, Op as Command, Owner, SeriesOp};
use skolecas_expr::{BinaryOp, EmptyEnv, Expr, eval_f64};
use skolecas_num as num;

use crate::construction::State;
use crate::expression::{self, Checked, GeoEnv};
use crate::symbolic::{self, Lookup, StateLookup};
use crate::{GeoError, GeoValue, ObjectKind, Point2, vectors};

/// Flest ledd en liste kan ha etter en kommando.
const MAX_ITEMS: usize = 10_000;
/// Dypeste kjede av lister som viser til hverandre.
const MAX_DEPTH: u32 = 32;

pub(crate) use skolecas_expr::commands::ListOp as Op;

/// Listekommandoen med dette navnet.
fn named(name: &str) -> Option<Op> {
    match commands::find(Owner::List, name)?.op {
        Command::List(op) => Some(op),
        _ => None,
    }
}

/// Listekommandoen med dette navnet som tar så mange argumenter.
fn taking(name: &str, count: usize) -> Option<Op> {
    let row = commands::find(Owner::List, name)?;
    match row.op {
        Command::List(op) if row.arity.accepts(count) => Some(op),
        _ => None,
    }
}

/// Den endelige følgen `Følge(uttrykk; 1 <= k <= 5)`.
fn is_sequence(name: &str, args: &[Expr]) -> bool {
    commands::find(Owner::Series, name).is_some_and(|row| {
        row.op == Command::Series(SeriesOp::Sequence) && row.arity.accepts(args.len())
    })
}

/// Er uttrykket en liste, ut fra oppbygningen og hva navnene står for?
pub(crate) fn is_list(expr: &Expr, lookup: &dyn Lookup) -> bool {
    match expr {
        Expr::List(_) => true,
        Expr::Symbol(name) => lookup.is_list(name),
        Expr::Call { name, args } => {
            is_sequence(name, args)
                || claims(name, args, lookup)
                    .is_some_and(|op| !op.summarizes() && op != Op::Element)
        }
        _ => false,
    }
}

/// Gir uttrykket en liste ut fra formen alene? For definisjoner uten noe å slå opp i.
pub(crate) fn looks_like_list(expr: &Expr) -> bool {
    match expr {
        Expr::List(_) => true,
        Expr::Call { name, args } => {
            is_sequence(name, args)
                || taking(name, args.len()).is_some_and(|op| !op.summarizes() && op != Op::Element)
        }
        _ => false,
    }
}

/// Er dette et kall av en listekommando? Et objekt brukeren har gitt samme navn går foran.
///
/// Oppsummeringene (`Sum`, `Maks`, `Snitt`, …) tar en liste eller flere ledd, og betyr det samme
/// uansett hvordan navnet skrives. Unntakene er rekken `Sum(k^2; k, 1, 10)` (se
/// [`commands::series_arguments`]) og de innebygde funksjonene `min`, `max`, `sum` og `product` med
/// navn som ikke er definert (`max(x, 1)` i en funksjon): de er funksjoner, ikke oppsummeringer.
/// Kall med feil form (`Maks(x^2, x, 0, 2)`, `Median()`) tas også, så de kan gi en feilmelding
/// i stedet for å bli stående uregnet.
pub(crate) fn claims(name: &str, args: &[Expr], lookup: &dyn Lookup) -> Option<Op> {
    let row = commands::find(Owner::List, name)?;
    let Command::List(op) = row.op else { return None };
    if lookup.defines(name) {
        return None;
    }
    if !op.summarizes() {
        return row.arity.accepts(args.len()).then_some(op);
    }
    // `Sum(k^2; k, 1, 10)` er rekken, ikke en oppsummering.
    if matches!(op, Op::Sum | Op::Product) && commands::series_arguments(args).is_some() {
        return None;
    }
    if misuse(op, name, args).is_some() {
        return Some(op);
    }
    let open = || args.iter().any(|a| a.free_symbols().iter().any(|s| !lookup.defines(s)));
    if skolecas_expr::is_builtin_function(name)
        && open()
        && !(args.len() == 1 && is_list(&args[0], lookup))
    {
        return None;
    }
    Some(op)
}

/// Feilen når en oppsummering er skrevet på en form den ikke har.
pub(crate) fn misuse(op: Op, name: &str, args: &[Expr]) -> Option<Message> {
    if args.is_empty() {
        return Some(msg!("list.summaryEmpty", name = name));
    }
    if commands::series_with_commas(op, args) {
        let call = Expr::call(name, vec![args[0].clone(), Expr::options(args[1..].to_vec())]);
        return Some(msg!("list.seriesForm", name = name, example = skolecas_expr::to_text(&call)));
    }
    commands::looks_like_function_form(op, args).then(|| msg!("list.summaryForm", name = name))
}

/// Leddene en oppsummering virker på: den ene listen, eller argumentene som ledd. `is_list` sier
/// om det ene argumentet er en liste.
fn operand(args: &[Expr], is_list: impl Fn(&Expr) -> bool) -> Expr {
    match args {
        [one] if is_list(one) => one.clone(),
        _ => Expr::List(args.to_vec()),
    }
}

fn claimed<'a>(state: &State, expr: &'a Expr) -> Option<(Op, &'a [Expr])> {
    let Expr::Call { name, args } = expr else { return None };
    claims(name, args, &StateLookup(state)).map(|op| (op, args.as_slice()))
}

// Leddene.

/// Et ledd slik sortering og oppsummering ser det.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Datum {
    Number(f64),
    Point(f64, f64),
    Other,
}

/// Hvor leddene kommer fra: konstruksjonen, eller uttrykk der alt er satt inn.
pub(crate) trait Source {
    /// Uttrykket listen med dette navnet har.
    fn list(&self, name: &str) -> Result<Expr, Message>;
    fn datum(&self, item: &Expr) -> Datum;
    /// Punktene til et sted (`Punkter(sted)`) som uttrykk; `None` når uttrykket ikke er et sted.
    fn locus_points(&self, _expr: &Expr) -> Option<Result<Vec<Expr>, Message>> {
        None
    }
}

/// Uttrykk der den symbolske motoren har satt inn alle navn.
pub(crate) struct Literal;

fn constant(e: &Expr) -> Option<f64> {
    eval_f64(e, &EmptyEnv).ok()
}

impl Source for Literal {
    fn list(&self, name: &str) -> Result<Expr, Message> {
        Err(msg!("list.notAList", name = name))
    }

    fn datum(&self, item: &Expr) -> Datum {
        match item {
            Expr::Tuple(v) if v.len() == 2 => match (constant(&v[0]), constant(&v[1])) {
                (Some(x), Some(y)) => Datum::Point(x, y),
                _ => Datum::Other,
            },
            // Løsninger `x = …`.
            Expr::Equation { rhs, .. } => constant(rhs).map_or(Datum::Other, Datum::Number),
            other => constant(other).map_or(Datum::Other, Datum::Number),
        }
    }
}

/// Objektene i konstruksjonen.
pub(crate) struct Objects<'a>(pub &'a State);

impl Source for Objects<'_> {
    fn list(&self, name: &str) -> Result<Expr, Message> {
        let object = self.0.by_name(name).map_err(|e| e.message())?;
        match (object.kind, object.effective_expr()) {
            (ObjectKind::List, Some(e)) if object.value.is_defined() => Ok(e.clone()),
            _ => Err(msg!("list.notDefined", name = name)),
        }
    }

    fn datum(&self, item: &Expr) -> Datum {
        match item_value(self.0, item) {
            GeoValue::Number(v) => Datum::Number(v),
            GeoValue::Angle(a) => Datum::Number(a.radians),
            GeoValue::Point(p) => Datum::Point(p.x, p.y),
            _ => Datum::Other,
        }
    }

    fn locus_points(&self, expr: &Expr) -> Option<Result<Vec<Expr>, Message>> {
        crate::paths::point_items(self.0, expr)
    }
}

/// Verdien til ett ledd.
pub(crate) fn item_value(state: &State, item: &Expr) -> GeoValue {
    let env = GeoEnv::new(state);
    let eval = |e: &Expr| eval_f64(&vectors::scalar(state, e), &env).ok();
    let value = match item {
        Expr::Symbol(name) => match state.by_name(name) {
            // Tall, vinkler og linjestykker (lengden) er tall også i en liste.
            Ok(object) if !object.kind.is_numeric() => Some(object.value.clone()),
            Ok(_) => eval(item).map(GeoValue::Number),
            Err(_) => eval(item).map(GeoValue::Number),
        },
        Expr::Tuple(v) if v.len() == 2 => {
            eval(&v[0]).zip(eval(&v[1])).map(|(x, y)| GeoValue::Point(Point2::new(x, y)))
        }
        Expr::Equation { rhs, .. } => eval(rhs).map(GeoValue::Number),
        Expr::List(v) => Some(GeoValue::List(v.iter().map(|i| item_value(state, i)).collect())),
        other => match vectors::value(state, other) {
            Some(value) => Some(value),
            None => eval(other).map(GeoValue::Number),
        },
    };
    value.unwrap_or(GeoValue::Undefined).finite()
}

fn whole(source: &dyn Source, e: &Expr, what: Message) -> Result<i64, Message> {
    match source.datum(e) {
        Datum::Number(v) if (v - v.round()).abs() < 1e-9 && v.abs() < 1e9 => Ok(v.round() as i64),
        _ => Err(msg!("list.wholeNumber", what = what)),
    }
}

fn number(source: &dyn Source, e: &Expr) -> Result<f64, Message> {
    match source.datum(e) {
        Datum::Number(v) if v.is_finite() => Ok(v),
        _ => Err(msg!("list.numbersOnly")),
    }
}

pub(crate) fn numbers(source: &dyn Source, items: &[Expr]) -> Result<Vec<f64>, Message> {
    items.iter().map(|e| number(source, e)).collect()
}

fn too_long() -> Message {
    msg!("list.tooLong")
}

/// Leddene i et listeuttrykk.
pub(crate) fn items(source: &dyn Source, expr: &Expr) -> Result<Vec<Expr>, Message> {
    items_at(source, expr, 0)
}

fn items_at(source: &dyn Source, expr: &Expr, depth: u32) -> Result<Vec<Expr>, Message> {
    if depth >= MAX_DEPTH {
        return Err(too_long());
    }
    let of = |e: &Expr| items_at(source, e, depth + 1);
    let out = match expr {
        Expr::List(v) => v.clone(),
        Expr::Symbol(name) => of(&source.list(name)?)?,
        Expr::Call { name, args } if is_sequence(name, args) => sequence(source, args)?,
        Expr::Call { name, args } => {
            let op = taking(name, args.len())
                .filter(|op| !op.summarizes())
                .ok_or_else(|| msg!("list.givesNoList", name = name))?;
            match op {
                Op::Element => of(&element(source, args, depth)?)?,
                Op::Sort => sorted(source, of(&args[0])?)?,
                Op::Reverse => {
                    let mut v = of(&args[0])?;
                    v.reverse();
                    v
                }
                Op::Unique => unique(source, of(&args[0])?),
                Op::Filter => filter(source, of(&args[0])?, &args[1], args.get(2))?,
                Op::Take => take(source, of(&args[0])?, &args[1..])?,
                Op::Join => {
                    let mut v = Vec::new();
                    for a in args {
                        v.extend(of(a)?);
                        if v.len() > MAX_ITEMS {
                            return Err(too_long());
                        }
                    }
                    v
                }
                Op::Points if args.len() == 1 => match source.locus_points(&args[0]) {
                    Some(points) => points?,
                    // Ikke et sted: en liste med punkter er sin egen liste.
                    None => of(&args[0])?,
                },
                Op::Points => {
                    let (xs, ys) = (of(&args[0])?, of(&args[1])?);
                    if xs.len() != ys.len() {
                        return Err(msg!("list.equalLength"));
                    }
                    xs.into_iter().zip(ys).map(|(x, y)| Expr::Tuple(vec![x, y])).collect()
                }
                _ => return Err(msg!("list.givesNoList", name = name)),
            }
        }
        _ => return Err(msg!("list.required")),
    };
    if out.len() > MAX_ITEMS {
        return Err(too_long());
    }
    Ok(out)
}

fn sequence(source: &dyn Source, args: &[Expr]) -> Result<Vec<Expr>, Message> {
    let args = &skolecas_expr::sequence::finite_arguments(args)?;
    let Expr::Symbol(var) = &args[1] else {
        return Err(msg!("list.sequenceVariable"));
    };
    let limit = |e: &Expr| number(source, e);
    let (from, to) = (limit(&args[2])?, limit(&args[3])?);
    let step = 1.0;
    let count = (((to - from) / step + 1e-9).floor() + 1.0).max(0.0);
    if count > MAX_ITEMS as f64 {
        return Err(too_long());
    }
    (0..count as usize)
        .map(|k| {
            let at = symbolic::number(from + step * k as f64)?;
            Ok(symbolic::rewrite(&args[0], &|e| {
                matches!(e, Expr::Symbol(s) if s == var).then(|| at.clone())
            }))
        })
        .collect()
}

fn element(source: &dyn Source, args: &[Expr], depth: u32) -> Result<Expr, Message> {
    let list = items_at(source, &args[0], depth + 1)?;
    let n = whole(source, &args[1], msg!("list.what.index"))?;
    usize::try_from(n - 1)
        .ok()
        .and_then(|i| list.get(i).cloned())
        .ok_or_else(|| msg!("list.noElement", length = list.len(), number = n))
}

fn sorted(source: &dyn Source, list: Vec<Expr>) -> Result<Vec<Expr>, Message> {
    let data: Vec<Datum> = list.iter().map(|e| source.datum(e)).collect();
    let numbers = data.iter().all(|d| matches!(d, Datum::Number(_)));
    if !numbers && !data.iter().all(|d| matches!(d, Datum::Point(..))) {
        return Err(msg!("list.sortable"));
    }
    let key = |d: &Datum| match *d {
        Datum::Number(v) => (v, 0.0),
        Datum::Point(x, y) => (x, y),
        Datum::Other => (f64::NAN, f64::NAN),
    };
    let mut keyed: Vec<((f64, f64), Expr)> = data.iter().map(key).zip(list).collect();
    keyed.sort_by(|(a, _), (b, _)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    Ok(keyed.into_iter().map(|(_, e)| e).collect())
}

#[expect(clippy::float_cmp, reason = "nøyaktig likhet først, så toleranse")]
fn same(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
}

/// Hvert ledd én gang, i den rekkefølgen de først står.
fn unique(source: &dyn Source, list: Vec<Expr>) -> Vec<Expr> {
    let mut kept: Vec<(Datum, Expr)> = Vec::new();
    for item in list {
        let datum = source.datum(&item);
        let seen = kept.iter().any(|(d, e)| match (*d, datum) {
            (Datum::Number(a), Datum::Number(b)) => same(a, b),
            (Datum::Point(a, b), Datum::Point(c, d)) => same(a, c) && same(b, d),
            _ => *e == item,
        });
        if !seen {
            kept.push((datum, item));
        }
    }
    kept.into_iter().map(|(_, e)| e).collect()
}

/// Variabelen vilkåret i `Filtrer` snakker om: den oppgitte, ellers `x`, ellers det ene navnet
/// som ikke er et objekt.
fn filter_variable(
    condition: &Expr,
    given: Option<&Expr>,
    defined: &dyn Fn(&str) -> bool,
) -> Result<String, Message> {
    match given {
        Some(Expr::Symbol(s)) => return Ok(s.clone()),
        Some(_) => {
            return Err(msg!("list.filterVariable"));
        }
        None => {}
    }
    let free = condition.free_symbols();
    if free.contains("x") || free.contains("y") {
        return Ok("x".to_owned());
    }
    let open: Vec<&String> = free.iter().filter(|s| !defined(s)).collect();
    match open.as_slice() {
        [one] => Ok((*one).clone()),
        _ => Err(msg!("list.filterForm")),
    }
}

/// Vilkåret med leddet satt inn. For punkter gir `x`, `y`, `x(P)` og `y(P)` koordinatene.
fn applied(condition: &Expr, var: &str, item: &Expr, datum: Datum) -> Result<Expr, Message> {
    let point = match datum {
        Datum::Point(x, y) => Some((symbolic::number(x)?, symbolic::number(y)?)),
        _ => None,
    };
    let value = match datum {
        Datum::Number(v) => Some(symbolic::number(v)?),
        _ => None,
    };
    let test = symbolic::rewrite(condition, &|e| match (e, &point) {
        (Expr::Call { name, args }, Some((x, y))) if matches!(args.as_slice(), [Expr::Symbol(s)] if s == var) => {
            match name.as_str() {
                "x" => Some(x.clone()),
                "y" => Some(y.clone()),
                _ => None,
            }
        }
        // `y(P)` leses som et produkt når `P` bare er variabelen i vilkåret.
        (Expr::Binary { op: BinaryOp::Mul, lhs, rhs }, Some((x, y))) if matches!(&**rhs, Expr::Symbol(s) if s == var && var != "x" && var != "y") => {
            match &**lhs {
                Expr::Symbol(s) if s == "x" => Some(x.clone()),
                Expr::Symbol(s) if s == "y" => Some(y.clone()),
                _ => None,
            }
        }
        (Expr::Symbol(s), Some((x, _))) if s == "x" => Some(x.clone()),
        (Expr::Symbol(s), Some((_, y))) if s == "y" => Some(y.clone()),
        (Expr::Symbol(s), None) if s == var => Some(value.clone().unwrap_or_else(|| item.clone())),
        _ => None,
    });
    // En likhet regnes bare ut som vilkår i `If`.
    Ok(match test {
        e @ Expr::Equation { .. } => Expr::call("If", vec![e, Expr::int(1), Expr::int(0)]),
        e => e,
    })
}

fn filter(
    source: &dyn Source,
    list: Vec<Expr>,
    condition: &Expr,
    given: Option<&Expr>,
) -> Result<Vec<Expr>, Message> {
    let var = filter_variable(condition, given, &|name| {
        !matches!(source.datum(&Expr::symbol(name)), Datum::Other)
    })?;
    let mut out = Vec::new();
    for item in list {
        let test = applied(condition, &var, &item, source.datum(&item))?;
        if matches!(source.datum(&test), Datum::Number(v) if v != 0.0 && !v.is_nan()) {
            out.push(item);
        }
    }
    Ok(out)
}

/// `Del(l, n)` er de `n` første leddene, `Del(l, a, b)` leddene fra nummer `a` til og med `b`.
fn take(source: &dyn Source, list: Vec<Expr>, args: &[Expr]) -> Result<Vec<Expr>, Message> {
    let bound = |e: &Expr| whole(source, e, msg!("list.what.index"));
    let (from, to) = match args {
        [n] => (1, bound(n)?),
        [a, b] => (bound(a)?, bound(b)?),
        _ => return Err(msg!("list.takeForm")),
    };
    if from < 1 || to < 0 {
        return Err(msg!("list.countFromOne"));
    }
    let skip = (from - 1) as usize;
    let count = (to - from + 1).max(0) as usize;
    Ok(list.into_iter().skip(skip).take(count).collect())
}

/// Oppsummeringen av en liste som flyttall; `NaN` når den ikke har noen verdi.
fn summary(source: &dyn Source, op: Op, list: &[Expr]) -> Result<f64, Message> {
    if op == Op::Count {
        return Ok(list.len() as f64);
    }
    let v = numbers(source, list)?;
    Ok(num::summarize(op, &v).unwrap_or(f64::NAN))
}

/// Oppsummeringen som eksakt uttrykk over leddene.
fn exact_summary(source: &dyn Source, op: Op, list: &[Expr]) -> Result<Expr, Message> {
    // Bare rekkefølgen avhenger av tallverdiene; en sum av bokstaver er fortsatt en sum.
    let values = match numbers(source, list) {
        Ok(v) => v,
        Err(_) if !matches!(op, Op::Min | Op::Max | Op::Median | Op::Quartile1 | Op::Quartile3) => {
            vec![f64::NAN; list.len()]
        }
        Err(e) => return Err(e),
    };
    cas::reduce(op, list, &values).map_err(|e| e.message())
}

/// Listekommandoen utført av den symbolske motoren, der alle navn i argumentene er satt inn.
pub(crate) fn apply(op: Op, name: &str, args: &[Expr]) -> Result<Expr, Message> {
    if op.summarizes() {
        if let Some(error) = misuse(op, name, args) {
            return Err(error);
        }
        let list = items(&Literal, &operand(args, looks_like_list))?;
        return match exact_summary(&Literal, op, &list) {
            // `max(x, 1)` med en ukjent x er funksjonen, som den symbolske motoren har regler for.
            Err(_)
                if matches!(op, Op::Min | Op::Max)
                    && list.iter().any(|e| !e.free_symbols().is_empty()) =>
            {
                Ok(Expr::call(if op == Op::Min { "min" } else { "max" }, list))
            }
            other => other,
        };
    }
    if op == Op::Element {
        return element(&Literal, args, 0);
    }
    Ok(Expr::List(items(&Literal, &Expr::call(name, args.to_vec()))?))
}

/// Variabelen i `Filtrer`, for den symbolske motoren som må vite hva som ikke skal settes inn.
pub(crate) fn bound_in_filter(args: &[Expr], lookup: &dyn Lookup) -> BTreeSet<String> {
    let mut out = BTreeSet::from(["x".to_owned(), "y".to_owned()]);
    if let Some(condition) = args.get(1)
        && let Ok(var) =
            filter_variable(condition, args.get(2), &|name| lookup.binding(name).is_some())
    {
        out.insert(var);
    }
    out
}

// Typesjekk og utregning i konstruksjonen.

fn invalid(message: Message) -> GeoError {
    GeoError::InvalidExpression(message)
}

/// Sjekk leddene i en liste skrevet rett ut.
fn check_item(
    state: &State,
    item: &Expr,
    bound: &[String],
    parents: &mut BTreeSet<crate::ObjectId>,
) -> Result<(), GeoError> {
    match item {
        Expr::Tuple(pair) if pair.len() == 2 => {
            for coordinate in pair {
                expression::walk(state, coordinate, bound, parents)?;
            }
        }
        Expr::Symbol(name) if !bound.contains(name) && state.by_name(name).is_ok() => {
            let object = state.by_name(name)?;
            if object.kind.is_space() || object.kind == ObjectKind::Text {
                return Err(GeoError::WrongType { name: name.clone(), found: object.kind });
            }
            parents.insert(object.id);
        }
        Expr::List(v) => {
            for item in v {
                check_item(state, item, bound, parents)?;
            }
        }
        other => match vectors::check(state, other).filter(|_| bound.is_empty()) {
            Some(checked) => parents.extend(checked?.parents),
            None => expression::walk(state, other, bound, parents)?,
        },
    }
    Ok(())
}

/// Sjekk et argument som skal være en liste.
pub(crate) fn check_list(
    state: &State,
    expr: &Expr,
    parents: &mut BTreeSet<crate::ObjectId>,
) -> Result<(), GeoError> {
    match expr {
        Expr::List(_) => check_item(state, expr, &[], parents),
        Expr::Symbol(name) => {
            let object = state.by_name(name)?;
            if object.kind != ObjectKind::List {
                return Err(GeoError::WrongType { name: name.clone(), found: object.kind });
            }
            parents.insert(object.id);
            Ok(())
        }
        Expr::Call { name, args } if is_sequence(name, args) => {
            let args = &skolecas_expr::sequence::finite_arguments(args).map_err(invalid)?;
            let Expr::Symbol(var) = &args[1] else {
                return Err(invalid(msg!("geo.sequenceVariable")));
            };
            check_item(state, &args[0], std::slice::from_ref(var), parents)?;
            for a in &args[2..] {
                expression::walk(state, a, &[], parents)?;
            }
            Ok(())
        }
        other => match claimed(state, other) {
            Some((op, args)) if !op.summarizes() => check_call(state, op, args, parents),
            _ => Err(invalid(msg!("geo.listRequired"))),
        },
    }
}

fn check_call(
    state: &State,
    op: Op,
    args: &[Expr],
    parents: &mut BTreeSet<crate::ObjectId>,
) -> Result<(), GeoError> {
    match op {
        // `Punkter(sted)`.
        Op::Points if args.len() == 1 && crate::paths::is_locus(state, &args[0]) => {
            crate::paths::check_locus(state, &args[0], parents)?;
        }
        Op::Join | Op::Points => {
            for a in args {
                check_list(state, a, parents)?;
            }
        }
        Op::Filter => {
            check_list(state, &args[0], parents)?;
            let var = filter_variable(&args[1], args.get(2), &|n| state.by_name(n).is_ok())
                .map_err(GeoError::Symbolic)?;
            // Vilkåret prøves med et tall der leddet skal stå.
            let probe = applied(&args[1], &var, &Expr::int(1), Datum::Point(1.0, 1.0))
                .map_err(GeoError::Symbolic)?;
            let probe = symbolic::rewrite(&probe, &|e| {
                matches!(e, Expr::Symbol(s) if *s == var).then(|| Expr::int(1))
            });
            expression::walk(state, &probe, &[], parents)?;
        }
        _ => {
            check_list(state, &args[0], parents)?;
            for a in &args[1..] {
                expression::walk(state, a, &[], parents)?;
            }
        }
    }
    Ok(())
}

/// Typen leddene i en liste har; `at` velger ett bestemt ledd.
pub(crate) fn item_kind(state: &State, expr: &Expr, at: Option<usize>, depth: u32) -> ObjectKind {
    let common = |kinds: Vec<ObjectKind>| match kinds.split_first() {
        Some((first, rest)) if rest.iter().all(|k| k == first) => *first,
        _ => ObjectKind::Number,
    };
    let of_item = |item: &Expr| match item {
        Expr::Tuple(_) => ObjectKind::Point,
        Expr::List(_) => ObjectKind::List,
        Expr::Symbol(s) => state.by_name(s).map_or(ObjectKind::Number, |o| {
            if o.kind.is_numeric() { ObjectKind::Number } else { o.kind }
        }),
        other => {
            vectors::check(state, other).and_then(Result::ok).map_or(ObjectKind::Number, |c| c.kind)
        }
    };
    if depth >= MAX_DEPTH {
        return ObjectKind::Number;
    }
    match expr {
        Expr::List(v) => match at.and_then(|i| v.get(i)) {
            Some(item) => of_item(item),
            None => common(v.iter().map(of_item).collect()),
        },
        Expr::Symbol(s) => state
            .by_name(s)
            .ok()
            .and_then(|o| o.definition.expr().cloned().zip(o.effective_expr().cloned()))
            .map_or(ObjectKind::Number, |(written, effective)| {
                // Et svar fra den symbolske motoren er listen leddene står i.
                let source = match written {
                    Expr::List(_) | Expr::Call { .. } if !matches!(effective, Expr::List(_)) => {
                        written
                    }
                    _ => effective,
                };
                item_kind(state, &source, at, depth + 1)
            }),
        Expr::Call { name, args } if is_sequence(name, args) => of_item(&args[0]),
        Expr::Call { name, args } => match named(name) {
            Some(Op::Points) => ObjectKind::Point,
            Some(Op::Join) => {
                common(args.iter().map(|a| item_kind(state, a, None, depth + 1)).collect())
            }
            Some(_) => {
                args.first().map_or(ObjectKind::Number, |a| item_kind(state, a, None, depth + 1))
            }
            None => ObjectKind::Number,
        },
        _ => ObjectKind::Number,
    }
}

/// Er alle leddene i listen tall (eller vinkler og lengder), ikke punkter eller lister?
fn all_numbers(state: &State, list: &Expr) -> bool {
    match list {
        Expr::List(v) => {
            (0..v.len()).all(|i| item_kind(state, list, Some(i), 0) == ObjectKind::Number)
        }
        other => item_kind(state, other, None, 0) == ObjectKind::Number,
    }
}

/// Typen kallet av en listekommando får.
pub(crate) fn static_kind(state: &State, expr: &Expr) -> Option<ObjectKind> {
    let (op, args) = claimed(state, expr)?;
    Some(match op {
        Op::Element => {
            let at = args
                .get(1)
                .and_then(constant)
                .filter(|n| *n >= 1.0 && n.fract() == 0.0)
                .map(|n| n as usize - 1);
            item_kind(state, &args[0], at, 0)
        }
        op if op.summarizes() => ObjectKind::Number,
        _ => ObjectKind::List,
    })
}

/// Typesjekk en liste skrevet rett ut, eller en listekommando som ikke oppsummerer.
pub(crate) fn check(state: &State, expr: &Expr) -> Option<Result<Checked, GeoError>> {
    let mut parents = BTreeSet::new();
    let kind = match expr {
        Expr::List(_) => check_list(state, expr, &mut parents).map(|()| ObjectKind::List),
        _ => {
            let (op, args) = claimed(state, expr).filter(|(op, _)| !op.summarizes())?;
            check_call(state, op, args, &mut parents)
                .map(|()| static_kind(state, expr).unwrap_or(ObjectKind::List))
        }
    };
    Some(kind.map(|kind| Checked { kind, parents: parents.into_iter().collect() }))
}

/// Verdien til en liste eller en listekommando som ikke oppsummerer.
pub(crate) fn value(state: &State, expr: &Expr) -> Option<GeoValue> {
    let source = Objects(state);
    let all = |list: Vec<Expr>| GeoValue::List(list.iter().map(|i| item_value(state, i)).collect());
    match expr {
        Expr::List(_) => Some(items(&source, expr).map_or(GeoValue::Undefined, all)),
        _ => {
            let (op, args) = claimed(state, expr).filter(|(op, _)| !op.summarizes())?;
            Some(if op == Op::Element {
                element(&source, args, 0)
                    .map_or(GeoValue::Undefined, |item| item_value(state, &item))
            } else {
                items(&source, expr).map_or(GeoValue::Undefined, all)
            })
        }
    }
}

/// Et kall i et tallutttrykk: en oppsummering, eller et ledd som er et tall.
pub(crate) fn number_call(state: &State, name: &str, args: &[Expr]) -> Option<f64> {
    let op = claims(name, args, &StateLookup(state))?;
    let source = Objects(state);
    if op == Op::Element {
        let item = element(&source, args, 0).ok();
        return Some(item.and_then(|i| item_value(state, &i).as_number()).unwrap_or(f64::NAN));
    }
    if !op.summarizes() {
        return None;
    }
    let lookup = StateLookup(state);
    let list = items(&source, &operand(args, |a| is_list(a, &lookup)));
    Some(list.and_then(|l| summary(&source, op, &l)).unwrap_or(f64::NAN))
}

/// Typesjekken av et slikt kall; `false` når kallet ikke hører til her.
pub(crate) fn check_number_call(
    state: &State,
    name: &str,
    args: &[Expr],
    parents: &mut BTreeSet<crate::ObjectId>,
) -> Result<bool, GeoError> {
    let Some(op) = claims(name, args, &StateLookup(state)) else { return Ok(false) };
    if op.summarizes() {
        if let Some(error) = misuse(op, name, args) {
            return Err(GeoError::InvalidExpression(error));
        }
        let lookup = StateLookup(state);
        let list = operand(args, |a| is_list(a, &lookup));
        check_list(state, &list, parents)?;
        if op != Op::Count && !all_numbers(state, &list) {
            return Err(GeoError::InvalidExpression(msg!("list.numbersOnly")));
        }
    } else {
        let call = Expr::call(name, args.to_vec());
        if op != Op::Element || !static_kind(state, &call).is_some_and(ObjectKind::is_numeric) {
            return Err(GeoError::InvalidExpression(msg!("geo.notNumberHere", name = name)));
        }
        check_call(state, op, args, parents)?;
    }
    Ok(true)
}

/// Bruker uttrykket den frie variabelen `x`? Vilkåret i `Filtrer` teller ikke.
pub(crate) fn uses_x(expr: &Expr) -> bool {
    match expr {
        Expr::Symbol(s) => s == "x",
        Expr::Call { name, args } if matches!(named(name), Some(Op::Filter)) => {
            args.first().is_some_and(uses_x)
        }
        Expr::Assign { .. } => expr.free_symbols().contains("x"),
        other => other.children().into_iter().any(uses_x),
    }
}

/// Navn i uttrykket som aldri skal bli glidere: variabelen i `Filtrer` og navn som står der en
/// liste skal stå.
pub(crate) fn never_sliders(expr: &Expr, out: &mut BTreeSet<String>) {
    if let Expr::Call { name, args } = expr
        && let Some(op) = taking(name, args.len())
    {
        let lists = match op {
            Op::Join | Op::Points => args.len(),
            op if op.summarizes() => 0,
            _ => 1,
        };
        out.extend(args.iter().take(lists).filter_map(|a| match a {
            Expr::Symbol(s) => Some(s.clone()),
            _ => None,
        }));
        if op == Op::Filter
            && let Some(Expr::Symbol(var)) = args.get(2)
        {
            out.insert(var.clone());
        }
    }
    for child in expr.children() {
        never_sliders(child, out);
    }
}
