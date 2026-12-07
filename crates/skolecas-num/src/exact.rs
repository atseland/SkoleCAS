//! Summer av flyttall uten avrundingsfeil underveis. Flyttallsregningen for lange datarekker, som
//! regnearket bygger på.
//!
//! Hvert flyttall er et heltall ganger en toerpotens, så en sum av dem (og av kvadratene deres)
//! kan holdes nøyaktig og rundes av én gang til slutt. Da er svaret det samme uansett hvilken
//! rekkefølge leddene kommer i og hvordan de er gruppert, og delsummer for strekk av et område
//! kan settes sammen.

use num_bigint::{BigInt, BigUint, Sign};

/// Det nøyaktige tallet `(units + recent) · 2^exp`.
#[derive(Debug, Clone, Default)]
pub struct Exact {
    units: BigInt,
    /// De siste leddene, så lenge de får plass uten et stort tall.
    recent: i128,
    exp: i64,
}

/// `x` som `mantisse · 2^eksponent`, med odde mantisse (eller 0).
fn parts(x: f64) -> (i64, i64) {
    let bits = x.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i64;
    let fraction = (bits & ((1 << 52) - 1)) as i64;
    let (mantissa, exp) = match exponent {
        0 => (fraction, -1074),
        _ => (fraction | (1 << 52), exponent - 1075),
    };
    if mantissa == 0 {
        return (0, 0);
    }
    let zeros = mantissa.trailing_zeros();
    let mantissa = mantissa >> zeros;
    (if x.is_sign_negative() { -mantissa } else { mantissa }, exp + i64::from(zeros))
}

impl Exact {
    /// Legg til det endelige tallet `x`.
    pub fn add(&mut self, x: f64) {
        let (mantissa, exp) = parts(x);
        self.add_units(i128::from(mantissa), exp);
    }

    /// Legg til `x²`.
    pub fn add_square(&mut self, x: f64) {
        let (mantissa, exp) = parts(x);
        // Mantissen har høyst 53 bit, så kvadratet får plass.
        self.add_units(i128::from(mantissa) * i128::from(mantissa), 2 * exp);
    }

    pub fn add_exact(&mut self, other: &Exact) {
        let units = other.whole();
        if units.sign() == Sign::NoSign {
            return;
        }
        if self.is_unset() {
            *self = Exact { units, recent: 0, exp: other.exp };
            return;
        }
        if other.exp >= self.exp {
            self.units += units << (other.exp - self.exp) as u64;
        } else {
            self.lower(other.exp);
            self.units += units;
        }
    }

    /// Er ingenting lagt til ennå, så eksponenten kan velges fritt?
    fn is_unset(&self) -> bool {
        self.recent == 0 && self.units.sign() == Sign::NoSign
    }

    fn whole(&self) -> BigInt {
        &self.units + self.recent
    }

    /// Skriv om til den mindre eksponenten `exp`.
    fn lower(&mut self, exp: i64) {
        let units = self.whole() << (self.exp - exp) as u64;
        (self.units, self.recent, self.exp) = (units, 0, exp);
    }

    fn add_units(&mut self, units: i128, exp: i64) {
        if units == 0 {
            return;
        }
        if self.is_unset() {
            (self.recent, self.exp) = (units, exp);
            return;
        }
        if exp < self.exp {
            self.lower(exp);
        }
        let shift = (exp - self.exp) as u64;
        if shift >= u64::from(units.unsigned_abs().leading_zeros()) {
            self.units += BigInt::from(units) << shift;
            return;
        }
        let units = units << shift;
        match self.recent.checked_add(units) {
            Some(sum) => self.recent = sum,
            None => {
                self.units += self.recent;
                self.recent = units;
            }
        }
    }

    /// Nærmeste flyttall.
    pub fn value(&self) -> f64 {
        let (sign, magnitude) = self.whole().into_parts();
        signed(sign, nearest(magnitude, self.exp, false))
    }

    /// Nærmeste flyttall til summen delt på `count` (som ikke er 0).
    pub fn divided(&self, count: u64) -> f64 {
        let (sign, magnitude) = self.whole().into_parts();
        signed(sign, quotient(&magnitude, self.exp, &BigUint::from(count)))
    }
}

