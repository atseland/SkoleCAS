//! Rekursive følger slik de skrives. Formen er den eneste kilden til hva som er en følge:
//!
//! - `a(n) := Følge(formel, a(1) = 2, a(2) = 4; n >= 3)` er `Expr::Assign` med funksjonshodet
//!   `a(n)` og en liste som verdi. Det første elementet er formelen, resten er startverdier og
//!   eventuelt `n >= k`. Parseren lager den formen fra `Følge`, og utskriften skriver `Følge`
//!   igjen. Uten startverdier er `a(n) := Følge(formel; n >= 1)` en vanlig funksjon med
//!   definisjonsmengde. Følgen skal aldri gjettes fra formen alene.
//! - `a(1) := 2` er en `Expr::Equation` med `a(1)` til venstre (se [`start_value`]); at den er en
//!   definisjon og ikke en likning, avgjør `:=` i teksten.
//!
//! Utregningen av leddene ligger i `skolecas-geo`.

use crate::commands::{self, Op, Owner, SeriesOp};
use crate::{Expr, Message, Number, Piece, RelOp, UnaryOp, domain, msg};

/// Delene av en følgedefinisjon skrevet på én rad.
#[derive(Debug, Clone, Copy)]
pub struct SequenceParts<'a> {
    pub name: &'a str,
    /// Indeksvariabelen, `n` i `a(n)`.
    pub param: &'a str,
    pub formula: &'a Expr,
    pub starts: &'a [Expr],
}

/// Heltallet et uttrykk skriver rett ut, `3` eller `-3`.
pub fn int_literal(expr: &Expr) -> Option<i64> {
    match expr {
        Expr::Number(Number::Integer(text)) => text.parse().ok(),
        Expr::Unary { op: UnaryOp::Neg, expr } => int_literal(expr)?.checked_neg(),
        _ => None,
    }
}

/// `a(3) = 5`: navnet, indeksen og verdien.
pub fn start_value(expr: &Expr) -> Option<(&str, i64, &Expr)> {
    let Expr::Equation { lhs, rhs } = expr else { return None };
    let Expr::Call { name, args } = &**lhs else { return None };
    let [index] = args.as_slice() else { return None };
    Some((name, int_literal(index)?, rhs))
}

/// `n >= 3` eller `n > 2` om variabelen `param`: første indeks formelen gjelder for.
pub fn first_index(expr: &Expr, param: &str) -> Option<i64> {
    let Expr::Relation { op, lhs, rhs } = expr else { return None };
    if !matches!(&**lhs, Expr::Symbol(s) if s == param) {
        return None;
    }
    let k = int_literal(rhs)?;
    match op {
        RelOp::Ge => Some(k),
        RelOp::Gt => k.checked_add(1),
        _ => None,
    }
}

/// Er `part` en startverdi for `name` eller `n >= k` for `param`?
pub(crate) fn is_tail_part(part: &Expr, name: &str, param: &str) -> bool {
    start_value(part).is_some_and(|(n, _, _)| n == name) || first_index(part, param).is_some()
}

/// Står `name(…)` et sted i uttrykket?
pub(crate) fn calls(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Call { name: n, .. } if n == name)
        || expr.children().into_iter().any(|c| calls(c, name))
}

/// Delene av en definisjon `a(n) := formel, startverdier …`; `None` for alt annet.
pub fn parts(expr: &Expr) -> Option<SequenceParts<'_>> {
    let Expr::Assign { name, params: Some(params), pieces } = expr else {
        return None;
    };
    let ([param], [Piece { value: Expr::List(items), condition: None }]) =
        (params.as_slice(), pieces.as_slice())
    else {
        return None;
    };
    let (formula, starts) = items.split_first()?;
    (!starts.is_empty() && starts.iter().all(|p| is_tail_part(p, name, param)))
        .then_some(SequenceParts { name, param, formula, starts })
}

