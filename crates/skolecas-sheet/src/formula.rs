//! Tolking av formler til uttrykk og avhengigheter.

use skolecas_expr::msg;
use std::collections::BTreeSet;
use std::sync::Arc;

use skolecas_expr::{Expr, Message, ParseContext, RelOp, UnaryOp, is_builtin_function, parse_with};

use crate::error::CellError;
use crate::functions::{self, EQUALS};
use crate::refs::{CellRange, CellRef, RefSpec};
use crate::scan::{self, Piece, RANGE};

/// En tolket formel.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Formula {
    pub pieces: Vec<Piece>,
    pub expr: Result<Expr, CellError>,
    /// Celler formelen bruker, enkeltvis.
    pub cells: BTreeSet<CellRef>,
    /// Områder formelen bruker.
    pub ranges: BTreeSet<CellRange>,
    /// Navn utenfor regnearket (variabler, objekter og funksjoner).
    pub external: BTreeSet<String>,
}

/// Tolk formelteksten (uten det ledende `=`).
pub(crate) fn compile(body: &str, ctx: &Arc<ParseContext>) -> Formula {
    let pieces = scan::scan(body, ctx);
    let mut formula = Formula {
        expr: Err(CellError::Ref),
        cells: BTreeSet::new(),
        ranges: BTreeSet::new(),
        external: BTreeSet::new(),
        pieces,
    };
    if formula.pieces.contains(&Piece::BadRef) {
        return formula;
    }
    formula.expr = expression(&formula.pieces, ctx);
    let exponent = formula.pieces.iter().find_map(|p| match p {
        Piece::Exponent(written) => Some(written),
        _ => None,
    });
    // Et desimalkomma forklares først: `2,5E3` er først og fremst skrevet med komma.
    if let Some(written) = exponent
        && !matches!(&formula.expr, Err(CellError::Syntax(m)) if m.decimal_comma().is_some())
    {
        formula.expr = Err(CellError::Syntax(ambiguous_exponent(written)));
    }
    if let Ok(expr) = &formula.expr {
        dependencies(expr, &mut formula.cells, &mut formula.ranges, &mut formula.external);
        // `A1B1` deles av parseren; slike skjulte referanser ville ikke fulgt med ved kopiering.
        let written: Vec<CellRange> = scan::references(&formula.pieces).collect();
        if let Some(hidden) =
            formula.cells.iter().find(|c| !written.iter().any(|r| r.contains(**c)))
        {
            formula.expr = Err(CellError::Syntax(msg!("cell.multiply", cell = hidden.to_string())));
            formula.cells.clear();
            formula.ranges.clear();
            formula.external.clear();
        }
    }
    formula
}

/// Forklaringen til et tall med E i en formel: tallet en vanlig celle ville lest, og produktet en
/// kan ha ment når det er en formel arket forstår.
#[expect(clippy::expect_used, reason = "kalles bare når skanneren har funnet en E i teksten")]
fn ambiguous_exponent(written: &str) -> Message {
    let at = written.find(['e', 'E']).expect("skanneren fant en E");
    let (mantissa, rest) = written.split_at(at);
    let (e, rest) = rest.split_at(1);
    let (sign, digits) = match rest.strip_prefix(['-', '−']) {
        Some(digits) => ("-", digits),
        None => rest.strip_prefix('+').map_or(("", rest), |digits| ("+", digits)),
    };
    // Uten fortegn er `E3` cellen, hvis den finnes. Med fortegn er det bare `e` som er et tall;
    // `E` alene er ikke noe navn.
    let product = if sign.is_empty() {
        let cell = format!("E{digits}");
        RefSpec::prefix(&cell)
            .is_some_and(|(_, n)| n == cell.len())
            .then(|| format!("{mantissa}*{cell}"))
    } else {
        (e == "e").then(|| format!("{mantissa}*e {sign} {digits}"))
    };
    let minus = if sign == "-" { "-" } else { "" };
    // Flyttall skrives aldri med E; svært store og små tall skrives som en tierpotens.
    let number = format!("{mantissa}e{minus}{digits}")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v != 0.0)
        .map(|v| v.to_string())
        .filter(|v| v.len() <= 15)
        .unwrap_or_else(|| format!("{mantissa}*10^{minus}{digits}"));
    match product {
        Some(product) => {
            msg!("cell.exponent", written = written, product = product, number = number)
        }
        None => msg!("cell.exponentNumber", written = written, number = number),
    }
}

