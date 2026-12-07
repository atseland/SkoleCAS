//! Metodene som skriver om integralet: utganging, substitusjon, delvis integrasjon og de
//! trigonometriske tilfellene.

use super::*;

pub(super) fn expanded(f: &Node, x: &str, depth: u32) -> Option<Node> {
    let e = simplify::expand(f).ok()?;
    if e == *f || !matches!(e, Node::Add(_)) {
        return None;
    }
    attempt(&e, x, depth + 1)
}

/// Deluttrykk som kan være en god substitusjon.
pub(super) fn candidates(f: &Node, x: &str, out: &mut Vec<Node>) {
    let mut add = |u: &Node| {
        if u.depends_on(x) && *u != node::sym(x) && !out.contains(u) {
            out.push(u.clone());
        }
    };
    match f {
        Node::Func(_, args) => {
            args.iter().for_each(&mut add);
            add(f);
        }
        Node::Pow(b, e) => {
            add(b);
            add(e);
            add(f);
        }
        _ => {}
    }
    for c in f.children() {
        candidates(c, x, out);
    }
}

/// Erstatt `u` (og potenser av `u`) med substitusjonsvariabelen.
fn replace_inner(f: &Node, u: &Node, name: &str) -> Node {
    let t = node::sym(name);
    if f == u {
        return t;
    }
    if let Node::Pow(b, e) = f {
        // e^(2v) = t² når u = e^v, og x⁴ = t² når u = x².
        if let Node::Pow(ub, ue) = u
            && b == ub
        {
            let (c, rest) = node::split_coeff(e);
            let (uc, urest) = node::split_coeff(ue);
            if rest == urest && !uc.is_zero() && !rest.is_one() {
                return node::pow(t, node::num(c / uc));
            }
            if let (Some(k), Some(uk)) = (e.as_num(), ue.as_num())
                && (k / uk).is_integer()
            {
                return node::pow(t, node::num(k / uk));
            }
        }
        if **b == *u {
            return node::pow(t, replace_inner(e, u, name));
        }
    }
    f.map(&mut |c| replace_inner(c, u, name))
}

pub(super) fn substitution(f: &Node, x: &str, depth: u32) -> Option<Node> {
    let mut list = Vec::new();
    candidates(f, x, &mut list);
    list.truncate(20);
    let name = fresh(x);
    for u in list {
        let Ok(du) = differentiate(&u, x).and_then(|d| simplify(&d)) else { continue };
        if du.is_zero() {
            continue;
        }
        let quotient = node::div(f.clone(), du);
        let mut q = replace_inner(&quotient, &u, &name);
        if q.depends_on(x) {
            let Ok(s) = simplify(&quotient) else { continue };
            q = replace_inner(&s, &u, &name);
        }
        if q.depends_on(x) {
            continue;
        }
        if let Some(g) = attempt(&q, &name, depth + 1) {
            return Some(g.subs(&name, &u));
        }
    }
    None
}

/// `x^r` med `r` rasjonal og ikke −1: faktoren som integreres når den andre faktoren er en
/// logaritme (`ln(x)/√x`).
fn is_rational_power(f: &Node, x: &str) -> bool {
    matches!(f, Node::Pow(b, e) if **b == node::sym(x)
        && e.as_num().is_some_and(|r| *r != BigRational::from_integer((-1).into())))
}

pub(super) fn is_polynomial(f: &Node, x: &str) -> bool {
    match f {
        Node::Sym(_) => true,
        _ if !f.depends_on(x) => true,
        Node::Add(a) | Node::Mul(a) => a.iter().all(|c| is_polynomial(c, x)),
        Node::Pow(b, e) => {
            e.as_num().is_some_and(|r| r.is_integer() && r.is_positive()) && is_polynomial(b, x)
        }
        _ => false,
    }
}

