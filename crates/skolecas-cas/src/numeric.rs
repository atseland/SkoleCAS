//! Numeriske metoder. All flyttallsevaluering går gjennom [`skolecas_expr::eval_f64`].

use skolecas_expr::{EmptyEnv, Env, Expr, Number, eval_f64};

use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
use skolecas_num::quadrature::{self, Refusal};
use skolecas_num::search::{self, horner};
pub(crate) use skolecas_num::search::{MAX_ROOTS, changes_far_out, complex_roots, newton};

use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::node::{self, Cn, Node};
use crate::precise;

/// Verdien til et konstant uttrykk, også når den er uendelig eller udefinert (NaN).
pub(crate) fn raw_value(node: &Node) -> Option<f64> {
    eval_f64(&convert::to_expr(node).ok()?, &EmptyEnv).ok()
}

/// Verdien til et konstant uttrykk, når den er endelig og til å stole på.
pub(crate) fn value(node: &Node) -> Option<f64> {
    match reliable(node) {
        Value::Good(v) => Some(v).filter(|v| v.is_finite()),
        // Fortegn og størrelse kan fortsatt brukes grovt når leddene nuller ut hverandre.
        Value::Cancelled(v) => Some(v).filter(|v| v.is_finite()),
        Value::Failed => None,
    }
}

pub(crate) enum Value {
    Good(f64),
    /// Leddene nuller nesten ut hverandre, og høyere presisjon er ikke tilgjengelig.
    Cancelled(f64),
    Failed,
}

fn float(node: &Node) -> Option<f64> {
    eval_f64(&convert::to_expr(node).ok()?, &EmptyEnv).ok()
}

/// Størst mulig tap av siffer i en sum inne i uttrykket: `min |sum| / max |ledd|`.
fn cancellation(node: &Node) -> f64 {
    let mut worst = node.children().iter().map(|c| cancellation(c)).fold(1.0, f64::min);
    if let Node::Add(terms) = node
        && !node.has_symbols()
        && let Some(sum) = float(node)
    {
        let largest = terms.iter().filter_map(float).map(f64::abs).fold(0.0, f64::max);
        if largest > 0.0 && largest.is_finite() {
            worst = worst.min(sum.abs() / largest);
        }
    }
    worst
}

/// Største argument en periodisk funksjon kan få når det ikke er et eksakt flyttall. Feilen i
/// argumentet er omtrent `|x|·10^-16`, og den slår rett ut i funksjonsverdien.
const MAX_INEXACT_ANGLE: f64 = 1e6;

