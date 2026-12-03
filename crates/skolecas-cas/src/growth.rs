//! Vekstrangering mot uendelig: logaritmer ≪ potenser ≪ eksponentialfunksjoner.
//!
//! Et uttrykk skrives som `f ~ c · e^(Σ a·x^k) · x^p · ln(x)^q` med `c ≠ 0`. Alle regler her
//! gir et bevis; der ledende ledd nuller hverandre ut, eller formen ikke kjennes, er svaret
//! `None`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::node::{self, Cn, Node};
use crate::simplify::{self, simplify};

/// Vekstorden. Den tomme ordenen er konstantene.
#[derive(Debug, Clone, Default)]
struct Order {
    /// `a` i `e^(a·x^k)`, ordnet etter `k > 0`; `a ≠ 0`.
    exponential: BTreeMap<BigRational, Node>,
    power: BigRational,
    log: BigRational,
}

impl Order {
    fn power(p: BigRational) -> Order {
        Order { power: p, ..Order::default() }
    }

    fn times(mut self, other: &Order) -> Option<Order> {
        for (k, a) in &other.exponential {
            let sum = match self.exponential.get(k) {
                Some(b) => simplify(&node::add(vec![a.clone(), b.clone()])).ok()?,
                None => a.clone(),
            };
            match simplify::sign(&sum)? {
                0 => self.exponential.remove(k),
                _ => self.exponential.insert(k.clone(), sum),
            };
        }
        self.power += &other.power;
        self.log += &other.log;
        Some(self)
    }

    fn raised(&self, r: &BigRational) -> Option<Order> {
        if r.is_zero() {
            return Some(Order::default());
        }
        let exponential = self
            .exponential
            .iter()
            .map(|(k, a)| {
                Some((k.clone(), simplify(&node::mul(vec![node::num(r.clone()), a.clone()])).ok()?))
            })
            .collect::<Option<_>>()?;
        Some(Order { exponential, power: &self.power * r, log: &self.log * r })
    }

    fn compare(&self, other: &Order) -> Option<Ordering> {
        let degrees: BTreeSet<&BigRational> =
            self.exponential.keys().chain(other.exponential.keys()).collect();
        for k in degrees.into_iter().rev() {
            let at = |o: &Order| o.exponential.get(k).cloned().unwrap_or_else(|| node::n(0));
            let difference = simplify(&node::sub(at(self), at(other))).ok()?;
            match simplify::sign(&difference)? {
                0 => {}
                s => return Some(s.cmp(&0)),
            }
        }
        Some(self.power.cmp(&other.power).then_with(|| self.log.cmp(&other.log)))
    }
}

/// Ledende ledd: orden og en konstant koeffisient med kjent fortegn, ulik null.
#[derive(Debug, Clone)]
struct Lead {
    order: Order,
    coefficient: Node,
    sign: i8,
}

impl Lead {
    fn new(order: Order, coefficient: Node) -> Option<Lead> {
        let coefficient = simplify(&coefficient).ok()?;
        if coefficient.has_symbols()
            || coefficient.any(&|x| matches!(x, Node::Const(Cn::I | Cn::Inf)))
        {
            return None;
        }
        let sign = simplify::sign(&coefficient).filter(|s| *s != 0)?;
        Some(Lead { order, coefficient, sign })
    }
}

fn is_variable(n: &Node, x: &str) -> bool {
    matches!(n, Node::Sym(s) if s == x)
}

/// `a·x^k` med konstant `a`: `(a, k)`.
fn monomial(n: &Node, x: &str) -> Option<(Node, BigRational)> {
    let factors = match n {
        Node::Mul(f) => f.clone(),
        other => vec![other.clone()],
    };
    let mut constants = Vec::new();
    let mut degree = BigRational::zero();
    for f in factors {
        if !f.depends_on(x) {
            constants.push(f);
        } else if is_variable(&f, x) {
            degree += BigRational::one();
        } else {
            let Node::Pow(b, e) = &f else { return None };
            if !is_variable(b, x) {
                return None;
            }
            degree += e.as_num()?;
        }
    }
    Some((node::mul(constants), degree))
}

/// `base^exponent` med konstant, positivt grunntall.
fn exponential(base: &Node, exponent: &Node, x: &str) -> Option<Lead> {
    if base.has_symbols() || simplify::sign(base) != Some(1) {
        return None;
    }
    let scale = node::ln(base.clone());
    let terms = match simplify::expand(exponent).ok()? {
        Node::Add(t) => t,
        other => vec![other],
    };
    let mut order = Order::default();
    let mut offset = Vec::new();
    for term in terms {
        if !term.depends_on(x) {
            offset.push(term);
            continue;
        }
        let (c, rest) = node::split_coeff(&term);
        if *base == node::e()
            && matches!(&rest, Node::Func(n, a) if n == "ln" && is_variable(&a[0], x))
        {
            order.power += c;
            continue;
        }
        let (a, k) = monomial(&term, x)?;
        if a.has_symbols() {
            return None;
        }
        // Ledd med negativ grad går mot null og endrer ikke den ledende formen.
        if k.is_positive() {
            let a = node::mul(vec![a, scale.clone()]);
            order = order.times(&Order {
                exponential: BTreeMap::from([(k, simplify(&a).ok()?)]),
                ..Order::default()
            })?;
        }
    }
    Lead::new(order, node::pow(base.clone(), node::add(offset)))
}

