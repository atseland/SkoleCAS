//! Tallverdier med høy presisjon for uttrykk der flyttall slukes ut (`10⁷ − √(10¹⁴ − 1)`).

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::node::{Cn, Node};

/// Antall biter bak komma i mellomresultatene.
const BITS: u64 = 400;
const MAX_BITS: u64 = 20_000;

const PI: &str =
    "314159265358979323846264338327950288419716939937510582097494459230781640628620899";
const E: &str = "271828182845904523536028747135266249775724709369995957496696762772407663035354759";

fn constant(digits: &str) -> Option<BigRational> {
    let n: BigInt = digits.parse().ok()?;
    Some(BigRational::new(n, num_traits::pow(BigInt::from(10), digits.len() - 1)))
}

/// Avrund til `BITS` signifikante biter, så brøkene ikke vokser uten grense.
fn trim(r: BigRational) -> Option<BigRational> {
    let (n, d) = (r.numer().bits(), r.denom().bits());
    if n.max(d) > MAX_BITS {
        return None;
    }
    let spare = n.min(d).saturating_sub(BITS);
    if spare == 0 {
        return Some(r);
    }
    let denom: BigInt = r.denom() >> spare;
    if denom.is_zero() {
        return Some(r);
    }
    Some(BigRational::new(r.numer() >> spare, denom))
}

fn root(b: &BigRational, q: u32) -> Option<BigRational> {
    if b.is_zero() {
        return Some(BigRational::zero());
    }
    if b.is_negative() {
        return if q % 2 == 1 { root(&-b, q).map(|r| -r) } else { None };
    }
    // Skaler slik at heltallsroten får BITS signifikante biter.
    let magnitude = b.numer().bits() as i64 - b.denom().bits() as i64;
    let shift = (BITS as i64 - magnitude / i64::from(q)).max(0) as u64;
    if shift.saturating_mul(u64::from(q)) > MAX_BITS {
        return None;
    }
    let scaled: BigInt = (b.numer() << (shift * u64::from(q))) / b.denom();
    Some(BigRational::new(scaled.nth_root(q), BigInt::one() << shift))
}

/// Verdien til et uttrykk av tall, `π`, `e`, summer, produkter og potenser med brøkeksponent.
/// Relativ feil er omtrent `2^-390`.
pub(crate) fn evaluate(node: &Node) -> Option<BigRational> {
    match node {
        Node::Num(r) => Some(r.clone()),
        Node::Const(Cn::Pi) => constant(PI),
        Node::Const(Cn::E) => constant(E),
        Node::Add(t) => {
            let mut sum = BigRational::zero();
            for x in t {
                sum = trim(sum + evaluate(x)?)?;
            }
            Some(sum)
        }
        Node::Mul(f) => {
            let mut product = BigRational::one();
            for x in f {
                product = trim(product * evaluate(x)?)?;
            }
            Some(product)
        }
        Node::Pow(b, x) => {
            let x = x.as_num()?;
            let mut base = evaluate(b)?;
            let q = x.denom().to_u32().filter(|q| *q <= 12)?;
            if q > 1 {
                base = root(&base, q)?;
            }
            let p = x.numer().to_i64().filter(|p| p.unsigned_abs() <= 200)?;
            if base.is_zero() {
                return (p > 0).then(BigRational::zero);
            }
            let size = base.numer().bits().max(base.denom().bits());
            if size.saturating_mul(p.unsigned_abs()) > MAX_BITS {
                return None;
            }
            let power = num_traits::pow(base, p.unsigned_abs() as usize);
            trim(if p < 0 { power.recip() } else { power })
        }
        _ => None,
    }
}
