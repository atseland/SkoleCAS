//! Prosent, vekstfaktor og følger slik de regnes i skolen.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use skolecas_expr::{Constant, Expr, RelOp, UnaryOp, parse};

use crate::condition::{self, Assumptions};
use crate::convert;
use crate::error::{CasError, Result, invalid};
use crate::node::{self, Cn, Node};
use crate::simplify::{self, simplify};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Helper {
    Percent,
    GrowthFactor,
    PercentFromFactor,
    PercentChange,
    ArithmeticTerm,
    ArithmeticSum,
    GeometricTerm,
    GeometricSum,
}

impl Helper {
    pub(crate) fn arity(self) -> usize {
        match self {
            Helper::GrowthFactor | Helper::PercentFromFactor => 1,
            Helper::Percent | Helper::PercentChange => 2,
            _ => 3,
        }
    }
}

fn has_percent_sign(e: &Expr) -> bool {
    matches!(e, Expr::Unary { op: UnaryOp::Percent, .. })
        || e.children().into_iter().any(has_percent_sign)
}

fn number(e: &Expr) -> Result<Node> {
    if matches!(
        e,
        Expr::Equation { .. }
            | Expr::Relation { .. }
            | Expr::List(_)
            | Expr::Tuple(_)
            | Expr::Matrix(_)
            | Expr::Assign { .. }
    ) {
        return invalid("Forventet et tall eller et uttrykk.");
    }
    let n = simplify(&convert::from_expr(e)?)?;
    if n == Node::Undefined || n.any(&|x| matches!(x, Node::Const(Cn::I | Cn::Inf))) {
        return invalid("Forventet et reelt tall.");
    }
    Ok(n)
}

/// Brøken som desimaltall når den går opp: `17/20` blir `0.85`. Verdien er fortsatt eksakt.
fn terminating(r: &BigRational) -> Option<Expr> {
    if r.is_integer() || r.numer().bits() > 100 {
        return None;
    }
    let mut scale = BigInt::one();
    for places in 1..=12usize {
        scale *= 10;
        if (&scale % r.denom()).is_zero() {
            let digits = (r.numer().abs() * &scale / r.denom()).to_string();
            let digits = format!("{digits:0>width$}", width = places + 1);
            let (whole, fraction) = digits.split_at(digits.len() - places);
            // Flere sifre enn dette overlever ikke visningen.
            if digits.trim_start_matches('0').len() > 15 {
                return None;
            }
            let value = parse(&format!("{whole}.{fraction}")).ok()?;
            return Some(if r.is_negative() { Expr::negate(value) } else { value });
        }
    }
    None
}

fn decimal(n: &Node) -> Result<Expr> {
    let n = simplify(n)?;
    if let Some(shown) = n.as_num().and_then(terminating) {
        return Ok(shown);
    }
    convert::to_expr(&n)
}

fn exact(n: &Node) -> Result<Expr> {
    convert::to_expr(&simplify(n)?)
}

fn percent_values(helper: Helper, args: &[Expr]) -> Result<Expr> {
    if args.iter().any(has_percent_sign) {
        return invalid("Skriv prosenten som et tall uten %-tegn: Vekstfaktor(15), ikke 15 %.");
    }
    let v: Vec<Node> = args.iter().map(number).collect::<Result<_>>()?;
    let hundred = || node::n(100);
    match (helper, v.as_slice()) {
        // p prosent av helheten.
        (Helper::Percent, [p, whole]) => {
            decimal(&node::div(node::mul(vec![p.clone(), whole.clone()]), hundred()))
        }
        (Helper::GrowthFactor, [p]) => {
            decimal(&node::add(vec![node::n(1), node::div(p.clone(), hundred())]))
        }
        (Helper::PercentFromFactor, [f]) => {
            decimal(&node::mul(vec![hundred(), node::sub(f.clone(), node::n(1))]))
        }
        (Helper::PercentChange, [old, new]) => {
            if simplify::is_zero(old) {
                return invalid("Prosentvis endring er ikke definert når den gamle verdien er 0.");
            }
            decimal(&node::div(
                node::mul(vec![hundred(), node::sub(new.clone(), old.clone())]),
                old.clone(),
            ))
        }
        _ => invalid("Feil antall argumenter."),
    }
}