/// Startverdiene og `n >= k` i delene, hver for seg.
pub fn tail<'a>(parts: &SequenceParts<'a>) -> (Vec<(i64, &'a Expr)>, Vec<i64>) {
    let mut starts = Vec::new();
    let mut from = Vec::new();
    for part in parts.starts {
        if let Some((_, index, value)) = start_value(part) {
            starts.push((index, value));
        } else if let Some(k) = first_index(part, parts.param) {
            from.push(k);
        }
    }
    (starts, from)
}

/// Er `written` kommandoen `Følge`?
pub fn is_command(written: &str) -> bool {
    commands::find_any_case(Owner::Series, written)
        .is_some_and(|c| c.op == Op::Series(SeriesOp::Sequence))
}

/// Variabelen en betingelse om indeksen handler om: `n` i `n >= 3` og i `1 <= n <= 5`.
fn range_variable(condition: &Expr) -> Option<&str> {
    match condition {
        Expr::Relation { lhs, rhs, .. } => match (&**lhs, &**rhs) {
            (Expr::Symbol(s), _) | (_, Expr::Symbol(s)) => Some(s),
            _ => None,
        },
        Expr::Binary { lhs, .. } => range_variable(lhs),
        _ => None,
    }
}

/// `Følge(2n + 1; 1 <= n <= 5)` som flate argumenter: leddet, variabelen og første og siste
/// indeks. Uten en endelig ramme er det ikke en liste.
pub fn finite_arguments(args: &[Expr]) -> Result<Vec<Expr>, Message> {
    let wrong = || msg!("list.sequenceRange");
    let (main, options) = Expr::call_groups("", args);
    let ([term], Some([condition])) = (main, options) else { return Err(wrong()) };
    let var = range_variable(condition).ok_or_else(wrong)?;
    let bounds = domain::bounds(condition, var).map_err(|_| wrong())?;
    let (Some(lower), Some(upper)) = (bounds.lower, bounds.upper) else { return Err(wrong()) };
    let step = |value: Expr, closed: bool, by: i64| {
        if closed {
            value
        } else {
            Expr::binary(crate::BinaryOp::Add, value, Expr::int(by))
        }
    };
    Ok(vec![
        term.clone(),
        Expr::symbol(var),
        step(lower.value, lower.closed, 1),
        step(upper.value, upper.closed, -1),
    ])
}

/// `a(n) := Følge(formel, a(1) = 2; n >= 3)`: definisjonen slik den lagres. `None` for kall som
/// ikke er en definisjon av følgen `name`; feilen er meldingen om hva som mangler.
pub fn definition(
    name: &str,
    param: &str,
    args: &[Expr],
) -> Result<Expr, Message> {
    let (main, options) = Expr::call_groups("", args);
    let Some((formula, starts)) = main.split_first() else {
        return Err(msg!("parse.sequenceStart", name = name));
    };
    if let Some(bad) = starts.iter().find(|p| start_value(p).is_none_or(|(n, _, _)| n != name)) {
        let _ = bad;
        return Err(msg!("parse.sequencePart", name = name));
    }
    let from = match options {
        None => None,
        Some([condition]) => {
            Some(first_index(condition, param).ok_or_else(|| msg!("parse.sequenceRange"))?)
        }
        Some(_) => return Err(msg!("parse.sequenceRange")),
    };
    let condition = |k: i64| {
        Expr::relation(RelOp::Ge, Expr::symbol(param), Expr::int(k))
    };
    let recursive = calls(formula, name);
    if starts.is_empty() && !recursive {
        // En vanlig funksjon over indeksene fra `k`.
        return Ok(Expr::Assign {
            name: name.to_owned(),
            params: Some(vec![param.to_owned()]),
            pieces: vec![Piece::new(formula.clone(), Some(condition(from.unwrap_or(1))))],
        });
    }
    if starts.is_empty() {
        return Err(msg!("parse.sequenceStart", name = name));
    }
    let mut items = vec![formula.clone()];
    items.extend(starts.iter().cloned());
    if let Some(k) = from {
        items.push(condition(k));
    }
    Ok(Expr::assign(name.to_owned(), Some(vec![param.to_owned()]), Expr::List(items)))
}

/// Kallet `Følge(formel, startverdier; n >= k)` en følgedefinisjon skrives som.
pub fn definition_call(parts: &SequenceParts<'_>) -> Expr {
    let (_, from) = tail(parts);
    let mut main = vec![parts.formula.clone()];
    main.extend(parts.starts.iter().filter(|p| start_value(p).is_some()).cloned());
    let mut args = main;
    if let Some(k) = from.first() {
        args.push(Expr::options(vec![Expr::relation(
            RelOp::Ge,
            Expr::symbol(parts.param),
            Expr::int(*k),
        )]));
    }
    Expr::call(commands::norwegian(Op::Series(SeriesOp::Sequence)), args)
}
