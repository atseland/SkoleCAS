//! Listekommandoene: `Element`, `Sorter`, `Snu`, `Unik`, `Filtrer`, `Del`, `Kombiner`, `Punkter`
//! og oppsummeringene `Lengde`, `Sum`, `Produkt`, `Min`, `Maks`, `Snitt`, `Median`,
//! `Standardavvik` og `Varians`.
//!
//! En listekommando virker på **leddene som uttrykk**: `Snu({A, B})` gir leddene `B, A`. Dermed
//! følger lister av punkter og andre objekter med når objektene flyttes, og den symbolske motoren
//! kan bruke de samme reglene eksakt. En liste kan holde tall, punkter og andre objekter i planet;
//! sortering, oppsummering og regresjon krever tall eller punkter.

use std::collections::BTreeSet;

use skolecas_cas as cas;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Element,
    Sort,
    Reverse,
    Unique,
    Filter,
    Take,
    Join,
    Points,
    // Oppsummeringer: ett tall (eller ett ledd) av en hel liste.
    Count,
    Sum,
    Product,
    Min,
    Max,
    Mean,
    Median,
    Deviation,
    DeviationP,
    Variance,
    VarianceP,
}

const NAMES: &[(&str, Op)] = &[
    ("Element", Op::Element),
    ("Sorter", Op::Sort),
    ("Sort", Op::Sort),
    ("Snu", Op::Reverse),
    ("Reverse", Op::Reverse),
    ("Unik", Op::Unique),
    ("Unique", Op::Unique),
    ("Filtrer", Op::Filter),
    ("Filter", Op::Filter),
    ("Del", Op::Take),
    ("Take", Op::Take),
    ("Kombiner", Op::Join),
    ("Join", Op::Join),
    ("Punkter", Op::Points),
    ("Points", Op::Points),
    ("Lengde", Op::Count),
    ("Length", Op::Count),
    ("Sum", Op::Sum),
    ("sum", Op::Sum),
    ("Summer", Op::Sum),
    ("Produkt", Op::Product),
    ("Product", Op::Product),
    ("product", Op::Product),
    ("Min", Op::Min),
    ("min", Op::Min),
    ("Maks", Op::Max),
    ("Max", Op::Max),
    ("max", Op::Max),
    ("Snitt", Op::Mean),
    ("Mean", Op::Mean),
    ("Gjennomsnitt", Op::Mean),
    ("Average", Op::Mean),
    ("Median", Op::Median),
    ("Standardavvik", Op::Deviation),
    ("Stdev", Op::Deviation),
    ("Stdav", Op::Deviation),
    ("StandardavvikP", Op::DeviationP),
    ("Stdevp", Op::DeviationP),
    ("Stdavp", Op::DeviationP),
    ("Varians", Op::Variance),
    ("Variance", Op::Variance),
    ("VariansP", Op::VarianceP),
    ("Variancep", Op::VarianceP),
];

pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    NAMES.iter().map(|(n, _)| *n)
}

impl Op {
    pub fn summarizes(self) -> bool {
        !matches!(
            self,
            Op::Element
                | Op::Sort
                | Op::Reverse
                | Op::Unique
                | Op::Filter
                | Op::Take
                | Op::Join
                | Op::Points
        )
    }

    fn accepts(self, count: usize) -> bool {
        match self {
            Op::Element | Op::Points => count == 2,
            Op::Filter | Op::Take => (2..=3).contains(&count),
            Op::Join => count >= 2,
            _ => count == 1,
        }
    }
}

fn named(name: &str) -> Option<Op> {
    NAMES.iter().find(|(n, _)| *n == name).map(|(_, op)| *op)
}

/// Følgen `Følge(uttrykk, k, a, b[, steg])`.
fn is_sequence(name: &str, args: &[Expr]) -> bool {
    matches!(name, "Følge" | "Sequence") && (4..=5).contains(&args.len())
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
                || named(name).is_some_and(|op| {
                    op.accepts(args.len()) && !op.summarizes() && op != Op::Element
                })
        }
        _ => false,
    }
}

/// Er dette et kall av en listekommando? Et objekt brukeren har gitt samme navn går foran, og
/// navn som også betyr noe annet (`Lengde`, `Sum`, `max`) er listekommandoer bare på en liste.
pub(crate) fn claims(name: &str, args: &[Expr], lookup: &dyn Lookup) -> Option<Op> {
    let op = named(name).filter(|op| op.accepts(args.len()))?;
    if lookup.defines(name) || (op.summarizes() && !is_list(&args[0], lookup)) {
        return None;
    }
    Some(op)
}

