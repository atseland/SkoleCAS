//! Intern kanonisk form og konstruktørene som holder den kanonisk.
//!
//! Alle noder bygges via [`add`], [`mul`], [`pow`] og [`func`]. De slår sammen like ledd og
//! potenser, regner eksakt med brøker og bruker identiteter som alltid gjelder for reelle tall.

use std::collections::{BTreeMap, BTreeSet};

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::arith::{self, frac, int};
use crate::sign::{constant_sign, is_even_integer, is_nonneg, is_positive};

mod functions;
mod powers;
mod products;
mod sums;
pub(crate) use functions::{func, pi_multiple};
pub(crate) use powers::pow;
pub(crate) use products::mul;
pub(crate) use sums::add;

/// Største koeffisient i et produkt.
const MAX_COEFFICIENT_BITS: u64 = 3_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Cn {
    Pi,
    E,
    I,
    Inf,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Node {
    Num(BigRational),
    Const(Cn),
    Sym(String),
    Func(String, Vec<Node>),
    Pow(Box<Node>, Box<Node>),
    /// Produkt. En eventuell tallkoeffisient står først.
    Mul(Vec<Node>),
    Add(Vec<Node>),
    Undefined,
}

pub(crate) fn num(r: BigRational) -> Node {
    Node::Num(r)
}

pub(crate) fn n(i: i64) -> Node {
    Node::Num(int(i))
}

pub(crate) fn ratio(a: i64, b: i64) -> Node {
    Node::Num(frac(a, b))
}

pub(crate) fn sym(name: &str) -> Node {
    Node::Sym(name.to_owned())
}

pub(crate) fn pi() -> Node {
    Node::Const(Cn::Pi)
}

pub(crate) fn e() -> Node {
    Node::Const(Cn::E)
}

pub(crate) fn inf() -> Node {
    Node::Const(Cn::Inf)
}

pub(crate) fn neg(a: Node) -> Node {
    mul(vec![n(-1), a])
}

pub(crate) fn sub(a: Node, b: Node) -> Node {
    add(vec![a, neg(b)])
}

pub(crate) fn div(a: Node, b: Node) -> Node {
    mul(vec![a, pow(b, n(-1))])
}

pub(crate) fn sqrt(a: Node) -> Node {
    pow(a, ratio(1, 2))
}

pub(crate) fn ln(a: Node) -> Node {
    func("ln", vec![a])
}

pub(crate) fn func1(name: &str, a: Node) -> Node {
    func(name, vec![a])
}

impl Node {
    pub(crate) fn as_num(&self) -> Option<&BigRational> {
        match self {
            Node::Num(r) => Some(r),
            _ => None,
        }
    }

    pub(crate) fn is_zero(&self) -> bool {
        matches!(self, Node::Num(r) if r.is_zero())
    }

    pub(crate) fn is_one(&self) -> bool {
        matches!(self, Node::Num(r) if r.is_one())
    }

    pub(crate) fn children(&self) -> Vec<&Node> {
        match self {
            Node::Func(_, a) | Node::Mul(a) | Node::Add(a) => a.iter().collect(),
            Node::Pow(b, x) => vec![b, x],
            _ => Vec::new(),
        }
    }

    pub(crate) fn depends_on(&self, var: &str) -> bool {
        match self {
            Node::Sym(s) => s == var,
            _ => self.children().iter().any(|c| c.depends_on(var)),
        }
    }

    pub(crate) fn symbols(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        self.collect_symbols(&mut out);
        out
    }

    fn collect_symbols(&self, out: &mut BTreeSet<String>) {
        if let Node::Sym(s) = self {
            out.insert(s.clone());
        }
        for c in self.children() {
            c.collect_symbols(out);
        }
    }

    pub(crate) fn has_symbols(&self) -> bool {
        matches!(self, Node::Sym(_)) || self.children().iter().any(|c| c.has_symbols())
    }

    pub(crate) fn any(&self, pred: &dyn Fn(&Node) -> bool) -> bool {
        pred(self) || self.children().iter().any(|c| c.any(pred))
    }

    /// Antall noder, brukt som mål på hvor komplisert et uttrykk er.
    pub(crate) fn size(&self) -> usize {
        1 + self.children().iter().map(|c| c.size()).sum::<usize>()
    }

    /// Bygg noden på nytt med `f` brukt på hvert direkte barn.
    pub(crate) fn map(&self, f: &mut dyn FnMut(&Node) -> Node) -> Node {
        match self {
            Node::Func(name, args) => func(name, args.iter().map(f).collect()),
            Node::Pow(b, x) => {
                let b = f(b);
                let x = f(x);
                pow(b, x)
            }
            Node::Mul(a) => mul(a.iter().map(f).collect()),
            Node::Add(a) => add(a.iter().map(f).collect()),
            other => other.clone(),
        }
    }

    pub(crate) fn subs(&self, var: &str, value: &Node) -> Node {
        match self {
            Node::Sym(s) if s == var => value.clone(),
            _ if !self.depends_on(var) => self.clone(),
            _ => self.map(&mut |c| c.subs(var, value)),
        }
    }

    pub(crate) fn replace(&self, from: &Node, to: &Node) -> Node {
        if self == from { to.clone() } else { self.map(&mut |c| c.replace(from, to)) }
    }
}

/// Del et ledd i tallkoeffisient og resten.
pub(crate) fn split_coeff(node: &Node) -> (BigRational, Node) {
    match node {
        Node::Num(r) => (r.clone(), n(1)),
        Node::Mul(f) => match f.first() {
            Some(Node::Num(c)) => {
                let rest = &f[1..];
                let rest = if rest.len() == 1 { rest[0].clone() } else { Node::Mul(rest.to_vec()) };
                (c.clone(), rest)
            }
            _ => (BigRational::one(), node.clone()),
        },
        _ => (BigRational::one(), node.clone()),
    }
}

fn make_term(c: BigRational, rest: Node) -> Node {
    if rest.is_one() {
        return Node::Num(c);
    }
    if c.is_one() {
        return rest;
    }
    match rest {
        Node::Mul(mut f) => {
            f.insert(0, Node::Num(c));
            Node::Mul(f)
        }
        other => Node::Mul(vec![Node::Num(c), other]),
    }
}

fn has_infinity(node: &Node) -> bool {
    node.any(&|x| *x == Node::Const(Cn::Inf))
}
