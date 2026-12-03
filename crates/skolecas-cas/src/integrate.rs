//! Antiderivasjon (tabell, linearitet, substitusjon, delvis integrasjon og delbrøk) og bestemte
//! integraler.

use std::cell::{Cell, OnceCell};

use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

use crate::arith;
use crate::calculus::{self, differentiate};
use crate::error::{CasError, Result, unsupported};
use crate::mpoly;
use crate::node::{self, Node, func1};
use crate::numeric::{self, Fun};
use crate::simplify::{self, simplify};
use crate::solve::{self, Constraint, Domain};
use crate::upoly::UPoly;

const MAX_DEPTH: u32 = 6;
const SUBSTITUTE: &str = "\u{1}t";

/// Et nytt navn på substitusjonsvariabelen for integralet i `x`. Hvert nivå må ha sitt eget,
/// ellers blandes variablene når substitusjoner nøstes.
fn fresh(x: &str) -> String {
    if x.starts_with(SUBSTITUTE) { format!("{x}'") } else { SUBSTITUTE.to_owned() }
}

/// En antiderivert av `f` (uten integrasjonskonstant).
pub(crate) fn antiderivative(f: &Node, x: &str) -> Result<Node> {
    let f = simplify(f)?;
    let result = attempt(&f, x, 0).ok_or(CasError::CannotIntegrate)?;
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

fn table(f: &Node, x: &str) -> Option<Node> {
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

/// Koeffisientene til `f` som andregradspolynom i `x` med tallkoeffisienter.
fn polynomial_in(f: &Node, x: &str) -> Option<UPoly> {
    let (rat, gens) = mpoly::rational_form(f, false).ok()?;
    let scale = rat.d.as_constant()?;
    let vars = rat.n.vars();
    if vars.len() > 1 || vars.iter().any(|v| gens.list[*v] != node::sym(x)) {
        return None;
    }
    let c = match vars.iter().next() {
        Some(v) => rat.n.coeffs(*v).iter().map(|c| c.as_constant()).collect::<Option<Vec<_>>>()?,
        None => vec![rat.n.as_constant()?],
    };
    Some(UPoly::new(c).scale(&scale.recip()))
}

/// `1/√(c − k·x²)` og `1/√(x² + c)`.
fn inverse_roots(b: &Node, e: &Node, x: &str) -> Option<Node> {
    if *e != node::ratio(-1, 2) {
        return None;
    }
    let p = polynomial_in(b, x)?;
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

fn expanded(f: &Node, x: &str, depth: u32) -> Option<Node> {
    let e = simplify::expand(f).ok()?;
    if e == *f || !matches!(e, Node::Add(_)) {
        return None;
    }
    attempt(&e, x, depth + 1)
}

/// Rasjonale funksjoner med tallkoeffisienter: polynomdivisjon og delbrøkoppspalting.
fn rational(f: &Node, x: &str) -> Option<Node> {
    let (rat, gens) = mpoly::rational_form(f, false).ok()?;
    let convert = |p: &mpoly::MPoly| -> Option<UPoly> {
        if p.vars().iter().any(|v| gens.list[*v] != node::sym(x)) {
            return None;
        }
        match p.vars().iter().next() {
            Some(v) => {
                let c = p.coeffs(*v);
                Some(UPoly::new(c.iter().map(|c| c.as_constant()).collect::<Option<_>>()?))
            }
            None => Some(UPoly::constant(p.as_constant()?)),
        }
    };
    let numerator = convert(&rat.n)?;
    let denominator = convert(&rat.d)?;
    if denominator.degree() == 0 || denominator.degree() > 12 {
        return None;
    }
    let (quotient, remainder) = numerator.divrem(&denominator);
    let var = node::sym(x);
    let mut terms: Vec<Node> = quotient
        .0
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let k = k as i64 + 1;
            node::mul(vec![node::num(c / arith::int(k)), node::pow(var.clone(), node::n(k))])
        })
        .collect();
    if !remainder.is_zero() {
        terms.extend(partial_fractions(&remainder, &denominator, &var)?);
    }
    Some(node::add(terms))
}

fn upoly_node(p: &UPoly, x: &Node) -> Node {
    node::add(
        p.0.iter()
            .enumerate()
            .map(|(k, c)| {
                node::mul(vec![node::num(c.clone()), node::pow(x.clone(), node::n(k as i64))])
            })
            .collect(),
    )
}

fn partial_fractions(numerator: &UPoly, denominator: &UPoly, x: &Node) -> Option<Vec<Node>> {
    let (unit, factors) = denominator.factor();
    if factors.iter().any(|(f, m)| f.degree() > 2 || (f.degree() == 2 && *m > 1)) {
        return None;
    }
    let monic = denominator.scale(&unit.recip());
    let numerator = numerator.scale(&unit.recip());
    // Én ukjent konstant per ledd; kolonnen er leddet ganget med hele nevneren.
    let mut columns = Vec::new();
    let mut parts = Vec::new();
    for (f, m) in &factors {
        let mut power = UPoly::from_ints(&[1]);
        for k in 1..=*m {
            power = power.mul(f);
            let cofactor = monic.exact_div(&power)?;
            if f.degree() == 1 {
                columns.push(cofactor);
                parts.push((f.clone(), k, 0));
            } else {
                columns.push(cofactor.clone());
                parts.push((f.clone(), k, 0));
                columns.push(cofactor.mul(&UPoly::from_ints(&[0, 1])));
                parts.push((f.clone(), k, 1));
            }
        }
    }
    let size = monic.degree();
    if columns.len() != size {
        return None;
    }
    let mut matrix: Vec<Vec<BigRational>> = (0..size)
        .map(|row| {
            let mut r: Vec<BigRational> = columns.iter().map(|c| c.coeff(row)).collect();
            r.push(numerator.coeff(row));
            r
        })
        .collect();
    for col in 0..size {
        let p = (col..size).find(|i| !matrix[*i][col].is_zero())?;
        matrix.swap(col, p);
        let inverse = matrix[col][col].recip();
        for v in &mut matrix[col] {
            *v *= &inverse;
        }
        for i in 0..size {
            if i != col && !matrix[i][col].is_zero() {
                let factor = matrix[i][col].clone();
                for k in 0..=size {
                    let t = &factor * &matrix[col][k];
                    matrix[i][k] -= t;
                }
            }
        }
    }
    let value: Vec<BigRational> = (0..size).map(|i| matrix[i][size].clone()).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let (f, k, _) = &parts[i];
        let k = i64::from(*k);
        if f.degree() == 1 {
            let a = value[i].clone();
            i += 1;
            if a.is_zero() {
                continue;
            }
            // f = p·x + q
            let p = f.coeff(1);
            let inner = upoly_node(f, x);
            out.push(if k == 1 {
                node::mul(vec![node::num(a / p), node::ln(func1("abs", inner))])
            } else {
                node::mul(vec![
                    node::num(a / (p * arith::int(1 - k))),
                    node::pow(inner, node::n(1 - k)),
                ])
            });
        } else {
            let (c, b) = (value[i].clone(), value[i + 1].clone());
            i += 2;
            // (b·x + c)/(p·x² + q·x + r)
            let (p, q, r) = (f.coeff(2), f.coeff(1), f.coeff(0));
            let inner = upoly_node(f, x);
            let log = b.clone() / (arith::int(2) * &p);
            if !log.is_zero() {
                let argument = func1("abs", inner);
                out.push(node::mul(vec![node::num(log.clone()), node::ln(argument)]));
            }
            let rest = c - &log * &q;
            if rest.is_zero() {
                continue;
            }
            let disc = arith::int(4) * &p * &r - &q * &q;
            let derivative = node::add(vec![
                node::mul(vec![node::num(arith::int(2) * &p), x.clone()]),
                node::num(q),
            ]);
            if disc.is_positive() {
                let root = node::sqrt(node::num(disc));
                out.push(node::mul(vec![
                    node::num(rest * arith::int(2)),
                    node::pow(root.clone(), node::n(-1)),
                    func1("atan", node::div(derivative, root)),
                ]));
            } else {
                let root = node::sqrt(node::num(-disc));
                let quotient = node::div(
                    node::sub(derivative.clone(), root.clone()),
                    node::add(vec![derivative, root.clone()]),
                );
                out.push(node::mul(vec![
                    node::num(rest),
                    node::pow(root, node::n(-1)),
                    node::ln(func1("abs", quotient)),
                ]));
            }
        }
    }
    Some(out)
}