fn claimed<'a>(state: &State, expr: &'a Expr) -> Option<(Op, &'a [Expr])> {
    let Expr::Call { name, args } = expr else { return None };
    claims(name, args, &StateLookup(state)).map(|op| (op, args.as_slice()))
}

// ---- Leddene ----------------------------------------------------------------------------------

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
    fn list(&self, name: &str) -> Result<Expr, String>;
    fn datum(&self, item: &Expr) -> Datum;
}

/// Uttrykk der den symbolske motoren har satt inn alle navn.
pub(crate) struct Literal;

fn constant(e: &Expr) -> Option<f64> {
    eval_f64(e, &EmptyEnv).ok()
}

impl Source for Literal {
    fn list(&self, name: &str) -> Result<Expr, String> {
        Err(format!("«{name}» er ikke en liste."))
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
    fn list(&self, name: &str) -> Result<Expr, String> {
        let object = self.0.by_name(name).map_err(|e| e.to_string())?;
        match (object.kind, object.effective_expr()) {
            (ObjectKind::List, Some(e)) if object.value.is_defined() => Ok(e.clone()),
            _ => Err(format!("«{name}» er ikke en definert liste.")),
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

fn whole(source: &dyn Source, e: &Expr, what: &str) -> Result<i64, String> {
    match source.datum(e) {
        Datum::Number(v) if (v - v.round()).abs() < 1e-9 && v.abs() < 1e9 => Ok(v.round() as i64),
        _ => Err(format!("{what} må være et helt tall.")),
    }
}

fn number(source: &dyn Source, e: &Expr) -> Result<f64, String> {
    match source.datum(e) {
        Datum::Number(v) if v.is_finite() => Ok(v),
        _ => Err("Listen må bare inneholde tall.".to_owned()),
    }
}

pub(crate) fn numbers(source: &dyn Source, items: &[Expr]) -> Result<Vec<f64>, String> {
    items.iter().map(|e| number(source, e)).collect()
}

fn too_long() -> String {
    "Listen blir for lang.".to_owned()
}

/// Leddene i et listeuttrykk.
pub(crate) fn items(source: &dyn Source, expr: &Expr) -> Result<Vec<Expr>, String> {
    items_at(source, expr, 0)
}

fn items_at(source: &dyn Source, expr: &Expr, depth: u32) -> Result<Vec<Expr>, String> {
    if depth >= MAX_DEPTH {
        return Err(too_long());
    }
    let of = |e: &Expr| items_at(source, e, depth + 1);
    let out = match expr {
        Expr::List(v) => v.clone(),
        Expr::Symbol(name) => of(&source.list(name)?)?,
        Expr::Call { name, args } if is_sequence(name, args) => sequence(source, args)?,
        Expr::Call { name, args } => {
            let op = named(name)
                .filter(|op| op.accepts(args.len()) && !op.summarizes())
                .ok_or_else(|| format!("«{name}» gir ikke en liste."))?;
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
                Op::Points => {
                    let (xs, ys) = (of(&args[0])?, of(&args[1])?);
                    if xs.len() != ys.len() {
                        return Err("De to listene må være like lange.".to_owned());
                    }
                    xs.into_iter().zip(ys).map(|(x, y)| Expr::Tuple(vec![x, y])).collect()
                }
                _ => return Err(format!("«{name}» gir ikke en liste.")),
            }
        }
        _ => return Err("Her må det stå en liste.".to_owned()),
    };
    if out.len() > MAX_ITEMS {
        return Err(too_long());
    }
    Ok(out)
}

fn sequence(source: &dyn Source, args: &[Expr]) -> Result<Vec<Expr>, String> {
    let Expr::Symbol(var) = &args[1] else {
        return Err("Det andre argumentet til «Følge» må være en variabel.".to_owned());
    };
    let limit = |e: &Expr| number(source, e);
    let (from, to) = (limit(&args[2])?, limit(&args[3])?);
    let step = args.get(4).map(limit).transpose()?.unwrap_or(1.0);
    if step == 0.0 {
        return Err("Steget kan ikke være null.".to_owned());
    }
    let count = (((to - from) / step + 1e-9).floor() + 1.0).max(0.0);
    if count > MAX_ITEMS as f64 {
        return Err(too_long());
    }
    (0..count as usize)
        .map(|k| {
            let at = symbolic::number(from + step * k as f64)?;
            Ok(replace(&args[0], &|e| matches!(e, Expr::Symbol(s) if s == var).then(|| at.clone())))
        })
        .collect()
}

/// Kopi av uttrykket der `f` får bytte ut noder.
fn replace(expr: &Expr, f: &dyn Fn(&Expr) -> Option<Expr>) -> Expr {
    if let Some(new) = f(expr) {
        return new;
    }
    match symbolic::map_children(expr, &mut |e| Ok::<_, std::convert::Infallible>(replace(e, f))) {
        Ok(out) => out,
        Err(never) => match never {},
    }
}

fn element(source: &dyn Source, args: &[Expr], depth: u32) -> Result<Expr, String> {
    let list = items_at(source, &args[0], depth + 1)?;
    let n = whole(source, &args[1], "Nummeret i listen")?;
    usize::try_from(n - 1).ok().and_then(|i| list.get(i).cloned()).ok_or_else(|| {
        format!("Listen har {} ledd, så det finnes ikke noe nummer {n}.", list.len())
    })
}

fn sorted(source: &dyn Source, list: Vec<Expr>) -> Result<Vec<Expr>, String> {
    let data: Vec<Datum> = list.iter().map(|e| source.datum(e)).collect();
    let numbers = data.iter().all(|d| matches!(d, Datum::Number(_)));
    if !numbers && !data.iter().all(|d| matches!(d, Datum::Point(..))) {
        return Err("Bare en liste med tall eller en med punkter kan sorteres.".to_owned());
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
) -> Result<String, String> {
    match given {
        Some(Expr::Symbol(s)) => return Ok(s.clone()),
        Some(_) => {
            return Err("Det tredje argumentet til «Filtrer» må være en variabel.".to_owned());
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
        _ => Err("Skriv vilkåret med x, eller oppgi variabelen: Filtrer(l, k > 2, k).".to_owned()),
    }
}

/// Vilkåret med leddet satt inn. For punkter gir `x`, `y`, `x(P)` og `y(P)` koordinatene.
fn applied(condition: &Expr, var: &str, item: &Expr, datum: Datum) -> Result<Expr, String> {
    let point = match datum {
        Datum::Point(x, y) => Some((symbolic::number(x)?, symbolic::number(y)?)),
        _ => None,
    };
    let value = match datum {
        Datum::Number(v) => Some(symbolic::number(v)?),
        _ => None,
    };
    Ok(replace(condition, &|e| match (e, &point) {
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
    }))
}

fn filter(
    source: &dyn Source,
    list: Vec<Expr>,
    condition: &Expr,
    given: Option<&Expr>,
) -> Result<Vec<Expr>, String> {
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
fn take(source: &dyn Source, list: Vec<Expr>, args: &[Expr]) -> Result<Vec<Expr>, String> {
    let bound = |e: &Expr| whole(source, e, "Nummeret i listen");
    let (from, to) = match args {
        [n] => (1, bound(n)?),
        [a, b] => (bound(a)?, bound(b)?),
        _ => return Err("Skriv Del(liste, antall) eller Del(liste, fra, til).".to_owned()),
    };
    if from < 1 || to < 0 {
        return Err("Leddene nummereres fra 1.".to_owned());
    }
    let skip = (from - 1) as usize;
    let count = (to - from + 1).max(0) as usize;
    Ok(list.into_iter().skip(skip).take(count).collect())
}

/// Oppsummeringen av en liste som flyttall; `NaN` når den ikke har noen verdi.
fn summary(source: &dyn Source, op: Op, list: &[Expr]) -> Result<f64, String> {
    if op == Op::Count {
        return Ok(list.len() as f64);
    }
    let v = numbers(source, list)?;
    let value = match op {
        Op::Sum => Some(num::sum(&v)),
        Op::Product => Some(v.iter().product()),
        Op::Min => v.iter().copied().reduce(f64::min),
        Op::Max => v.iter().copied().reduce(f64::max),
        Op::Mean => num::mean(&v),
        Op::Median => num::median(&v),
        Op::Deviation => num::stddev_sample(&v),
        Op::DeviationP => num::stddev_population(&v),
        Op::Variance => num::variance_sample(&v),
        Op::VarianceP => num::variance_population(&v),
        _ => None,
    };
    Ok(value.unwrap_or(f64::NAN))
}

/// Oppsummeringen som eksakt uttrykk over leddene.
fn exact_summary(source: &dyn Source, op: Op, list: &[Expr]) -> Result<Expr, String> {
    if op == Op::Count {
        return Ok(Expr::int(list.len() as i64));
    }
    let values = numbers(source, list)?;
    let n = list.len();
    let needed = match op {
        Op::Sum | Op::Product => 0,
        Op::Deviation | Op::Variance => 2,
        _ => 1,
    };
    if n < needed {
        return Err("Listen har for få tall til dette.".to_owned());
    }
    let add = |v: Vec<Expr>| symbolic::balanced(BinaryOp::Add, v).unwrap_or_else(|| Expr::int(0));
    let over = |e: Expr, d: usize| Expr::binary(BinaryOp::Div, e, Expr::int(d as i64));
    let mean = || over(add(list.to_vec()), n);
    // Leddene i stigende rekkefølge.
    let order = || {
        let mut v: Vec<(f64, &Expr)> = values.iter().copied().zip(list).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|(_, e)| e.clone()).collect::<Vec<_>>()
    };
    let variance = |divisor: usize| -> Result<Expr, String> {
        let middle = cas::simplify(&mean()).map_err(|e| e.to_string())?;
        let squares = list
            .iter()
            .map(|x| {
                let d = Expr::binary(BinaryOp::Sub, x.clone(), middle.clone());
                Expr::binary(BinaryOp::Pow, d, Expr::int(2))
            })
            .collect();
        Ok(over(add(squares), divisor))
    };
    let root = |e: Expr| Expr::call("sqrt", vec![e]);
    Ok(match op {
        Op::Sum => add(list.to_vec()),
        Op::Product => symbolic::balanced(BinaryOp::Mul, list.to_vec()).unwrap_or(Expr::int(1)),
        Op::Min => order().swap_remove(0),
        Op::Max => order().swap_remove(n - 1),
        Op::Mean => mean(),
        Op::Median => {
            let v = order();
            if n % 2 == 1 {
                v[n / 2].clone()
            } else {
                over(add(vec![v[n / 2 - 1].clone(), v[n / 2].clone()]), 2)
            }
        }
        Op::Variance => variance(n - 1)?,
        Op::VarianceP => variance(n)?,
        Op::Deviation => root(variance(n - 1)?),
        Op::DeviationP => root(variance(n)?),
        _ => return Err("Dette er ikke en oppsummering.".to_owned()),
    })
}

/// Listekommandoen utført av den symbolske motoren, der alle navn i argumentene er satt inn.
pub(crate) fn apply(op: Op, name: &str, args: &[Expr]) -> Result<Expr, String> {
    if op.summarizes() {
        let list = items(&Literal, &args[0])?;
        let exact = exact_summary(&Literal, op, &list)?;
        return cas::simplify(&exact).map_err(|e| e.to_string());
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

// ---- Typesjekk og utregning i konstruksjonen --------------------------------------------------

fn invalid(message: &str) -> GeoError {
    GeoError::InvalidExpression(message.to_owned())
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
            let Expr::Symbol(var) = &args[1] else {
                return Err(invalid("det andre argumentet til «Følge» må være en variabel"));
            };
            check_item(state, &args[0], std::slice::from_ref(var), parents)?;
            for a in &args[2..] {
                expression::walk(state, a, &[], parents)?;
            }
            Ok(())
        }
        other => match claimed(state, other) {
            Some((op, args)) if !op.summarizes() => check_call(state, op, args, parents),
            _ => Err(invalid("her må det stå en liste")),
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
        Op::Join | Op::Points => {
            for a in args {
                check_list(state, a, parents)?;
            }
        }
        Op::Filter => {
            check_list(state, &args[0], parents)?;
            let var = filter_variable(&args[1], args.get(2), &|n| state.by_name(n).is_ok())
                .map_err(GeoError::InvalidExpression)?;
            // Vilkåret prøves med et tall der leddet skal stå.
            let probe = applied(&args[1], &var, &Expr::int(1), Datum::Point(1.0, 1.0))
                .map_err(GeoError::InvalidExpression)?;
            let probe = replace(&probe, &|e| {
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
fn item_kind(state: &State, expr: &Expr, at: Option<usize>, depth: u32) -> ObjectKind {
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
    Some(items(&source, &args[0]).and_then(|l| summary(&source, op, &l)).unwrap_or(f64::NAN))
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
        check_list(state, &args[0], parents)?;
    } else {
        let call = Expr::call(name, args.to_vec());
        if op != Op::Element || !static_kind(state, &call).is_some_and(ObjectKind::is_numeric) {
            return Err(GeoError::InvalidExpression(format!("«{name}» gir ikke et tall her")));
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
        && let Some(op) = named(name).filter(|op| op.accepts(args.len()))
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
