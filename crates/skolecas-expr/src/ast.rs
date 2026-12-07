//! Abstrakt syntakstre.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::Number;

/// Matematiske konstanter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Constant {
    Pi,
    E,
    I,
    Infinity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    Neg,
    Not,
    Factorial,
    /// Postfiks `%`.
    Percent,
    /// Postfiks `°`.
    Degree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    /// `a × b`: kryssprodukt av to vektorer. Regnes som `Mul` ellers.
    Cross,
    Div,
    Pow,
    And,
    Or,
}

/// Ulikheter. Likhet uttrykkes med [`Expr::Equation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelOp {
    Lt,
    Le,
    Gt,
    Ge,
    Ne,
}

/// Et uttrykk i SkoleCAS.
///
/// Parseren lager aldri negative [`Number`]-verdier eller [`Number::Rational`]; `-3` blir
/// `Unary(Neg, 3)` og `1/2` blir en divisjon. Betingede uttrykk er `Call` med navnet `If`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    Number(Number),
    Symbol(String),
    Constant(Constant),
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// Funksjonskall eller kommando. Absoluttverdi er `abs`, kvadratrot er `sqrt`.
    /// `log` med to argumenter er `log(grunntall, x)`.
    Call {
        name: String,
        args: Vec<Expr>,
    },
    List(Vec<Expr>),
    /// Punkt eller vektor.
    Tuple(Vec<Expr>),
    Equation {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Relation {
        op: RelOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// Definisjon av et objekt (`a = 3`) eller en funksjon (`f(x) = x^2`).
    Assign {
        name: String,
        params: Option<Vec<String>>,
        value: Box<Expr>,
        /// Definisjonsmengden til en funksjon `f(x) = x^2, 0 <= x < 5`: ulikheter om parameteren,
        /// alle skrivemåter (`x ∈ [0, 5⟩`, `D_f = …`) er lest til dette (se [`crate::domain`]).
        /// `None` er den implisitte definisjonsmengden.
        domain: Option<Box<Expr>>,
    },
    /// Rader av lik lengde.
    Matrix(Vec<Vec<Expr>>),
    Interval {
        start: Box<Expr>,
        end: Box<Expr>,
        start_closed: bool,
        end_closed: bool,
    },
    Text(String),
}

impl Expr {
    pub fn int(value: i64) -> Self {
        Expr::Number(Number::from(value))
    }

    pub fn symbol(name: impl Into<String>) -> Self {
        Expr::Symbol(name.into())
    }

    pub fn call(name: impl Into<String>, args: Vec<Expr>) -> Self {
        Expr::Call { name: name.into(), args }
    }

    pub fn unary(op: UnaryOp, expr: Expr) -> Self {
        Expr::Unary { op, expr: Box::new(expr) }
    }

    pub fn negate(expr: Expr) -> Self {
        Self::unary(UnaryOp::Neg, expr)
    }

    pub fn binary(op: BinaryOp, lhs: Expr, rhs: Expr) -> Self {
        Expr::Binary { op, lhs: Box::new(lhs), rhs: Box::new(rhs) }
    }

    pub fn equation(lhs: Expr, rhs: Expr) -> Self {
        Expr::Equation { lhs: Box::new(lhs), rhs: Box::new(rhs) }
    }

    pub fn relation(op: RelOp, lhs: Expr, rhs: Expr) -> Self {
        Expr::Relation { op, lhs: Box::new(lhs), rhs: Box::new(rhs) }
    }

    /// Direkte deluttrykk, fra venstre mot høyre.
    pub fn children(&self) -> Vec<&Expr> {
        match self {
            Expr::Number(_) | Expr::Symbol(_) | Expr::Constant(_) | Expr::Text(_) => Vec::new(),
            Expr::Unary { expr, .. } => vec![expr],
            Expr::Binary { lhs, rhs, .. }
            | Expr::Equation { lhs, rhs }
            | Expr::Relation { lhs, rhs, .. } => vec![lhs, rhs],
            Expr::Call { args: items, .. } | Expr::List(items) | Expr::Tuple(items) => {
                items.iter().collect()
            }
            Expr::Assign { value, domain, .. } => {
                std::iter::once(&**value).chain(domain.as_deref()).collect()
            }
            Expr::Matrix(rows) => rows.iter().flatten().collect(),
            Expr::Interval { start, end, .. } => vec![start, end],
        }
    }

    /// Brukes symbolet i uttrykket? Som [`Expr::free_symbols`], men uten å allokere.
    pub fn mentions(&self, symbol: &str) -> bool {
        let any = |items: &[Expr]| items.iter().any(|e| e.mentions(symbol));
        match self {
            Expr::Symbol(name) => name == symbol,
            Expr::Number(_) | Expr::Constant(_) | Expr::Text(_) => false,
            Expr::Unary { expr, .. } => expr.mentions(symbol),
            Expr::Binary { lhs, rhs, .. }
            | Expr::Equation { lhs, rhs }
            | Expr::Relation { lhs, rhs, .. } => lhs.mentions(symbol) || rhs.mentions(symbol),
            Expr::Call { args: items, .. } | Expr::List(items) | Expr::Tuple(items) => any(items),
            Expr::Assign { params, value, domain, .. } => {
                !params.iter().flatten().any(|p| p == symbol)
                    && (value.mentions(symbol)
                        || domain.as_ref().is_some_and(|d| d.mentions(symbol)))
            }
            Expr::Matrix(rows) => rows.iter().any(|r| any(r)),
            Expr::Interval { start, end, .. } => start.mentions(symbol) || end.mentions(symbol),
        }
    }

    /// Direkte deluttrykk, fra venstre mot høyre, til å endre på stedet.
    pub fn children_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            Expr::Number(_) | Expr::Symbol(_) | Expr::Constant(_) | Expr::Text(_) => Vec::new(),
            Expr::Unary { expr, .. } => vec![expr],
            Expr::Binary { lhs, rhs, .. }
            | Expr::Equation { lhs, rhs }
            | Expr::Relation { lhs, rhs, .. } => vec![lhs, rhs],
            Expr::Call { args: items, .. } | Expr::List(items) | Expr::Tuple(items) => {
                items.iter_mut().collect()
            }
            Expr::Assign { value, domain, .. } => {
                std::iter::once(&mut **value).chain(domain.as_deref_mut()).collect()
            }
            Expr::Matrix(rows) => rows.iter_mut().flatten().collect(),
            Expr::Interval { start, end, .. } => vec![start, end],
        }
    }

    /// Kopi der hvert direkte deluttrykk er byttet ut med det `f` gir; alt annet beholdes.
    ///
    /// Gjennomganger av treet bør gå gjennom denne, [`Self::children`] eller
    /// [`Self::children_mut`] for de nodene de ikke behandler selv, så nye varianter ikke glemmes.
    pub fn try_map_children<E>(
        &self,
        mut f: impl FnMut(&Expr) -> Result<Expr, E>,
    ) -> Result<Expr, E> {
        Ok(match self {
            Expr::Number(_) | Expr::Symbol(_) | Expr::Constant(_) | Expr::Text(_) => self.clone(),
            Expr::Unary { op, expr } => Expr::Unary { op: *op, expr: Box::new(f(expr)?) },
            Expr::Binary { op, lhs, rhs } => {
                Expr::Binary { op: *op, lhs: Box::new(f(lhs)?), rhs: Box::new(f(rhs)?) }
            }
            Expr::Equation { lhs, rhs } => {
                Expr::Equation { lhs: Box::new(f(lhs)?), rhs: Box::new(f(rhs)?) }
            }
            Expr::Relation { op, lhs, rhs } => {
                Expr::Relation { op: *op, lhs: Box::new(f(lhs)?), rhs: Box::new(f(rhs)?) }
            }
            Expr::Call { name, args } => Expr::Call {
                name: name.clone(),
                args: args.iter().map(f).collect::<Result<_, _>>()?,
            },
            Expr::List(items) => Expr::List(items.iter().map(f).collect::<Result<_, _>>()?),
            Expr::Tuple(items) => Expr::Tuple(items.iter().map(f).collect::<Result<_, _>>()?),
            Expr::Assign { name, params, value, domain } => Expr::Assign {
                name: name.clone(),
                params: params.clone(),
                value: Box::new(f(value)?),
                domain: domain.as_deref().map(&mut f).transpose()?.map(Box::new),
            },
            Expr::Matrix(rows) => Expr::Matrix(
                rows.iter()
                    .map(|row| row.iter().map(&mut f).collect::<Result<Vec<_>, _>>())
                    .collect::<Result<_, _>>()?,
            ),
            Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
                start: Box::new(f(start)?),
                end: Box::new(f(end)?),
                start_closed: *start_closed,
                end_closed: *end_closed,
            },
        })
    }

    /// Som [`Self::try_map_children`], for en `f` som ikke kan feile.
    pub fn map_children(&self, mut f: impl FnMut(&Expr) -> Expr) -> Expr {
        match self.try_map_children(|e| Ok::<_, std::convert::Infallible>(f(e))) {
            Ok(out) => out,
            Err(never) => match never {},
        }
    }

    /// Alle symboler som brukes i uttrykket. Parametrene i en funksjonsdefinisjon regnes ikke med,
    /// og funksjonsnavn i kall er ikke symboler.
    pub fn free_symbols(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        self.collect_symbols(&mut out);
        out
    }

    fn collect_symbols(&self, out: &mut BTreeSet<String>) {
        match self {
            Expr::Symbol(name) => {
                out.insert(name.clone());
            }
            Expr::Assign { params: Some(params), value, domain, .. } => {
                let mut inner = value.free_symbols();
                if let Some(domain) = domain {
                    inner.append(&mut domain.free_symbols());
                }
                for p in params {
                    inner.remove(p);
                }
                out.append(&mut inner);
            }
            _ => {
                for child in self.children() {
                    child.collect_symbols(out);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mutable_and_mapping_traversals_reach_the_same_children() {
        let x = || Expr::symbol("x");
        let interval = Expr::Interval {
            start: Box::new(x()),
            end: Box::new(x()),
            start_closed: true,
            end_closed: false,
        };
        let mut expr = Expr::List(vec![
            Expr::Matrix(vec![vec![x(), interval]]),
            Expr::relation(RelOp::Lt, Expr::negate(x()), Expr::call("f", vec![x()])),
        ]);
        fn rename(e: &Expr) -> Expr {
            match e {
                Expr::Symbol(_) => Expr::symbol("y"),
                other => other.map_children(rename),
            }
        }
        let mapped = rename(&expr);
        fn mutate(e: &mut Expr) {
            if let Expr::Symbol(s) = e {
                *s = "y".to_owned();
            }
            e.children_mut().into_iter().for_each(mutate);
        }
        mutate(&mut expr);
        assert_eq!(mapped, expr);
        assert_eq!(expr.free_symbols(), BTreeSet::from(["y".to_owned()]));
    }
}
