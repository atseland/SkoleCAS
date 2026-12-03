//! Faktorisering av polynomer og rasjonale uttrykk.

use std::cmp::Ordering;

use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive};
use skolecas_expr::{BinaryOp, Expr};

use crate::arith;
use crate::convert;
use crate::error::{CasError, Result};
use crate::mpoly::{self, Gens, MPoly};
use crate::node::{self, Node};
use crate::upoly::UPoly;

const MAX_DEGREE: u32 = 100;
const MAX_RECURSION: u32 = 40;

/// Tallfaktor og primitive faktorer med multiplisitet.
pub(crate) type Factors = Vec<(MPoly, u32)>;

pub(crate) fn factor_mpoly(p: &MPoly) -> Result<(BigRational, Factors)> {
    if p.total_degree() > MAX_DEGREE {
        return Err(CasError::TooLarge);
    }
    if p.is_zero() {
        return Ok((BigRational::from_integer(0.into()), Vec::new()));
    }
    let (unit, prim) = p.primitive();
    let mut list = Vec::new();
    split(&prim, 1, 0, &mut list)?;
    let mut merged: Factors = Vec::new();
    for (f, m) in list {
        match merged.iter_mut().find(|(g, _)| *g == f) {
            Some((_, k)) => *k += m,
            None => merged.push((f, m)),
        }
    }
    // Tallfaktoren justeres slik at produktet stemmer nøyaktig.
    let mut product = MPoly::one();
    for (f, m) in &merged {
        product = product.mul(&f.pow(*m)?)?;
    }
    match prim.exact_div(&product).and_then(|q| q.as_constant()) {
        Some(c) => Ok((unit * c, merged)),
        None => Ok((unit, vec![(prim, 1)])),
    }
}

fn push(out: &mut Factors, f: MPoly, mult: u32) {
    let (_, f) = f.primitive();
    if f.as_constant().is_none() {
        out.push((f, mult));
    }
}

fn split(p: &MPoly, mult: u32, depth: u32, out: &mut Factors) -> Result<()> {
    if p.as_constant().is_some() {
        return Ok(());
    }
    if depth > MAX_RECURSION {
        push(out, p.clone(), mult);
        return Ok(());
    }
    let vars: Vec<usize> = p.vars().into_iter().collect();
    // Felles potens av en variabel i alle ledd.
    for &v in &vars {
        let low = p.0.keys().map(|m| m.get(v).copied().unwrap_or(0)).min().unwrap_or(0);
        if low > 0 {
            let x = MPoly::var(v, 1);
            if *p == x {
                break;
            }
            let rest = p.exact_div(&MPoly::var(v, low)).ok_or(CasError::TooLarge)?;
            out.push((x, low * mult));
            return split(&rest, mult, depth + 1, out);
        }
    }
    if let [v] = vars.as_slice() {
        let coeffs: Vec<BigRational> =
            p.coeffs(*v).iter().map(|c| c.as_constant().unwrap_or_else(|| arith::int(0))).collect();
        let (_, factors) = UPoly::new(coeffs).factor();
        for (f, m) in factors {
            push(out, from_upoly(&f, *v)?, m * mult);
        }
        return Ok(());
    }
    // Felles faktor i koeffisientene.
    for &v in &vars {
        let c = mpoly::content(p, v);
        if c.as_constant().is_none()
            && let Some(rest) = p.exact_div(&c)
        {
            split(&c, mult, depth + 1, out)?;
            return split(&rest, mult, depth + 1, out);
        }
    }
    // Gjentatte faktorer.
    for &v in &vars {
        let g = mpoly::gcd(p, &p.derivative(v));
        if g.as_constant().is_none()
            && let Some(rest) = p.exact_div(&g)
        {
            split(&g, mult, depth + 1, out)?;
            return split(&rest, mult, depth + 1, out);
        }
    }
    if let Some(parts) = homogeneous(p, &vars)? {
        for (f, m) in parts {
            push(out, f, m * mult);
        }
        return Ok(());
    }
    for &v in &vars {
        if let Some((a, b)) = quadratic_split(p, v)? {
            split(&a, mult, depth + 1, out)?;
            return split(&b, mult, depth + 1, out);
        }
    }
    push(out, p.clone(), mult);
    Ok(())
}

