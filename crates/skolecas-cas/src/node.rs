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

/// Største koeffisient i et produkt.
const MAX_COEFFICIENT_BITS: u64 = 3_000_000;
/// Største heltall det regnes fakultet av.
const MAX_FACTORIAL: i64 = 1000;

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

/// Sum i kanonisk form.
pub(crate) fn add(terms: Vec<Node>) -> Node {
    let mut flat = Vec::with_capacity(terms.len());
    let mut stack: Vec<Node> = terms.into_iter().rev().collect();
    while let Some(t) = stack.pop() {
        match t {
            Node::Add(inner) => stack.extend(inner.into_iter().rev()),
            Node::Undefined => return Node::Undefined,
            other => flat.push(other),
        }
    }
    let mut infinity: Option<bool> = None;
    let mut map: BTreeMap<Node, BigRational> = BTreeMap::new();
    for t in flat {
        let (c, rest) = split_coeff(&t);
        if rest == inf() {
            let positive = c.is_positive();
            if infinity.is_some_and(|p| p != positive) {
                return Node::Undefined;
            }
            infinity = Some(positive);
            continue;
        }
        *map.entry(rest).or_insert_with(BigRational::zero) += c;
    }
    if let Some(positive) = infinity {
        return if positive { inf() } else { Node::Mul(vec![n(-1), inf()]) };
    }
    let mut out: Vec<Node> =
        map.into_iter().filter(|(_, c)| !c.is_zero()).map(|(r, c)| make_term(c, r)).collect();
    match out.len() {
        0 => n(0),
        1 => out.pop().expect("ett ledd"),
        _ => {
            out.sort();
            Node::Add(out)
        }
    }
}

fn is_radical_number(base: &Node, exp: &Node) -> Option<(BigInt, BigInt, u32)> {
    let (Node::Num(b), Node::Num(x)) = (base, exp) else { return None };
    if x.is_integer() || !b.is_integer() || !b.is_positive() {
        return None;
    }
    Some((b.numer().clone(), x.numer().clone(), x.denom().to_u32()?))
}

/// Legg faktorene i et delprodukt til resultatet, med tallene samlet i koeffisienten.
fn absorb(factors: Vec<Node>, coeff: &mut BigRational, out: &mut Vec<Node>) {
    for f in factors {
        match f {
            Node::Num(r) => *coeff *= r,
            other => out.push(other),
        }
    }
}

/// Produkt i kanonisk form.
pub(crate) fn mul(factors: Vec<Node>) -> Node {
    mul_depth(factors, 0)
}

