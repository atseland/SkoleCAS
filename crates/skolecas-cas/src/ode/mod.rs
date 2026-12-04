//! Differensiallikninger: `LøsODE(y' = 2y, y(0) = 3)`.
//!
//! Støttet: `y' = g(x)`, lineære likninger av første orden, separable likninger der `y`-siden
//! er en potens, et andregradspolynom (bl.a. den logistiske) eller en eksponential, og lineære
//! likninger av andre orden med konstante koeffisienter. Hvert svar settes inn i likningen og
//! kontrolleres i tallpunkter før det gis; består det ikke, avvises oppgaven.

use skolecas_expr::msg;
use std::collections::{BTreeMap, BTreeSet};

use num_traits::{Signed, ToPrimitive};
use skolecas_expr::{BinaryOp, Env, Expr, RelOp, eval_f64};

use crate::calculus;
use crate::condition::WHEN;
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::factor;
use crate::integrate;
use crate::node::{self, Cn, Node};
use crate::numeric;
use crate::placeholder::{P, Q, Y};
use crate::sign;
use crate::simplify::{self, simplify};

mod check;
mod first_order;
mod names;
mod second_order;

use check::{answer, constant_names, meets, verified};
use first_order::{Branch, first_order};
use names::{Condition, as_equation, condition, lower};
pub use names::{OdeNames, ode_names};
use second_order::{forcing, linear_in, particular, second_order};

fn d(f: &Node, var: &str) -> Result<Node> {
    simplify(&calculus::differentiate(f, var)?)
}

fn at(f: &Node, var: &str, value: &Node) -> Result<Node> {
    let out = simplify(&f.subs(var, value))?;
    if out == Node::Undefined {
        return invalid(msg!("cas.ode.conditionOutside"));
    }
    Ok(out)
}

/// Forenkle hvert ledd for seg. Hele summen på felles brøkstrek ville blitt uleselig.
fn tidy(n: &Node) -> Result<Node> {
    Ok(match n {
        Node::Add(terms) => node::add(terms.iter().map(simplify).collect::<Result<_>>()?),
        other => simplify(other)?,
    })
}

/// Er konstanten null? `None` når den inneholder bokstaver og ikke er identisk null.
fn vanishes(n: &Node) -> Option<bool> {
    if simplify::is_zero(n) {
        return Some(true);
    }
    if n.has_symbols() { None } else { numeric::value(n).map(|v| v.abs() < 1e-12) }
}

fn exp(x: Node) -> Node {
    node::pow(node::e(), x)
}

fn square(x: Node) -> Node {
    node::pow(x, node::n(2))
}

fn integral(f: &Node, x: &str) -> Result<Node> {
    if simplify::is_zero(f) {
        return Ok(node::n(0));
    }
    match integrate::antiderivative(f, x) {
        Ok(v) => simplify(&v),
        Err(first) => {
            let spread = simplify(&simplify::expand(f)?)?;
            integrate::antiderivative(&spread, x).and_then(|v| simplify(&v)).map_err(|_| first)
        }
    }
}

/// Likningen og betingelsene, klare til å løses.
struct Problem {
    names: OdeNames,
    /// `venstre − høyre`, med plassholdere for den ukjente og de deriverte.
    equation: Node,
    conditions: Vec<Condition>,
    /// Navnene på integrasjonskonstantene.
    constants: Vec<Node>,
    /// Koeffisienten foran den høyeste deriverte.
    leading: Node,
    /// Resten av likningen.
    rest: Node,
}

