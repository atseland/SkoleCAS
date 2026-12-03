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
            Expr::Assign { value, .. } => vec![value],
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
            Expr::Assign { params, value, .. } => {
                !params.iter().flatten().any(|p| p == symbol) && value.mentions(symbol)
            }
            Expr::Matrix(rows) => rows.iter().any(|r| any(r)),
            Expr::Interval { start, end, .. } => start.mentions(symbol) || end.mentions(symbol),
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
            Expr::Assign { params: Some(params), value, .. } => {
                let mut inner = value.free_symbols();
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