fn from_upoly(f: &UPoly, v: usize) -> Result<MPoly> {
    let mut out = MPoly::zero();
    for (k, c) in f.0.iter().enumerate() {
        let power = if k == 0 { MPoly::one() } else { MPoly::var(v, k as u32) };
        out = out.add(&power.scale(c));
    }
    Ok(out)
}

/// Homogene polynomer i to variabler faktoriseres via ett polynom i én variabel.
fn homogeneous(p: &MPoly, vars: &[usize]) -> Result<Option<Factors>> {
    let [x, y] = vars else { return Ok(None) };
    let degree = p.total_degree();
    if p.0.keys().any(|m| m.iter().sum::<u32>() != degree) {
        return Ok(None);
    }
    let mut coeffs = vec![arith::int(0); degree as usize + 1];
    for (m, c) in &p.0 {
        coeffs[m.get(*x).copied().unwrap_or(0) as usize] = c.clone();
    }
    let (_, factors) = UPoly::new(coeffs).factor();
    if factors.len() == 1 && factors[0].1 == 1 {
        return Ok(None);
    }
    let mut out = Vec::new();
    for (f, m) in factors {
        let d = f.degree();
        let mut h = MPoly::zero();
        for (k, c) in f.0.iter().enumerate() {
            let mut t = MPoly::constant(c.clone());
            if k > 0 {
                t = t.mul(&MPoly::var(*x, k as u32))?;
            }
            if d > k {
                t = t.mul(&MPoly::var(*y, (d - k) as u32))?;
            }
            h = h.add(&t);
        }
        out.push((h, m));
    }
    Ok(Some(out))
}

/// Andregradsuttrykk i `v` der diskriminanten er et kvadrat (bl.a. konjugatsetningen).
fn quadratic_split(p: &MPoly, v: usize) -> Result<Option<(MPoly, MPoly)>> {
    if p.degree(v) != 2 {
        return Ok(None);
    }
    let c = p.coeffs(v);
    let (c0, b, a) = (&c[0], &c[1], &c[2]);
    let disc = b.mul(b)?.sub(&a.mul(c0)?.scale(&arith::int(4)));
    let Some(root) = disc.sqrt() else { return Ok(None) };
    let linear = a.mul(&MPoly::var(v, 1))?.scale(&arith::int(2)).add(b);
    let first = linear.sub(&root);
    let content = mpoly::content(&first, v);
    let Some(first) = first.exact_div(&content) else { return Ok(None) };
    let first = first.primitive().1;
    if first.degree(v) != 1 {
        return Ok(None);
    }
    Ok(p.exact_div(&first).filter(|q| q.as_constant().is_none()).map(|q| (first, q)))
}

fn is_monomial(f: &MPoly) -> bool {
    f.0.len() == 1
}

/// Rekkefølgen faktorene skrives i: enkeltvariabler først, så etter grad, så største rot først.
fn order(a: &MPoly, b: &MPoly) -> Ordering {
    let root = |f: &MPoly| -> f64 {
        let vars = f.vars();
        let Some(v) = vars.iter().next().copied() else { return 0.0 };
        if vars.len() != 1 || f.degree(v) != 1 {
            return 0.0;
        }
        let c = f.coeffs(v);
        let value = |p: &MPoly| p.as_constant().and_then(|r| r.to_f64()).unwrap_or(0.0);
        -value(&c[0]) / value(&c[1])
    };
    is_monomial(b)
        .cmp(&is_monomial(a))
        .then_with(|| a.total_degree().cmp(&b.total_degree()))
        .then_with(|| root(b).partial_cmp(&root(a)).unwrap_or(Ordering::Equal))
        .then_with(|| b.0.keys().rev().cmp(a.0.keys().rev()))
}