fn expression(pieces: &[Piece], ctx: &Arc<ParseContext>) -> Result<Expr, CellError> {
    // Cellenavnene legges oppå de delte navnene, så de ikke kopieres for hver formel.
    let mut ctx = ParseContext::over(Arc::clone(ctx));
    for p in pieces {
        match p {
            Piece::Ref(r) => ctx.define_variable(r.cell.to_string()),
            Piece::Range(a, b) => {
                ctx.define_variable(a.cell.to_string());
                ctx.define_variable(b.cell.to_string());
            }
            _ => {}
        }
    }
    let text = scan::parse_text(pieces);
    if pieces.iter().any(|p| matches!(p, Piece::Text(t) if t.contains(":="))) {
        return Err(CellError::Syntax(msg!("cell.walrus")));
    }
    let expr = parse_with(&text, &ctx).map_err(|e| CellError::Syntax(e.message))?;
    Ok(comparisons(expr))
}

/// Skriv likheter om til kall, siden evaluatoren ikke regner ut likninger. På øverste nivå
/// tolker parseren `A1 = B1` som en tilordning.
fn comparisons(expr: Expr) -> Expr {
    let equals = |a: Expr, b: Expr| Expr::call(EQUALS, vec![comparisons(a), comparisons(b)]);
    let boxed = |e: Box<Expr>| Box::new(comparisons(*e));
    let each = |v: Vec<Expr>| v.into_iter().map(comparisons).collect();
    match expr {
        Expr::Equation { lhs, rhs } => equals(*lhs, *rhs),
        Expr::Assign { name, params, mut pieces } if pieces.len() == 1 => {
            let value = pieces.remove(0).value;
            let lhs = match params {
                Some(p) => Expr::call(name, p.into_iter().map(Expr::Symbol).collect()),
                None => Expr::Symbol(name),
            };
            equals(lhs, value)
        }
        Expr::Relation { op: RelOp::Ne, lhs, rhs } => Expr::unary(UnaryOp::Not, equals(*lhs, *rhs)),
        Expr::Relation { op, lhs, rhs } => Expr::Relation { op, lhs: boxed(lhs), rhs: boxed(rhs) },
        Expr::Unary { op, expr } => Expr::Unary { op, expr: boxed(expr) },
        Expr::Binary { op, lhs, rhs } => Expr::Binary { op, lhs: boxed(lhs), rhs: boxed(rhs) },
        Expr::Call { name, args } => Expr::Call { name, args: each(args) },
        Expr::List(v) => Expr::List(each(v)),
        Expr::Tuple(v) => Expr::Tuple(each(v)),
        other => other,
    }
}

/// Området i et `CellRange(A1, B5)`-kall.
pub(crate) fn range_of(args: &[Expr]) -> Option<CellRange> {
    match args {
        [Expr::Symbol(a), Expr::Symbol(b)] => {
            Some(CellRange::new(CellRef::from_symbol(a)?, CellRef::from_symbol(b)?))
        }
        _ => None,
    }
}

fn dependencies(
    expr: &Expr,
    cells: &mut BTreeSet<CellRef>,
    ranges: &mut BTreeSet<CellRange>,
    external: &mut BTreeSet<String>,
) {
    match expr {
        Expr::Symbol(name) => match CellRef::from_symbol(name) {
            Some(c) => _ = cells.insert(c),
            None => _ = external.insert(name.clone()),
        },
        Expr::Call { name, args } => {
            if name == RANGE
                && let Some(r) = range_of(args)
            {
                ranges.insert(r);
                return;
            }
            if name != EQUALS && !is_builtin_function(name) && !functions::is_function(name) {
                external.insert(name.clone());
            }
            for a in args {
                dependencies(a, cells, ranges, external);
            }
        }
        _ => {
            for child in expr.children() {
                dependencies(child, cells, ranges, external);
            }
        }
    }
}
