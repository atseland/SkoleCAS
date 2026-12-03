//! Definisjonsmengden: betingelsene for at et uttrykk er et reelt tall, og om de holder. Alt om
//! dette står her.
//!
//! [`as_written`] leser betingelsene ut av uttrykket slik brukeren skrev det (før forenklingen
//! kan fjerne dem), [`domain`] av kanonisk form. Begge bruker [`function_conditions`].

use num_integer::Integer;
use num_rational::BigRational;
use num_traits::Signed;
use skolecas_expr::{BinaryOp, Expr};

use crate::condition::Assumptions;
use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::node::{self, Cn, Node};
use crate::numeric;
use crate::sign;
use crate::simplify;
use crate::solve::Root;

/// Betingelser for at et uttrykk skal være definert.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Constraint {
    NonZero(Node),
    Positive(Node),
    NonNegative(Node),
}

impl Constraint {
    pub(crate) fn argument(&self) -> &Node {
        match self {
            Constraint::NonZero(n) | Constraint::Positive(n) | Constraint::NonNegative(n) => n,
        }
    }

    pub(crate) fn subs(&self, var: &str, value: &Node) -> Constraint {
        match self {
            Constraint::NonZero(n) => Constraint::NonZero(n.subs(var, value)),
            Constraint::Positive(n) => Constraint::Positive(n.subs(var, value)),
            Constraint::NonNegative(n) => Constraint::NonNegative(n.subs(var, value)),
        }
    }

    /// Er betingelsen bevist sann for alle verdier symbolene kan ha under antakelsene `a`?
    pub(crate) fn proven(&self, a: &Assumptions) -> bool {
        match self {
            Constraint::NonZero(g) => sign::nonzero(g, a),
            Constraint::Positive(g) => sign::positive(g, a),
            Constraint::NonNegative(g) => sign::nonneg(g, a),
        }
    }

    /// Tillater betingelsen at argumentet har flyttallsverdien `v`? Uten slingringsmonn.
    pub(crate) fn admits(&self, v: f64) -> bool {
        match self {
            Constraint::NonZero(_) => !v.is_nan(),
            Constraint::Positive(_) => v > 0.0,
            Constraint::NonNegative(_) => v >= 0.0,
        }
    }

    /// Holder betingelsen i roten `root`?
    pub(crate) fn holds(&self, var: &str, root: &Root) -> bool {
        self.satisfied(&self.argument().subs(var, &root.sample()), root.exact) == Some(true)
    }

    /// Holder betingelsen når argumentet har fått verdien `g`? `exact` sier om verdiene som er
    /// satt inn er eksakte. `None` når verdien ikke kan regnes ut.
    pub(crate) fn satisfied(&self, g: &Node, exact: bool) -> Option<bool> {
        if *g == Node::Undefined {
            return Some(false);
        }
        if g.has_symbols() {
            return Some(
                !(matches!(self, Constraint::NonZero(_) | Constraint::Positive(_))
                    && simplify::is_zero(g)),
            );
        }
        if g.any(&|x| *x == Node::Const(Cn::I)) {
            // Numeriske komplekse røtter kan ikke kontrolleres eksakt.
            return Some(
                !(matches!(self, Constraint::NonZero(_)) && exact && simplify::is_zero(g)),
            );
        }
        let v = numeric::value(g)?;
        // En liten eksakt verdi er bare null når det kan bevises.
        let zero = v.abs() < 1e-9 && (!exact || simplify::is_zero(g));
        Some(match self {
            Constraint::NonZero(_) => !zero,
            Constraint::Positive(_) => v > 0.0 && !zero,
            Constraint::NonNegative(_) => v >= 0.0 || zero,
        })
    }
}

// ---- Slik uttrykket er skrevet ---------------------------------------------------------------

/// Finn definisjonsbetingelsene slik uttrykket er skrevet, for dem som avhenger av `var`.
pub(crate) fn as_written(expr: &Expr, var: &str, out: &mut Vec<Constraint>) {
    let add = |out: &mut Vec<Constraint>, e: &Expr, make: fn(Node) -> Constraint| {
        if e.free_symbols().contains(var)
            && let Ok(n) = convert::from_expr(e)
        {
            out.push(make(n));
        }
    };
    match expr {
        Expr::Binary { op: BinaryOp::Div, rhs, .. } => add(out, rhs, Constraint::NonZero),
        Expr::Binary { op: BinaryOp::Pow, lhs, rhs } => {
            if let Ok(x) = convert::from_expr(rhs)
                && let Some(r) = x.as_num()
            {
                let (nonnegative, nonzero) = rational_power(r);
                if nonnegative {
                    add(out, lhs, Constraint::NonNegative);
                }
                if nonzero {
                    add(out, lhs, Constraint::NonZero);
                }
            } else if lhs.free_symbols().contains(var) {
                if rhs.free_symbols().contains(var) {
                    // u^v med variabel i begge er bare definert (sammenhengende) for u > 0.
                    add(out, lhs, Constraint::Positive);
                } else if rhs.free_symbols().is_empty() {
                    // Irrasjonal eksponent: x^π krever x ≥ 0. (En ukjent parameter som
                    // eksponent gir ingen betingelse her.)
                    add(out, lhs, Constraint::NonNegative);
                }
            }
        }
        Expr::Call { name, args } if args.iter().any(|a| a.free_symbols().contains(var)) => {
            let nodes: Result<Vec<Node>> = args.iter().map(convert::from_expr).collect();
            if let Some(found) = nodes.ok().and_then(|n| function_conditions(name, &n)) {
                out.extend(found.into_iter().filter(|c| c.argument().depends_on(var)));
            }
        }
        _ => {}
    }
    for c in expr.children() {
        as_written(c, var, out);
    }
}

