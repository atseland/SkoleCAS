//! Heltallsfunksjonene `nCr`, `nPr`, `factorial`, `gcd` og `lcm`.
//!
//! Den symbolske motoren bruker [`integer`] eksakt, og [`crate::eval_f64`] bruker den samme
//! definisjonen i flyttall for `nCr`, `nPr`, `gcd` og `lcm`. `factorial` i flyttall går derimot
//! gjennom [`crate::gamma`], som også gir verdier mellom de hele tallene (`0.5!`).
//!
//! `nCr(n, k)` og `nPr(n, k)` er definert for hele tall med `n ≥ 0`, og er `0` når `k < 0`
//! eller `k > n`. `factorial(n)` er definert for `n ≥ 0`.

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

/// Flest faktorer i et produkt.
const MAX_FACTORS: u64 = 1000;
/// Flest biter et produkt får ha.
const MAX_BITS: u64 = 100_000;

/// Antall faktorer i `nCr`/`nPr`, når produktet ikke blir for stort.
fn bounded(n: &BigInt, k: &BigInt) -> Option<u64> {
    k.to_u64().filter(|k| *k <= MAX_FACTORS && n.bits().saturating_mul(*k) <= MAX_BITS)
}

/// Verdien av funksjonen `name` i hele tall. `None` utenfor definisjonsmengden, for ukjente navn
/// og når svaret ville blitt urimelig stort.
pub fn integer(name: &str, args: &[BigInt]) -> Option<BigInt> {
    match (name, args) {
        ("factorial", [n]) => {
            let n = n.to_u64().filter(|n| *n <= MAX_FACTORS)?;
            Some((2..=n).fold(BigInt::one(), |acc, i| acc * i))
        }
        ("nCr" | "binom" | "nPr", [n, k]) => {
            if n.is_negative() {
                return None;
            }
            if k.is_negative() || k > n {
                return Some(BigInt::zero());
            }
            if name == "nPr" {
                let k = bounded(n, k)?;
                return Some((0..k).fold(BigInt::one(), |acc, i| acc * (n - i)));
            }
            let k = bounded(n, k.min(&(n - k)))?;
            // Hver delverdi er selv en binomialkoeffisient, så divisjonen går alltid opp.
            Some((0..k).fold(BigInt::one(), |acc, i| acc * (n - i) / (i + 1)))
        }
        ("gcd", [_, ..]) => Some(args.iter().fold(BigInt::zero(), |g, x| g.gcd(x))),
        ("lcm", [_, ..]) => args
            .iter()
            .try_fold(BigInt::one(), |l, x| (l.bits() + x.bits() <= MAX_BITS).then(|| l.lcm(x))),
        _ => None,
    }
}

/// [`integer`] med flyttall: `NaN` når argumentene ikke er hele tall i definisjonsmengden.
pub(crate) fn float(name: &str, args: &[f64]) -> f64 {
    let whole = |x: &f64| -> Option<BigInt> {
        let r = x.round();
        // Avrundingsstøy godtas; over 2^53 skiller ikke flyttall mellom hele tall.
        ((x - r).abs() <= 1e-9 * r.abs().max(1.0) && r.abs() <= 9_007_199_254_740_992.0)
            .then(|| BigInt::from(r as i64))
    };
    args.iter()
        .map(whole)
        .collect::<Option<Vec<_>>>()
        .and_then(|v| integer(name, &v))
        .and_then(|v| v.to_f64())
        .unwrap_or(f64::NAN)
}
