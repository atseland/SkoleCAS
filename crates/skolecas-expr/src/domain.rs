//! Definisjonsmengden som funksjonen eier: `f(x) := x^2, 0 <= x < 5`. Alle skrivemåter leses til
//! samme form her, så resten av systemet bare ser ulikheter om parameteren.
//!
//! - ulikheter: `0 <= x < 5`, `x > 3`, `3 < x`
//! - intervall: `x ∈ [0, 5⟩` (`[` `]` er lukket, `⟨` `⟩` er åpen)
//! - navn: `D_f = [0, 5⟩`
//!
//! Den lagrede formen ([`normalize`]) er `a <= x < b` med to grenser (en kjede av to ulikheter) eller
//! `x >= a` / `x <= b` med én. [`bounds`] leser den (og de andre skrivemåtene av ulikheter) tilbake.

use crate::{BinaryOp, Constant, Env, Expr, RelOp, UnaryOp, eval_f64};

/// Én ende av definisjonsmengden. Grensen er et uttrykk (`e`, `sqrt(2)`, `pi/2` eller et navn).
#[derive(Debug, Clone, PartialEq)]
pub struct Bound {
    pub value: Expr,
    pub closed: bool,
}

/// Endene av definisjonsmengden. En ende som mangler, er uendelig.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bounds {
    pub lower: Option<Bound>,
    pub upper: Option<Bound>,
}

/// Hvorfor en definisjonsmengde ikke kan leses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Ulikheten handler om dette symbolet i stedet for parameteren.
    Variable(String),
    /// Formen er ikke en nedre og/eller øvre grense på parameteren.
    Shape,
}

fn flip(op: RelOp) -> RelOp {
    match op {
        RelOp::Lt => RelOp::Gt,
        RelOp::Le => RelOp::Ge,
        RelOp::Gt => RelOp::Lt,
        RelOp::Ge => RelOp::Le,
        RelOp::Ne => RelOp::Ne,
    }
}

fn leaves<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    match e {
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => {
            leaves(lhs, out);
            leaves(rhs, out);
        }
        other => out.push(other),
    }
}

/// Er uttrykket (en ulikhet eller en kjede av dem) en betingelse om et symbol? Brukes til å avgjøre
/// om teksten etter kommaet er ment som en definisjonsmengde.
pub fn is_relations(e: &Expr) -> bool {
    let mut all = Vec::new();
    leaves(e, &mut all);
    all.iter().all(|l| matches!(l, Expr::Relation { .. }))
}

