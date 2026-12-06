//! Tabellen over kjente antideriverte.

use super::*;

pub(super) fn table(f: &Node, x: &str) -> Option<Node> {
    let over = |value: Node, a: Node| node::div(value, a);
    match f {
        Node::Sym(_) => Some(node::mul(vec![node::ratio(1, 2), node::pow(f.clone(), node::n(2))])),
        Node::Pow(b, e) if !e.depends_on(x) => {
            if let Some(a) = slope(b, x) {
                if **e == node::n(-1) {
                    return Some(over(node::ln(func1("abs", (**b).clone())), a));
                }
                let next = node::add(vec![(**e).clone(), node::n(1)]);
                return Some(node::div(
                    node::pow((**b).clone(), next.clone()),
                    node::mul(vec![a, next]),
                ));
            }
            if let Node::Func(name, args) = &**b
                && let [u] = args.as_slice()
                && let Some(a) = slope(u, x)
            {
                let sine = || func1("sin", u.clone());
                let cosine = || func1("cos", u.clone());
                let double = || func1("sin", node::mul(vec![node::n(2), u.clone()]));
                let half = |sign: i64| {
                    node::add(vec![
                        node::mul(vec![node::ratio(1, 2), u.clone()]),
                        node::mul(vec![node::ratio(sign, 4), double()]),
                    ])
                };
                let k = e.as_num().and_then(arith::to_i64)?;
                let value = match (name.as_str(), k) {
                    ("sin", 2) => half(-1),
                    ("cos", 2) => half(1),
                    ("tan", 2) => node::sub(func1("tan", u.clone()), u.clone()),
                    ("cos", -2) => func1("tan", u.clone()),
                    ("sin", -2) => node::neg(node::div(cosine(), sine())),
                    ("cosh", -2) => func1("tanh", u.clone()),
                    _ => return None,
                };
                return Some(over(value, a));
            }
            inverse_roots(b, e, x)
        }
        Node::Pow(b, e) if !b.depends_on(x) => {
            let a = slope(e, x)?;
            Some(node::div(f.clone(), node::mul(vec![a, node::ln((**b).clone())])))
        }
        Node::Func(name, args) => {
            if let [base, u] = args.as_slice()
                && name == "log"
                && !base.depends_on(x)
            {
                let a = slope(u, x)?;
                let inner = node::sub(node::mul(vec![u.clone(), node::ln(u.clone())]), u.clone());
                return Some(node::div(inner, node::mul(vec![a, node::ln(base.clone())])));
            }
            let [u] = args.as_slice() else { return None };
            let a = slope(u, x)?;
            let times = |g: Node| node::mul(vec![u.clone(), g]);
            let root = |g: Node| node::sqrt(g);
            let square = || node::pow(u.clone(), node::n(2));
            let value = match name.as_str() {
                "sin" => node::neg(func1("cos", u.clone())),
                "cos" => func1("sin", u.clone()),
                "tan" => node::neg(node::ln(func1("abs", func1("cos", u.clone())))),
                "cot" => node::ln(func1("abs", func1("sin", u.clone()))),
                "sinh" => func1("cosh", u.clone()),
                "cosh" => func1("sinh", u.clone()),
                "tanh" => node::ln(func1("cosh", u.clone())),
                "ln" => node::sub(times(node::ln(u.clone())), u.clone()),
                "lg" => node::sub(
                    times(func1("lg", u.clone())),
                    node::div(u.clone(), node::ln(node::n(10))),
                ),
                "asin" => node::add(vec![
                    times(func1("asin", u.clone())),
                    root(node::sub(node::n(1), square())),
                ]),
                "acos" => node::sub(
                    times(func1("acos", u.clone())),
                    root(node::sub(node::n(1), square())),
                ),
                "atan" => node::sub(
                    times(func1("atan", u.clone())),
                    node::mul(vec![
                        node::ratio(1, 2),
                        node::ln(node::add(vec![square(), node::n(1)])),
                    ]),
                ),
                "abs" => node::mul(vec![node::ratio(1, 2), u.clone(), func1("abs", u.clone())]),
                _ => return None,
            };
            Some(over(value, a))
        }
        _ => None,
    }
}

/// `√(k·u² + d)` med `u = x − s`: kvadratet fullføres, så også `√(2x − x²)` får svar.
fn root_of_quadratic(b: &Node, x: &str) -> Option<Node> {
    let p = UPoly::of(b, &node::sym(x))?;
    if p.degree() != 2 {
        return None;
    }
    let (c, l, k) = (p.coeff(0), p.coeff(1), p.coeff(2));
    let four = BigRational::from_integer(4.into());
    let shift = -&l / (&k + &k);
    let d = &c - &l * &l / (&four * &k);
    let u = node::sub(node::sym(x), node::num(shift));
    let half_u_root = node::mul(vec![node::ratio(1, 2), u.clone(), node::sqrt(b.clone())]);
    if k.is_negative() && d.is_positive() {
        let m = -&k;
        let ratio = node::sqrt(node::num(&m / &d));
        let arc = func1("asin", node::mul(vec![ratio, u]));
        let factor = node::div(node::num(d), node::mul(vec![node::n(2), node::sqrt(node::num(m))]));
        return Some(node::add(vec![half_u_root, node::mul(vec![factor, arc])]));
    }
    if k.is_positive() && !d.is_zero() {
        let root = node::sqrt(node::num(k));
        let inside = node::add(vec![node::mul(vec![root.clone(), u]), node::sqrt(b.clone())]);
        let factor = node::div(node::num(d), node::mul(vec![node::n(2), root]));
        return Some(node::add(vec![
            half_u_root,
            node::mul(vec![factor, node::ln(func1("abs", inside))]),
        ]));
    }
    None
}

/// `1/√(c − k·x²)` og `1/√(x² + c)`.
fn inverse_roots(b: &Node, e: &Node, x: &str) -> Option<Node> {
    if *e == node::ratio(1, 2) {
        return root_of_quadratic(b, x);
    }
    if *e != node::ratio(-1, 2) {
        return None;
    }
    let p = UPoly::of(b, &node::sym(x))?;
    if p.degree() != 2 || !p.coeff(1).is_zero() {
        return None;
    }
    let (c, k) = (p.coeff(0), p.coeff(2));
    let x = node::sym(x);
    if k.is_negative() && c.is_positive() {
        let ratio = node::sqrt(node::num(-&k / &c));
        return Some(node::div(
            func1("asin", node::mul(vec![ratio, x])),
            node::sqrt(node::num(-k)),
        ));
    }
    if k.is_positive() && !c.is_zero() {
        let root = node::sqrt(node::num(k.clone()));
        let inside = node::add(vec![node::mul(vec![root.clone(), x]), node::sqrt(b.clone())]);
        return Some(node::div(node::ln(func1("abs", inside)), root));
    }
    None
}
