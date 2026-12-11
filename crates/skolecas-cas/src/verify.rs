//! Etterprøving av numeriske polynomrøtter med eksakt regning.
//!
//! For dårlig kondisjonerte polynomer (`(x + 1)^30` ganget ut) kan flyttallsmetodene gi tall
//! som ikke er i nærheten av en rot. Ingen rot slippes ut herfra uten bevis.

use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

use crate::budget;
use crate::numeric;
use crate::upoly::UPoly;

/// Høyeste grad som etterprøves.
const MAX_DEGREE: usize = 40;
/// Relativ nøyaktighet en reell rot må ha (det vises 12 sifre).
const PRECISION: f64 = 2e-12;

fn charge(p: &UPoly) -> bool {
    let bits = p.0.iter().map(|c| c.numer().bits() + c.denom().bits()).max().unwrap_or(0);
    budget::charge(p.0.len() as u64 * (bits / 64 + 1) * 4)
}

/// Antall forskjellige reelle røtter, med Sturms setning.
fn count_real_roots(p: &UPoly) -> Option<usize> {
    let mut chain = vec![p.clone(), p.derivative()];
    loop {
        let [.., a, b] = chain.as_slice() else { return None };
        if charge(a) {
            return None;
        }
        let rest = a.divrem(b).1;
        if rest.is_zero() {
            break;
        }
        // `primitive` gir positiv ledende koeffisient; fortegnet til `-rest` må beholdes.
        let (unit, positive) = rest.primitive();
        let sign = if unit.is_negative() { 1 } else { -1 };
        chain.push(positive.scale(&BigRational::from_integer(sign.into())));
    }
    let variations = |at_minus_infinity: bool| {
        let signs: Vec<bool> = chain
            .iter()
            .map(|q| q.lead().is_positive() != (at_minus_infinity && q.degree() % 2 == 1))
            .collect();
        signs.windows(2).filter(|w| w[0] != w[1]).count()
    };
    variations(true).checked_sub(variations(false))
}

/// Newtons metode med eksakt utregning av polynomet.
#[expect(clippy::float_cmp, reason = "Newton stopper når skrittet ikke flytter roten")]
fn polish(p: &UPoly, slope: &UPoly, mut root: f64) -> f64 {
    for _ in 0..8 {
        let Some(x) = BigRational::from_float(root) else { break };
        if charge(p) {
            break;
        }
        let d = slope.eval(&x);
        if d.is_zero() {
            break;
        }
        let Some(step) = (p.eval(&x) / d).to_f64() else { break };
        let next = root - step;
        let moved = (next - root).abs();
        if moved.is_nan() || moved > 1e-2 * root.abs().max(1.0) || next == root {
            break;
        }
        root = next;
    }
    root
}

/// Skifter polynomet eksakt fortegn tett rundt `root` (eller er null der)?
fn encloses_root(p: &UPoly, root: f64) -> bool {
    let at = |x: f64| BigRational::from_float(x).map(|x| p.eval(&x));
    let Some(value) = at(root) else { return false };
    if value.is_zero() {
        return true;
    }
    let d = root.abs() * PRECISION;
    matches!((at(root - d), at(root + d)), (Some(a), Some(b))
        if a.is_positive() != b.is_positive())
}

/// Alle reelle røtter til polynomet (koeffisienter fra grad 0), eller `None` når de ikke kan
/// finnes med sikkerhet.
pub(crate) fn real_roots(coefficients: &[BigRational], approximate: &[f64]) -> Option<Vec<f64>> {
    let p = UPoly::new(coefficients.to_vec());
    if p.degree() > MAX_DEGREE {
        return None;
    }
    let expected = count_real_roots(&p)?;
    let slope = p.derivative();
    let mut out: Vec<f64> = numeric::polynomial_roots(approximate)
        .into_iter()
        .map(|r| polish(&p, &slope, r))
        .filter(|r| !charge(&p) && encloses_root(&p, *r))
        .collect();
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() <= 2.0 * PRECISION * b.abs());
    (out.len() == expected).then_some(out)
}

type Complex = (BigRational, BigRational);

/// Er hver av de komplekse tilnærmingene nær en egen rot?
pub(crate) fn complex_roots_hold(coefficients: &[BigRational], roots: &[(f64, f64)]) -> bool {
    if coefficients.len() > MAX_DEGREE + 1 || roots.len() + 1 != coefficients.len() {
        return false;
    }
    let apart = roots.iter().enumerate().all(|(i, a)| {
        roots[..i].iter().all(|b| (a.0 - b.0).hypot(a.1 - b.1) > 1e-7 * a.0.hypot(a.1).max(1.0))
    });
    let times = |a: &Complex, b: &Complex| -> Complex {
        (&a.0 * &b.0 - &a.1 * &b.1, &a.0 * &b.1 + &a.1 * &b.0)
    };
    apart
        && roots.iter().all(|(re, im)| {
            let (Some(re_exact), Some(im_exact)) =
                (BigRational::from_float(*re), BigRational::from_float(*im))
            else {
                return false;
            };
            if budget::charge(coefficients.len() as u64 * 200) {
                return false;
            }
            let z = (re_exact, im_exact);
            let zero = (BigRational::zero(), BigRational::zero());
            let (mut value, mut slope) = (zero.clone(), zero);
            for k in coefficients.iter().rev() {
                let s = times(&slope, &z);
                slope = (s.0 + &value.0, s.1 + &value.1);
                let v = times(&value, &z);
                value = (v.0 + k, v.1);
            }
            // Newtonkorreksjonen `|p/p'|` anslår avstanden til roten.
            let norm = |a: &Complex| &a.0 * &a.0 + &a.1 * &a.1;
            let (top, bottom) = (norm(&value), norm(&slope));
            if bottom.is_zero() {
                return top.is_zero();
            }
            (top / bottom).to_f64().is_some_and(|d| d.sqrt() <= 1e-8 * re.hypot(*im).max(1.0))
        })
}