fn mul_depth(factors: Vec<Node>, depth: u8) -> Node {
    let mut coeff = BigRational::one();
    let mut bases: BTreeMap<Node, Vec<Node>> = BTreeMap::new();
    let mut infinite = false;
    let mut stack: Vec<Node> = factors.into_iter().rev().collect();
    while let Some(f) = stack.pop() {
        match f {
            Node::Mul(inner) => stack.extend(inner.into_iter().rev()),
            Node::Undefined => return Node::Undefined,
            Node::Num(r) => coeff *= r,
            Node::Const(Cn::Inf) => infinite = true,
            Node::Pow(b, x) => bases.entry(*b).or_default().push(*x),
            other => bases.entry(other).or_default().push(n(1)),
        }
    }
    if infinite {
        if coeff.is_zero() {
            return Node::Undefined;
        }
        let known =
            bases.iter().all(|(b, x)| is_positive(b) && x.iter().all(|k| k.as_num().is_some()));
        if known {
            let s = if coeff.is_negative() { -1 } else { 1 };
            return if s == 1 { inf() } else { Node::Mul(vec![n(-1), inf()]) };
        }
    }
    if coeff.is_zero() {
        return n(0);
    }
    let bits = coeff.numer().bits() + coeff.denom().bits();
    if bits > MAX_COEFFICIENT_BITS || crate::budget::charge(1 + bits / 4096) {
        crate::budget::exhaust();
        return Node::Undefined;
    }
    if infinite {
        // Fortegnet er ukjent: behold produktet slik det er.
        bases.entry(Node::Const(Cn::Inf)).or_default().push(n(1));
    }
    let mut out: Vec<Node> = Vec::new();
    // Tallrøtter med samme rotindeks slås sammen: √2·√3 = √6.
    let mut radicals: BTreeMap<u32, Vec<(BigInt, BigInt)>> = BTreeMap::new();
    let mut again = false;
    for (base, mut exps) in bases {
        let exponent = if exps.len() == 1 { exps.pop().expect("en") } else { add(exps) };
        let p = pow(base, exponent);
        match p {
            Node::Undefined => return Node::Undefined,
            Node::Num(r) => coeff *= r,
            Node::Mul(inner) => {
                again = true;
                absorb(inner, &mut coeff, &mut out);
            }
            Node::Pow(b, x) => match is_radical_number(&b, &x) {
                Some((base, p, q)) => radicals.entry(q).or_default().push((base, p)),
                None => out.push(Node::Pow(b, x)),
            },
            other => out.push(other),
        }
    }
    for (q, list) in radicals {
        if list.len() == 1 {
            let (b, p) = &list[0];
            out.push(Node::Pow(
                Box::new(num(BigRational::from_integer(b.clone()))),
                Box::new(num(BigRational::new(p.clone(), BigInt::from(q)))),
            ));
            continue;
        }
        let mut product = BigInt::one();
        for (b, p) in &list {
            let p = p.to_usize().unwrap_or(1);
            product *= num_traits::pow(b.clone(), p);
        }
        let merged = pow(num(BigRational::from_integer(product)), ratio(1, i64::from(q)));
        match merged {
            Node::Num(r) => coeff *= r,
            Node::Mul(inner) => {
                again = true;
                absorb(inner, &mut coeff, &mut out);
            }
            other => out.push(other),
        }
    }
    if again && depth < 4 {
        out.push(Node::Num(coeff));
        return mul_depth(out, depth + 1);
    }
    if coeff.is_zero() {
        return n(0);
    }
    out.sort();
    if out.is_empty() {
        return Node::Num(coeff);
    }
    if out.len() == 1 {
        if coeff.is_one() {
            return out.pop().expect("en faktor");
        }
        // Et tall ganger en sum ganges inn: 2(x + 1) = 2x + 2.
        if let Node::Add(terms) = &out[0] {
            let c = Node::Num(coeff);
            return add(terms.iter().map(|t| mul(vec![c.clone(), t.clone()])).collect());
        }
    }
    if !coeff.is_one() {
        out.insert(0, Node::Num(coeff));
    }
    Node::Mul(out)
}

pub(crate) fn is_positive(node: &Node) -> bool {
    match node {
        Node::Num(r) => r.is_positive(),
        Node::Const(c) => matches!(c, Cn::Pi | Cn::E),
        Node::Pow(b, x) => {
            (is_positive(b) && !x.any(&|v| *v == Node::Const(Cn::I)))
                || (is_even_integer(x) && is_positive(b))
        }
        Node::Mul(f) => f.iter().all(is_positive),
        Node::Add(t) => {
            t.iter().any(is_positive) && t.iter().all(|x| is_positive(x) || is_nonneg(x))
        }
        _ => false,
    }
}

pub(crate) fn is_nonneg(node: &Node) -> bool {
    match node {
        Node::Num(r) => !r.is_negative(),
        Node::Func(name, _) => name == "abs",
        Node::Pow(b, x) => {
            is_positive(node)
                || is_even_integer(x)
                || x.as_num().is_some_and(|r| r.denom().is_even())
                || (is_nonneg(b) && x.as_num().is_some_and(|r| r.is_positive()))
        }
        Node::Mul(f) => f.iter().all(is_nonneg),
        Node::Add(t) => t.iter().all(is_nonneg),
        _ => is_positive(node),
    }
}

