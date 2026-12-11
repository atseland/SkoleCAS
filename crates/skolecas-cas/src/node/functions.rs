//! Funksjonskall i kanonisk form: eksakte verdier av trigonometri, logaritmer og kombinatorikk.

use super::*;

/// `k` når uttrykket er `k·π`.
pub(crate) fn pi_multiple(node: &Node) -> Option<BigRational> {
    if node.is_zero() {
        return Some(BigRational::zero());
    }
    let (c, rest) = split_coeff(node);
    (rest == pi()).then_some(c)
}

/// `sin(m·π/12)` for vinklene i tabellen.
pub(super) fn sin_table(m: i64) -> Option<Node> {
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

pub(super) fn tan_table(m: i64) -> Option<Node> {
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

pub(super) fn twelfths(arg: &Node) -> Option<i64> {
    let m = pi_multiple(arg)? * int(12);
    if !m.is_integer() {
        return None;
    }
    (m.numer().mod_floor(&BigInt::from(24))).to_i64()
}

pub(super) fn trig(name: &str, arg: &Node) -> Option<Node> {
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

pub(super) fn inverse_trig(name: &str, arg: &Node) -> Option<Node> {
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

pub(super) fn natural_log(a: Node) -> Node {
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

pub(super) fn is_exp_e(node: &Node) -> bool {
    matches!(node, Node::Pow(b, _) if **b == e())
}

pub(super) fn logarithm(base: Node, x: Node) -> Node {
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

pub(super) fn integers(args: &[Node]) -> Option<Vec<BigInt>> {
    args.iter().map(|a| a.as_num().filter(|r| r.is_integer()).map(|r| r.numer().clone())).collect()
}

pub(super) fn combinatorics(name: &str, args: &[Node]) -> Option<Node> {
    let v = integers(args)?;
    skolecas_expr::combinatorics::integer(name, &v).map(|r| num(BigRational::from_integer(r)))
}

/// `atan2(y, x)`, retningsvinkelen til `(x, y)` i `⟨−π, π]`, når fortegnene til begge er kjent.
/// I origo og med uendelige argumenter står kallet.
fn direction(y: &Node, x: &Node) -> Option<Node> {
    let (sy, sx) = (constant_sign(y)?, constant_sign(x)?);
    let slope = || func1("atan", div(y.clone(), x.clone()));
    Some(match (sx, sy) {
        (1, _) => slope(),
        (-1, -1) => sub(slope(), pi()),
        (-1, _) => add(vec![slope(), pi()]),
        (0, 0) => return None,
        _ => mul(vec![ratio(i64::from(sy), 2), pi()]),
    })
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
    if name == "atan2"
        && let [y, x] = args.as_slice()
        && let Some(v) = direction(y, x)
    {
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
    if matches!(name, "min" | "max") && args.iter().all(|a| a.as_num().is_some()) {
        let it = args.iter().filter_map(|a| a.as_num().cloned());
        // Ingen argumenter gir `None`, og da går vi videre som før.
        if let Some(v) = if name == "min" { it.min() } else { it.max() } {
            return num(v);
        }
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