/// Deluttrykk som kan være en god substitusjon.
fn candidates(f: &Node, x: &str, out: &mut Vec<Node>) {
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

fn substitution(f: &Node, x: &str, depth: u32) -> Option<Node> {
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

fn is_polynomial(f: &Node, x: &str) -> bool {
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
fn by_parts(f: &Node, x: &str, depth: u32) -> Option<Node> {
    let factors = match f {
        Node::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let (poly, other): (Vec<Node>, Vec<Node>) =
        factors.into_iter().partition(|g| is_polynomial(g, x));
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
    if integrate_first && p.depends_on(x) {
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
fn linear_change(f: &Node, x: &str, depth: u32) -> Option<Node> {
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
fn odd_trig_power(f: &Node, x: &str, depth: u32) -> Option<Node> {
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
fn exponential_trig(f: &Node, x: &str) -> Option<Node> {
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

/// Ligger det en ikke-integrerbar singularitet inne i `(a, b)`?
fn singular_inside(f: &Node, expr_conditions: &[Constraint], x: &str, a: f64, b: f64) -> bool {
    let mut suspects: Vec<f64> = Vec::new();
    let mut targets: Vec<Node> = expr_conditions.iter().map(|c| c.argument().clone()).collect();
    if let Ok(d) = crate::factor::denominator(f) {
        targets.push(d);
    }
    for g in targets {
        if !g.depends_on(x) {
            continue;
        }
        let exact = solve::zeros(&g, x, Domain::Real, 0)
            .ok()
            .filter(|r| r.list.iter().all(|r| r.param.is_none()));
        match exact {
            Some(r) => suspects.extend(r.list.iter().filter_map(|r| numeric::value(&r.value))),
            None => {
                if let Ok(fun) = Fun::new(&g, x) {
                    suspects.extend(numeric::roots_in(&|t| fun.at(t), a, b));
                }
            }
        }
    }
    let Ok(fun) = Fun::new(f, x) else { return false };
    suspects.into_iter().filter(|s| *s >= a - 1e-12 && *s <= b + 1e-12).any(|s| {
        // |f| vokser minst som 1/|x − s| når singulariteten ikke er integrerbar.
        let side = |direction: f64| {
            let near = (fun.at(s + direction * 1e-6) * 1e-6).abs();
            let nearer = (fun.at(s + direction * 1e-9) * 1e-9).abs();
            let inside = s + direction * 1e-6 >= a && s + direction * 1e-6 <= b;
            inside && nearer.is_finite() && nearer > 1e-12 && nearer > 0.5 * near
        };
        side(1.0) || side(-1.0)
    })
}

/// Verdien i et endepunkt der ledd av typen `x·ln x` går mot null.
fn logarithmic_endpoint(primitive: &Node, x: &str, end: &Node) -> Option<Node> {
    let terms = match primitive {
        Node::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let is_log = |g: &Node| {
        let base = match g {
            Node::Pow(b, e) if e.as_num().is_some_and(Signed::is_positive) => &**b,
            other => other,
        };
        matches!(base, Node::Func(n, a) if (n == "ln" || n == "lg")
            && !a.iter().any(|a| a.any(&|y| matches!(y, Node::Pow(_, e) if e.has_symbols()))))
    };
    let mut values = Vec::new();
    for term in terms {
        let direct = term.subs(x, end);
        if direct != Node::Undefined {
            values.push(direct);
            continue;
        }
        let Node::Mul(factors) = &term else { return None };
        let (logs, others): (Vec<Node>, Vec<Node>) =
            factors.iter().cloned().partition(|g| is_log(g));
        let rest = node::mul(others).subs(x, end);
        if logs.is_empty() || rest == Node::Undefined || !simplify::is_zero(&rest) {
            return None;
        }
    }
    Some(node::add(values))
}

/// Er integranden udefinert i en del av `(low, high)`? Da finnes ikke integralet, selv om en
/// antiderivert kan regnes ut i endepunktene.
fn outside_domain(conditions: &[Constraint], x: &str, low: f64, high: f64) -> bool {
    let (low, high) = (low.max(-1e6), high.min(1e6));
    conditions.iter().any(|c| {
        if matches!(c, Constraint::NonZero(_)) {
            return false;
        }
        let Ok(fun) = Fun::new(c.argument(), x) else { return false };
        let mut cuts = vec![low, high];
        cuts.extend((1..200).map(|i| low + (high - low) * f64::from(i) / 200.0));
        cuts.extend(numeric::roots_in(&|t| fun.at(t), low, high));
        cuts.sort_by(f64::total_cmp);
        cuts.windows(2).filter(|w| w[1] - w[0] > 1e-9 * w[1].abs().max(1.0)).any(|w| {
            let v = fun.at(0.5 * (w[0] + w[1]));
            v.is_nan() || v < -1e-9
        })
    })
}

/// Har integranden knekkpunkter eller sprang, så den kan være null på hele delintervaller?
fn piecewise(f: &Node) -> bool {
    numeric::has_steps(f)
        || f.any(&|n| matches!(n, Node::Func(m, _) if matches!(m.as_str(), "abs" | "min" | "max")))
}

/// Punktene der integranden kan ha en topp: nullpunktene til den deriverte. `None` når de ikke
/// kan finnes alle sammen.
fn features(f: &Node, x: &str) -> Option<Vec<f64>> {
    if piecewise(f) {
        return None;
    }
    let slope = simplify(&differentiate(f, x).ok()?).ok()?;
    if slope.size() > 300 {
        return None;
    }
    let roots = solve::zeros(&solve::prepare(&slope, x), x, Domain::Real, 0).ok()?;
    if roots.list.iter().any(|r| r.param.is_some()) {
        return None;
    }
    // Røtter uten reell verdi er ikke steder på tallinja.
    Some(roots.list.iter().filter_map(|r| numeric::value(&r.value)).collect())
}

/// Bestemt integral. Det andre resultatet er usant når svaret er numerisk.
pub(crate) fn definite(
    f: &Node,
    conditions: &[Constraint],
    x: &str,
    a: &Node,
    b: &Node,
) -> Result<(Node, bool)> {
    if a == b {
        return Ok((node::n(0), true));
    }
    let f = simplify(f)?;
    let infinite = |n: &Node| node::split_coeff(n).1 == node::inf();
    let bound = |n: &Node| -> Option<f64> {
        if infinite(n) {
            return Some(f64::INFINITY.copysign(node::split_coeff(n).0.to_f64()?));
        }
        numeric::value(n)
    };
    let (low, high) = (bound(a), bound(b));
    if let (Some(low), Some(high)) = (low, high)
        && singular_inside(&f, conditions, x, low.min(high), low.max(high))
    {
        return Err(CasError::DivergentIntegral);
    }
    if let (Some(low), Some(high)) = (low, high)
        && outside_domain(conditions, x, low.min(high), low.max(high))
    {
        return Err(CasError::Undefined);
    }
    let found = OnceCell::new();
    let numeric_value = |low: f64, high: f64| -> Result<f64> {
        if !low.is_finite() || !high.is_finite() {
            return unsupported(
                "Kan ikke regne ut det uegentlige integralet: fant ingen eksakt grense, og \
                 numerisk integrasjon støtter ikke uendelige grenser. Det kan godt konvergere.",
            );
        }
        let fun = Fun::new(&f, x)?;
        let features = found.get_or_init(|| features(&f, x));
        numeric::quadrature(&|t| fun.at(t), low, high, features.as_deref(), piecewise(&f))
    };
    // En antiderivert uten endelig grense viser at integralet divergerer.
    let diverges = Cell::new(false);
    let exact = antiderivative(&f, x).ok().and_then(|primitive| {
        let at = |end: &Node| -> Option<Node> {
            if infinite(end) {
                let (v, exact) = calculus::limit(&primitive, x, end).ok()?;
                if exact && infinite(&v) {
                    diverges.set(true);
                }
                return (exact && !infinite(&v)).then_some(v);
            }
            let direct = primitive.subs(x, end);
            if direct != Node::Undefined {
                return Some(direct);
            }
            logarithmic_endpoint(&primitive, x, end).or_else(|| {
                calculus::limit(&primitive, x, end).ok().filter(|(_, e)| *e).map(|(v, _)| v)
            })
        };
        let value = simplify(&node::sub(at(b)?, at(a)?)).ok()?;
        if value.has_symbols() {
            return Some(value);
        }
        let v = numeric::value(&value)?;
        // Kontroller mot numerisk integrasjon: antideriverte kan ha sprang.
        if let (Some(low), Some(high)) = (low, high)
            && let Ok(check) = numeric_value(low, high)
            && (check - v).abs() > 1e-4 * v.abs().max(1.0)
        {
            return None;
        }
        Some(value)
    });
    if let Some(v) = exact {
        return Ok((v, true));
    }
    if diverges.get() {
        return Err(CasError::DivergentIntegral);
    }
    let (Some(low), Some(high)) = (low, high) else { return Err(CasError::CannotIntegrate) };
    let v = numeric_value(low, high)?;
    let v = numeric::round_significant(v, 12);
    BigRational::from_float(v).map(|r| (node::num(r), false)).ok_or(CasError::DivergentIntegral)
}