fn factor_list(factors: &Factors, gens: &Gens) -> Result<Vec<Expr>> {
    let mut sorted = factors.clone();
    sorted.sort_by(|a, b| order(&a.0, &b.0));
    sorted
        .iter()
        .map(|(f, m)| {
            let base = convert::to_expr(&f.to_node(gens))?;
            Ok(if *m == 1 {
                base
            } else {
                Expr::binary(BinaryOp::Pow, base, Expr::int(i64::from(*m)))
            })
        })
        .collect()
}

fn multiply(items: Vec<Expr>) -> Option<Expr> {
    items.into_iter().reduce(|a, b| Expr::binary(BinaryOp::Mul, a, b))
}

fn integer_factorisation(r: &BigRational) -> Result<Option<Expr>> {
    if !r.is_integer() {
        return Ok(None);
    }
    if r.numer().bits() > 200 {
        return Err(CasError::TooLarge);
    }
    let primes = arith::factor_integer(r.numer());
    // Et sammensatt tall må aldri vises som om det var en primfaktor.
    if !primes.iter().all(|(p, _)| arith::is_prime(p)) {
        return Err(CasError::TooLarge);
    }
    let parts: Vec<Expr> = primes
        .into_iter()
        .map(|(p, k)| {
            let base = convert::rational_expr(&BigRational::from_integer(p));
            if k == 1 { base } else { Expr::binary(BinaryOp::Pow, base, Expr::int(i64::from(k))) }
        })
        .collect();
    Ok((!parts.is_empty()).then(|| convert::signed_product(parts, r.is_negative())))
}

/// Faktorisert form av et uttrykk. Heltall primtallsfaktoriseres.
pub(crate) fn factor(node: &Node) -> Result<Expr> {
    if let Some(r) = node.as_num() {
        return match integer_factorisation(r)? {
            Some(e) => Ok(e),
            None => convert::to_expr(node),
        };
    }
    // Faktoriser inne i funksjonsargumenter hver for seg.
    let node = node.map(&mut |c| factor_arguments(c));
    let (rat, gens) = mpoly::rational_form(&node, false)?;
    if rat.n.is_zero() {
        return Ok(Expr::int(0));
    }
    let (nu, nf) = factor_mpoly(&rat.n)?;
    let (du, df) = factor_mpoly(&rat.d)?;
    let coeff = nu / du;
    let mut top = factor_list(&nf, &gens)?;
    let mut bottom = factor_list(&df, &gens)?;
    let negative = coeff.is_negative();
    let coeff = coeff.abs();
    if !coeff.numer().is_one() {
        top.insert(0, convert::rational_expr(&BigRational::from_integer(coeff.numer().clone())));
    }
    if !coeff.denom().is_one() {
        bottom.insert(0, convert::rational_expr(&BigRational::from_integer(coeff.denom().clone())));
    }
    let numerator = convert::signed_product(top, negative);
    Ok(match multiply(bottom) {
        Some(d) => Expr::binary(BinaryOp::Div, numerator, d),
        None => numerator,
    })
}

fn factor_arguments(node: &Node) -> Node {
    match node {
        Node::Func(..) => node.clone(),
        _ => node.map(&mut |c| factor_arguments(c)),
    }
}

/// Faktorene i telleren (uten multiplisitet), brukt av likningsløseren.
pub(crate) fn numerator_factors(node: &Node) -> Result<(Vec<Node>, bool)> {
    let (rat, gens) = mpoly::rational_form(node, true)?;
    if rat.n.is_zero() {
        return Ok((Vec::new(), true));
    }
    let (_, factors) = factor_mpoly(&rat.n)?;
    Ok((factors.into_iter().map(|(f, _)| f.to_node(&gens)).collect(), false))
}

/// Nevneren i brøkformen av uttrykket.
pub(crate) fn denominator(node: &Node) -> Result<Node> {
    let (rat, gens) = mpoly::rational_form(node, true)?;
    Ok(if rat.d == MPoly::one() { node::n(1) } else { rat.d.to_node(&gens) })
}