fn signed(sign: Sign, magnitude: f64) -> f64 {
    if sign == Sign::Minus { -magnitude } else { magnitude }
}

/// Variansen til `count` tall med summen `sum` og kvadratsummen `squares`: kvadratavvikene fra
/// snittet delt på `divisor`, som `numerator · 2^exp / nevner`.
fn deviations(sum: &Exact, squares: &Exact, count: u64, divisor: u64) -> (BigUint, i64, BigUint) {
    // n·Σx² − (Σx)² = n · Σ(x − snitt)², og er aldri negativ.
    let total = sum.whole();
    let mut scaled = Exact { units: squares.whole() * count, recent: 0, exp: squares.exp };
    scaled.add_exact(&Exact { units: -(&total * &total), recent: 0, exp: 2 * sum.exp });
    let denominator = BigUint::from(count) * divisor;
    (scaled.whole().into_parts().1, scaled.exp, denominator)
}

/// Variansen, riktig avrundet. `divisor` er `count` (populasjon) eller `count − 1` (utvalg).
pub fn variance(sum: &Exact, squares: &Exact, count: u64, divisor: u64) -> f64 {
    let (numerator, exp, denominator) = deviations(sum, squares, count, divisor);
    quotient(&numerator, exp, &denominator)
}

/// Standardavviket, riktig avrundet.
pub fn deviation(sum: &Exact, squares: &Exact, count: u64, divisor: u64) -> f64 {
    let (numerator, exp, denominator) = deviations(sum, squares, count, divisor);
    if numerator.bits() == 0 {
        return 0.0;
    }
    // Kvotienten skaleres til minst 112 bit og en partallseksponent før roten tas.
    let mut shift = (112 + denominator.bits() as i64 - numerator.bits() as i64).max(0);
    if (exp - shift) % 2 != 0 {
        shift += 1;
    }
    let scaled = numerator << shift as u64;
    let whole = &scaled / &denominator;
    let root = whole.sqrt();
    let inexact = &whole * &denominator != scaled || &root * &root != whole;
    nearest(root, (exp - shift) / 2, inexact)
}

/// Nærmeste flyttall til `numerator · 2^exp / denominator`.
fn quotient(numerator: &BigUint, exp: i64, denominator: &BigUint) -> f64 {
    if numerator.bits() == 0 {
        return 0.0;
    }
    // Minst 56 bit i heltallskvotienten, så resten bare avgjør avrundingen.
    let shift = (57 + denominator.bits() as i64 - numerator.bits() as i64).max(0);
    let scaled = numerator << shift as u64;
    let whole = &scaled / denominator;
    let inexact = &whole * denominator != scaled;
    nearest(whole, exp - shift, inexact)
}

/// `2^e` for en eksponent innenfor de normale tallene.
fn power(e: i64) -> f64 {
    f64::from_bits(((e + 1023) as u64) << 52)
}

/// Nærmeste flyttall til `(units + rest) · 2^exp`, der `0 ≤ rest < 1` og `rest > 0` bare når
/// `inexact`. Halve veien går til partall. Med `inexact` må `units` ha minst 55 bit.
fn nearest(units: BigUint, exp: i64, inexact: bool) -> f64 {
    let bits = units.bits() as i64;
    if bits == 0 {
        return 0.0;
    }
    let top = exp + bits - 1;
    if top > 1023 {
        return f64::INFINITY;
    }
    // Eksponenten til den minste biten svaret har plass til.
    let last = (top - 52).max(-1074);
    let drop = last - exp;
    let (mantissa, last) = if drop <= 0 {
        (low_bits(&units), exp)
    } else {
        let drop = drop as u64;
        let kept = low_bits(&(&units >> drop));
        let half = units.bit(drop - 1);
        let beyond = inexact || units.trailing_zeros().is_some_and(|zeros| zeros < drop - 1);
        (kept + u64::from(half && (beyond || kept & 1 == 1)), last)
    };
    // I to steg: svaret kan være subnormalt, eller eksponenten stor.
    let first = last / 2;
    mantissa as f64 * power(first) * power(last - first)
}

