//! Tall: eksakte heltall og brøker, eller desimaltall med originaltekst.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};
use serde::{Deserialize, Serialize};

/// Et tall. Store heltall lagres som desimalstrenger slik at de overlever JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Number {
    Integer(String),
    Rational {
        num: String,
        den: String,
    },
    /// `text` er skrivemåten (kun siffer og punktum, ev. med minus foran).
    Decimal {
        value: f64,
        text: String,
    },
}

impl From<i64> for Number {
    fn from(value: i64) -> Self {
        Number::Integer(value.to_string())
    }
}

impl Number {
    pub fn integer(value: &BigInt) -> Self {
        Number::Integer(value.to_string())
    }

    /// Normalisert brøk; blir et heltall når nevneren er 1.
    pub fn rational(value: &BigRational) -> Self {
        if value.denom().is_one() {
            Self::integer(value.numer())
        } else {
            Number::Rational { num: value.numer().to_string(), den: value.denom().to_string() }
        }
    }

    /// `None` for uendelig og NaN.
    pub fn decimal(value: f64) -> Option<Self> {
        value.is_finite().then(|| {
            // `Display` for f64 bruker aldri eksponentnotasjon.
            let mut text = value.to_string();
            if !text.contains('.') {
                text.push_str(".0");
            }
            Number::Decimal { value, text }
        })
    }

    /// Den eksakte verdien. Desimaltall tolkes etter skrivemåten (`0.1` er nøyaktig 1/10).
    /// `None` hvis strengene er ugyldige eller nevneren er null.
    pub fn to_rational(&self) -> Option<BigRational> {
        match self {
            Number::Integer(s) => s.parse::<BigInt>().ok().map(BigRational::from_integer),
            Number::Rational { num, den } => {
                let num: BigInt = num.parse().ok()?;
                let den: BigInt = den.parse().ok()?;
                (!den.is_zero()).then(|| BigRational::new(num, den))
            }
            Number::Decimal { text, .. } => {
                let (int, frac) = text.split_once('.').unwrap_or((text, ""));
                let digits: BigInt = format!("{int}{frac}").parse().ok()?;
                let scale = num_traits::pow(BigInt::from(10), frac.len());
                Some(BigRational::new(digits, scale))
            }
        }
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            Number::Decimal { value, .. } => *value,
            Number::Integer(s) => s.parse().unwrap_or(f64::NAN),
            Number::Rational { .. } => {
                self.to_rational().and_then(|r| r.to_f64()).unwrap_or(f64::NAN)
            }
        }
    }

    pub fn is_negative(&self) -> bool {
        match self {
            Number::Integer(s) => s.starts_with('-'),
            Number::Rational { num, den } => num.starts_with('-') != den.starts_with('-'),
            Number::Decimal { text, .. } => text.starts_with('-'),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_values() {
        let d = Number::decimal(0.1).unwrap();
        assert_eq!(d.to_rational(), Some(BigRational::new(1.into(), 10.into())));
        let half = Number::Decimal { value: 0.5, text: ".5".into() };
        assert_eq!(half.to_rational(), Some(BigRational::new(1.into(), 2.into())));
        assert_eq!(
            Number::rational(&BigRational::new(4.into(), 2.into())),
            Number::Integer("2".into())
        );
        assert_eq!(Number::Rational { num: "1".into(), den: "0".into() }.to_rational(), None);
        assert_eq!(Number::decimal(f64::NAN), None);
        assert_eq!(Number::decimal(2.0).unwrap().to_f64(), 2.0);
    }
}
