//! Potenser i kanonisk form.

use super::*;

pub(super) fn raw_pow(b: Node, x: Node) -> Node {
    Node::Pow(Box::new(b), Box::new(x))
}

/// Potens i kanonisk form.
pub(crate) fn pow(base: Node, exp: Node) -> Node {
    if base == Node::Undefined || exp == Node::Undefined {
        return Node::Undefined;
    }
    if exp.is_zero() {
        // `∞^0` er ubestemt.
        return if has_infinity(&base) { Node::Undefined } else { n(1) };
    }
    if exp.is_one() {
        return base;
    }
    if base.is_one() {
        // `1^∞` er ubestemt.
        return if has_infinity(&exp) { Node::Undefined } else { n(1) };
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

pub(super) fn pow_integer(base: Node, x: BigRational) -> Node {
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
pub(super) fn numeric_root(b: &BigRational, x: &BigRational) -> Option<Node> {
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

pub(super) fn pow_fraction(base: Node, x: BigRational) -> Node {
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
                        outside.push(pow(factor, num(x.clone())));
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
pub(super) fn as_log_term(base: &Node, term: &Node) -> Option<(Node, BigRational)> {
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

pub(super) fn pow_symbolic(base: Node, exp: Node) -> Node {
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