/// `ln u`, delt på `ln b` for andre grunntall.
fn logarithm(u: &Node, x: &str, depth: u32) -> Option<Lead> {
    let inner = lead(u, x, depth)?;
    if inner.sign < 0 {
        return None;
    }
    if let Some((k, a)) = inner.order.exponential.last_key_value() {
        return Lead::new(Order::power(k.clone()), a.clone());
    }
    if !inner.order.power.is_zero() {
        let order = Order { log: BigRational::one(), ..Order::default() };
        return Lead::new(order, node::num(inner.order.power.clone()));
    }
    if !inner.order.log.is_zero() {
        // `ln(ln x)` har en orden vi ikke regner med.
        return None;
    }
    Lead::new(Order::default(), node::ln(inner.coefficient))
}

fn lead(f: &Node, x: &str, depth: u32) -> Option<Lead> {
    if depth > 40 || crate::budget::charge(20) {
        return None;
    }
    let go = |g: &Node| lead(g, x, depth + 1);
    if !f.depends_on(x) {
        return Lead::new(Order::default(), f.clone());
    }
    match f {
        Node::Sym(_) => Lead::new(Order::power(BigRational::one()), node::n(1)),
        Node::Mul(factors) => {
            let mut order = Order::default();
            let mut coefficients = Vec::new();
            for g in factors {
                let l = go(g)?;
                order = order.times(&l.order)?;
                coefficients.push(l.coefficient);
            }
            Lead::new(order, node::mul(coefficients))
        }
        Node::Add(terms) => {
            let leads: Vec<Lead> = terms.iter().map(go).collect::<Option<_>>()?;
            let mut top = leads.first()?.order.clone();
            for l in &leads {
                if l.order.compare(&top)? == Ordering::Greater {
                    top = l.order.clone();
                }
            }
            let mut sum = Vec::new();
            for l in &leads {
                if l.order.compare(&top)? == Ordering::Equal {
                    sum.push(l.coefficient.clone());
                }
            }
            Lead::new(top, node::add(sum))
        }
        Node::Pow(b, e) if !e.depends_on(x) => {
            let r = e.as_num()?;
            let l = go(b)?;
            if l.sign < 0 && !r.is_integer() {
                return None;
            }
            Lead::new(l.order.raised(r)?, node::pow(l.coefficient, (**e).clone()))
        }
        Node::Pow(b, e) if !b.depends_on(x) => exponential(b, e, x),
        Node::Func(name, args) => match (name.as_str(), args.as_slice()) {
            ("ln", [u]) => logarithm(u, x, depth + 1),
            ("lg", [u]) => {
                let l = logarithm(u, x, depth + 1)?;
                Lead::new(l.order, node::div(l.coefficient, node::ln(node::n(10))))
            }
            ("log", [b, u]) if !b.depends_on(x) => {
                let l = logarithm(u, x, depth + 1)?;
                Lead::new(l.order, node::div(l.coefficient, node::ln(b.clone())))
            }
            ("atan", [u]) => {
                let l = go(u)?;
                (l.order.compare(&Order::default())? == Ordering::Greater).then_some(())?;
                let half = node::mul(vec![node::ratio(i64::from(l.sign), 2), node::pi()]);
                Lead::new(Order::default(), half)
            }
            _ => None,
        },
        _ => None,
    }
}

/// `f(x)` eller `f(-x)`, så retningen alltid er mot `+∞`.
fn upward(f: &Node, x: &str, positive: bool) -> Node {
    if positive { f.clone() } else { f.subs(x, &node::neg(node::sym(x))) }
}

/// Grensen mot `±∞` ut fra ledende ledd.
pub(crate) fn limit(f: &Node, x: &str, positive: bool) -> Option<Node> {
    let l = lead(&upward(f, x, positive), x, 0)?;
    Some(match l.order.compare(&Order::default())? {
        Ordering::Less => node::n(0),
        Ordering::Equal => l.coefficient,
        Ordering::Greater if l.sign > 0 => node::inf(),
        Ordering::Greater => node::neg(node::inf()),
    })
}

/// Fortegnet `f` til slutt får mot `±∞`, når ledende ledd viser det.
pub(crate) fn eventual_sign(f: &Node, x: &str, positive: bool) -> Option<i8> {
    lead(&upward(f, x, positive), x, 0).map(|l| l.sign)
}
