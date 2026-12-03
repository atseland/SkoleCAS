//! Felles numerisk evaluator (`Expr → f64`).
//!
//! Dette er den ENESTE flyttallsevaluatoren i workspacet. cas, num, geo og api bruker den via
//! [`Env`] for å slå opp variabler og brukerdefinerte funksjoner. Utvid her, ikke dupliser.

use crate::{BinaryOp, Constant, Expr, RelOp, UnaryOp, combinatorics};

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
        if args.iter().any(|a| a.free_symbols().contains(self.name)) {
            return None;
        }
        self.parent.call_expr(name, args)
    }
    fn degrees(&self) -> bool {
        self.parent.degrees()
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EvalError {
    #[error("ukjent navn «{0}»")]
    UnknownSymbol(String),
    #[error("ukjent funksjon «{0}»")]
    UnknownFunction(String),
    #[error("feil antall argumenter til «{0}»")]
    Arity(String),
    #[error("kan ikke regne ut dette som et tall")]
    NotNumeric,
}

/// Regner ut et uttrykk som et reelt tall. Udefinerte verdier (f.eks. `sqrt(-1)`, `1/0`) gir
/// `Ok(NaN)`/`Ok(±inf)` – bare strukturelle feil gir `Err`. Sannhetsverdier er 1.0/0.0.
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
        Expr::Unary { op, expr } => {
            let v = ev(expr)?;
            match op {
                UnaryOp::Neg => -v,
                UnaryOp::Not => bool_f(v == 0.0),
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
                BinaryOp::Div => a / b,
                BinaryOp::Pow => pow(a, b),
                BinaryOp::And => bool_f(a != 0.0 && b != 0.0),
                BinaryOp::Or => bool_f(a != 0.0 || b != 0.0),
            }
        }
        Expr::Relation { op, lhs, rhs } => {
            let (a, b) = (ev(lhs)?, ev(rhs)?);
            bool_f(match op {
                RelOp::Lt => a < b,
                RelOp::Le => a <= b,
                RelOp::Gt => a > b,
                RelOp::Ge => a >= b,
                RelOp::Ne => a != b,
            })
        }
        Expr::Call { name, args } => return call(name, args, env),
        _ => return Err(EvalError::NotNumeric),
    })
}

fn bool_f(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

/// Reell potens: negative grunntall med odde rasjonal-nevner (f.eks. `(-8)^(1/3)`) gir reelt svar.
fn pow(a: f64, b: f64) -> f64 {
    if a < 0.0 && b.fract() != 0.0 {
        for den in [3.0, 5.0, 7.0, 9.0] {
            let num = b * den;
            if (num - num.round()).abs() < 1e-9 {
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
    if name == "If" {
        return match args {
            [c, t] => Ok(if eval_f64(c, env)? != 0.0 { eval_f64(t, env)? } else { f64::NAN }),
            [c, t, f] => {
                if eval_f64(c, env)? != 0.0 {
                    eval_f64(t, env)
                } else {
                    eval_f64(f, env)
                }
            }
            _ => Err(EvalError::Arity(name.into())),
        };
    }
    let v: Vec<f64> = args.iter().map(|a| eval_f64(a, env)).collect::<Result<_, _>>()?;
    let one = |f: fn(f64) -> f64| match v.as_slice() {
        [x] => Ok(f(*x)),
        _ => Err(EvalError::Arity(name.into())),
    };
    let two = |f: fn(f64, f64) -> f64| match v.as_slice() {
        [x, y] => Ok(f(*x, *y)),
        _ => Err(EvalError::Arity(name.into())),
    };
    if env.degrees()
        && let Some(result) = in_degrees(name, &v)
    {
        return Ok(result);
    }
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
        "log" => match v.as_slice() {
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
        "root" => two(|x, n| pow(x, 1.0 / n)),
        "mod" => two(f64::rem_euclid),
        "nCr" | "binom" => two(|n, k| combinatorics::float("nCr", &[n, k])),
        "nPr" => two(|n, k| combinatorics::float("nPr", &[n, k])),
        "gcd" | "lcm" if !v.is_empty() => Ok(combinatorics::float(name, &v)),
        "min" if !v.is_empty() => Ok(v.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" if !v.is_empty() => Ok(v.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        _ => env.call(name, &v).ok_or_else(|| EvalError::UnknownFunction(name.into())),
    }
}

/// Trigonometri i gradmodus. `None` for andre funksjoner og feil antall argumenter, som da
/// behandles som vanlig.
fn in_degrees(name: &str, v: &[f64]) -> Option<f64> {
    Some(match (name, v) {
        ("sin", [x]) => sin_degrees(*x),
        ("cos", [x]) => sin_degrees(*x + 90.0),
        ("tan", [x]) => sin_degrees(*x) / sin_degrees(*x + 90.0),
        ("cot", [x]) => sin_degrees(*x + 90.0) / sin_degrees(*x),
        ("sec", [x]) => 1.0 / sin_degrees(*x + 90.0),
        ("csc", [x]) => 1.0 / sin_degrees(*x),
        ("asin", [x]) => x.asin().to_degrees(),
        ("acos", [x]) => x.acos().to_degrees(),
        ("atan", [x]) => x.atan().to_degrees(),
        ("acot", [x]) => (1.0 / x).atan().to_degrees(),
        ("atan2", [y, x]) => y.atan2(*x).to_degrees(),
        _ => return None,
    })
}

/// Sinus av en vinkel i grader, eksakt for hele rette vinkler (`sin(180°)` er 0).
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

/// Gammafunksjonen (Lanczos), eksakt for små heltall.
pub fn gamma(x: f64) -> f64 {
    // Polene i 0, -1, -2, …: refleksjonsformelen ville gitt store, meningsløse tall der.
    if x.fract() == 0.0 && x <= 0.0 {
        return f64::NAN;
    }
    if x.fract() == 0.0 && x > 0.0 && x <= 171.0 {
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
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * s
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
        let Expr::Assign { value, .. } = &f else { panic!("{f:?}") };
        assert_eq!(eval_f64(value, &BindVar { name: "x", value: 3.0, parent: &P }).unwrap(), 6.0);
        assert_eq!(to_text(&p("f(x) = x(x + 1)")), "f(x) = x*(x + 1)");
        assert_eq!(to_text(&p("x(x + 1)")), "x*(x + 1)");
        assert_eq!(to_text(&p("x(a)")), "x*a");
        assert_eq!(to_text(&p("y(A) - 1")), "y(A) - 1");
    }
}