/// `∫u'v = uv − ∫uv'` for polynom ganger eksponential-, trigonometrisk eller logaritmefunksjon.
pub(super) fn by_parts(f: &Node, x: &str, depth: u32) -> Option<Node> {
    let factors = match f {
        Node::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let is_log = |g: &Node| matches!(g, Node::Func(n, _) if n == "ln" || n == "lg");
    let with_log = factors.iter().any(is_log);
    let (poly, other): (Vec<Node>, Vec<Node>) = factors
        .into_iter()
        .partition(|g| is_polynomial(g, x) || (with_log && is_rational_power(g, x)));
    let p = node::mul(poly);
    if other.len() != 1 {
        return None;
    }
    let g = other.into_iter().next()?;
    let integrate_first = match &g {
        Node::Pow(b, e) if !b.depends_on(x) => slope(e, x).is_some(),
        Node::Pow(b, e) if matches!(&**b, Node::Func(n, _) if n == "sin" || n == "cos") => {
            **e == node::n(2)
        }
        Node::Func(n, a) if matches!(n.as_str(), "sin" | "cos" | "sinh" | "cosh") => {
            a.len() == 1 && slope(&a[0], x).is_some()
        }
        _ => false,
    };
    if integrate_first && p.depends_on(x) && is_polynomial(&p, x) {
        // ∫p·g = Σ (−1)^k · p^(k) · G_(k+1); polynomet deriveres til det forsvinner.
        let mut derivative = simplify::expand(&p).ok()?;
        let mut integral = g;
        let mut terms = Vec::new();
        for k in 0..=60 {
            if derivative.is_zero() {
                return simplify::expand(&node::add(terms)).ok();
            }
            integral = simplify::expand(&attempt(&integral, x, depth + 1)?).ok()?;
            let sign = node::n(if k % 2 == 0 { 1 } else { -1 });
            terms.push(node::mul(vec![sign, derivative.clone(), integral.clone()]));
            derivative = simplify::expand(&differentiate(&derivative, x).ok()?).ok()?;
        }
        return None;
    }
    let logarithmic = |g: &Node| match g {
        Node::Func(n, _) => matches!(n.as_str(), "ln" | "lg" | "log" | "atan" | "asin"),
        Node::Pow(b, e) => {
            matches!(&**b, Node::Func(n, _) if n == "ln")
                && e.as_num().is_some_and(|r| r.is_integer() && r.is_positive())
        }
        _ => false,
    };
    if logarithmic(&g) {
        // Integrer polynomet og deriver logaritmen.
        let capital = attempt(&simplify::expand(&p).ok()?, x, depth + 1)?;
        let dg = differentiate(&g, x).ok()?;
        let rest = simplify(&node::mul(vec![capital.clone(), dg])).ok()?;
        let rest = attempt(&rest, x, depth + 1)?;
        return Some(node::sub(node::mul(vec![capital, g]), rest));
    }
    None
}

/// Skift variabel til `t = a·x + b` når `t` står under en rot eller i en logaritme:
/// `x·√(x + 3)` blir `(t − 3)·√t`.
pub(super) fn linear_change(f: &Node, x: &str, depth: u32) -> Option<Node> {
    if x.starts_with(SUBSTITUTE) {
        return None;
    }
    let mut list = Vec::new();
    candidates(f, x, &mut list);
    let t = node::sym(SUBSTITUTE);
    for u in list {
        let inside = f.any(&|g| match g {
            Node::Pow(b, e) => **b == u && e.as_num().is_some_and(|r| !r.is_integer()),
            Node::Func(n, a) => n == "ln" && a.first() == Some(&u),
            _ => false,
        });
        let Some(a) = slope(&u, x).filter(|_| inside) else { continue };
        let offset = u.subs(x, &node::n(0));
        let old = node::div(node::sub(t.clone(), offset), a.clone());
        let replaced = f.replace(&u, &t).subs(x, &old);
        let replaced = simplify::expand(&replaced).ok()?;
        if replaced.depends_on(x) {
            continue;
        }
        if let Some(g) = attempt(&replaced, SUBSTITUTE, depth + 1) {
            return Some(node::div(g.subs(SUBSTITUTE, &u), a));
        }
    }
    None
}

/// `sin^m(u)·cos^n(u)` der en av eksponentene er odde: bruk `sin² + cos² = 1` og substituer.
pub(super) fn odd_trig_power(f: &Node, x: &str, depth: u32) -> Option<Node> {
    let factors = match f {
        Node::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let mut powers: [i64; 2] = [0, 0];
    let mut argument: Option<Node> = None;
    for g in &factors {
        let (base, k) = match g {
            Node::Pow(b, e) => (&**b, e.as_num().and_then(arith::to_i64)?),
            other => (other, 1),
        };
        let Node::Func(name, args) = base else { return None };
        let [u] = args.as_slice() else { return None };
        let index = match name.as_str() {
            "sin" => 0,
            "cos" => 1,
            _ => return None,
        };
        if argument.as_ref().is_some_and(|a| a != u) || !(1..=25).contains(&k) {
            return None;
        }
        argument = Some(u.clone());
        powers[index] = k;
    }
    let u = argument?;
    let a = slope(&u, x)?;
    let [sines, cosines] = powers;
    let odd = if cosines % 2 == 1 {
        1
    } else if sines % 2 == 1 {
        0
    } else {
        return None;
    };
    // Med t = sin u (eller cos u) blir resten et polynom i t.
    let variable = fresh(x);
    let t = node::sym(&variable);
    let (own, other) = if odd == 1 { (sines, cosines) } else { (cosines, sines) };
    let square = node::sub(node::n(1), node::pow(t.clone(), node::n(2)));
    let polynomial =
        node::mul(vec![node::pow(t, node::n(own)), node::pow(square, node::n((other - 1) / 2))]);
    let integral = attempt(&simplify::expand(&polynomial).ok()?, &variable, depth + 1)?;
    let (name, sign) = if odd == 1 { ("sin", 1) } else { ("cos", -1) };
    let value = integral.subs(&variable, &func1(name, u));
    Some(node::div(node::mul(vec![node::n(sign), value]), a))
}

/// `∫e^(px)·sin(qx) dx` og tilsvarende med cosinus.
pub(super) fn exponential_trig(f: &Node, x: &str) -> Option<Node> {
    let Node::Mul(factors) = f else { return None };
    let [a, b] = factors.as_slice() else { return None };
    for (first, second) in [(a, b), (b, a)] {
        let Node::Pow(base, e) = first else { continue };
        if **base != node::e() {
            continue;
        }
        let Node::Func(name, args) = second else { continue };
        let [u] = args.as_slice() else { continue };
        let (p, q) = (slope(e, x)?, slope(u, x)?);
        let sine = func1("sin", u.clone());
        let cosine = func1("cos", u.clone());
        let inner = match name.as_str() {
            "sin" => {
                node::sub(node::mul(vec![p.clone(), sine]), node::mul(vec![q.clone(), cosine]))
            }
            "cos" => node::add(vec![
                node::mul(vec![p.clone(), cosine]),
                node::mul(vec![q.clone(), sine]),
            ]),
            _ => continue,
        };
        let norm = node::add(vec![node::pow(p, node::n(2)), node::pow(q, node::n(2))]);
        return Some(node::div(node::mul(vec![first.clone(), inner]), norm));
    }
    None
}
