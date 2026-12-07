//! Antiderivasjon (tabell, linearitet, substitusjon, delvis integrasjon og delbrøk) og bestemte
//! integraler.

use skolecas_expr::msg;
use std::cell::{Cell, OnceCell};

use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

use crate::arith;
use crate::calculus::{self, differentiate};
use crate::constraint::{self, Constraint};
use crate::error::{CasError, Result, unsupported};
use crate::node::{self, Node, func1};
use crate::numeric::{self, Fun};
use crate::partial;
use crate::placeholder::SUBSTITUTE;
use crate::simplify::{self, simplify};
use crate::solve::{self, Domain};
use crate::upoly::UPoly;
use skolecas_num::quadrature;

mod abs;
mod definite;
mod methods;
mod peaks;
mod radical;
mod rational;
mod table;

pub(crate) use definite::definite;
use methods::{by_parts, expanded, exponential_trig, linear_change, odd_trig_power, substitution};
use peaks::{features, peak_hints, piecewise};
use rational::rational;
use table::table;

const MAX_DEPTH: u32 = 6;

/// Et nytt navn på substitusjonsvariabelen for integralet i `x`. Hvert nivå må ha sitt eget,
/// ellers blandes variablene når substitusjoner nøstes.
fn fresh(x: &str) -> String {
    if x.starts_with(SUBSTITUTE) { format!("{x}'") } else { SUBSTITUTE.to_owned() }
}

/// En antiderivert av `f` (uten integrasjonskonstant).
pub(crate) fn antiderivative(f: &Node, x: &str) -> Result<Node> {
    let mut f = simplify(f)?;
    // `sqrt(h^2)` er `abs(h)`.
    if let Some(rewritten) = radical::square_roots(&f, x) {
        f = simplify(&rewritten)?;
    }
    let result = match attempt(&f, x, 0) {
        Some(found) => found,
        None => match abs::indefinite(&f, x) {
            Some(answer) => answer?,
            None => return Err(CasError::CannotIntegrate),
        },
    };
    if result == Node::Undefined { Err(CasError::CannotIntegrate) } else { Ok(result) }
}

/// Den deriverte av `u` når den er konstant, altså når `u` er lineær i `x`.
fn slope(u: &Node, x: &str) -> Option<Node> {
    let d = simplify(&differentiate(u, x).ok()?).ok()?;
    (!d.depends_on(x) && !d.is_zero()).then_some(d)
}

fn attempt(f: &Node, x: &str, depth: u32) -> Option<Node> {
    if depth > MAX_DEPTH || f.size() > 400 {
        return None;
    }
    if !f.depends_on(x) {
        return Some(node::mul(vec![f.clone(), node::sym(x)]));
    }
    if let Node::Add(terms) = f {
        let each: Option<Vec<Node>> = terms.iter().map(|t| attempt(t, x, depth)).collect();
        if let Some(v) = each {
            return Some(node::add(v));
        }
    }
    if let Node::Mul(factors) = f {
        let (inside, outside): (Vec<Node>, Vec<Node>) =
            factors.iter().cloned().partition(|g| g.depends_on(x));
        if !outside.is_empty() {
            let rest = node::mul(inside);
            let inner = attempt(&rest, x, depth)?;
            return Some(node::mul(vec![node::mul(outside), inner]));
        }
    }
    table(f, x)
        .or_else(|| rational(f, x))
        .or_else(|| expanded(f, x, depth))
        .or_else(|| odd_trig_power(f, x, depth))
        .or_else(|| substitution(f, x, depth))
        .or_else(|| linear_change(f, x, depth))
        .or_else(|| by_parts(f, x, depth))
        .or_else(|| exponential_trig(f, x))
}
