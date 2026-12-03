//! Taylorpolynomer, eksakt.
//!
//! Funksjonen må være deriverbar i en omegn av utviklingspunktet. Det kontrolleres på uttrykket
//! slik det er skrevet, før noen forenkling kan skjule et hull eller et knekkpunkt.

use num_traits::Signed;
use skolecas_expr::{BinaryOp, Expr, UnaryOp};

use crate::calculus;
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Cn, Node};
use crate::simplify::{self, simplify};
use crate::solve::{self, Constraint};

/// Høyeste orden.
const MAX_ORDER: u32 = 20;
/// Midlertidig navn på `x − a`.
const SHIFTED: &str = "\u{2}u";

/// Funksjoner med sprang, eller som ikke er definert for reelle tall.
const NOT_SMOOTH: [&str; 14] = [
    "floor", "ceil", "round", "sign", "mod", "If", "min", "max", "gcd", "lcm", "nCr", "nPr",
    "binom", "atan2",
];

fn at(n: &Node, var: &str, a: &Node) -> Result<Node> {
    let v = simplify(&n.subs(var, a))?;
    if v == Node::Undefined || solve::is_unreal(&v) {
        return Err(CasError::Undefined);
    }
    Ok(v)
}

fn rough<T>() -> Result<T> {
    invalid("Funksjonen er ikke deriverbar i en omegn av utviklingspunktet.")
}

/// Er uttrykket (som funksjon av `var`) pent i en omegn av `a`?
fn smooth(e: &Expr, var: &str, a: &Node) -> Result<()> {
    if let Expr::Call { name, args } = e
        && e.free_symbols().contains(var)
    {
        if NOT_SMOOTH.contains(&name.as_str()) || name == "factorial" {
            return unsupported(format!("Taylorpolynom støttes ikke for «{name}»."));
        }
        if name == "abs"
            && let [u] = args.as_slice()
        {
            let value = at(&convert::from_expr(u)?, var, a)?;
            if !matches!(simplify::sign(&value), Some(1 | -1)) {
                return rough();
            }
        }
    }
    if matches!(e, Expr::Unary { op: UnaryOp::Factorial, .. }) && e.free_symbols().contains(var) {
        return unsupported("Taylorpolynom støttes ikke for fakultet av variabelen.");
    }
    for child in e.children() {
        smooth(child, var, a)?;
    }
    Ok(())
}

/// Betingelsene for at funksjonen er definert må holde strengt i punktet.
fn inside(e: &Expr, var: &str, a: &Node) -> Result<()> {
    let mut conditions = Vec::new();
    solve::constraints(e, var, &mut conditions);
    for c in conditions {
        let value = at(c.argument(), var, a)?;
        let holds = match c {
            Constraint::NonZero(_) => matches!(simplify::sign(&value), Some(1 | -1)),
            Constraint::Positive(_) | Constraint::NonNegative(_) => {
                simplify::sign(&value) == Some(1)
            }
        };
        if !holds {
            return invalid(
                "Funksjonen (eller en av de deriverte) er ikke definert i en omegn av \
                 utviklingspunktet.",
            );
        }
    }
    Ok(())
}

fn replace(e: &Expr, with: &Expr) -> Expr {
    let go = |x: &Expr| replace(x, with);
    match e {
        Expr::Symbol(s) if s == SHIFTED => with.clone(),
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr)),
        Expr::Binary { op, lhs, rhs } => Expr::binary(*op, go(lhs), go(rhs)),
        Expr::Call { name, args } => Expr::call(name.clone(), args.iter().map(go).collect()),
        other => other.clone(),
    }
}

/// Taylorpolynomet av grad høyst `order` til `f` om `var = a`, med leddene i stigende orden.
pub(crate) fn polynomial(f: &Expr, var: &str, a: &Expr, order: u32) -> Result<Expr> {
    crate::budget::run(&[f, a], || {
        if order > MAX_ORDER {
            return invalid(format!("Taylorpolynom kan ha orden høyst {MAX_ORDER}."));
        }
        let body = crate::body(f)?;
        if solve::has_unreal_constant(body) {
            return Err(CasError::Undefined);
        }
        let a_node = simplify(&convert::from_expr(a)?)?;
        if a_node.depends_on(var)
            || a_node.has_symbols()
            || a_node.any(&|x| matches!(x, Node::Const(Cn::I | Cn::Inf)) || *x == Node::Undefined)
        {
            return invalid("Utviklingspunktet må være et reelt tall.");
        }
        smooth(body, var, &a_node)?;
        inside(body, var, &a_node)?;
        let mut derivative = simplify(&convert::from_expr(body)?)?;
        let mut factorial = num_bigint::BigInt::from(1);
        let mut terms: Vec<(bool, Expr)> = Vec::new();
        let shifted = if a_node.is_zero() {
            Expr::symbol(var)
        } else {
            let (negative, size) = match a_node.as_num() {
                Some(r) if r.is_negative() => (true, node::num(-r)),
                _ => (false, a_node.clone()),
            };
            let op = if negative { BinaryOp::Add } else { BinaryOp::Sub };
            Expr::binary(op, Expr::symbol(var), convert::to_expr(&size)?)
        };
        for k in 0..=order {
            if k > 0 {
                derivative = calculus::derivative(&derivative, var, 1)?;
                factorial *= k;
            }
            if crate::budget::charge(derivative.size() as u64) {
                return Err(CasError::TooLarge);
            }
            let value = at(&derivative, var, &a_node)?;
            let inverse = node::num(num_rational::BigRational::new(1.into(), factorial.clone()));
            let coefficient = simplify(&node::mul(vec![inverse, value]))?;
            if simplify::is_zero(&coefficient) {
                continue;
            }
            let (sign, _) = node::split_coeff(&coefficient);
            let negative = sign.is_negative() && !matches!(coefficient, Node::Add(_));
            let coefficient = if negative { node::neg(coefficient) } else { coefficient };
            let term =
                node::mul(vec![coefficient, node::pow(node::sym(SHIFTED), node::n(k.into()))]);
            terms.push((negative, replace(&convert::to_expr(&term)?, &shifted)));
        }
        let mut out: Option<Expr> = None;
        for (negative, term) in terms {
            out = Some(match out {
                None if negative => Expr::negate(term),
                None => term,
                Some(acc) => {
                    let op = if negative { BinaryOp::Sub } else { BinaryOp::Add };
                    Expr::binary(op, acc, term)
                }
            });
        }
        Ok(out.unwrap_or_else(|| Expr::int(0)))
    })
}
