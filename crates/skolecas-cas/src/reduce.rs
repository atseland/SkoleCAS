//! Oppsummeringer av flere ledd, eksakt: `Sum`, `Produkt`, `Min`, `Maks`, `Snitt`, `Median`,
//! `Kvartil1`, `Kvartil3`, `Varians`, `Standardavvik` (og P-variantene) og `Antall`.
//!
//! Dette er den ene eksakte regnemåten. Listekommandoene, den symbolske motorens rekkeutvidelse
//! og alle navn som skrives på flere måter (`Maks`, `max`, `Max`) kommer hit; flyttallsversjonen
//! er [`skolecas_num::summarize`], og plassene medianen og kvartilene leses fra er felles
//! ([`skolecas_num::median_places`], [`skolecas_num::quartile_halves`]).

use skolecas_expr::commands::ListOp;
use skolecas_expr::{BinaryOp, Expr, msg};

use crate::error::{Result, invalid};

/// Et balansert tre, så lange summer ikke gir dype uttrykk.
pub fn balanced(op: BinaryOp, mut terms: Vec<Expr>) -> Option<Expr> {
    while terms.len() > 1 {
        let mut next = Vec::with_capacity(terms.len().div_ceil(2));
        let mut rest = terms.into_iter();
        while let Some(a) = rest.next() {
            next.push(match rest.next() {
                Some(b) => Expr::binary(op, a, b),
                None => a,
            });
        }
        terms = next;
    }
    terms.pop()
}

/// Oppsummeringen `op` av `items` som et forenklet, eksakt uttrykk. `values` er tallverdien til
/// hvert ledd (like mange som leddene); de avgjør bare rekkefølgen for `Min`, `Maks`, `Median` og
/// kvartilene. Kaller må ha sjekket at alle leddene er tall.
pub fn reduce(op: ListOp, items: &[Expr], values: &[f64]) -> Result<Expr> {
    let n = items.len();
    if op == ListOp::Count {
        return Ok(Expr::int(n as i64));
    }
    let needed = match op {
        ListOp::Sum | ListOp::Product => 0,
        ListOp::Deviation | ListOp::Variance => 2,
        _ => 1,
    };
    if n < needed {
        return invalid(msg!("list.tooFew"));
    }
    let add = |v: Vec<Expr>| balanced(BinaryOp::Add, v).unwrap_or_else(|| Expr::int(0));
    let over = |e: Expr, d: usize| Expr::binary(BinaryOp::Div, e, Expr::int(d as i64));
    let mean = || over(add(items.to_vec()), n);
    // Leddene i stigende rekkefølge.
    let order = || {
        let mut v: Vec<(f64, &Expr)> = values.iter().copied().zip(items).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|(_, e)| e.clone()).collect::<Vec<_>>()
    };
    // Medianen av `count` ledd fra plass `from` i den sorterte rekken.
    let median_of = |sorted: &[Expr], from: usize, count: usize| {
        match skolecas_num::median_places(from, count) {
            (k, None) => sorted[k].clone(),
            (k, Some(l)) => over(add(vec![sorted[k].clone(), sorted[l].clone()]), 2),
        }
    };
    let variance = |divisor: usize| -> Result<Expr> {
        let middle = crate::simplify(&mean())?;
        let squares = items
            .iter()
            .map(|x| {
                let d = Expr::binary(BinaryOp::Sub, x.clone(), middle.clone());
                Expr::binary(BinaryOp::Pow, d, Expr::int(2))
            })
            .collect();
        Ok(over(add(squares), divisor))
    };
    let root = |e: Expr| Expr::call("sqrt", vec![e]);
    let exact = match op {
        ListOp::Sum => add(items.to_vec()),
        ListOp::Product => balanced(BinaryOp::Mul, items.to_vec()).unwrap_or(Expr::int(1)),
        ListOp::Min => order().swap_remove(0),
        ListOp::Max => order().swap_remove(n - 1),
        ListOp::Mean => mean(),
        ListOp::Median => median_of(&order(), 0, n),
        ListOp::Quartile1 | ListOp::Quartile3 => {
            let sorted = order();
            if n == 1 {
                sorted[0].clone()
            } else {
                let (lower, upper) = skolecas_num::quartile_halves(n);
                let (from, count) = if op == ListOp::Quartile1 { lower } else { upper };
                median_of(&sorted, from, count)
            }
        }
        ListOp::Variance => variance(n - 1)?,
        ListOp::VarianceP => variance(n)?,
        ListOp::Deviation => root(variance(n - 1)?),
        ListOp::DeviationP => root(variance(n)?),
        _ => return invalid(msg!("list.notSummary")),
    };
    crate::simplify(&exact)
}
