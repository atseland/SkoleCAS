//! Rekursive følger slik de skrives. Formen er den eneste kilden til hva som er en følge:
//!
//! - `a(n) := formel, a(1) = 2, a(2) = 4, n >= 3` er `Expr::Assign` med funksjonshodet `a(n)` og
//!   en liste som verdi. Det første elementet er formelen, resten er startverdier og eventuelt
//!   `n >= k`. Parseren lager den formen, og den samme listen kan skrives rett ut med `{ }`.
//! - `a(1) := 2` er en `Expr::Equation` med `a(1)` til venstre (se [`start_value`]); at den er en
//!   definisjon og ikke en likning, avgjør `:=` i teksten.
//!
//! Utregningen av leddene ligger i `skolecas-geo`.

use crate::{Expr, Number, Piece, RelOp, UnaryOp};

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

/// Er `formel, deler …` en følge og ikke en funksjon med definisjonsmengde? Én regel for parseren
/// og for lesingen av det lagrede: det er en følge når en del er en startverdi `a(1) = 2`, eller
/// formelen kaller seg selv (`a(n-1)`). En eksplisitt formel med bare `n >= 1` etter seg er en
/// funksjon med definisjonsmengde (`f(x) := x^2, x >= 3`).
pub(crate) fn is_sequence(name: &str, formula: &Expr, tail: &[Expr]) -> bool {
    tail.iter().any(|p| start_value(p).is_some_and(|(n, _, _)| n == name)) || calls(formula, name)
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
    (!starts.is_empty()
        && starts.iter().all(|p| is_tail_part(p, name, param))
        && is_sequence(name, formula, starts))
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
