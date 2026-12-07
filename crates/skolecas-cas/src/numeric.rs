//! Numeriske metoder. All flyttallsevaluering går gjennom [`skolecas_expr::eval_f64`].

use std::cell::Cell;

use skolecas_expr::msg;
use skolecas_expr::{EmptyEnv, Env, Expr, Number, eval_f64};

use num_bigint::{BigInt, BigUint};
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use skolecas_num::quadrature::{self, Refusal};
use skolecas_num::search::{self, horner};
pub(crate) use skolecas_num::search::{MAX_ROOTS, changes_far_out, complex_roots, newton};

use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::funcs;
use crate::node::{self, Cn, Node};
use crate::placeholder;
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

/// Størst mulig tap av siffer i en sum inne i uttrykket: `min |sum| / max |ledd|`.
fn cancellation(node: &Node) -> f64 {
    let mut worst = node.children().iter().map(|c| cancellation(c)).fold(1.0, f64::min);
    if let Node::Add(terms) = node
        && !node.has_symbols()
        && let Some(sum) = raw_value(node)
    {
        let largest = terms.iter().filter_map(raw_value).map(f64::abs).fold(0.0, f64::max);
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
pub(crate) fn lost_period(node: &Node) -> bool {
    node.any(&|n| {
        let Node::Func(name, args) = n else { return false };
        let [a] = args.as_slice() else { return false };
        if !funcs::is_trig(name) || a.has_symbols() {
            return false;
        }
        let Some(v) = raw_value(a) else { return false };
        // Et tall som er nøyaktig et flyttall, reduseres riktig uansett størrelse.
        v.abs() > MAX_INEXACT_ANGLE
            && !a.as_num().is_some_and(|r| BigRational::from_float(v).as_ref() == Some(r))
    })
}

pub(crate) fn reliable(node: &Node) -> Value {
    if crate::budget::charge(node.size() as u64 / 8) || lost_period(node) {
        return Value::Failed;
    }
    let Some(v) = raw_value(node) else { return Value::Failed };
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

/// Graden til leddet `c·var^k`, når det er et.
fn power_term(t: &Node, var: &str) -> Option<(BigRational, usize)> {
    let (c, rest) = node::split_coeff(t);
    let k = match &rest {
        r if r.is_one() => 0,
        Node::Sym(s) if s == var => 1,
        Node::Pow(b, e) if matches!(&**b, Node::Sym(s) if s == var) => {
            e.as_num().filter(|r| r.is_integer())?.numer().to_usize().filter(|k| *k <= 200)?
        }
        _ => return None,
    };
    Some((c, k))
}

fn is_power_term(t: &Node, var: &str) -> bool {
    power_term(t, var).is_some()
}

/// Et polynom med brøkkoeffisienter, regnet ut slik at utslokning ikke ødelegger verdien.
struct Polynomial {
    /// Koeffisientene ganget med fellesnevneren `denominator`.
    integer: Vec<BigInt>,
    denominator: BigInt,
    float: Vec<f64>,
    /// Siste eksakte utregning, `(x, verdi)`: samme polynom står ofte flere steder i uttrykket.
    last: Cell<Option<(u64, f64)>>,
}

impl Polynomial {
    /// `node` som sum av ledd `c·var^k`, med minst grad 2.
    fn new(node: &Node, var: &str) -> Option<Polynomial> {
        let Node::Add(terms) = node else { return None };
        let mut exact: Vec<BigRational> = Vec::new();
        for t in terms {
            let (c, k) = power_term(t, var)?;
            if exact.len() <= k {
                exact.resize(k + 1, BigRational::zero());
            }
            exact[k] += c;
        }
        if exact.len() < 3 {
            return None;
        }
        Polynomial::from_coefficients(&exact)
    }

    /// Fra koeffisientene, fra grad 0.
    fn from_coefficients(exact: &[BigRational]) -> Option<Polynomial> {
        let float = exact.iter().map(|c| c.to_f64()).collect::<Option<Vec<_>>>()?;
        let denominator = exact.iter().fold(BigInt::one(), |acc, c| acc.lcm(c.denom()));
        let integer = exact.iter().map(|c| c.numer() * (&denominator / c.denom())).collect();
        Some(Polynomial { integer, denominator, float, last: Cell::new(None) })
    }

    fn at(&self, x: f64) -> f64 {
        let value = horner(&self.float, x);
        if !value.is_finite() {
            return value;
        }
        let size = self.float.iter().rev().fold(0.0, |acc, c| acc * x.abs() + c.abs());
        let noise = size * f64::EPSILON * self.float.len() as f64 * 2.0;
        // Minst ti riktige sifre i flyttall; ellers regnes det eksakt.
        if value.abs() >= noise * 1e10 || !x.is_finite() {
            return value;
        }
        if let Some((at, exact)) = self.last.get()
            && at == x.to_bits()
        {
            return exact;
        }
        if crate::budget::charge(self.integer.len() as u64 * 2) {
            return f64::NAN;
        }
        let exact = self.exact_at(x);
        self.last.set(Some((x.to_bits(), exact)));
        exact
    }

    /// Verdien i det endelige flyttallet `x`, korrekt avrundet. `x` er `p/2^s`, så alt regnes i
    /// heltall; brøkregning ville forkortet i hvert steg.
    fn exact_at(&self, x: f64) -> f64 {
        let (mantissa, exponent, sign) = num_traits::Float::integer_decode(x);
        let mut p = BigInt::from(mantissa) * i32::from(sign);
        let mut e = i64::from(exponent);
        let zeros = i64::from(mantissa.trailing_zeros().min(63));
        if mantissa != 0 {
            p >>= zeros;
            e += zeros;
        } else {
            e = 0;
        }
        if e > 0 {
            p <<= e;
        }
        let s = (-e).max(0);
        // Σ c_k p^k 2^(s(n−k)), som deles på `denominator · 2^(sn)`.
        let mut sum = BigInt::zero();
        let mut shift = 0;
        for c in self.integer.iter().rev() {
            sum = sum * &p + (c << shift);
            shift += s;
        }
        quotient(&sum, &self.denominator, -(shift - s))
    }
}

/// `n / d · 2^exponent` som nærmeste flyttall. `d` er positiv.
fn quotient(n: &BigInt, d: &BigInt, exponent: i64) -> f64 {
    if n.is_zero() {
        return 0.0;
    }
    // Kvotienten får minst 65 biter; en rest merkes i den laveste, så avrundingen blir riktig.
    let shift = 65 + d.bits() as i64 - n.bits() as i64;
    let magnitude = n.magnitude();
    let (mut q, rest) = if shift >= 0 {
        (magnitude << shift).div_rem(d.magnitude())
    } else {
        magnitude.div_rem(&(d.magnitude() << -shift))
    };
    if !rest.is_zero() {
        q |= BigUint::one();
    }
    let mut value = q.to_f64().unwrap_or(f64::INFINITY);
    // I flere steg, så mellomresultatet ikke går ut av flyttallenes område.
    let mut left = (exponent - shift).clamp(-4000, 4000) as i32;
    while left != 0 {
        let step = left.clamp(-1000, 1000);
        value *= 2f64.powi(step);
        left -= step;
    }
    if n.is_negative() { -value } else { value }
}

/// Bytt ut polynomdelene med hjelpenavn, så de kan regnes nøyaktig.
fn extract_polynomials(node: &Node, var: &str, out: &mut Vec<Polynomial>) -> Node {
    if let Some(p) = Polynomial::new(node, var) {
        out.push(p);
        return node::sym(&placeholder::polynomial(out.len() - 1));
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
        Node::Add(a) => {
            // Polynomleddene kan også stå ganget ut ved siden av andre ledd, som i
            // `x^2 - 14x + 49 + sin(x)`.
            let (part, mut rest): (Vec<Node>, Vec<Node>) =
                a.iter().cloned().partition(|t| is_power_term(t, var));
            match Polynomial::new(&Node::Add(part.clone()), var) {
                Some(p) if !rest.is_empty() => {
                    out.push(p);
                    let name = node::sym(&placeholder::polynomial(out.len() - 1));
                    rest = rest.iter().map(|c| extract_polynomials(c, var, out)).collect();
                    rest.push(name);
                    Node::Add(rest)
                }
                _ => Node::Add(a.iter().map(|c| extract_polynomials(c, var, out)).collect()),
            }
        }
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
        let index = placeholder::polynomial_index(name)?;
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
    let found = search::roots_in_checked(f, a, b, &crate::budget::charge);
    if found.complete {
        return Ok(found.points);
    }
    // Grafen viser det søket fant og sier fra; en kommando gir en feil.
    if crate::budget::is_best_effort() && !crate::budget::exhausted() {
        crate::budget::mark_incomplete();
        return Ok(found.points);
    }
    unsupported(msg!("cas.rootsTooClose"))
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
    known: quadrature::Known,
    piecewise: bool,
) -> Result<f64> {
    quadrature::checked(f, a, b, known, piecewise).map_err(|refusal| match refusal {
        Refusal::Undefined => CasError::Undefined,
        Refusal::Divergent => CasError::DivergentIntegral,
        Refusal::Imprecise => CasError::Unsupported(msg!("cas.integralImprecise")),
        Refusal::Unseen => CasError::Unsupported(msg!("cas.narrowPeak")),
    })
}

/// Har uttrykket trigonometriske funksjoner av `var`?
pub(crate) fn has_trig(f: &Node, var: &str) -> bool {
    f.any(&|x| matches!(x, Node::Func(n, _) if funcs::is_trig(n)) && x.depends_on(var))
}

/// Har uttrykket funksjoner med sprang?
pub(crate) fn has_steps(f: &Node) -> bool {
    f.any(&|x| matches!(x, Node::Func(n, _) if funcs::has_jumps(n)))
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
        return unsupported(msg!("cas.unreliableDecimal"));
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
            return unsupported(msg!("cas.trigTooLarge"));
        }
        return match reliable(&node) {
            Value::Good(w) if w.is_finite() && w != 0.0 => {
                decimal_expr(w, trusted_digits(&node, digits)?)
            }
            Value::Good(w) if w.is_nan() => decimal_expr(w, digits),
            Value::Good(w) if w == 0.0 && precise::evaluate(&node).is_some() => {
                decimal_expr(w, digits)
            }
            Value::Cancelled(_) => unsupported(msg!("cas.unreliableDecimal")),
            _ => unsupported(msg!("cas.decimalOutOfRange")),
        };
    }
    let go = |e: &Expr| approximate(e, digits);
    Ok(match expr {
        // Heltallseksponenter beholdes eksakte: x^2, ikke x^2.0.
        Expr::Binary { op: op @ skolecas_expr::BinaryOp::Pow, lhs, rhs }
            if matches!(&**rhs, Expr::Number(Number::Integer(_))) =>
        {
            Expr::binary(*op, go(lhs)?, (**rhs).clone())
        }
        // En ukjent alene på venstresiden blir stående.
        Expr::Equation { lhs, rhs } if matches!(**lhs, Expr::Symbol(_)) => {
            Expr::equation((**lhs).clone(), go(rhs)?)
        }
        other => other.try_map_children(go)?,
    })
}

/// Har uttrykket et desimaltall skrevet som desimaltall?
pub fn has_decimal(expr: &Expr) -> bool {
    matches!(expr, Expr::Number(Number::Decimal { .. }))
        || expr.children().into_iter().any(has_decimal)
}

/// Som [`has_decimal`], men grensene i `Løs(likning, x, 0.001, 0.01)` er søkeområdet og ikke
/// data i oppgaven: de gjør ikke svaret til et desimaltall.
pub fn has_decimal_data(expr: &Expr) -> bool {
    match expr {
        Expr::Call { name, args }
            if crate::command::command_op(name) == Some(skolecas_expr::commands::CasOp::Solve) =>
        {
            args.iter()
                .enumerate()
                .filter(|(i, a)| *i == 0 || !a.free_symbols().is_empty())
                .any(|(_, a)| has_decimal_data(a))
        }
        Expr::Number(Number::Decimal { .. }) => true,
        other => other.children().into_iter().any(has_decimal_data),
    }
}

/// Svaret til en rad med desimaltall (brukerens valg 2026-12-07): alle eksakte tall som ikke er
/// heltall, og konstante deluttrykk som `ln(3)/60`, blir desimaltall. Heltall, heltallseksponenter
/// og røtter (`x^(1/2)`) står som de er, det samme gjør desimaltall som allerede finnes. En
/// brøk `a/n` med konstant nevner blir `0.2*a`, så ingen brøker står igjen mellom desimaltallene.
pub fn decimalize(expr: &Expr, digits: u8) -> Result<Expr> {
    decimalized(expr, digits, true)
}

/// `alone`: uttrykket er hele svaret eller en hel verdi i en liste, et punkt eller en likning.
/// Da regnes også `π` og `e` ut; inni et uttrykk med ukjente (`e^(-0.4t)`) står de som de er.
fn decimalized(expr: &Expr, digits: u8, alone: bool) -> Result<Expr> {
    use skolecas_expr::BinaryOp;
    let go = |e: &Expr| decimalized(e, digits, false);
    let each = |e: &Expr| decimalized(e, digits, alone);
    let constant = expr.free_symbols().is_empty();
    Ok(match expr {
        Expr::Number(Number::Rational { .. }) => approximate(expr, digits)?,
        Expr::Number(_) | Expr::Symbol(_) | Expr::Text(_) => expr.clone(),
        Expr::Constant(_) if !alone => expr.clone(),
        Expr::Constant(_) | Expr::Unary { .. } | Expr::Binary { .. } | Expr::Call { .. }
            if constant && !is_literal_number(expr) =>
        {
            approximate(expr, digits)?
        }
        Expr::Binary { op: BinaryOp::Div, lhs, rhs } if rhs.free_symbols().is_empty() => {
            let inverse = Expr::binary(BinaryOp::Div, Expr::int(1), (**rhs).clone());
            let product = Expr::binary(BinaryOp::Mul, go(lhs)?, approximate(&inverse, digits)?);
            fold_numbers(product, digits)?
        }
        Expr::Binary { op: BinaryOp::Mul, .. } => fold_numbers(expr.try_map_children(go)?, digits)?,
        Expr::Binary { op: BinaryOp::Pow, lhs, rhs } if keeps_exponent(rhs) => {
            Expr::binary(BinaryOp::Pow, go(lhs)?, (**rhs).clone())
        }
        Expr::List(_) | Expr::Tuple(_) | Expr::Equation { .. } | Expr::Relation { .. } => {
            expr.try_map_children(each)?
        }
        other => other.try_map_children(go)?,
    })
}

/// Tallfaktorene i et produkt slås sammen til ett desimaltall: `-2*t*0.2` blir `-0.4*t`.
fn fold_numbers(product: Expr, digits: u8) -> Result<Expr> {
    use skolecas_expr::BinaryOp;
    fn factors(e: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Binary { op: BinaryOp::Mul, lhs, rhs } => {
                factors(lhs, out);
                factors(rhs, out);
            }
            other => out.push(other.clone()),
        }
    }
    let mut all = Vec::new();
    factors(&product, &mut all);
    let (numbers, rest): (Vec<Expr>, Vec<Expr>) = all.into_iter().partition(is_literal_number);
    if numbers.len() < 2 || rest.is_empty() {
        return Ok(product);
    }
    let value = numbers
        .into_iter()
        .reduce(|a, b| Expr::binary(BinaryOp::Mul, a, b))
        .map_or(Ok(Expr::int(1)), |p| approximate(&p, digits))?;
    let mut out = vec![value];
    out.extend(rest);
    Ok(out.into_iter().reduce(|a, b| Expr::binary(BinaryOp::Mul, a, b)).unwrap_or(product))
}

/// `5`, `-5` og `1/2` er tall som står som de er; resten av konstante uttrykk regnes ut.
fn is_literal_number(expr: &Expr) -> bool {
    match expr {
        Expr::Number(_) => true,
        Expr::Unary { op: skolecas_expr::UnaryOp::Neg, expr } => is_literal_number(expr),
        _ => false,
    }
}

/// Heltall og røtter (`1/n`) som eksponent skrives ikke som desimaltall. Andre brøker er
/// eksponenter som `-2t/5` i `e^(-2t/5)`, og blir desimaltall.
fn keeps_exponent(rhs: &Expr) -> bool {
    use skolecas_expr::BinaryOp;
    match rhs {
        Expr::Number(Number::Integer(_)) => true,
        Expr::Unary { expr, .. } => keeps_exponent(expr),
        Expr::Binary { op: BinaryOp::Div, lhs, rhs } => {
            matches!(&**lhs, Expr::Number(Number::Integer(n)) if n == "1")
                && matches!(&**rhs, Expr::Number(Number::Integer(_)))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Heltallsregningen skal gi samme verdi som brøkregning, bit for bit.
    #[test]
    fn exact_polynomials_agree_with_rational_arithmetic() {
        let r = |n: i64, d: i64| BigRational::new(BigInt::from(n), BigInt::from(d));
        let polynomials = [
            vec![r(1, 1), r(-2, 1), r(1, 1)],
            vec![r(-32, 1), r(0, 1), r(80, 1), r(0, 1), r(-80, 1), r(0, 1), r(40, 1)],
            vec![r(1, 3), r(-7, 11), r(0, 1), r(5, 1_000_000_007)],
            vec![r(0, 1), r(0, 1), r(-1, 7)],
        ];
        let points =
            [0.0, 1.0, -1.0, 3.0, 1.0 + 1e-9, 0.999_999, -2.5e-7, std::f64::consts::SQRT_2];
        let far = [1e-300, -1e-310, 5e-324, 1e20, -1e120, 2f64.powi(60)];
        for c in &polynomials {
            let p = Polynomial::from_coefficients(c).unwrap();
            for x in points.into_iter().chain(far) {
                let at = BigRational::from_float(x).unwrap();
                let want = c.iter().rev().fold(BigRational::zero(), |acc, c| acc * &at + c);
                let want = want.to_f64().unwrap();
                let got = p.exact_at(x);
                // Subnormale tall avrundes to ganger.
                let near = want.abs() < f64::MIN_POSITIVE && (got - want).abs() <= 1e-323;
                assert!(got == want || near, "{c:?} i {x:e}: {got:e} != {want:e}");
            }
        }
    }
}