fn is_infinite(e: &Expr) -> Option<bool> {
    match e {
        Expr::Constant(Constant::Infinity) => Some(true),
        Expr::Unary { op: UnaryOp::Neg, expr } => match **expr {
            Expr::Constant(Constant::Infinity) => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// Endene i `domain` for parameteren `param`.
pub fn bounds(domain: &Expr, param: &str) -> Result<Bounds, Problem> {
    let mut found = Bounds::default();
    let mut all = Vec::new();
    leaves(domain, &mut all);
    for leaf in all {
        let Expr::Relation { op, lhs, rhs } = leaf else { return Err(Problem::Shape) };
        let (symbol, op, other) = match (&**lhs, &**rhs) {
            (Expr::Symbol(s), o) => (s, *op, o),
            (o, Expr::Symbol(s)) => (s, flip(*op), o),
            _ => return Err(Problem::Shape),
        };
        if symbol != param {
            return Err(Problem::Variable(symbol.clone()));
        }
        if other.mentions(param) || op == RelOp::Ne {
            return Err(Problem::Shape);
        }
        let lower = matches!(op, RelOp::Gt | RelOp::Ge);
        let closed = matches!(op, RelOp::Ge | RelOp::Le);
        // `x < ∞` og `x > -∞` sier ingenting.
        match (is_infinite(other), lower) {
            (Some(true), false) | (Some(false), true) => continue,
            (Some(_), _) => return Err(Problem::Shape),
            (None, _) => {}
        }
        let slot = if lower { &mut found.lower } else { &mut found.upper };
        if slot.is_some() {
            return Err(Problem::Shape);
        }
        *slot = Some(Bound { value: other.clone(), closed });
    }
    Ok(found)
}

impl Bounds {
    /// Ulikhetene i lagret form. `None` når det ikke er noen grenser.
    pub fn to_expr(&self, param: &str) -> Option<Expr> {
        let x = || Expr::symbol(param);
        let rel = |op, lhs, rhs| Expr::relation(op, lhs, rhs);
        let low_op = |b: &Bound| if b.closed { RelOp::Le } else { RelOp::Lt };
        match (&self.lower, &self.upper) {
            (None, None) => None,
            (Some(l), None) => Some(rel(flip(low_op(l)), x(), l.value.clone())),
            (None, Some(u)) => Some(rel(low_op(u), x(), u.value.clone())),
            (Some(l), Some(u)) => Some(Expr::binary(
                BinaryOp::And,
                rel(low_op(l), l.value.clone(), x()),
                rel(low_op(u), x(), u.value.clone()),
            )),
        }
    }

    /// Deler de to mengdene noen verdi? `None` når en grense ikke er et tall under `env`
    /// (en ukjent som `k` i `x < k`): da kan det ikke avgjøres.
    #[expect(clippy::float_cmp, reason = "like endepunkter")]
    pub fn overlaps(&self, other: &Bounds, env: &dyn Env) -> Option<bool> {
        let value = |b: &Option<Bound>| match b {
            None => Some(None),
            Some(b) => {
                eval_f64(&b.value, env).ok().filter(|v| !v.is_nan()).map(|v| Some((v, b.closed)))
            }
        };
        // Av to nedre grenser gjelder den største, av to øvre den minste; er de like, er punktet med
        // bare hvis begge er lukket.
        let merge = |a: Option<(f64, bool)>, b: Option<(f64, bool)>, lower: bool| match (a, b) {
            (Some((x, cx)), Some((y, cy))) => Some(if x == y {
                (x, cx && cy)
            } else if (x > y) == lower {
                (x, cx)
            } else {
                (y, cy)
            }),
            (one, None) | (None, one) => one,
        };
        let lower = merge(value(&self.lower)?, value(&other.lower)?, true);
        let upper = merge(value(&self.upper)?, value(&other.upper)?, false);
        Some(match (lower, upper) {
            (Some((l, lc)), Some((u, uc))) => l < u || (l == u && lc && uc),
            _ => true,
        })
    }

    /// Er `x` i mengden? Grenser som ikke kan regnes ut under `env`, gir `None`.
    pub fn admits(&self, x: f64, env: &dyn Env) -> Option<bool> {
        let value = |b: &Bound| eval_f64(&b.value, env).ok().filter(|v| !v.is_nan());
        let mut inside = true;
        if let Some(l) = &self.lower {
            let v = value(l)?;
            inside &= if l.closed { x >= v } else { x > v };
        }
        if let Some(u) = &self.upper {
            let v = value(u)?;
            inside &= if u.closed { x <= v } else { x < v };
        }
        Some(inside)
    }
}

/// Definisjonsmengden som tekst, `0 <= x < 5`.
pub fn text(domain: &Expr) -> String {
    crate::text::domain_text(domain)
}

/// Ulikhetene i `domain` skrevet i den lagrede formen.
pub fn normalize(domain: &Expr, param: &str) -> Result<Expr, Problem> {
    bounds(domain, param)?.to_expr(param).ok_or(Problem::Shape)
}

/// `x ∈ I` og `D_f = I` for et intervall `I`: ulikhetene om `param`.
pub fn from_interval(interval: &Expr, param: &str) -> Result<Expr, Problem> {
    let Expr::Interval { start, end, start_closed, end_closed } = interval else {
        return Err(Problem::Shape);
    };
    let mut found = Bounds::default();
    if is_infinite(start) != Some(false) {
        found.lower = Some(Bound { value: (**start).clone(), closed: *start_closed });
    }
    if is_infinite(end) != Some(true) {
        found.upper = Some(Bound { value: (**end).clone(), closed: *end_closed });
    }
    // Hele tallinja er ingen begrensning, men er likevel en skrivemåte som skal leses.
    found.to_expr(param).ok_or(Problem::Shape)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EmptyEnv, parse};

    fn read(text: &str) -> Bounds {
        bounds(&parse(text).unwrap(), "x").unwrap()
    }

    #[test]
    fn inequalities_in_both_orders_are_the_same_domain() {
        assert_eq!(read("0 <= x < 5"), read("x >= 0 and x < 5"));
        assert_eq!(read("x > 3"), read("3 < x"));
        let b = read("0 < x < e");
        assert!(!b.lower.as_ref().unwrap().closed && !b.upper.as_ref().unwrap().closed);
        assert_eq!(b.admits(2.0, &EmptyEnv), Some(true));
        assert_eq!(b.admits(0.0, &EmptyEnv), Some(false));
        assert_eq!(b.admits(3.0, &EmptyEnv), Some(false));
    }

    #[test]
    fn closed_ends_are_admitted_and_open_ends_are_not() {
        let b = read("0 <= x < 5");
        assert_eq!(b.admits(0.0, &EmptyEnv), Some(true));
        assert_eq!(b.admits(5.0, &EmptyEnv), Some(false));
    }

    #[test]
    fn other_symbols_and_shapes_are_problems() {
        assert_eq!(bounds(&parse("y > 3").unwrap(), "x"), Err(Problem::Variable("y".into())));
        assert_eq!(bounds(&parse("x != 3").unwrap(), "x"), Err(Problem::Shape));
        assert_eq!(bounds(&parse("x > 1 and x > 2").unwrap(), "x"), Err(Problem::Shape));
    }

    #[test]
    fn the_stored_form_reads_back_to_itself() {
        for text in ["0 <= x < 5", "x >= 3", "x < 2", "0 < x < e"] {
            let stored = normalize(&parse(text).unwrap(), "x").unwrap();
            assert_eq!(normalize(&stored, "x").unwrap(), stored, "{text}");
        }
    }
}