fn is_even_integer(x: &Node) -> bool {
    x.as_num().is_some_and(|r| r.is_integer() && r.numer().is_even())
}

fn raw_pow(b: Node, x: Node) -> Node {
    Node::Pow(Box::new(b), Box::new(x))
}

/// Potens i kanonisk form.
pub(crate) fn pow(base: Node, exp: Node) -> Node {
    if base == Node::Undefined || exp == Node::Undefined {
        return Node::Undefined;
    }
    if exp.is_zero() {
        return n(1);
    }
    if exp.is_one() {
        return base;
    }
    if base.is_one() {
        return n(1);
    }
    if base == inf() {
        return match exp.as_num() {
            Some(r) if r.is_positive() => inf(),
            Some(_) => n(0),
            None => raw_pow(base, exp),
        };
    }
    if exp == inf() || split_coeff(&exp).1 == inf() {
        let up = split_coeff(&exp).0.is_positive();
        let big = match &base {
            Node::Num(b) if b.is_positive() => Some(*b > BigRational::one()),
            Node::Const(Cn::E | Cn::Pi) => Some(true),
            _ => None,
        };
        return match big {
            Some(big) if big == up => inf(),
            Some(_) => n(0),
            None => raw_pow(base, exp),
        };
    }
    if base.is_zero() {
        return match exp.as_num() {
            Some(r) if r.is_positive() => n(0),
            Some(_) => Node::Undefined,
            None => raw_pow(base, exp),
        };
    }
    match &exp {
        Node::Num(x) if x.is_integer() => pow_integer(base, x.clone()),
        Node::Num(x) => pow_fraction(base, x.clone()),
        _ => pow_symbolic(base, exp),
    }
}

fn pow_integer(base: Node, x: BigRational) -> Node {
    let k = arith::to_i64(&x);
    match base {
        Node::Num(b) => match k.and_then(|k| arith::pow_int(&b, k)) {
            Some(r) => num(r),
            None => raw_pow(num(b), num(x)),
        },
        Node::Const(Cn::I) => {
            let m = x.numer().mod_floor(&BigInt::from(4)).to_u8().unwrap_or(0);
            match m {
                0 => n(1),
                1 => Node::Const(Cn::I),
                2 => n(-1),
                _ => Node::Mul(vec![n(-1), Node::Const(Cn::I)]),
            }
        }
        // (b^c)^k = b^(ck) gjelder alltid for heltall k.
        Node::Pow(b, c) => pow(*b, mul(vec![*c, num(x)])),
        Node::Mul(f) => mul(f.into_iter().map(|f| pow(f, num(x.clone()))).collect()),
        Node::Func(name, args) if name == "abs" && x.numer().is_even() => {
            pow(args.into_iter().next().unwrap_or(Node::Undefined), num(x))
        }
        other => {
            // (√a)^2 inne i en sum håndteres av nodene selv; summer ekspanderes ikke her.
            raw_pow(other, num(x))
        }
    }
}

/// `b^x` for brøk `x` og positivt brøktall `b`.
fn numeric_root(b: &BigRational, x: &BigRational) -> Option<Node> {
    let k = x.floor();
    let f = x - &k;
    let q = f.denom().to_u32().filter(|q| *q <= 64)?;
    let p = f.numer().to_usize()?;
    let whole = arith::pow_int(b, arith::to_i64(&k)?)?;
    // (a/c)^(p/q) = (a^p · c^(q-p))^(1/q) / c
    if b.numer().bits() + b.denom().bits() > 2000 {
        return None;
    }
    let radicand =
        num_traits::pow(b.numer().clone(), p) * num_traits::pow(b.denom().clone(), q as usize - p);
    let (outside, inside, index) = arith::extract_root(&radicand, q);
    let coeff = whole * BigRational::new(outside, b.denom().clone());
    if inside.is_one() || index == 1 {
        return Some(num(coeff * BigRational::from_integer(inside)));
    }
    let root = raw_pow(
        num(BigRational::from_integer(inside)),
        num(BigRational::new(BigInt::one(), BigInt::from(index))),
    );
    Some(if coeff.is_one() { root } else { Node::Mul(vec![num(coeff), root]) })
}