fn problem(args: &[Expr]) -> Result<Problem> {
    // Betingelser kan stå i en liste.
    let mut flat = Vec::new();
    for (i, a) in args.iter().enumerate() {
        match a {
            Expr::List(items) if i > 0 => flat.extend(items.iter().cloned()),
            other => flat.push(other.clone()),
        }
    }
    let names = ode_names(&flat)?;
    let (lhs, rhs) = as_equation(&flat[0])?;
    let equation = simplify(&node::sub(
        convert::from_expr(&lower(&lhs, &names)?)?,
        convert::from_expr(&lower(&rhs, &names)?)?,
    ))?;
    let conditions: Vec<Condition> = flat[1..]
        .iter()
        .filter(|a| !matches!(a, Expr::Symbol(_)))
        .map(|a| condition(a, &names))
        .collect::<Result<_>>()?;
    let mut taken = equation.symbols();
    for c in &conditions {
        taken.extend(c.at.symbols());
        taken.extend(c.value.symbols());
    }
    let constants = constant_names(&taken);
    let top = if names.order == 1 { P } else { Q };
    let leading = d(&equation, top)?;
    if leading.depends_on(top) || leading.is_zero() {
        return unsupported(msg!("cas.ode.firstDegree"));
    }
    let rest = simplify(&equation.subs(top, &node::n(0)))?;
    if rest == Node::Undefined {
        return unsupported(msg!("cas.ode.unverified"));
    }
    Ok(Problem { names, equation, conditions, constants, leading, rest })
}

pub(crate) fn solve(args: &[Expr]) -> Result<Expr> {
    let problem = problem(args)?;
    if problem.names.order == 1 { solve_first(&problem) } else { solve_second(&problem) }
}

fn solve_first(problem: &Problem) -> Result<Expr> {
    let Problem { names, equation, conditions, constants, leading, rest } = problem;
    let x = names.independent.as_str();
    let quotient = node::neg(node::div(rest.clone(), leading.clone()));
    let r = simplify(&quotient)?;
    if r == Node::Undefined {
        return Err(CasError::Undefined);
    }
    let shape = first_order(&r, x)?;
    // `y y' = y`: divisjonen med koeffisienten til `y'` kan ha tatt bort `y = 0`.
    let zero = node::n(0);
    let divided_away = leading.depends_on(Y)
        && !simplify::is_zero(&r.subs(Y, &zero))
        && [&leading, &rest].iter().all(|f| simplify::is_zero(&f.subs(Y, &zero)));
    match conditions.as_slice() {
        [] => {
            let mut branches = shape.general(&constants[0]);
            branches.extend(shape.lost().into_iter().map(Branch::plain));
            if divided_away {
                branches.push(Branch::plain(node::n(0)));
            }
            verified(equation, &branches, names)?;
            answer(branches, names)
        }
        [c] => {
            if divided_away && vanishes(&c.value) == Some(true) {
                return invalid(msg!("cas.ode.zeroStart"));
            }
            let branch = shape.through(x, &c.at, &c.value)?;
            let branch = Branch { value: tidy(&branch.value)?, ..branch };
            verified(equation, std::slice::from_ref(&branch), names)?;
            meets(&branch.value, x, conditions)?;
            answer(vec![branch], names)
        }
        _ => invalid(msg!("cas.ode.firstCondition")),
    }
}

fn solve_second(problem: &Problem) -> Result<Expr> {
    let Problem { names, equation, conditions, constants, leading, .. } = problem;
    let x = names.independent.as_str();
    let slope = d(equation, P)?;
    let level = d(equation, Y)?;
    for k in [leading, &slope, &level] {
        if [x, Y, P, Q].iter().any(|v| k.depends_on(v)) {
            return unsupported(msg!("cas.ode.secondLinear"));
        }
    }
    let over = |n: Node| simplify(&node::div(n, leading.clone()));
    let free = simplify(&equation.subs(Q, &node::n(0)).subs(P, &node::n(0)).subs(Y, &node::n(0)))?;
    // Likningen må virkelig være lineær: ingen ledd må være igjen utover de fire.
    let rebuilt = node::add(vec![
        node::mul(vec![leading.clone(), node::sym(Q)]),
        node::mul(vec![slope.clone(), node::sym(P)]),
        node::mul(vec![level.clone(), node::sym(Y)]),
        free.clone(),
    ]);
    if free == Node::Undefined || !simplify::is_zero(&node::sub(equation.clone(), rebuilt)) {
        return unsupported(msg!("cas.ode.linear"));
    }
    let solution = second_order(&over(slope)?, &over(level)?, &over(node::neg(free))?, x)?;
    let value = if conditions.is_empty() {
        solution.general(&constants[0], &constants[1])
    } else {
        solution.through(x, conditions)?
    };
    let branch = Branch::plain(tidy(&value)?);
    verified(equation, std::slice::from_ref(&branch), names)?;
    meets(&branch.value, x, conditions)?;
    answer(vec![branch], names)
}