// ---- Potenser og funksjoner ------------------------------------------------------------------

/// Regelen for en potens med brøktall som eksponent: krever den `grunntall ≥ 0` (partallsrot) og
/// `grunntall ≠ 0` (negativ eksponent)?
fn rational_power(exponent: &BigRational) -> (bool, bool) {
    (Integer::is_even(exponent.denom()), exponent.is_negative())
}

/// Betingelsene for at `b^x` i kanonisk form er et reelt tall. Til forskjell fra
/// [`as_written`] slås `≥ 0` og `≠ 0` sammen til `> 0`, og en eksponent som ikke er et tall,
/// krever `b > 0` med mindre det er bevist.
fn power_conditions(b: &Node, x: &Node, out: &mut Vec<Constraint>) {
    match x.as_num() {
        Some(r) => match rational_power(r) {
            (true, false) => out.push(Constraint::NonNegative(b.clone())),
            (true, true) => out.push(Constraint::Positive(b.clone())),
            (false, true) => out.push(Constraint::NonZero(b.clone())),
            (false, false) => {}
        },
        None => {
            if !sign::positive(b, &Assumptions::default()) {
                out.push(Constraint::Positive(b.clone()));
            }
        }
    }
}

/// Betingelsene funksjonen `name` stiller til argumentene. Dette er den eneste tabellen: den
/// brukes både på uttrykk slik de er skrevet ([`as_written`]) og på kanonisk form
/// ([`domain`]). `None` når definisjonsmengden ikke kan skrives som ulikheter.
pub(crate) fn function_conditions(name: &str, args: &[Node]) -> Option<Vec<Constraint>> {
    let one_minus_square = |u: &Node| node::sub(node::n(1), node::pow(u.clone(), node::n(2)));
    let mut out = Vec::new();
    match (name, args) {
        (
            "sin" | "cos" | "sinh" | "cosh" | "tanh" | "asinh" | "atan" | "acot" | "abs" | "floor"
            | "ceil" | "round" | "sign" | "min" | "max" | "exp" | "cbrt",
            _,
        ) => {}
        ("ln" | "lg" | "log" | "log10" | "log2", [u]) => out.push(Constraint::Positive(u.clone())),
        ("log", [b, u]) => {
            out.push(Constraint::Positive(b.clone()));
            out.push(Constraint::Positive(u.clone()));
            out.push(Constraint::NonZero(node::sub(b.clone(), node::n(1))));
        }
        ("sqrt", [u]) => out.push(Constraint::NonNegative(u.clone())),
        ("root", [u, k]) => {
            // `root(u, k)` er `u^(1/k)`; den nullte roten finnes ikke.
            if k.as_num().is_none() || k.is_zero() {
                out.push(Constraint::NonZero(k.clone()));
            }
            if !k.is_zero() {
                power_conditions(u, &node::pow(k.clone(), node::n(-1)), &mut out);
            }
        }
        ("asin" | "acos", [u]) => out.push(Constraint::NonNegative(one_minus_square(u))),
        ("atanh", [u]) => out.push(Constraint::Positive(one_minus_square(u))),
        ("acosh", [u]) => out.push(Constraint::NonNegative(node::sub(u.clone(), node::n(1)))),
        ("tan" | "sec", [u]) => out.push(Constraint::NonZero(node::func1("cos", u.clone()))),
        ("cot" | "csc", [u]) => out.push(Constraint::NonZero(node::func1("sin", u.clone()))),
        ("mod", [_, m]) => out.push(Constraint::NonZero(m.clone())),
        _ => return None,
    }
    Some(out)
}

/// Betingelsene for at uttrykket i kanonisk form er et reelt tall. Feil når de ikke kan skrives
/// som ulikheter.
pub(crate) fn domain(n: &Node, out: &mut Vec<Constraint>) -> Result<()> {
    match n {
        Node::Undefined | Node::Const(Cn::I | Cn::Inf) => return Err(CasError::CannotSolve),
        Node::Num(_) | Node::Sym(_) | Node::Const(_) => {}
        Node::Add(_) | Node::Mul(_) => {}
        Node::Pow(b, x) => power_conditions(b, x, out),
        Node::Func(name, args) => match function_conditions(name, args) {
            Some(found) => out.extend(found),
            None => return unsupported("Definisjonsmengden til svaret kan ikke uttrykkes."),
        },
    }
    for c in n.children() {
        domain(c, out)?;
    }
    Ok(())
}
