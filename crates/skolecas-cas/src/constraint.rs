//! Definisjonsmengden: betingelsene for at et uttrykk er et reelt tall, og om de holder. Alt om
//! dette står her.
//!
//! [`as_written`] leser betingelsene ut av uttrykket slik brukeren skrev det (før forenklingen
//! kan fjerne dem), [`domain`] av kanonisk form. Begge bruker [`function_conditions`].

use num_integer::Integer;
use num_traits::Signed;
use skolecas_expr::{BinaryOp, Expr, RelOp, msg};

use crate::condition::Assumptions;
use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::node::{self, Cn, Node};
use crate::numeric::{self, Fun};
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
            Constraint::NonZero(_) => v != 0.0 && !v.is_nan(),
            Constraint::Positive(_) => v > 0.0,
            Constraint::NonNegative(_) => v >= 0.0,
        }
    }

    /// Holder betingelsen i en hel omegn av et punkt der argumentet har den eksakte verdien
    /// `value`? `≠ 0` krever kjent fortegn, de andre positivt.
    pub(crate) fn holds_around(&self, value: &Node) -> bool {
        let sign = simplify::sign(value);
        match self {
            Constraint::NonZero(_) => matches!(sign, Some(1 | -1)),
            Constraint::Positive(_) | Constraint::NonNegative(_) => sign == Some(1),
        }
    }

    /// Brytes betingelsen ikke når tilordningen settes inn? Det som ikke kan regnes ut, godtas.
    pub(crate) fn allows(&self, assignment: &[(String, Node)], exact: bool) -> bool {
        let value = assignment.iter().fold(self.argument().clone(), |acc, (v, x)| acc.subs(v, x));
        self.satisfied(&value, exact) != Some(false)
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

/// Er en av betingelsene brutt i en del av `(low, high)`? Prøves midt i hver del mellom
/// betingelsenes nullpunkter og i et jevnt rutenett. Enkeltpunkter (`≠ 0`) teller ikke.
pub(crate) fn broken_between(conditions: &[Constraint], var: &str, low: f64, high: f64) -> bool {
    let (low, high) = (low.max(-1e6), high.min(1e6));
    conditions.iter().any(|c| {
        if matches!(c, Constraint::NonZero(_)) {
            return false;
        }
        let Ok(fun) = Fun::new(c.argument(), var) else { return false };
        let mut cuts = vec![low, high];
        cuts.extend((1..200).map(|i| low + (high - low) * f64::from(i) / 200.0));
        cuts.extend(numeric::roots_in(&|t| fun.at(t), low, high));
        cuts.sort_by(f64::total_cmp);
        cuts.windows(2).filter(|w| w[1] - w[0] > 1e-9 * w[1].abs().max(1.0)).any(|w| {
            let v = fun.at(f64::midpoint(w[0], w[1]));
            v.is_nan() || v < -1e-9
        })
    })
}

// Slik uttrykket er skrevet.

thread_local! {
    /// Svarene fra kommandoer inni det som løses (`Integral(…)` i `Løs(Integral(…) = 12; m)`).
    static COMPUTED: std::cell::RefCell<Vec<Expr>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Hvor mange kommandoer som er i gang, ytterste først.
    static RUNNING: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Kjør en kommando. Svaret huskes som utregnet (ikke skrevet av brukeren) så lenge kommandoen
/// utenfor er i gang; [`as_written`] leser ikke betingelser ut av det.
pub fn computed_scope<E>(
    run: impl FnOnce() -> std::result::Result<Expr, E>,
) -> std::result::Result<Expr, E> {
    let mark = COMPUTED.with(|c| c.borrow().len());
    let nested = RUNNING.with(|r| r.replace(r.get() + 1)) > 0;
    let result = run();
    RUNNING.with(|r| r.set(r.get() - 1));
    COMPUTED.with(|c| {
        let mut c = c.borrow_mut();
        c.truncate(mark);
        if nested && let Ok(answer) = &result {
            c.push(answer.clone());
        }
    });
    result
}

/// Finn definisjonsbetingelsene slik uttrykket er skrevet, for dem som avhenger av `var`. Svar
/// fra kommandoer inni oppgaven hoppes over: nevneren i antideriverten `(12m − cos 6m + 1)/m` er
/// ikke et unntak fra definisjonsmengden til `∫₀⁶ (sin(m x) + 2) dx = 12`.
pub(crate) fn as_written(expr: &Expr, var: &str, out: &mut Vec<Constraint>) {
    if COMPUTED.with(|c| c.borrow().contains(expr)) {
        return;
    }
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
            match convert::from_expr(rhs).ok().as_ref().and_then(exponent_needs) {
                Some(needs) => {
                    if let Some(make) = needs.constraint() {
                        add(out, lhs, make);
                    }
                }
                // u^v med variabel i begge er bare definert (sammenhengende) for u > 0. En
                // ukjent parameter som eksponent kan være et helt tall og gir ingen betingelse
                // her.
                None if rhs.free_symbols().contains(var) => add(out, lhs, Constraint::Positive),
                None => {}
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

// Oppgitt definisjonsmengde.

/// Betingelsene i en definisjonsmengde funksjonen har fått av brukeren (`f(x) := …, 0 <= x < 5`):
/// ulikheter, hver som en betingelse på forskjellen. En lukket grense er `NonNegative` og en åpen
/// `Positive`, så endepunktene avgjøres av samme regler som de implisitte betingelsene.
pub(crate) fn given(domain: &Expr, out: &mut Vec<Constraint>) -> Result<()> {
    match domain {
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => {
            given(lhs, out)?;
            given(rhs, out)
        }
        Expr::Relation { op, lhs, rhs } => {
            let (l, r) = (convert::from_expr(lhs)?, convert::from_expr(rhs)?);
            let (up, down) = (node::sub(l.clone(), r.clone()), node::sub(r, l));
            out.push(match op {
                RelOp::Gt => Constraint::Positive(up),
                RelOp::Ge => Constraint::NonNegative(up),
                RelOp::Lt => Constraint::Positive(down),
                RelOp::Le => Constraint::NonNegative(down),
                RelOp::Ne => Constraint::NonZero(up),
            });
            Ok(())
        }
        _ => unsupported(msg!("cas.domainNotExpressible")),
    }
}

// Potenser og funksjoner.

/// Hva en potens krever av grunntallet.
#[derive(Debug, Clone, Copy)]
struct Needs {
    /// `grunntall ≥ 0`: partallsrot eller irrasjonal eksponent.
    nonnegative: bool,
    /// `grunntall ≠ 0`: negativ eksponent.
    nonzero: bool,
}

impl Needs {
    fn constraint(self) -> Option<fn(Node) -> Constraint> {
        match (self.nonnegative, self.nonzero) {
            (true, true) => Some(Constraint::Positive),
            (true, false) => Some(Constraint::NonNegative),
            (false, true) => Some(Constraint::NonZero),
            (false, false) => None,
        }
    }
}

/// Den ene regelen for eksponenter, brukt både på skrevne og forenklede uttrykk. `None` når
/// eksponenten har bokstaver, så det ikke kan avgjøres.
fn exponent_needs(x: &Node) -> Option<Needs> {
    if let Some(r) = x.as_num() {
        return Some(Needs { nonnegative: Integer::is_even(r.denom()), nonzero: r.is_negative() });
    }
    // Irrasjonal eksponent: `u^π` krever `u ≥ 0`, og `u^(-π)` krever `u > 0`.
    (!x.has_symbols())
        .then(|| Needs { nonnegative: true, nonzero: !sign::positive(x, &Assumptions::default()) })
}

/// Betingelsene for at `b^x` i kanonisk form er et reelt tall. Til forskjell fra
/// [`as_written`] forutsettes `b > 0` når eksponenten har bokstaver.
fn power_conditions(b: &Node, x: &Node, out: &mut Vec<Constraint>) {
    let make = match exponent_needs(x) {
        Some(needs) => needs.constraint(),
        None => Some(Constraint::Positive as fn(Node) -> Constraint),
    };
    // Et tall som eksponent gir betingelsen slik den er; ellers droppes den når den er bevist.
    if let Some(make) = make
        && (x.as_num().is_some() || !sign::positive(b, &Assumptions::default()))
    {
        out.push(make(b.clone()));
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
            None => return unsupported(msg!("cas.domainNotExpressible")),
        },
    }
    for c in n.children() {
        domain(c, out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &str) -> Vec<Constraint> {
        let mut out = Vec::new();
        as_written(&skolecas_expr::parse(text).unwrap(), "x", &mut out);
        out
    }

    fn canonical(text: &str) -> Vec<Constraint> {
        let mut out = Vec::new();
        domain(&convert::from_expr(&skolecas_expr::parse(text).unwrap()).unwrap(), &mut out)
            .unwrap();
        // Tall i eksponenten (`sqrt(2)`) har sine egne betingelser.
        out.retain(|c| c.argument().depends_on("x"));
        out
    }

    #[test]
    fn written_and_canonical_powers_agree() {
        let x = || node::sym("x");
        for (text, want) in [
            ("x^pi", Constraint::NonNegative(x())),
            ("x^sqrt(2)", Constraint::NonNegative(x())),
            ("x^(-pi)", Constraint::Positive(x())),
            ("x^(1/2)", Constraint::NonNegative(x())),
            ("x^(-1/2)", Constraint::Positive(x())),
            ("x^x", Constraint::Positive(x())),
        ] {
            assert_eq!(canonical(text), std::slice::from_ref(&want), "{text}");
            assert_eq!(written(text), [want], "{text}");
        }
        // Bare den forenklede formen forutsetter positivt grunntall for en parameter.
        assert!(written("x^a").is_empty());
        assert_eq!(canonical("x^a"), [Constraint::Positive(x())]);
    }
}