/// Antall ledd: et helt tall fra 1, eller et uttrykk med bokstaver.
fn count(n: &Node) -> Result<()> {
    if n.has_symbols() {
        return Ok(());
    }
    match n.as_num() {
        Some(r) if r.is_integer() && r.is_positive() => {
            if r.numer().bits() > 40 {
                Err(CasError::TooLarge)
            } else {
                Ok(())
            }
        }
        _ => invalid("Antall ledd (n) må være et helt tall som er minst 1."),
    }
}

fn conditional(value: Expr, condition: Expr) -> Expr {
    Expr::call(condition::WHEN, vec![value, condition])
}

fn infinite_geometric(first: &Node, ratio: &Node) -> Result<Expr> {
    if simplify::is_zero(first) {
        return Ok(Expr::int(0));
    }
    let value = || exact(&node::div(first.clone(), node::sub(node::n(1), ratio.clone())));
    if ratio.has_symbols() {
        let size = node::func1("abs", ratio.clone());
        if condition::nonneg(&node::sub(size.clone(), node::n(1)), &Assumptions::default()) {
            return invalid("Den geometriske rekken konvergerer ikke: |k| ≥ 1.");
        }
        return Ok(conditional(
            value()?,
            Expr::relation(RelOp::Lt, convert::to_expr(&size)?, Expr::int(1)),
        ));
    }
    let size = node::sub(node::n(1), node::func1("abs", ratio.clone()));
    match simplify::sign(&simplify(&size)?) {
        Some(1) => value(),
        Some(_) => invalid("Den geometriske rekken konvergerer bare når |k| < 1."),
        None => invalid("Kan ikke avgjøre om |k| < 1."),
    }
}

fn sequence(helper: Helper, args: &[Expr]) -> Result<Expr> {
    let [first, step, n] = args else { return invalid("Feil antall argumenter.") };
    let (first, step) = (number(first)?, number(step)?);
    let infinite = matches!(n, Expr::Constant(Constant::Infinity));
    if infinite {
        return match helper {
            Helper::GeometricSum => infinite_geometric(&first, &step),
            _ => invalid("Bare en geometrisk rekke kan ha uendelig mange ledd."),
        };
    }
    let n = number(n)?;
    count(&n)?;
    let before = node::sub(n.clone(), node::n(1));
    match helper {
        Helper::ArithmeticTerm => exact(&node::add(vec![first, node::mul(vec![before, step])])),
        Helper::ArithmeticSum => {
            let twice = node::mul(vec![node::n(2), first]);
            let inner = node::add(vec![twice, node::mul(vec![before, step])]);
            let value = simplify(&node::mul(vec![node::ratio(1, 2), n, inner]))?;
            if value.has_symbols() {
                crate::factor::factor(&value).or_else(|_| convert::to_expr(&value))
            } else {
                convert::to_expr(&value)
            }
        }
        Helper::GeometricTerm => exact(&node::mul(vec![first, node::pow(step, before)])),
        Helper::GeometricSum => {
            let one = node::sub(step.clone(), node::n(1));
            if simplify::is_zero(&one) {
                return exact(&node::mul(vec![first, n]));
            }
            let top = node::mul(vec![first, node::sub(node::pow(step.clone(), n), node::n(1))]);
            let value = exact(&node::div(top, one.clone()))?;
            if step.has_symbols() && !condition::nonzero(&one, &Assumptions::default()) {
                return Ok(conditional(
                    value,
                    Expr::relation(RelOp::Ne, convert::to_expr(&step)?, Expr::int(1)),
                ));
            }
            Ok(value)
        }
        _ => invalid("Feil antall argumenter."),
    }
}

pub(crate) fn run(helper: Helper, args: &[Expr]) -> Result<Expr> {
    let inputs: Vec<&Expr> = args.iter().collect();
    crate::budget::run(&inputs, || match helper {
        Helper::Percent
        | Helper::GrowthFactor
        | Helper::PercentFromFactor
        | Helper::PercentChange => percent_values(helper, args),
        _ => sequence(helper, args),
    })
}

/// `n` uten bruk andre steder: eksportert for testene av desimalformen.
#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::to_text;

    #[test]
    fn terminating_fractions_are_written_as_decimals() {
        for (p, q, want) in
            [(17, 20, "0.85"), (-1, 8, "-0.125"), (1, 1000, "0.001"), (41, 2, "20.5")]
        {
            let r = BigRational::new(p.into(), q.into());
            assert_eq!(to_text(&terminating(&r).unwrap()), want);
        }
        assert!(terminating(&BigRational::new(1.into(), 3.into())).is_none());
    }
}