fn pow_fraction(base: Node, x: BigRational) -> Node {
    let odd_root = x.denom().is_odd();
    match base {
        Node::Num(b) => {
            if b.is_negative() {
                if odd_root {
                    let sign = if x.numer().is_odd() { -1 } else { 1 };
                    return mul(vec![n(sign), pow(num(-b), num(x))]);
                }
                if *x.denom() == BigInt::from(2) {
                    let k = BigRational::from_integer(x.numer().clone());
                    return mul(vec![pow_integer(Node::Const(Cn::I), k), pow(num(-b), num(x))]);
                }
                return raw_pow(num(b), num(x));
            }
            numeric_root(&b, &x).unwrap_or_else(|| raw_pow(num(b), num(x)))
        }
        Node::Pow(b, c) => {
            if is_positive(&b) {
                return pow(*b, mul(vec![*c, num(x)]));
            }
            if let Some(cr) = c.as_num().cloned() {
                let product = &cr * &x;
                if cr.is_integer() && cr.numer().is_even() {
                    // (u^2k)^x = |u|^(2kx)
                    if product.is_integer() && product.numer().is_even() {
                        return pow(*b, num(product));
                    }
                    return pow(func1("abs", *b), num(product));
                }
                if cr.is_integer() && odd_root {
                    return pow(*b, num(product));
                }
                if !cr.is_integer() && cr.denom().is_even() {
                    return pow(*b, num(product));
                }
            }
            raw_pow(Node::Pow(b, c), num(x))
        }
        Node::Mul(f) => {
            // Faktorer som aldri er negative kan tas ut av roten.
            let mut outside = Vec::new();
            let mut inside = Vec::new();
            for factor in f {
                match &factor {
                    Node::Num(c) if c.is_negative() => {
                        if *c != int(-1) {
                            outside.push(pow(num(-c.clone()), num(x.clone())));
                        }
                        inside.push(n(-1));
                    }
                    _ if is_nonneg(&factor) => outside.push(pow(factor, num(x.clone()))),
                    Node::Pow(_, c) if is_even_integer(c) => {
                        outside.push(pow(factor, num(x.clone())))
                    }
                    _ => inside.push(factor),
                }
            }
            if outside.is_empty() {
                let inner = if inside.len() == 1 { inside.remove(0) } else { Node::Mul(inside) };
                return raw_pow(inner, num(x));
            }
            let inner = mul(inside);
            outside.push(match inner {
                Node::Num(r) => pow(num(r), num(x)),
                other => raw_pow(other, num(x)),
            });
            mul(outside)
        }
        other => raw_pow(other, num(x)),
    }
}

/// Er `u` på formen `c·ln(v)` (eller `lg`/`log`) med logaritme i grunntallet `base`?
fn as_log_term(base: &Node, term: &Node) -> Option<(Node, BigRational)> {
    let (c, rest) = split_coeff(term);
    let matches = |name: &str, args: &[Node]| -> Option<Node> {
        match (name, args) {
            ("ln", [v]) if *base == e() => Some(v.clone()),
            ("lg", [v]) if *base == n(10) => Some(v.clone()),
            ("log", [b, v]) if b == base => Some(v.clone()),
            _ => None,
        }
    };
    if let Node::Func(name, args) = &rest {
        return matches(name, args).map(|v| (v, c));
    }
    // b^(ln v / ln b) = v
    if let Node::Mul(f) = &rest
        && let [a, b] = f.as_slice()
    {
        for (x, y) in [(a, b), (b, a)] {
            if let (Node::Func(name, args), Node::Pow(d, k)) = (x, y)
                && name == "ln"
                && **k == n(-1)
                && **d == Node::Func("ln".into(), vec![base.clone()])
            {
                return Some((args[0].clone(), c));
            }
        }
    }
    None
}

