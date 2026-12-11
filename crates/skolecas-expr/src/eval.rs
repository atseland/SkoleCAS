//! Felles numerisk evaluator (`Expr → f64`).
//!
//! Dette er den ENESTE flyttallsevaluatoren i workspacet. cas, num, geo og api bruker den via
//! [`Env`] for å slå opp variabler og brukerdefinerte funksjoner. Utvid her, ikke dupliser.

use crate::{
    BinaryOp, Constant, Expr, Message, Number, RelOp, UnaryOp, builtins, combinatorics, msg,
};

/// Oppslag av navn under evaluering.
pub trait Env {
    /// Verdien til en variabel/objekt, eller `None` hvis ukjent.
    fn var(&self, name: &str) -> Option<f64>;
    /// Kall av en brukerdefinert funksjon (`f(2)`), eller `None` hvis ukjent.
    /// Innebygde funksjoner håndteres av evaluatoren og når aldri hit.
    fn call(&self, _name: &str, _args: &[f64]) -> Option<f64> {
        None
    }
    /// Kall med UEVALUERTE argumenter, spurt FØR argumentene regnes ut og før innebygde
    /// funksjoner. Brukes for objektfunksjoner som `x(A)`, `Distance(A, B)`, `Area(poly1)`.
    /// Returner `None` for å la evaluatoren fortsette som vanlig.
    fn call_expr(&self, _name: &str, _args: &[Expr]) -> Option<Result<f64, EvalError>> {
        None
    }
    /// Gradmodus: trigonometriske funksjoner tar og gir vinkler i grader, og `30°` er tallet 30.
    /// Miljøer som pakker inn et annet, må sende valget videre.
    fn degrees(&self) -> bool {
        false
    }
}

/// Tomt miljø: kun konstanter og innebygde funksjoner.
pub struct EmptyEnv;
impl Env for EmptyEnv {
    fn var(&self, _name: &str) -> Option<f64> {
        None
    }
}

