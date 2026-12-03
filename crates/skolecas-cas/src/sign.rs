//! Fortegn bevist ut fra formen på et uttrykk, i to styrker:
//!
//! - [`is_positive`] og [`is_nonneg`] ser bare på formen. De brukes av de kanoniske
//!   konstruktørene i [`crate::node`], som ikke kan regne ut verdier.
//! - [`positive`], [`negative`], [`nonneg`], [`nonpos`] og [`nonzero`] bruker i tillegg
//!   antakelser om symbolene og verdien til konstante uttrykk.

use num_integer::Integer;
use num_traits::Signed;

use crate::condition::{Assumptions, Sign};
use crate::node::{Cn, Node};
use crate::simplify;

// ---- Ut fra formen alene ---------------------------------------------------------------------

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

pub(crate) fn is_even_integer(x: &Node) -> bool {
    x.as_num().is_some_and(|r| r.is_integer() && r.numer().is_even())
}

// ---- Med antakelser og konstante verdier ------------------------------------------------------

pub(crate) fn constant_sign(n: &Node) -> Option<i8> {
    if n.has_symbols() || n.any(&|x| matches!(x, Node::Const(Cn::I | Cn::Inf))) {
        return None;
    }
    simplify::sign(n)
}

pub(crate) fn integer_exponent(x: &Node) -> Option<bool> {
    let r = x.as_num().filter(|r| r.is_integer())?;
    Some(Integer::is_even(r.numer()))
}

/// Fortegnet til et produkt der hver faktor har kjent fortegn: antall negative faktorer.
fn negatives(
    factors: &[Node],
    a: &Assumptions,
    up: fn(&Node, &Assumptions) -> bool,
    down: fn(&Node, &Assumptions) -> bool,
) -> Option<usize> {
    let mut count = 0;
    for f in factors {
        if down(f, a) {
            count += 1;
        } else if !up(f, a) {
            return None;
        }
    }
    Some(count)
}

pub(crate) fn positive(n: &Node, a: &Assumptions) -> bool {
    match n {
        Node::Num(r) => r.is_positive(),
        Node::Const(c) => matches!(c, Cn::Pi | Cn::E),
        Node::Sym(s) => a.has(s, &[Sign::Positive]),
        Node::Mul(f) => negatives(f, a, positive, negative).is_some_and(|k| k % 2 == 0),
        Node::Add(t) => {
            t.iter().all(|x| nonneg(x, a)) && t.iter().any(|x| positive(x, a))
                || constant_sign(n) == Some(1)
        }
        Node::Pow(b, x) => {
            let real = !x.any(&|v| *v == Node::Const(Cn::I));
            (real && positive(b, a))
                || (integer_exponent(x) == Some(true) && nonzero(b, a))
                || constant_sign(n) == Some(1)
        }
        Node::Func(name, args) => {
            (name == "abs" && args.len() == 1 && nonzero(&args[0], a))
                || constant_sign(n) == Some(1)
        }
        Node::Undefined => false,
    }
}

pub(crate) fn negative(n: &Node, a: &Assumptions) -> bool {
    match n {
        Node::Num(r) => r.is_negative(),
        Node::Sym(s) => a.has(s, &[Sign::Negative]),
        Node::Mul(f) => negatives(f, a, positive, negative).is_some_and(|k| k % 2 == 1),
        Node::Add(t) => {
            t.iter().all(|x| nonpos(x, a)) && t.iter().any(|x| negative(x, a))
                || constant_sign(n) == Some(-1)
        }
        Node::Pow(b, x) => {
            (integer_exponent(x) == Some(false) && negative(b, a)) || constant_sign(n) == Some(-1)
        }
        Node::Func(..) => constant_sign(n) == Some(-1),
        Node::Const(_) | Node::Undefined => false,
    }
}

pub(crate) fn nonneg(n: &Node, a: &Assumptions) -> bool {
    if positive(n, a) || n.is_zero() {
        return true;
    }
    match n {
        Node::Sym(s) => a.has(s, &[Sign::NonNegative]),
        Node::Mul(f) => negatives(f, a, nonneg, nonpos).is_some_and(|k| k % 2 == 0),
        Node::Add(t) => t.iter().all(|x| nonneg(x, a)),
        Node::Pow(b, x) => {
            integer_exponent(x) == Some(true)
                || x.as_num().is_some_and(|r| Integer::is_even(r.denom()))
                || (nonneg(b, a) && x.as_num().is_some_and(Signed::is_positive))
        }
        Node::Func(name, _) => name == "abs",
        _ => false,
    }
}

pub(crate) fn nonpos(n: &Node, a: &Assumptions) -> bool {
    if negative(n, a) || n.is_zero() {
        return true;
    }
    match n {
        Node::Sym(s) => a.has(s, &[Sign::NonPositive]),
        Node::Mul(f) => negatives(f, a, nonneg, nonpos).is_some_and(|k| k % 2 == 1),
        Node::Add(t) => t.iter().all(|x| nonpos(x, a)),
        _ => false,
    }
}

pub(crate) fn nonzero(n: &Node, a: &Assumptions) -> bool {
    if positive(n, a) || negative(n, a) {
        return true;
    }
    match n {
        Node::Sym(s) => a.has(s, &[Sign::NonZero]),
        Node::Mul(f) => f.iter().all(|x| nonzero(x, a)),
        Node::Pow(b, x) => x.as_num().is_some() && nonzero(b, a),
        _ => false,
    }
}
