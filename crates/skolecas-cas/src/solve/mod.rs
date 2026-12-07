//! Likninger og likningssystemer.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive};
use skolecas_expr::{BinaryOp, Constant, EmptyEnv, Expr, RelOp, UnaryOp, eval_f64};

use crate::arith;
use crate::calculus;
use crate::condition::{self, Assumptions, Sign};
use crate::constraint::{self, Constraint};
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::factor;
use crate::funcs;
use crate::linear;
use crate::mpoly::{self, Gens, MPoly};
use crate::node::{self, Cn, Node};
use crate::numeric::{self, Fun};
use crate::placeholder::PARAMETER;
use crate::precise;
use crate::sign;
use crate::simplify::{self, sign, simplify};
use crate::verify;
use skolecas_expr::msg;

mod candidates;
mod cases;
mod forms;
mod inversion;
mod nsolve;
mod parametric;
mod polynomials;
mod stretch;
mod systems;

use candidates::*;
pub(crate) use candidates::{
    KLimits, Test, add_edge_roots, add_factor_roots, boundaries, equation, family_limits,
    has_unreal_constant, in_hole, is_unreal, satisfies,
};
use cases::{Level, cases};
use forms::*;
pub(crate) use forms::{prepare, zeros};
pub(crate) use inversion::PARAMETER_NAMES;
use inversion::*;
pub(crate) use nsolve::{
    SEARCHED, nothing_found, numeric_near, numeric_roots, numeric_system, proves_no_roots,
    search_is_empty,
};
use parametric::*;
pub(crate) use parametric::{linear_cases, single};
use polynomials::*;
pub(crate) use polynomials::{compare_values, same_value};
pub(crate) use stretch::zero_stretch;
pub(crate) use systems::system;
use systems::*;

const MAX_DEPTH: u32 = 12;

/// Gjeldende siffer i numeriske løsninger.
const DIGITS: u8 = 12;

/// Tallområdet løsningene søkes i.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Domain {
    #[default]
    Real,
    Complex,
}

/// Én del av en løsningsmengde. En tom liste betyr at det ikke finnes løsninger.
#[derive(Debug, Clone, PartialEq)]
pub enum Solution {
    /// Verdier for en eller flere variabler. `exact` er usann for numeriske tilnærminger.
    /// Variabler som mangler i listen kan velges fritt. `conditions` er ulikheter i parametrene
    /// (`a ≥ 0`, `g ≠ 0`) som må gjelde for at løsningen skal gjelde; vanligvis tom.
    Values { values: Vec<(String, Expr)>, exact: bool, conditions: Vec<Expr> },
    /// Et sammenhengende intervall ([`Expr::Interval`]) fra en ulikhet.
    Interval { var: String, interval: Expr },
    /// Alle reelle tall (der uttrykkene er definert).
    All { vars: Vec<String> },
}

impl Solution {
    /// Betingelsene løsningen gjelder under.
    pub fn conditions(&self) -> &[Expr] {
        match self {
            Solution::Values { conditions, .. } => conditions,
            _ => &[],
        }
    }

    /// Løsningen skrevet som likning, ulikhet eller liste av likninger. En betinget løsning
    /// skrives `Når(løsning, betingelse, …)`; se [`crate::display_text`].
    pub fn to_expr(&self) -> Expr {
        let plain = self.unconditional();
        if self.conditions().is_empty() {
            return plain;
        }
        let args = std::iter::once(plain).chain(self.conditions().iter().cloned()).collect();
        Expr::call(condition::WHEN, args)
    }

    fn unconditional(&self) -> Expr {
        match self {
            Solution::Values { values, .. } if !values.is_empty() && values.iter().all(free) => {
                everything(values.iter().map(|(v, _)| v.as_str()))
            }
            Solution::Values { values, .. } => {
                let mut list: Vec<Expr> = values
                    .iter()
                    .map(|(v, e)| Expr::equation(Expr::symbol(v.clone()), e.clone()))
                    .collect();
                if list.len() == 1 { list.remove(0) } else { Expr::List(list) }
            }
            Solution::Interval { var, interval } => interval_relation(var, interval),
            Solution::All { vars } => everything(vars.iter().map(String::as_str)),
        }
    }
}

/// Er den ukjente fri (`x = x`)?
fn free((v, e): &(String, Expr)) -> bool {
    matches!(e, Expr::Symbol(s) if s == v)
}

/// Alle verdier er løsning: `x = x` for én ukjent, `Alle(x, y)` (vist `x, y ∈ ℝ`) for flere.
fn everything<'a>(vars: impl Iterator<Item = &'a str>) -> Expr {
    let symbols: Vec<Expr> = vars.map(Expr::symbol).collect();
    match symbols.as_slice() {
        [] => Expr::equation(Expr::symbol("x"), Expr::symbol("x")),
        [x] => Expr::equation(x.clone(), x.clone()),
        _ => Expr::call(condition::ALL, symbols),
    }
}

fn is_infinite(e: &Expr) -> bool {
    match e {
        Expr::Constant(Constant::Infinity) => true,
        Expr::Unary { op: UnaryOp::Neg, expr } => is_infinite(expr),
        _ => false,
    }
}