fn pow_symbolic(base: Node, exp: Node) -> Node {
    if matches!(base, Node::Const(Cn::E) | Node::Num(_)) {
        if let Some((v, c)) = as_log_term(&base, &exp) {
            return pow(v, num(c));
        }
        if let Node::Add(terms) = &exp {
            let mut factors = Vec::new();
            let mut rest = Vec::new();
            for t in terms {
                match as_log_term(&base, t) {
                    Some((v, c)) => factors.push(pow(v, num(c))),
                    None => rest.push(t.clone()),
                }
            }
            if !factors.is_empty() {
                factors.push(pow(base, add(rest)));
                return mul(factors);
            }
        }
    }
    match base {
        Node::Pow(b, c) if is_positive(&b) => pow(*b, mul(vec![*c, exp])),
        other => raw_pow(other, exp),
    }
}

/// `k` når uttrykket er `k·π`.
pub(crate) fn pi_multiple(node: &Node) -> Option<BigRational> {
    if node.is_zero() {
        return Some(BigRational::zero());
    }
    let (c, rest) = split_coeff(node);
    (rest == pi()).then_some(c)
}

/// `sin(m·π/12)` for vinklene i tabellen.
fn sin_table(m: i64) -> Option<Node> {
    let m = m.rem_euclid(24);
    if m >= 12 {
        return sin_table(m - 12).map(neg);
    }
    let m = if m > 6 { 12 - m } else { m };
    Some(match m {
        0 => n(0),
        2 => ratio(1, 2),
        3 => mul(vec![ratio(1, 2), sqrt(n(2))]),
        4 => mul(vec![ratio(1, 2), sqrt(n(3))]),
        6 => n(1),
        _ => return None,
    })
}

fn tan_table(m: i64) -> Option<Node> {
    let m = m.rem_euclid(12);
    if m > 6 {
        return tan_table(12 - m).map(neg);
    }
    Some(match m {
        0 => n(0),
        2 => mul(vec![ratio(1, 3), sqrt(n(3))]),
        3 => n(1),
        4 => sqrt(n(3)),
        6 => Node::Undefined,
        _ => return None,
    })
}

fn twelfths(arg: &Node) -> Option<i64> {
    let m = pi_multiple(arg)? * int(12);
    if !m.is_integer() {
        return None;
    }
    (m.numer().mod_floor(&BigInt::from(24))).to_i64()
}

fn trig(name: &str, arg: &Node) -> Option<Node> {
    let m = twelfths(arg)?;
    match name {
        "sin" => sin_table(m),
        "cos" => sin_table(m + 6),
        "tan" => tan_table(m),
        "cot" => tan_table(6 - m),
        "sec" => sin_table(m + 6).map(|v| pow(v, n(-1))),
        "csc" => sin_table(m).map(|v| pow(v, n(-1))),
        _ => None,
    }
}

fn inverse_trig(name: &str, arg: &Node) -> Option<Node> {
    // Vinkler i enheter av π/12.
    let candidates: &[i64] = match name {
        "asin" => &[-6, -4, -3, -2, 0, 2, 3, 4, 6],
        "acos" => &[0, 2, 3, 4, 6, 8, 9, 10, 12],
        "atan" => &[-4, -3, -2, 0, 2, 3, 4],
        _ => return None,
    };
    for &m in candidates {
        let value = match name {
            "asin" => sin_table(m),
            "acos" => sin_table(m + 6),
            _ => tan_table(m),
        };
        let value = value?;
        let matches = value == *arg
            // √3/3 skrives også 1/√3, som gir samme kanoniske form.
            || (value.is_zero() && arg.is_zero());
        if matches {
            return Some(mul(vec![ratio(m, 12), pi()]));
        }
    }
    None
}