/// Har uttrykket en periodisk funksjon av et så stort tall at flyttallsverdien er meningsløs?
fn lost_period(node: &Node) -> bool {
    node.any(&|n| {
        let Node::Func(name, args) = n else { return false };
        let periodic = matches!(name.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc");
        let [a] = args.as_slice() else { return false };
        if !periodic || a.has_symbols() {
            return false;
        }
        let Some(v) = float(a) else { return false };
        // Et tall som er nøyaktig et flyttall, reduseres riktig uansett størrelse.
        v.abs() > MAX_INEXACT_ANGLE
            && !a.as_num().is_some_and(|r| BigRational::from_float(v).as_ref() == Some(r))
    })
}

pub(crate) fn reliable(node: &Node) -> Value {
    if crate::budget::charge(node.size() as u64 / 8) || lost_period(node) {
        return Value::Failed;
    }
    let Some(v) = float(node) else { return Value::Failed };
    let loss = cancellation(node);
    let degenerate = v == 0.0 || !v.is_finite() || v.abs() < f64::MIN_POSITIVE;
    if loss >= 1e-3 && !degenerate {
        return Value::Good(v);
    }
    if let Some(exact) = precise::evaluate(node) {
        return match num_traits::ToPrimitive::to_f64(&exact) {
            // En verdi som ikke er null, men blir 0 eller ∞, kan ikke skrives som flyttall.
            Some(w) if w.is_finite() && (w != 0.0 || exact.is_zero()) => Value::Good(w),
            _ => Value::Failed,
        };
    }
    if loss < 1e-11 { Value::Cancelled(v) } else { Value::Good(v) }
}

/// Et polynom med brøkkoeffisienter, regnet ut slik at utslokning ikke ødelegger verdien.
struct Polynomial {
    exact: Vec<BigRational>,
    float: Vec<f64>,
}

impl Polynomial {
    /// `node` som sum av ledd `c·var^k`, med minst grad 2.
    fn new(node: &Node, var: &str) -> Option<Polynomial> {
        let Node::Add(terms) = node else { return None };
        let mut exact: Vec<BigRational> = Vec::new();
        for t in terms {
            let (c, rest) = node::split_coeff(t);
            let k = match &rest {
                r if r.is_one() => 0,
                Node::Sym(s) if s == var => 1,
                Node::Pow(b, e) if matches!(&**b, Node::Sym(s) if s == var) => e
                    .as_num()
                    .filter(|r| r.is_integer())?
                    .numer()
                    .to_usize()
                    .filter(|k| *k <= 200)?,
                _ => return None,
            };
            if exact.len() <= k {
                exact.resize(k + 1, BigRational::zero());
            }
            exact[k] += c;
        }
        if exact.len() < 3 {
            return None;
        }
        let float = exact.iter().map(|c| c.to_f64()).collect::<Option<Vec<_>>>()?;
        Some(Polynomial { exact, float })
    }

    fn at(&self, x: f64) -> f64 {
        let value = horner(&self.float, x);
        if !value.is_finite() {
            return value;
        }
        let size = self.float.iter().rev().fold(0.0, |acc, c| acc * x.abs() + c.abs());
        let noise = size * f64::EPSILON * self.float.len() as f64 * 2.0;
        // Minst ti riktige sifre i flyttall; ellers regnes det eksakt.
        if value.abs() >= noise * 1e10 {
            return value;
        }
        let Some(x) = BigRational::from_float(x) else { return value };
        if crate::budget::charge(self.exact.len() as u64 * 2) {
            return f64::NAN;
        }
        let exact = self.exact.iter().rev().fold(BigRational::zero(), |acc, c| acc * &x + c);
        exact.to_f64().unwrap_or(value)
    }
}

/// Bytt ut polynomdelene med hjelpenavn, så de kan regnes nøyaktig.
fn extract_polynomials(node: &Node, var: &str, out: &mut Vec<Polynomial>) -> Node {
    if let Some(p) = Polynomial::new(node, var) {
        out.push(p);
        return node::sym(&format!("\u{2}p{}", out.len() - 1));
    }
    match node {
        Node::Func(name, args) => Node::Func(
            name.clone(),
            args.iter().map(|a| extract_polynomials(a, var, out)).collect(),
        ),
        Node::Pow(b, x) => Node::Pow(
            Box::new(extract_polynomials(b, var, out)),
            Box::new(extract_polynomials(x, var, out)),
        ),
        Node::Add(a) => Node::Add(a.iter().map(|c| extract_polynomials(c, var, out)).collect()),
        Node::Mul(a) => Node::Mul(a.iter().map(|c| extract_polynomials(c, var, out)).collect()),
        other => other.clone(),
    }
}

/// En funksjon av én variabel.
pub(crate) struct Fun {
    expr: Expr,
    var: String,
    polynomials: Vec<Polynomial>,
    /// Arbeidsenheter per utregning.
    cost: u64,
}

struct Point<'a> {
    fun: &'a Fun,
    x: f64,
}

impl Env for Point<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        if name == self.fun.var {
            return Some(self.x);
        }
        let index: usize = name.strip_prefix("\u{2}p")?.parse().ok()?;
        self.fun.polynomials.get(index).map(|p| p.at(self.x))
    }
}

impl Fun {
    /// Feiler når uttrykket har andre ukjente enn `var`, eller ikke kan regnes ut.
    pub(crate) fn new(node: &Node, var: &str) -> Result<Fun> {
        let cost = 1 + node.size() as u64 / 4;
        let mut polynomials = Vec::new();
        let node = extract_polynomials(node, var, &mut polynomials);
        let expr = convert::to_expr(&node)?;
        let f = Fun { expr, var: var.to_owned(), polynomials, cost };
        eval_f64(&f.expr, &Point { fun: &f, x: 0.5 })?;
        Ok(f)
    }

