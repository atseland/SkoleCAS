//! Polynomer i én variabel over de rasjonale tallene, med faktorisering.

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::arith;
use crate::error::Result;
use crate::mpoly::{self, Gens, MPoly};
use crate::node::{self, Node};

const MAX_KRONECKER_TRIES: usize = 20_000;

/// Koeffisienter fra grad 0, uten nuller på slutten.
/// Anslått arbeid for en operasjon mellom alle koeffisientene i to polynomer.
fn cost(a: &[BigRational], b: &[BigRational]) -> u64 {
    let words = |c: &[BigRational]| {
        c.iter().map(|k| k.numer().bits().max(k.denom().bits())).max().unwrap_or(0) / 64 + 1
    };
    (a.len() as u64 * b.len() as u64).saturating_mul(words(a) * words(b))
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UPoly(pub Vec<BigRational>);

impl UPoly {
    /// Polynomet `p` i uttrykket `x`, når alle variablene i `p` er `x` og koeffisientene tall.
    pub(crate) fn from_mpoly(p: &MPoly, gens: &Gens, x: &Node) -> Option<UPoly> {
        let vars = p.vars();
        if vars.iter().any(|v| gens.list[*v] != *x) {
            return None;
        }
        match vars.iter().next() {
            Some(&v) => {
                p.coeffs(v).iter().map(MPoly::as_constant).collect::<Option<_>>().map(UPoly::new)
            }
            None => p.as_constant().map(UPoly::constant),
        }
    }

    /// Teller og nevner når `node` er en rasjonal funksjon av `x` med tallkoeffisienter.
    pub(crate) fn fraction_of(node: &Node, x: &Node) -> Result<Option<(UPoly, UPoly)>> {
        let (rat, gens) = mpoly::rational_form(node, false)?;
        let convert = |p: &MPoly| UPoly::from_mpoly(p, &gens, x);
        Ok(convert(&rat.n).zip(convert(&rat.d)))
    }

    /// `node` som polynom i `x` med tallkoeffisienter.
    pub(crate) fn of(node: &Node, x: &Node) -> Option<UPoly> {
        let (numerator, denominator) = UPoly::fraction_of(node, x).ok()??;
        (denominator.degree() == 0 && !denominator.is_zero())
            .then(|| numerator.scale(&denominator.lead().recip()))
    }

    /// Polynomet som uttrykk i `x`.
    pub(crate) fn to_node(&self, x: &Node) -> Node {
        node::add(
            self.0
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.is_zero())
                .map(|(i, c)| {
                    node::mul(vec![node::num(c.clone()), node::pow(x.clone(), node::n(i as i64))])
                })
                .collect(),
        )
    }

    pub(crate) fn new(mut c: Vec<BigRational>) -> Self {
        while c.last().is_some_and(Zero::is_zero) {
            c.pop();
        }
        UPoly(c)
    }

    pub(crate) fn from_ints(c: &[i64]) -> Self {
        Self::new(c.iter().map(|x| arith::int(*x)).collect())
    }

    pub(crate) fn constant(c: BigRational) -> Self {
        Self::new(vec![c])
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn degree(&self) -> usize {
        self.0.len().saturating_sub(1)
    }

    pub(crate) fn lead(&self) -> BigRational {
        self.0.last().cloned().unwrap_or_else(BigRational::zero)
    }

    pub(crate) fn coeff(&self, i: usize) -> BigRational {
        self.0.get(i).cloned().unwrap_or_else(BigRational::zero)
    }

    pub(crate) fn eval(&self, x: &BigRational) -> BigRational {
        self.0.iter().rev().fold(BigRational::zero(), |acc, c| acc * x + c)
    }

    pub(crate) fn add(&self, o: &Self) -> Self {
        let len = self.0.len().max(o.0.len());
        Self::new((0..len).map(|i| self.coeff(i) + o.coeff(i)).collect())
    }

    pub(crate) fn scale(&self, k: &BigRational) -> Self {
        Self::new(self.0.iter().map(|c| c * k).collect())
    }

    pub(crate) fn sub(&self, o: &Self) -> Self {
        self.add(&o.scale(&arith::int(-1)))
    }

    pub(crate) fn mul(&self, o: &Self) -> Self {
        if self.is_zero() || o.is_zero() {
            return UPoly(Vec::new());
        }
        let mut out = vec![BigRational::zero(); self.0.len() + o.0.len() - 1];
        if crate::budget::charge(cost(&self.0, &o.0)) {
            return UPoly(Vec::new());
        }
        for (i, a) in self.0.iter().enumerate() {
            for (j, b) in o.0.iter().enumerate() {
                out[i + j] += a * b;
            }
        }
        Self::new(out)
    }

    /// Kvotient og rest. `d` må være forskjellig fra null.
    pub(crate) fn divrem(&self, d: &Self) -> (Self, Self) {
        let mut r = self.0.clone();
        if self.0.len() < d.0.len() {
            return (UPoly(Vec::new()), self.clone());
        }
        let lead = d.lead();
        if crate::budget::charge(cost(&r, &d.0)) {
            return (UPoly(Vec::new()), self.clone());
        }
        let mut q = vec![BigRational::zero(); self.0.len() - d.0.len() + 1];
        for i in (0..q.len()).rev() {
            let c = &r[i + d.degree()] / &lead;
            for (j, dc) in d.0.iter().enumerate() {
                let t = &c * dc;
                r[i + j] -= t;
            }
            q[i] = c;
        }
        (Self::new(q), Self::new(r))
    }

    pub(crate) fn exact_div(&self, d: &Self) -> Option<Self> {
        let (q, r) = self.divrem(d);
        r.is_zero().then_some(q)
    }

    pub(crate) fn derivative(&self) -> Self {
        Self::new(
            self.0.iter().enumerate().skip(1).map(|(i, c)| c * arith::int(i as i64)).collect(),
        )
    }

    /// Tallinnhold (med fortegnet til ledende koeffisient) og primitivt heltallspolynom.
    pub(crate) fn primitive(&self) -> (BigRational, Self) {
        if self.is_zero() {
            return (BigRational::zero(), self.clone());
        }
        let mut num = BigInt::zero();
        let mut den = BigInt::one();
        for c in &self.0 {
            num = num.gcd(c.numer());
            den = den.lcm(c.denom());
        }
        let mut unit = BigRational::new(num, den);
        if self.lead().is_negative() {
            unit = -unit;
        }
        let p = self.scale(&unit.recip());
        (unit, p)
    }

    pub(crate) fn gcd(&self, o: &Self) -> Self {
        let mut a = self.primitive().1;
        let mut b = o.primitive().1;
        while !b.is_zero() {
            if crate::budget::exhausted() {
                return UPoly::from_ints(&[1]);
            }
            let r = a.divrem(&b).1.primitive().1;
            a = b;
            b = r;
        }
        a
    }

    /// Kvadratfri oppdeling (Yun): par av faktor og multiplisitet.
    pub(crate) fn square_free(&self) -> Vec<(UPoly, u32)> {
        let mut out = Vec::new();
        if self.degree() == 0 {
            return out;
        }
        let p = self.primitive().1;
        let d = p.derivative();
        let mut a = p.gcd(&d);
        let Some(mut b) = p.exact_div(&a) else { return vec![(p, 1)] };
        let Some(mut c) = d.exact_div(&a) else { return vec![(p, 1)] };
        let mut i = 1;
        while b.degree() > 0 && !crate::budget::exhausted() {
            let dd = c.sub(&b.derivative());
            a = if dd.is_zero() { b.primitive().1 } else { b.gcd(&dd) };
            if a.degree() > 0 {
                out.push((a.clone(), i));
            }
            let (Some(nb), nc) = (b.exact_div(&a), dd.exact_div(&a)) else { break };
            b = nb;
            c = nc.unwrap_or_else(|| UPoly(Vec::new()));
            i += 1;
        }
        out
    }

    /// Alle rasjonale røtter (uten multiplisitet).
    pub(crate) fn rational_roots(&self) -> Vec<BigRational> {
        let mut roots = Vec::new();
        if self.degree() == 0 {
            return roots;
        }
        let p = self.primitive().1;
        let low = p.0.iter().position(|c| !c.is_zero()).unwrap_or(0);
        if low > 0 {
            roots.push(BigRational::zero());
        }
        let q = UPoly::new(p.0[low..].to_vec());
        if q.degree() == 0 {
            return roots;
        }
        if q.degree() == 1 {
            roots.push(-q.coeff(0) / q.coeff(1));
            return roots;
        }
        if q.degree() == 2 {
            let (a, b, c) = (q.coeff(2), q.coeff(1), q.coeff(0));
            if let Some(s) = arith::rational_sqrt(&(&b * &b - arith::int(4) * &a * &c)) {
                let two_a = arith::int(2) * &a;
                roots.push((-&b + &s) / &two_a);
                if !s.is_zero() {
                    roots.push((-&b - &s) / &two_a);
                }
            }
            return roots;
        }
        let (Some(tops), Some(bottoms)) =
            (arith::divisors(q.coeff(0).numer()), arith::divisors(q.lead().numer()))
        else {
            return roots;
        };
        if tops.len() * bottoms.len() > 20_000 {
            return roots;
        }
        for t in &tops {
            for b in &bottoms {
                if crate::budget::charge(q.0.len() as u64 * 4) {
                    return roots;
                }
                for sign in [1i64, -1] {
                    let r = BigRational::new(t * sign, b.clone());
                    if q.eval(&r).is_zero() && !roots.contains(&r) {
                        roots.push(r);
                    }
                }
            }
        }
        roots
    }

    /// En andregradsfaktor med heltallskoeffisienter (Kroneckers metode).
    fn quadratic_factor(&self) -> Option<UPoly> {
        let p = self.primitive().1;
        let at = |x: i64| p.eval(&arith::int(x));
        let leads = arith::divisors(p.lead().numer())?;
        let zeros = arith::divisors(at(0).numer())?;
        let ones = arith::divisors(at(1).numer())?;
        if leads.len() * zeros.len() * ones.len() * 4 > MAX_KRONECKER_TRIES {
            return None;
        }
        for a in &leads {
            for c in &zeros {
                for d in &ones {
                    if crate::budget::charge(p.0.len() as u64 * 8) {
                        return None;
                    }
                    for (sc, sd) in [(1i64, 1i64), (1, -1), (-1, 1), (-1, -1)] {
                        let c = c * sc;
                        let b = d * sd - a - &c;
                        let q = UPoly::new(
                            [c, b, a.clone()].into_iter().map(BigRational::from_integer).collect(),
                        );
                        if p.exact_div(&q).is_some() {
                            return Some(q.primitive().1);
                        }
                    }
                }
            }
        }
        None
    }

    fn split_square_free(&self) -> Vec<UPoly> {
        let mut rest = self.primitive().1;
        let mut out = Vec::new();
        for r in rest.rational_roots() {
            let f = UPoly::new(vec![
                BigRational::from_integer(-r.numer()),
                BigRational::from_integer(r.denom().clone()),
            ]);
            if let Some(q) = rest.exact_div(&f) {
                rest = q;
                out.push(f);
            }
        }
        while rest.degree() >= 4 {
            let Some(f) = rest.quadratic_factor() else { break };
            let Some(q) = rest.exact_div(&f) else { break };
            rest = q;
            out.push(f);
        }
        if rest.degree() > 0 {
            out.push(rest.primitive().1);
        }
        out
    }

    /// Faktorisering over Q: tallfaktor og primitive faktorer med multiplisitet.
    pub(crate) fn factor(&self) -> (BigRational, Vec<(UPoly, u32)>) {
        let mut out = Vec::new();
        for (part, mult) in self.square_free() {
            for f in part.split_square_free() {
                out.push((f, mult));
            }
        }
        let product_lead = out.iter().fold(BigRational::one(), |acc, (f, m): &(UPoly, u32)| {
            acc * num_traits::pow(f.lead(), *m as usize)
        });
        (self.lead() / product_lead, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(c: &[i64], degrees: &[(usize, u32)]) {
        let p = UPoly::from_ints(c);
        let (unit, factors) = p.factor();
        let mut product = UPoly::constant(unit);
        for (f, m) in &factors {
            for _ in 0..*m {
                product = product.mul(f);
            }
        }
        assert_eq!(product, p, "{c:?}");
        let mut got: Vec<(usize, u32)> = factors.iter().map(|(f, m)| (f.degree(), *m)).collect();
        got.sort_unstable();
        assert_eq!(got, degrees, "{c:?}: {factors:?}");
    }

    #[test]
    fn factorisation() {
        check(&[6, -5, 1], &[(1, 1), (1, 1)]);
        check(&[1, 2, 1], &[(1, 2)]);
        check(&[1, 0, 1], &[(2, 1)]);
        check(&[-1, 0, 0, 1], &[(1, 1), (2, 1)]);
        check(&[1, 0, 1, 0, 1], &[(2, 1), (2, 1)]);
        check(&[4, 0, 0, 0, 1], &[(2, 1), (2, 1)]);
        check(&[0, 0, -4, 0, 1], &[(1, 1), (1, 1), (1, 2)]);
        check(&[-8, 12, -6, 1], &[(1, 3)]);
        check(&[2, 7, 6], &[(1, 1), (1, 1)]);
        check(&[1, 1, 0, 0, 0, 1], &[(2, 1), (3, 1)]);
    }
}