fn interval_relation(var: &str, interval: &Expr) -> Expr {
    let Expr::Interval { start, end, start_closed, end_closed } = interval else {
        return interval.clone();
    };
    let x = Expr::symbol(var);
    let op = |closed: bool, less: bool| match (closed, less) {
        (true, true) => RelOp::Le,
        (false, true) => RelOp::Lt,
        (true, false) => RelOp::Ge,
        (false, false) => RelOp::Gt,
    };
    match (is_infinite(start), is_infinite(end)) {
        (true, true) => Expr::equation(x.clone(), x),
        (true, false) => Expr::relation(op(*end_closed, true), x, (**end).clone()),
        (false, true) => Expr::relation(op(*start_closed, false), x, (**start).clone()),
        (false, false) => Expr::binary(
            BinaryOp::And,
            Expr::relation(op(*start_closed, true), (**start).clone(), x.clone()),
            Expr::relation(op(*end_closed, true), x, (**end).clone()),
        ),
    }
}

/// `a + b·i` med desimaltall.
fn decimal_complex(value: &Node) -> Result<Expr> {
    let terms = match value {
        Node::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let (mut re, mut im) = (0.0, 0.0);
    for t in terms {
        let (c, rest) = node::split_coeff(&t);
        let c = c.to_f64().ok_or(CasError::CannotSolve)?;
        match rest {
            Node::Const(Cn::I) => im += c,
            r if r.is_one() => re += c,
            _ => return convert::to_expr(value),
        }
    }
    let imaginary = Expr::binary(
        BinaryOp::Mul,
        numeric::decimal_expr(im.abs(), DIGITS)?,
        Expr::Constant(Constant::I),
    );
    let real = numeric::decimal_expr(re, DIGITS)?;
    let op = if im < 0.0 { BinaryOp::Sub } else { BinaryOp::Add };
    Ok(if re == 0.0 {
        if im < 0.0 { Expr::negate(imaginary) } else { imaginary }
    } else {
        Expr::binary(op, real, imaginary)
    })
}

/// En kandidat til løsning.
#[derive(Debug, Clone)]
pub(crate) struct Root {
    pub value: Node,
    pub exact: bool,
    /// Må kontrolleres i den opprinnelige likningen (kvadrering o.l.).
    check: bool,
    /// Navnet på heltallsparameteren i periodiske løsninger.
    pub param: Option<String>,
    /// Betingelser på parametrene fra omforminger som bare gjelder for noen verdier.
    pub(crate) conditions: Vec<Constraint>,
    /// Mellomregninger med parametre; definisjonsmengden deres må også gjelde.
    inputs: Vec<Node>,
}

impl Root {
    pub(crate) fn exact(value: Node) -> Self {
        Root::new(value, true)
    }

    fn new(value: Node, exact: bool) -> Self {
        Root { value, exact, check: false, param: None, conditions: Vec::new(), inputs: Vec::new() }
    }

    pub(crate) fn approximate(v: f64) -> Option<Self> {
        Some(Root::new(node::num(BigRational::from_float(v)?), false))
    }

    /// Verdien med eventuell parameter satt til null.
    pub(crate) fn sample(&self) -> Node {
        match &self.param {
            Some(p) => self.value.subs(p, &node::n(0)),
            None => self.value.clone(),
        }
    }

    /// Medlemmene `-reach..=reach` av en periodisk familie; bare verdien selv uten parameter.
    fn samples(&self, reach: i64) -> Vec<Root> {
        let Some(p) = &self.param else { return vec![self.clone()] };
        (-reach..=reach)
            .map(|k| Root { value: self.value.subs(p, &node::n(k)), param: None, ..self.clone() })
            .collect()
    }

    /// Medlem nr. `k` av en periodisk familie, uten parameter.
    pub(crate) fn member(&self, k: i64) -> Root {
        let Some(p) = &self.param else { return self.clone() };
        Root { value: self.value.subs(p, &node::n(k)), param: None, ..self.clone() }
    }

    /// Kommer roten fra en omforming som kan gi falske løsninger?
    pub(crate) fn needs_check(&self) -> bool {
        self.check
    }

    pub(crate) fn to_expr(&self) -> Result<Expr> {
        if !self.exact && self.value.any(&|x| *x == Node::Const(Cn::I)) {
            return decimal_complex(&self.value);
        }
        let e = convert::to_expr(&self.value)?;
        if self.exact { Ok(e) } else { numeric::approximate(&e, DIGITS) }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Roots {
    pub list: Vec<Root>,
    pub all: bool,
}

impl Roots {
    fn of(list: Vec<Root>) -> Self {
        Roots { list, all: false }
    }
}

/// Velg ukjent når den ikke er oppgitt.
pub(crate) fn default_variable(symbols: &BTreeSet<String>) -> Result<String> {
    if symbols.len() == 1 {
        return Ok(symbols.iter().next().cloned().unwrap_or_default());
    }
    if symbols.is_empty() || symbols.contains("x") {
        return Ok("x".into());
    }
    Err(CasError::AmbiguousVariable)
}