fn natural_log(a: Node) -> Node {
    let opaque = |a: Node| Node::Func("ln".into(), vec![a]);
    match a {
        Node::Num(r) => {
            if r.is_one() {
                n(0)
            } else if r.is_zero() {
                Node::Undefined
            } else if r.is_negative() {
                opaque(num(r))
            } else if let Some((base, k)) = arith::perfect_power(&r) {
                mul(vec![n(k), natural_log(num(base))])
            } else if r.numer().is_one() {
                neg(natural_log(num(r.recip())))
            } else {
                opaque(num(r))
            }
        }
        Node::Const(Cn::E) => n(1),
        Node::Const(Cn::Inf) => inf(),
        Node::Pow(b, x) => {
            if *b == e() {
                *x
            } else if is_positive(&b) {
                mul(vec![*x, natural_log(*b)])
            } else {
                opaque(Node::Pow(b, x))
            }
        }
        Node::Mul(f) if f.contains(&e()) || f.iter().any(is_exp_e) => {
            if f.iter().all(is_positive) {
                add(f.into_iter().map(natural_log).collect())
            } else {
                opaque(Node::Mul(f))
            }
        }
        other => opaque(other),
    }
}

fn is_exp_e(node: &Node) -> bool {
    matches!(node, Node::Pow(b, _) if **b == e())
}

fn logarithm(base: Node, x: Node) -> Node {
    if base == e() {
        return natural_log(x);
    }
    if let (Some(b), Some(v)) = (base.as_num(), x.as_num()) {
        if let Some(r) = arith::exact_log(b, v) {
            return num(r);
        }
        if v.is_zero() {
            return Node::Undefined;
        }
    }
    if x.is_one() {
        return n(0);
    }
    if x == base {
        return n(1);
    }
    if let Node::Pow(b, k) = &x
        && **b == base
    {
        return (**k).clone();
    }
    if base == n(10) {
        Node::Func("lg".into(), vec![x])
    } else {
        Node::Func("log".into(), vec![base, x])
    }
}

fn integers(args: &[Node]) -> Option<Vec<BigInt>> {
    args.iter().map(|a| a.as_num().filter(|r| r.is_integer()).map(|r| r.numer().clone())).collect()
}

fn factorial(k: i64) -> BigInt {
    (2..=k).fold(BigInt::one(), |acc, i| acc * i)
}

fn combinatorics(name: &str, args: &[Node]) -> Option<Node> {
    let v = integers(args)?;
    match (name, v.as_slice()) {
        ("factorial", [k]) => {
            let k = k.to_i64().filter(|k| (0..=MAX_FACTORIAL).contains(k))?;
            Some(num(BigRational::from_integer(factorial(k))))
        }
        ("nCr" | "binom" | "nPr", [a, b]) => {
            let a = a.to_i64().filter(|k| (0..=MAX_FACTORIAL).contains(k))?;
            let b = b.to_i64().filter(|k| *k >= 0)?;
            if b > a {
                return Some(n(0));
            }
            let mut r = factorial(a) / factorial(a - b);
            if name != "nPr" {
                r /= factorial(b);
            }
            Some(num(BigRational::from_integer(r)))
        }
        ("gcd", [_, ..]) => {
            Some(num(BigRational::from_integer(v.iter().fold(BigInt::zero(), |g, x| g.gcd(x)))))
        }
        ("lcm", [_, ..]) => {
            Some(num(BigRational::from_integer(v.iter().fold(BigInt::one(), |g, x| g.lcm(x)))))
        }
        _ => None,
    }
}