fn low_bits(units: &BigUint) -> u64 {
    units.iter_u64_digits().next().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use num_bigint::BigInt;
    use num_rational::BigRational;
    use num_traits::{Signed, Zero};

    use super::*;

    fn rational(x: f64) -> BigRational {
        BigRational::from_float(x).unwrap()
    }

    /// Ligger `x` minst like nær `exact` som begge naboene?
    fn is_nearest(x: f64, exact: &BigRational) -> bool {
        let error = |y: f64| (rational(y) - exact).abs();
        [x.next_up(), x.next_down()].iter().all(|n| !n.is_finite() || error(x) <= error(*n))
    }

    fn samples() -> Vec<Vec<f64>> {
        let wave = |k: i32, scale: f64| (f64::from(k) * 0.7).sin() * scale;
        vec![
            vec![0.1, 0.2, 0.3],
            vec![1e9 + 1.0, 1e9 + 2.0, 1e9 + 3.0],
            vec![0.1; 1000],
            vec![-0.0, 0.0, -0.0],
            vec![1e16, 1.0, -1e16],
            vec![1e308, 1e308, -1e308],
            vec![5e-324, 5e-324, 1e-320, 2.5e-308],
            vec![1e200, -1e200, 3.0],
            vec![1e-170, 2e-170, 4e-170],
            (1..200).map(|k| wave(k, 10f64.powi(k % 31 - 15))).collect(),
            (1..200).map(|k| 1e12 + wave(k, 1e-3)).collect(),
            (1..200).map(|k| wave(k, 100.0)).collect(),
        ]
    }

    #[test]
    fn sums_means_and_variances_are_correctly_rounded() {
        for data in samples() {
            let (mut sum, mut squares) = (Exact::default(), Exact::default());
            data.iter().for_each(|&x| {
                sum.add(x);
                squares.add_square(x);
            });
            let n = data.len() as u64;
            let exact_sum: BigRational = data.iter().map(|&x| rational(x)).sum();
            let count = BigRational::from_integer(BigInt::from(n));
            let mean = &exact_sum / &count;
            let squared: BigRational =
                data.iter().map(|&x| (rational(x) - &mean) * (rational(x) - &mean)).sum();
            if sum.value().is_finite() {
                assert!(is_nearest(sum.value(), &exact_sum), "sum {data:?}: {}", sum.value());
            }
            assert!(is_nearest(sum.divided(n), &mean), "snitt {data:?}");
            for divisor in [n, n - 1] {
                let wanted = &squared / BigRational::from_integer(BigInt::from(divisor));
                let var = variance(&sum, &squares, n, divisor);
                if var.is_finite() {
                    assert!(var >= 0.0 && is_nearest(var, &wanted), "varians {data:?}: {var:e}");
                } else {
                    assert!(wanted > rational(f64::MAX), "{data:?}");
                }
                let root = deviation(&sum, &squares, n, divisor);
                // Nærmest betyr at kvadratet av midtpunktene på hver side omslutter variansen.
                if root > 0.0 && root.is_finite() {
                    let two = BigRational::from_integer(BigInt::from(2));
                    let below = (rational(root) + rational(root.next_down())) / &two;
                    let above = (rational(root) + rational(root.next_up())) / &two;
                    assert!(&below * &below <= wanted && wanted <= &above * &above, "{data:?}");
                } else if root == 0.0 {
                    assert!(wanted.is_zero(), "{data:?}");
                }
            }
        }
    }

    #[test]
    fn halfway_goes_to_even() {
        let mut sum = Exact::default();
        sum.add(1.0);
        sum.add(power(-53));
        assert_eq!(sum.value(), 1.0);
        sum.add(power(-80));
        assert_eq!(sum.value(), 1.0f64.next_up());
        let mut constant = Exact::default();
        let mut squares = Exact::default();
        for _ in 0..7 {
            constant.add(0.1);
            squares.add_square(0.1);
        }
        assert_eq!(variance(&constant, &squares, 7, 6), 0.0);
        assert_eq!(deviation(&constant, &squares, 7, 6), 0.0);
    }
}