    pub(crate) fn at(&self, x: f64) -> f64 {
        // Uten budsjett igjen blir hele kallet forkastet; da er det ingen grunn til å regne.
        if crate::budget::charge(self.cost) {
            return f64::NAN;
        }
        eval_f64(&self.expr, &Point { fun: self, x }).unwrap_or(f64::NAN)
    }
}

// Selve søkene og integrasjonen ligger i `skolecas-num`. Her kobles de til budsjettet og
// feilmeldingene.

/// Alle røtter i `[a, b]`: oppløsningen økes til antallet står stille.
pub(crate) fn all_roots_in(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Result<Vec<f64>> {
    search::all_roots_in(f, a, b, &crate::budget::charge).map_or_else(
        || unsupported("Røttene ligger for tett til å finnes sikkert. Velg et mindre intervall."),
        Ok,
    )
}

/// Røtter i `[a, b]`.
pub(crate) fn roots_in(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Vec<f64> {
    search::roots_in(f, a, b, &crate::budget::charge)
}

/// Røtter på hele tallinja: tett rundt origo og logaritmisk utover.
pub(crate) fn roots_global(f: &dyn Fn(f64) -> f64) -> Vec<f64> {
    search::roots_global(f, &crate::budget::charge)
}

/// Som [`roots_global`], og om det fantes flere røtter enn [`MAX_ROOTS`].
pub(crate) fn roots_global_counted(f: &dyn Fn(f64) -> f64) -> (Vec<f64>, bool) {
    search::roots_global_counted(f, &crate::budget::charge)
}

/// Som [`roots_global_counted`], med ekstra tette prøver rundt `special` (poler og kanter).
pub(crate) fn roots_global_around(f: &dyn Fn(f64) -> f64, special: &[f64]) -> (Vec<f64>, bool) {
    search::roots_global_around(f, special, &crate::budget::charge)
}

/// Alle reelle røtter i et polynom (koeffisienter fra grad 0).
pub(crate) fn polynomial_roots(c: &[f64]) -> Vec<f64> {
    search::polynomial_roots(c, &crate::budget::charge)
}

/// Adaptiv numerisk integrasjon, se [`skolecas_num::quadrature::checked`].
pub(crate) fn quadrature(
    f: &dyn Fn(f64) -> f64,
    a: f64,
    b: f64,
    features: Option<&[f64]>,
    piecewise: bool,
) -> Result<f64> {
    quadrature::checked(f, a, b, features, piecewise).map_err(|refusal| match refusal {
        Refusal::Undefined => CasError::Undefined,
        Refusal::Divergent => CasError::DivergentIntegral,
        Refusal::Unseen => CasError::Unsupported(
            "Integralet kan ikke regnes ut sikkert: en smal topp i integranden kan bli \
             oversett."
                .into(),
        ),
    })
}

/// Har uttrykket trigonometriske funksjoner av `var`?
pub(crate) fn has_trig(f: &Node, var: &str) -> bool {
    f.any(&|x| {
        matches!(x, Node::Func(n, _)
            if matches!(n.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc"))
            && x.depends_on(var)
    })
}

/// Har uttrykket funksjoner med sprang?
pub(crate) fn has_steps(f: &Node) -> bool {
    f.any(&|x| {
        matches!(x, Node::Func(n, _)
            if matches!(n.as_str(), "floor" | "ceil" | "round" | "sign" | "mod" | "If"))
    })
}

/// Avrund til `digits` gjeldende siffer.
pub(crate) fn round_significant(v: f64, digits: u8) -> f64 {
    if v == 0.0 {
        return v;
    }
    skolecas_expr::format::round_significant(v, digits.clamp(1, 17))
}

/// Desimaltall som uttrykk. Heltallige verdier skrives uten desimaler.
pub(crate) fn decimal_expr(v: f64, digits: u8) -> Result<Expr> {
    let v = round_significant(v, digits) + 0.0;
    if v.is_nan() {
        return Err(CasError::Undefined);
    }
    if v.is_infinite() {
        let inf = Expr::Constant(skolecas_expr::Constant::Infinity);
        return Ok(if v > 0.0 { inf } else { Expr::negate(inf) });
    }
    let magnitude = v.abs();
    let number = if v.fract() == 0.0 && magnitude < 1e15 {
        Expr::int(magnitude as i64)
    } else {
        Expr::Number(Number::decimal(magnitude).ok_or(CasError::Undefined)?)
    };
    Ok(if v < 0.0 { Expr::negate(number) } else { number })
}

/// Hvor mange av de ønskede sifrene overlever utslokningen når uttrykket bare kan regnes i
/// flyttall?
fn trusted_digits(node: &Node, wanted: u8) -> Result<u8> {
    let loss = cancellation(node);
    if loss >= 1e-3 || precise::evaluate(node).is_some() {
        return Ok(wanted);
    }
    let left = (15.0 + loss.log10()).floor();
    if left < 3.0 {
        return unsupported(
            "Leddene nuller nesten ut hverandre, så desimalverdien blir upålitelig.",
        );
    }
    Ok(wanted.min(left as u8))
}

/// Erstatt alle konstante deluttrykk med desimaltilnærminger.
pub(crate) fn approximate(expr: &Expr, digits: u8) -> Result<Expr> {
    let constant = expr.free_symbols().is_empty();
    if constant
        && matches!(
            expr,
            Expr::Number(_)
                | Expr::Constant(_)
                | Expr::Unary { .. }
                | Expr::Binary { .. }
                | Expr::Call { .. }
        )
        && let Ok(v) = eval_f64(expr, &EmptyEnv)
    {
        let Ok(node) = convert::from_expr(expr) else { return decimal_expr(v, digits) };
        if node.is_zero() || node.any(&|x| *x == Node::Const(Cn::Inf)) {
            return decimal_expr(v, digits);
        }
        if lost_period(&node) {
            return unsupported(
                "Argumentet til en trigonometrisk funksjon er for stort til at desimalverdien \
                 kan regnes ut sikkert.",
            );
        }
        return match reliable(&node) {
            Value::Good(w) if w.is_finite() && w != 0.0 => {
                decimal_expr(w, trusted_digits(&node, digits)?)
            }
            Value::Good(w) if w.is_nan() => decimal_expr(w, digits),
            Value::Good(w) if w == 0.0 && precise::evaluate(&node).is_some() => {
                decimal_expr(w, digits)
            }
            Value::Cancelled(_) => unsupported(
                "Leddene nuller nesten ut hverandre, så desimalverdien blir upålitelig.",
            ),
            _ => unsupported(
                "Tallverdien er for stor eller for liten til å skrives som desimaltall.",
            ),
        };
    }
    let go = |e: &Expr| approximate(e, digits);
    let all = |v: &[Expr]| v.iter().map(go).collect::<Result<Vec<_>>>();
    Ok(match expr {
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr)?),
        Expr::Binary { op, lhs, rhs } => {
            // Heltallseksponenter beholdes eksakte: x^2, ikke x^2.0.
            let right = match &**rhs {
                Expr::Number(Number::Integer(_)) if *op == skolecas_expr::BinaryOp::Pow => {
                    (**rhs).clone()
                }
                other => go(other)?,
            };
            Expr::binary(*op, go(lhs)?, right)
        }
        Expr::Call { name, args } => Expr::call(name.clone(), all(args)?),
        Expr::List(v) => Expr::List(all(v)?),
        Expr::Tuple(v) => Expr::Tuple(all(v)?),
        Expr::Equation { lhs, rhs } => {
            let left = if matches!(**lhs, Expr::Symbol(_)) { (**lhs).clone() } else { go(lhs)? };
            Expr::equation(left, go(rhs)?)
        }
        Expr::Relation { op, lhs, rhs } => Expr::relation(*op, go(lhs)?, go(rhs)?),
        Expr::Assign { name, params, value } => {
            Expr::Assign { name: name.clone(), params: params.clone(), value: Box::new(go(value)?) }
        }
        Expr::Matrix(rows) => Expr::Matrix(rows.iter().map(|r| all(r)).collect::<Result<_>>()?),
        Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
            start: Box::new(go(start)?),
            end: Box::new(go(end)?),
            start_closed: *start_closed,
            end_closed: *end_closed,
        },
        other => other.clone(),
    })
}