/// Funksjonskall i kanonisk form.
pub(crate) fn func(name: &str, mut args: Vec<Node>) -> Node {
    if args.contains(&Node::Undefined) {
        return Node::Undefined;
    }
    match (name, args.len()) {
        ("sqrt", 1) => return sqrt(args.remove(0)),
        ("cbrt", 1) => return pow(args.remove(0), ratio(1, 3)),
        ("root", 2) => {
            let k = args.remove(1);
            return pow(args.remove(0), pow(k, n(-1)));
        }
        ("exp", 1) => return pow(e(), args.remove(0)),
        ("ln", 1) => return natural_log(args.remove(0)),
        ("lg" | "log10", 1) | ("log", 1) => return logarithm(n(10), args.remove(0)),
        ("log2", 1) => return logarithm(n(2), args.remove(0)),
        ("log", 2) => {
            let x = args.remove(1);
            return logarithm(args.remove(0), x);
        }
        _ => {}
    }
    if let Some(v) = combinatorics(name, &args) {
        return v;
    }
    if args.len() == 1 {
        let a = &args[0];
        let (c, rest) = split_coeff(a);
        let negative = c.is_negative();
        match name {
            "sin" | "cos" | "tan" | "cot" | "sec" | "csc" => {
                if let Some(v) = trig(name, a) {
                    return v;
                }
                let inverse = match name {
                    "sin" => "asin",
                    "cos" => "acos",
                    "tan" => "atan",
                    _ => "",
                };
                if let Node::Func(inner, v) = a
                    && inner == inverse
                    && v.len() == 1
                {
                    return v[0].clone();
                }
                if negative {
                    let flipped = func1(name, make_term(-c, rest));
                    return if matches!(name, "cos" | "sec") { flipped } else { neg(flipped) };
                }
            }
            "asin" | "acos" | "atan" => {
                if let Some(v) = inverse_trig(name, a) {
                    return v;
                }
                if negative && name != "acos" {
                    return neg(func1(name, make_term(-c, rest)));
                }
            }
            "sinh" | "tanh" | "asinh" | "atanh" => {
                if a.is_zero() {
                    return n(0);
                }
                if negative {
                    return neg(func1(name, make_term(-c, rest)));
                }
            }
            "cosh" => {
                if a.is_zero() {
                    return n(1);
                }
                if negative {
                    return func1(name, make_term(-c, rest));
                }
            }
            "abs" => {
                if is_nonneg(a) {
                    return a.clone();
                }
                if let Node::Num(r) = a {
                    return num(r.abs());
                }
                if !a.has_symbols()
                    && !a.any(&|x| matches!(x, Node::Const(Cn::I | Cn::Inf)))
                    && let Some(v) = crate::numeric::value(a)
                    && v.abs() > 1e-9
                {
                    return if v > 0.0 { a.clone() } else { neg(a.clone()) };
                }
                if *a == Node::Const(Cn::I) {
                    return n(1);
                }
                if negative {
                    return func1(name, make_term(-c, rest));
                }
                if !c.is_one() {
                    return mul(vec![num(c), func1(name, rest)]);
                }
            }
            "floor" | "ceil" | "round" | "sign" => {
                if let Node::Num(r) = a {
                    return match name {
                        "floor" => num(r.floor()),
                        "ceil" => num(r.ceil()),
                        "round" => num(r.round()),
                        _ if r.is_zero() => n(0),
                        _ => num(r.signum()),
                    };
                }
            }
            _ => {}
        }
    }
    if matches!(name, "min" | "max")
        && !args.is_empty()
        && args.iter().all(|a| a.as_num().is_some())
    {
        let it = args.iter().filter_map(|a| a.as_num().cloned());
        let v = if name == "min" { it.min() } else { it.max() };
        return num(v.expect("ikke tom"));
    }
    if name == "mod"
        && let [Node::Num(a), Node::Num(b)] = args.as_slice()
    {
        if b.is_zero() {
            return Node::Undefined;
        }
        let m = b.abs();
        return num(a - &m * (a / &m).floor());
    }
    Node::Func(name.to_owned(), args)
}