/// Én variabel bundet til en verdi, med fallback til et annet miljø (brukes ved plotting: `x`).
pub struct BindVar<'a> {
    pub name: &'a str,
    pub value: f64,
    pub parent: &'a dyn Env,
}
impl Env for BindVar<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        if name == self.name { Some(self.value) } else { self.parent.var(name) }
    }
    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        self.parent.call(name, args)
    }
    fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
        // Argumenter som nevner den bundne variabelen må regnes ut her (med bindingen).
        if args.iter().any(|a| a.mentions(self.name)) {
            return None;
        }
        self.parent.call_expr(name, args)
    }
    fn degrees(&self) -> bool {
        self.parent.degrees()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EvalError {
    UnknownSymbol(String),
    UnknownFunction(String),
    Arity(String),
    NotNumeric,
    /// `×` er vektorproduktet og har ingen tallverdi.
    Cross,
}

impl EvalError {
    pub fn message(&self) -> Message {
        match self {
            EvalError::UnknownSymbol(n) => msg!("unknownName", name = n),
            EvalError::UnknownFunction(n) => msg!("unknownFunction", name = n),
            EvalError::Arity(n) => msg!("arity", name = n),
            EvalError::NotNumeric => msg!("notNumeric"),
            EvalError::Cross => msg!("crossProduct"),
        }
    }
}

impl std::fmt::Display for EvalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for EvalError {}

/// Regner ut et uttrykk som et reelt tall. Udefinerte verdier (f.eks. `sqrt(-1)`, `1/0`) gir
/// `Ok(NaN)`/`Ok(±inf)` – bare strukturelle feil gir `Err`. Sannhetsverdier er 1.0/0.0, og NaN
/// når det ikke kan avgjøres. Likheter regnes bare ut som vilkår (i `If` og logiske uttrykk).
pub fn eval_f64(expr: &Expr, env: &dyn Env) -> Result<f64, EvalError> {
    let ev = |e: &Expr| eval_f64(e, env);
    Ok(match expr {
        Expr::Number(n) => n.to_f64(),
        Expr::Constant(c) => match c {
            Constant::Pi => std::f64::consts::PI,
            Constant::E => std::f64::consts::E,
            Constant::Infinity => f64::INFINITY,
            Constant::I => return Err(EvalError::NotNumeric),
        },
        Expr::Symbol(s) => env.var(s).ok_or_else(|| EvalError::UnknownSymbol(s.clone()))?,
        Expr::Unary { op: UnaryOp::Not, expr } => not(condition(expr, env)?),
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => {
            and(condition(lhs, env)?, condition(rhs, env)?)
        }
        Expr::Binary { op: BinaryOp::Or, lhs, rhs } => {
            not(and(not(condition(lhs, env)?), not(condition(rhs, env)?)))
        }
        Expr::Unary { op, expr } => {
            let v = ev(expr)?;
            match op {
                UnaryOp::Neg => -v,
                UnaryOp::Not => not(v),
                UnaryOp::Factorial => gamma(v + 1.0),
                UnaryOp::Percent => v / 100.0,
                UnaryOp::Degree if env.degrees() => v,
                UnaryOp::Degree => v.to_radians(),
            }
        }
        Expr::Binary { op, lhs, rhs } => {
            let (a, b) = (ev(lhs)?, ev(rhs)?);
            match op {
                BinaryOp::Add => a + b,
                BinaryOp::Sub => a - b,
                BinaryOp::Mul => a * b,
                BinaryOp::Cross => return Err(EvalError::Cross),
                // Eksakte brøker med hundrevis av siffer: hver side flyter over for seg.
                BinaryOp::Div if a.is_infinite() || b.is_infinite() => {
                    integer_quotient(lhs, rhs).unwrap_or(a / b)
                }
                BinaryOp::Div => a / b,
                BinaryOp::Pow => pow(a, b),
                BinaryOp::And => and(a, b),
                BinaryOp::Or => not(and(not(a), not(b))),
            }
        }
        Expr::Relation { op, lhs, rhs } => {
            let (a, b) = (ev(lhs)?, ev(rhs)?);
            if a.is_nan() || b.is_nan() {
                return Ok(f64::NAN);
            }
            bool_f(match op {
                RelOp::Lt => a < b,
                RelOp::Le => a <= b,
                RelOp::Gt => a > b,
                RelOp::Ge => a >= b,
                RelOp::Ne => !approximately(a, b),
            })
        }
        Expr::Call { name, args } => return call(name, args, env),
        _ => return Err(EvalError::NotNumeric),
    })
}

/// Kvotienten av to skrevne heltall, regnet eksakt. `None` for andre uttrykk.
fn integer_quotient(lhs: &Expr, rhs: &Expr) -> Option<f64> {
    fn integer(e: &Expr) -> Option<(bool, &str)> {
        match e {
            Expr::Number(Number::Integer(s)) => Some(match s.strip_prefix('-') {
                Some(digits) => (true, digits),
                None => (false, s),
            }),
            Expr::Unary { op: UnaryOp::Neg, expr } => integer(expr).map(|(n, s)| (!n, s)),
            _ => None,
        }
    }
    let ((minus_a, a), (minus_b, b)) = (integer(lhs)?, integer(rhs)?);
    let sign = if minus_a != minus_b { "-" } else { "" };
    let fraction = Number::Rational { num: format!("{sign}{a}"), den: b.to_owned() };
    Some(fraction.to_f64()).filter(|v| !v.is_nan())
}

fn bool_f(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

/// Likhet med slingringsmonn for avrunding (`0.1 + 0.2 == 0.3`).
#[expect(clippy::float_cmp, reason = "nøyaktig likhet først, så toleranse")]
fn approximately(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
}

/// Verdien av et vilkår: som [`eval_f64`], men en likhet er her sann eller usann.
fn condition(expr: &Expr, env: &dyn Env) -> Result<f64, EvalError> {
    let Expr::Equation { lhs, rhs } = expr else { return eval_f64(expr, env) };
    let (a, b) = (eval_f64(lhs, env)?, eval_f64(rhs, env)?);
    Ok(if a.is_nan() || b.is_nan() { f64::NAN } else { bool_f(approximately(a, b)) })
}

/// Treverdig logikk, der NaN er «vet ikke».
fn not(v: f64) -> f64 {
    if v.is_nan() { v } else { bool_f(v == 0.0) }
}

/// «Og» er usant så snart én side er usann, selv om den andre er ukjent.
fn and(a: f64, b: f64) -> f64 {
    if a == 0.0 || b == 0.0 {
        0.0
    } else if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        1.0
    }
}

/// `If(b1, v1, b2, v2, …, ellers)`. Bare grenen som velges, regnes ut. Er et vilkår ukjent, er
/// også svaret det.
fn conditional(args: &[Expr], env: &dyn Env) -> Result<f64, EvalError> {
    if args.len() < 2 {
        return Err(EvalError::Arity("If".into()));
    }
    let (pairs, rest) = args.as_chunks::<2>();
    for [test, value] in pairs {
        let truth = condition(test, env)?;
        if truth.is_nan() {
            return Ok(f64::NAN);
        }
        if truth != 0.0 {
            return eval_f64(value, env);
        }
    }
    match rest {
        [otherwise] => eval_f64(otherwise, env),
        _ => Ok(f64::NAN),
    }
}

/// Flest ledd en sum eller et produkt regner ut; lengre gir NaN.
const MAX_TERMS: f64 = 100_000.0;

/// `sum(ledd; k, fra, til)` og `product(…)`, eller summen/produktet av en liste.
fn series(name: &str, args: &[Expr], env: &dyn Env) -> Result<f64, EvalError> {
    let product = name == "product";
    let start = if product { 1.0 } else { 0.0 };
    let combine = |total: f64, term: f64| if product { total * term } else { total + term };
    // `sum(k^2; k, 1, 10)`: valgene etter semikolonet er variabelen og grensene.
    let flat: Vec<Expr>;
    let args = match args {
        [term, options] if options.as_options().is_some_and(|o| o.len() == 3) => {
            let options = options.as_options().unwrap_or_default();
            flat = std::iter::once(term).chain(options).cloned().collect();
            flat.as_slice()
        }
        _ => args,
    };
    let (term, variable, from, to) = match args {
        [Expr::List(items)] => {
            return items.iter().try_fold(start, |t, e| Ok(combine(t, eval_f64(e, env)?)));
        }
        [term, variable, from, to] => (term, variable, from, to),
        _ => return Err(EvalError::Arity(name.into())),
    };
    // `e` og `i` leses som konstanter av parseren, men er her vanlige navn.
    let (variable, term) = match variable {
        Expr::Symbol(s) => (s.as_str(), std::borrow::Cow::Borrowed(term)),
        Expr::Constant(c @ (Constant::E | Constant::I)) => {
            let letter = if *c == Constant::E { "e" } else { "i" };
            (letter, std::borrow::Cow::Owned(replace_constant(term, *c, letter)))
        }
        _ => return Err(EvalError::NotNumeric),
    };
    let (from, to) = (eval_f64(from, env)?, eval_f64(to, env)?);
    let count = to - from + 1.0;
    if !(from.fract() == 0.0 && to.fract() == 0.0 && count <= MAX_TERMS) {
        return Ok(f64::NAN);
    }
    (0..count.max(0.0) as usize).try_fold(start, |total, k| {
        let bound = BindVar { name: variable, value: from + k as f64, parent: env };
        Ok(combine(total, eval_f64(&term, &bound)?))
    })
}

fn replace_constant(expr: &Expr, constant: Constant, name: &str) -> Expr {
    match expr {
        Expr::Constant(c) if *c == constant => Expr::symbol(name),
        other => other.map_children(|e| replace_constant(e, constant, name)),
    }
}

/// Reell potens: negative grunntall med odde rasjonal-nevner (f.eks. `(-8)^(1/3)`) gir reelt svar.
/// Nevnere til og med 99 kjennes igjen; `root(x, n)` gjelder alle odde `n`.
#[expect(clippy::float_cmp, reason = "rem_euclid(2.0) er nøyaktig 1 for odde heltall")]
fn pow(a: f64, b: f64) -> f64 {
    if a < 0.0 && b.fract() != 0.0 {
        for den in (3..=99).step_by(2) {
            let den = f64::from(den);
            let num = b * den;
            // Store nevnere treffer tilfeldige tall med et romslig slingringsmonn.
            let slack = if den < 10.0 { 1e-9 } else { 1e-12 * num.abs().max(1.0) };
            if (num - num.round()).abs() < slack {
                let r = (-a).powf(1.0 / den);
                let n = num.round();
                let s = if n.rem_euclid(2.0) == 1.0 { -1.0 } else { 1.0 };
                return s * r.powf(n);
            }
        }
    }
    a.powf(b)
}

fn call(name: &str, args: &[Expr], env: &dyn Env) -> Result<f64, EvalError> {
    if let Some(r) = env.call_expr(name, args) {
        return r;
    }
    match name {
        "If" => return conditional(args, env),
        "sum" | "product" => return series(name, args, env),
        _ => {}
    }
    // Korte argumentlister legges på stakken; grafer regner ut tusenvis av kall.
    let mut few = [0.0; 4];
    let many: Vec<f64>;
    let v: &[f64] = if args.len() <= few.len() {
        for (slot, arg) in few.iter_mut().zip(args) {
            *slot = eval_f64(arg, env)?;
        }
        &few[..args.len()]
    } else {
        many = args.iter().map(|a| eval_f64(a, env)).collect::<Result<_, _>>()?;
        &many
    };
    if !env.degrees() {
        return in_radians(name, v, env);
    }
    // Vinkelenheten gjelder bare funksjonene som tar eller gir en vinkel.
    if builtins::gives_angle(name) {
        return in_radians(name, v, env).map(f64::to_degrees);
    }
    match v {
        [x] if builtins::takes_angle(name) => match of_degrees(name, *x) {
            Some(result) => Ok(result),
            None => in_radians(name, v, env),
        },
        _ => in_radians(name, v, env),
    }
}

/// En funksjon brukt på utregnede argumenter, med vinkler i radianer.
#[expect(clippy::float_cmp, reason = "rem_euclid(2.0) er nøyaktig 1 for odde heltall")]
fn in_radians(name: &str, v: &[f64], env: &dyn Env) -> Result<f64, EvalError> {
    let one = |f: fn(f64) -> f64| match v {
        [x] => Ok(f(*x)),
        _ => Err(EvalError::Arity(name.into())),
    };
    let two = |f: fn(f64, f64) -> f64| match v {
        [x, y] => Ok(f(*x, *y)),
        _ => Err(EvalError::Arity(name.into())),
    };
    match name {
        "sin" => one(f64::sin),
        "cos" => one(f64::cos),
        "tan" => one(f64::tan),
        "cot" => one(|x| 1.0 / x.tan()),
        "sec" => one(|x| 1.0 / x.cos()),
        "csc" => one(|x| 1.0 / x.sin()),
        "asin" => one(f64::asin),
        "acos" => one(f64::acos),
        "atan" => one(f64::atan),
        "acot" => one(|x| (1.0 / x).atan()),
        "sinh" => one(f64::sinh),
        "cosh" => one(f64::cosh),
        "tanh" => one(f64::tanh),
        "asinh" => one(f64::asinh),
        "acosh" => one(f64::acosh),
        "atanh" => one(f64::atanh),
        "sqrt" => one(f64::sqrt),
        "cbrt" => one(f64::cbrt),
        "exp" => one(f64::exp),
        "ln" => one(f64::ln),
        "lg" | "log10" => one(f64::log10),
        "log2" => one(f64::log2),
        "log" => match v {
            [x] => Ok(x.log10()),
            [b, x] => Ok(x.ln() / b.ln()),
            _ => Err(EvalError::Arity(name.into())),
        },
        "abs" => one(f64::abs),
        "factorial" => one(|x| gamma(x + 1.0)),
        "floor" => one(f64::floor),
        "ceil" => one(f64::ceil),
        "round" => one(f64::round),
        "sign" => one(|x| if x == 0.0 { 0.0 } else { x.signum() }),
        "atan2" => two(f64::atan2),
        "root" => two(|x, n| {
            if x < 0.0 && n.rem_euclid(2.0) == 1.0 { -(-x).powf(1.0 / n) } else { pow(x, 1.0 / n) }
        }),
        "mod" => two(f64::rem_euclid),
        "nCr" | "binom" => two(|n, k| combinatorics::float("nCr", &[n, k])),
        "nPr" => two(|n, k| combinatorics::float("nPr", &[n, k])),
        "gcd" | "lcm" if !v.is_empty() => Ok(combinatorics::float(name, v)),
        "min" | "max" if !v.is_empty() && v.iter().any(|x| x.is_nan()) => Ok(f64::NAN),
        "min" if !v.is_empty() => Ok(v.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" if !v.is_empty() => Ok(v.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        "gcd" | "lcm" | "min" | "max" => Err(EvalError::Arity(name.into())),
        _ => env.call(name, v).ok_or_else(|| EvalError::UnknownFunction(name.into())),
    }
}

/// En funksjon som tar en vinkel, brukt på en vinkel i grader. `None` for funksjoner uten en egen
/// utregning her.
fn of_degrees(name: &str, x: f64) -> Option<f64> {
    Some(match name {
        "sin" => sin_degrees(x),
        "cos" => sin_degrees(x + 90.0),
        "tan" => sin_degrees(x) / sin_degrees(x + 90.0),
        "cot" => sin_degrees(x + 90.0) / sin_degrees(x),
        "sec" => 1.0 / sin_degrees(x + 90.0),
        "csc" => 1.0 / sin_degrees(x),
        _ => return None,
    })
}

/// Sinus av en vinkel i grader, eksakt for hele rette vinkler (`sin(180°)` er 0).
#[expect(clippy::float_cmp, reason = "eksakte vinkler gir eksakte verdier")]
fn sin_degrees(x: f64) -> f64 {
    let turn = x.rem_euclid(360.0);
    if turn == 0.0 || turn == 180.0 {
        0.0
    } else if turn == 90.0 {
        1.0
    } else if turn == 270.0 {
        -1.0
    } else {
        turn.to_radians().sin()
    }
}

/// Gammafunksjonen (Lanczos), eksakt for små heltall. Udefinert (NaN) i polene (0, −1, −2, …),
/// uendelig når svaret er for stort for et flyttall.
pub fn gamma(x: f64) -> f64 {
    // Polene i 0, -1, -2, …: refleksjonsformelen ville gitt store, meningsløse tall der.
    if x.fract() == 0.0 && x <= 0.0 {
        return f64::NAN;
    }
    if x > 171.624_376_956_302_7 {
        return f64::INFINITY;
    }
    if x.fract() == 0.0 && x <= 171.0 {
        return (1..x as u64).fold(1.0, |acc, k| acc * k as f64);
    }
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let t = x + 7.5;
    let s = G.iter().enumerate().skip(1).fold(G[0], |acc, (i, g)| acc + g / (x + i as f64));
    // Potensen deles i to; hel flyter den over lenge før svaret gjør det.
    let half = t.powf(f64::midpoint(x, 0.5));
    (2.0 * std::f64::consts::PI).sqrt() * half * (half * (-t).exp()) * s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn e(s: &str) -> f64 {
        eval_f64(&parse(s).unwrap(), &EmptyEnv).unwrap()
    }

    #[test]
    fn basics() {
        assert_eq!(e("2+3*4"), 14.0);
        assert_eq!(e("-2^2"), -4.0);
        assert_eq!(e("5!"), 120.0);
        assert!((e("sin(30°)") - 0.5).abs() < 1e-12);
        assert!((e("(-8)^(1/3)") + 2.0).abs() < 1e-12);
        assert_eq!(e("nCr(5,2)"), 10.0);
        assert!((e("log(2, 8)") - 3.0).abs() < 1e-12);
        assert!(e("sqrt(-1)").is_nan());
        assert_eq!(e("If(2 > 1, 7, 8)"), 7.0);
        assert!((gamma(0.5) - std::f64::consts::PI.sqrt()).abs() < 1e-12);
    }

    #[test]
    fn degree_mode() {
        struct Degrees;
        impl Env for Degrees {
            fn var(&self, _: &str) -> Option<f64> {
                None
            }
            fn degrees(&self) -> bool {
                true
            }
        }
        let d = |s: &str| {
            let bound = BindVar { name: "x", value: 90.0, parent: &Degrees };
            eval_f64(&parse(s).unwrap(), &bound).unwrap()
        };
        let cases = [
            ("sin(30)", 0.5),
            ("sin(30°)", 0.5),
            ("cos(60)", 0.5),
            ("tan(45)", 1.0),
            ("asin(0.5)", 30.0),
            ("acos(0)", 90.0),
            ("atan(1)", 45.0),
            ("atan2(1, 1)", 45.0),
            ("sin(180)", 0.0),
            ("cos(90)", 0.0),
            // Gjennom en bundet variabel, slik grafer regnes ut.
            ("sin(x)", 1.0),
            // Hyperbolske funksjoner har ingen vinkel.
            ("sinh(0)", 0.0),
        ];
        for (text, expected) in cases {
            assert!((d(text) - expected).abs() < 1e-12, "{text}: {}", d(text));
        }
        assert!(!d("tan(90)").is_finite());
        assert!((e("sin(30)") - 30f64.sin()).abs() < 1e-15);
    }

    /// Hver funksjon med en vinkel regnes annerledes i gradmodus, og ingen andre.
    #[test]
    #[expect(clippy::float_cmp, reason = "nøyaktig likhet først, så toleranse")]
    fn the_angle_unit_reaches_every_angle_function() {
        struct Degrees;
        impl Env for Degrees {
            fn var(&self, _: &str) -> Option<f64> {
                None
            }
            fn degrees(&self) -> bool {
                true
            }
        }
        let mut checked = 0;
        for name in crate::builtin_function_names() {
            let arguments = if name == "atan2" { "(0.5, 0.25)" } else { "(0.5)" };
            let Ok(call) = parse(&format!("{name}{arguments}")) else { continue };
            let Ok(radians) = eval_f64(&call, &EmptyEnv) else { continue };
            let degrees = eval_f64(&call, &Degrees).unwrap();
            let Expr::Call { name, .. } = &call else { continue };
            let expected = if crate::gives_angle(name) {
                radians.to_degrees()
            } else if crate::takes_angle(name) {
                let converted = parse(&format!("{name}({})", 0.5_f64.to_radians())).unwrap();
                eval_f64(&converted, &EmptyEnv).unwrap()
            } else {
                radians
            };
            assert!(
                degrees == expected
                    || degrees.is_nan() && expected.is_nan()
                    || (degrees - expected).abs() < 1e-12 * expected.abs(),
                "{name}: {degrees} mot {expected}"
            );
            checked += 1;
        }
        // Funksjoner som ikke tar ett tall, hoppes over; en løkke som sjekker (nesten) ingenting,
        // skal ikke bestå.
        assert!(checked >= 35, "bare {checked} funksjoner sjekket");
        // Feil antall argumenter meldes likt i begge enhetene.
        for text in ["sin(1, 2)", "asin(1, 2)", "atan2(1)"] {
            let call = parse(text).unwrap_or_else(|_| Expr::call("atan2", vec![Expr::int(1)]));
            assert_eq!(eval_f64(&call, &Degrees), eval_f64(&call, &EmptyEnv), "{text}");
        }
    }

    #[test]
    fn env_binding() {
        let x = parse("x^2 + a").unwrap();
        struct A;
        impl Env for A {
            fn var(&self, n: &str) -> Option<f64> {
                (n == "a").then_some(1.0)
            }
        }
        let env = BindVar { name: "x", value: 3.0, parent: &A };
        assert_eq!(eval_f64(&x, &env).unwrap(), 10.0);
        assert!(matches!(eval_f64(&x, &A), Err(EvalError::UnknownSymbol(_))));
    }

    #[test]
    fn object_calls_and_coordinate_parsing() {
        use crate::{ParseContext, parse_with, to_text};
        struct P;
        impl Env for P {
            fn var(&self, _: &str) -> Option<f64> {
                None
            }
            fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
                match (name, args) {
                    ("x", [Expr::Symbol(p)]) if p == "A" => Some(Ok(2.0)),
                    ("y", [Expr::Symbol(p)]) if p == "A" => Some(Ok(5.0)),
                    _ => None,
                }
            }
        }
        let mut ctx = ParseContext::new();
        ctx.define_point("A");
        ctx.define_variable("a");
        let p = |s: &str| parse_with(s, &ctx).unwrap();
        assert_eq!(eval_f64(&p("x(A) + y(A)"), &P).unwrap(), 7.0);
        let f = p("f(x) = x(A)*x");
        let value = f.assigned_value().unwrap_or_else(|| panic!("{f:?}"));
        assert_eq!(eval_f64(value, &BindVar { name: "x", value: 3.0, parent: &P }).unwrap(), 6.0);
        assert_eq!(to_text(&p("f(x) = x(x + 1)")), "f(x) = x*(x + 1)");
        assert_eq!(to_text(&p("x(x + 1)")), "x*(x + 1)");
        assert_eq!(to_text(&p("x(a)")), "x*a");
        assert_eq!(to_text(&p("y(A) - 1")), "y(A) - 1");
    }
}
