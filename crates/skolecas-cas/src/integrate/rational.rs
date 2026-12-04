//! Rasjonale funksjoner: polynomdivisjon og delbrøkoppspalting.

use super::*;

/// Rasjonale funksjoner med tallkoeffisienter: polynomdivisjon og delbrøkoppspalting.
pub(super) fn rational(f: &Node, x: &str) -> Option<Node> {
    let var = node::sym(x);
    let (numerator, denominator) = UPoly::fraction_of(f, &var).ok()??;
    if denominator.degree() == 0 || denominator.degree() > 12 {
        return None;
    }
    let (quotient, remainder) = numerator.divrem(&denominator);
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
        terms.extend(integrate_fractions(&remainder, &denominator, &var)?);
    }
    Some(node::add(terms))
}

fn integrate_fractions(numerator: &UPoly, denominator: &UPoly, x: &Node) -> Option<Vec<Node>> {
    let (unit, factors) = denominator.factor();
    if factors.iter().any(|(f, m)| f.degree() > 2 || (f.degree() == 2 && *m > 1)) {
        return None;
    }
    let monic = denominator.scale(&unit.recip());
    let numerator = numerator.scale(&unit.recip());
    let parts: Vec<(&UPoly, u32)> =
        factors.iter().flat_map(|(f, m)| (1..=*m).map(move |k| (f, k))).collect();
    let numerators = partial::split(&numerator, &monic, &factors).ok()?;
    let mut out = Vec::new();
    for ((f, k), part) in parts.into_iter().zip(numerators) {
        let k = i64::from(k);
        if f.degree() == 1 {
            let a = part.coeff(0);
            if a.is_zero() {
                continue;
            }
            // f = p·x + q
            let p = f.coeff(1);
            let inner = f.to_node(x);
            out.push(if k == 1 {
                node::mul(vec![node::num(a / p), node::ln(func1("abs", inner))])
            } else {
                node::mul(vec![
                    node::num(a / (p * arith::int(1 - k))),
                    node::pow(inner, node::n(1 - k)),
                ])
            });
        } else {
            let (c, b) = (part.coeff(0), part.coeff(1));
            // (b·x + c)/(p·x² + q·x + r)
            let (p, q, r) = (f.coeff(2), f.coeff(1), f.coeff(0));
            let inner = f.to_node(x);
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
