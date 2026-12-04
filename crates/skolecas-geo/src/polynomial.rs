//! Det geometrien leser ut av oppbygningen til et uttrykk uten den symbolske motoren: polynomgrad
//! og koeffisienter. Linjer, plan, kjeglesnitt og grafsøk spør her.

use skolecas_expr::{BinaryOp, Env, Expr, UnaryOp, eval_f64};

/// Hva en gradsjekk regner som polynom.
pub(crate) struct Rules {
    variables: &'static [&'static str],
    /// Høyeste grad noe ledd kan ha; over den er graden ukjent.
    max: u32,
    /// Eksponentene som godtas når grunntallet har en variabel.
    exponents: &'static [u32],
}

/// Linjer i planet.
pub(crate) const LINE: Rules = Rules { variables: &["x", "y"], max: u32::MAX, exponents: &[1] };
/// Plan i rommet. Her godtas ingen potens av en variabel, heller ikke `^1`.
pub(crate) const PLANE: Rules =
    Rules { variables: &["x", "y", "z"], max: u32::MAX, exponents: &[] };
/// Kjeglesnitt: høyst andre grad.
pub(crate) const CONIC: Rules = Rules { variables: &["x", "y"], max: 2, exponents: &[0, 1, 2] };

impl Rules {
    fn exponent(&self, expr: &Expr) -> Option<u32> {
        let Expr::Number(n) = expr else { return None };
        let value = n.to_f64();
        self.exponents.iter().copied().find(|e| f64::from(*e) == value)
    }
}

/// Polynomgraden så langt den kan ses av oppbygningen; `None` når den ikke kan det.
pub(crate) fn degree(expr: &Expr, rules: &Rules) -> Option<u32> {
    let go = |e: &Expr| degree(e, rules);
    let constant = |e: &Expr| go(e) == Some(0);
    let found = match expr {
        Expr::Number(_) | Expr::Constant(_) => 0,
        Expr::Symbol(s) => u32::from(rules.variables.contains(&s.as_str())),
        Expr::Unary { op: UnaryOp::Neg, expr } => go(expr)?,
        Expr::Unary { expr, .. } if constant(expr) => 0,
        Expr::Binary { op, lhs, rhs } => match op {
            BinaryOp::Add | BinaryOp::Sub => go(lhs)?.max(go(rhs)?),
            BinaryOp::Mul => go(lhs)?.saturating_add(go(rhs)?),
            BinaryOp::Div if constant(rhs) => go(lhs)?,
            BinaryOp::Pow if constant(lhs) && constant(rhs) => 0,
            BinaryOp::Pow => go(lhs)?.saturating_mul(rules.exponent(rhs)?),
            _ => return None,
        },
        Expr::Call { args, .. } if args.iter().all(constant) => 0,
        _ => return None,
    };
    (found <= rules.max).then_some(found)
}

/// Er begge sidene av grad høyst én?
pub(crate) fn is_linear(lhs: &Expr, rhs: &Expr, rules: &Rules) -> bool {
    [lhs, rhs].into_iter().all(|side| degree(side, rules).is_some_and(|d| d <= 1))
}

// Polynomer av grad høyst to i x og y.

/// Koeffisientene `[x², xy, y², x, y, 1]`.
type Quadratic = [f64; 6];

fn constant(v: f64) -> Quadratic {
    [0.0, 0.0, 0.0, 0.0, 0.0, v]
}

fn order(p: &Quadratic) -> u32 {
    if p[..3].iter().any(|v| *v != 0.0) { 2 } else { u32::from(p[3] != 0.0 || p[4] != 0.0) }
}

fn product(a: &Quadratic, b: &Quadratic) -> Option<Quadratic> {
    if order(a) + order(b) > 2 {
        return None;
    }
    let scale = |p: &Quadratic, k: f64| p.map(|v| v * k);
    if order(a) == 0 {
        return Some(scale(b, a[5]));
    }
    if order(b) == 0 {
        return Some(scale(a, b[5]));
    }
    Some([
        a[3] * b[3],
        a[3] * b[4] + a[4] * b[3],
        a[4] * b[4],
        a[3] * b[5] + a[5] * b[3],
        a[4] * b[5] + a[5] * b[4],
        a[5] * b[5],
    ])
}

/// Koeffisientene til et uttrykk av høyst andre grad i `x` og `y`. De regnes ut ledd for ledd, så
/// store konstantledd ikke spiser presisjonen i de andre.
pub(crate) fn quadratic(expr: &Expr, env: &dyn Env) -> Option<Quadratic> {
    if degree(expr, &CONIC)? == 0 {
        return Some(constant(eval_f64(expr, env).ok()?));
    }
    let go = |e: &Expr| quadratic(e, env);
    Some(match expr {
        Expr::Symbol(s) if s == "x" => [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        Expr::Symbol(s) if s == "y" => [0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        Expr::Unary { op: UnaryOp::Neg, expr } => go(expr)?.map(|v| -v),
        Expr::Binary { op, lhs, rhs } => match op {
            BinaryOp::Add | BinaryOp::Sub => {
                let (a, b) = (go(lhs)?, go(rhs)?);
                let sign = if *op == BinaryOp::Add { 1.0 } else { -1.0 };
                std::array::from_fn(|i| a[i] + sign * b[i])
            }
            BinaryOp::Mul => product(&go(lhs)?, &go(rhs)?)?,
            BinaryOp::Div => {
                let divisor = go(rhs)?;
                (order(&divisor) == 0).then_some(())?;
                go(lhs)?.map(|v| v / divisor[5])
            }
            BinaryOp::Pow => match CONIC.exponent(rhs)? {
                0 => constant(1.0),
                1 => go(lhs)?,
                _ => {
                    let base = go(lhs)?;
                    product(&base, &base)?
                }
            },
            _ => return None,
        },
        _ => return None,
    })
}

/// Koeffisientene `[a, b, c]` i `a·x + b·y + c` for et uttrykk av grad høyst én.
pub(crate) fn linear(expr: &Expr, env: &dyn Env) -> Option<[f64; 3]> {
    (degree(expr, &LINE)? <= 1).then_some(())?;
    let [.., x, y, one] = quadratic(expr, env)?;
    Some([x, y, one])
}

// Polynomer i én variabel.

/// Høyeste grad som behandles som polynom.
const MAX_DEGREE: usize = 60;
/// Så liten del av summen av leddene kan være ren avrunding.
const NOISE: f64 = 1e-14;

/// Et polynom i én variabel: koeffisientene fra grad 0, hver med størrelsen på leddene den er
/// summen av, så avrundingsrester (`0.1 + 0.2 - 0.3`) kan skilles fra små koeffisienter.
pub(crate) struct Univariate(Vec<(f64, f64)>);

impl Univariate {
    fn constant(v: f64) -> Self {
        Univariate(vec![(v, v.abs())])
    }

    fn add(mut self, other: Univariate, sign: f64) -> Self {
        if other.0.len() > self.0.len() {
            self.0.resize(other.0.len(), (0.0, 0.0));
        }
        for (into, (v, size)) in self.0.iter_mut().zip(other.0) {
            *into = (into.0 + sign * v, into.1 + size);
        }
        self
    }

    fn multiply(&self, other: &Univariate) -> Option<Self> {
        let length = self.0.len() + other.0.len() - 1;
        if length > MAX_DEGREE + 1 {
            return None;
        }
        let mut out = vec![(0.0, 0.0); length];
        for (i, a) in self.0.iter().enumerate() {
            for (j, b) in other.0.iter().enumerate() {
                out[i + j].0 += a.0 * b.0;
                out[i + j].1 += a.1 * b.1;
            }
        }
        Some(Univariate(out))
    }

    /// Koeffisientene uten avrundingsrester øverst; tom for nullpolynomet.
    pub(crate) fn coefficients(&self) -> Option<Vec<f64>> {
        let mut out: Vec<f64> =
            self.0.iter().map(|(v, size)| if v.abs() <= NOISE * size { 0.0 } else { *v }).collect();
        while out.last() == Some(&0.0) {
            out.pop();
        }
        out.iter().all(|v| v.is_finite()).then_some(out)
    }
}

/// `expr` som polynom i `var`, med verdiene fra `env` for alt annet. `None` når det ikke er et
/// polynom ut fra oppbygningen.
pub(crate) fn univariate(expr: &Expr, var: &str, env: &dyn Env) -> Option<Univariate> {
    if !expr.free_symbols().contains(var) {
        return eval_f64(expr, env).ok().filter(|v| v.is_finite()).map(Univariate::constant);
    }
    let go = |e: &Expr| univariate(e, var, env);
    Some(match expr {
        Expr::Symbol(s) if s == var => Univariate(vec![(0.0, 0.0), (1.0, 1.0)]),
        Expr::Unary { op: UnaryOp::Neg, expr } => Univariate::constant(0.0).add(go(expr)?, -1.0),
        Expr::Binary { op: BinaryOp::Add, lhs, rhs } => go(lhs)?.add(go(rhs)?, 1.0),
        Expr::Binary { op: BinaryOp::Sub, lhs, rhs } => go(lhs)?.add(go(rhs)?, -1.0),
        Expr::Binary { op: BinaryOp::Mul, lhs, rhs } => go(lhs)?.multiply(&go(rhs)?)?,
        Expr::Binary { op: BinaryOp::Div, lhs, rhs } if !rhs.free_symbols().contains(var) => {
            let divisor = eval_f64(rhs, env).ok().filter(|v| v.is_finite() && *v != 0.0)?;
            go(lhs)?.multiply(&Univariate::constant(1.0 / divisor))?
        }
        Expr::Binary { op: BinaryOp::Pow, lhs, rhs } if !rhs.free_symbols().contains(var) => {
            let n = eval_f64(rhs, env).ok()?;
            if n.fract() != 0.0 || !(0.0..=MAX_DEGREE as f64).contains(&n) {
                return None;
            }
            let base = go(lhs)?;
            let mut out = Univariate::constant(1.0);
            for _ in 0..n as usize {
                out = out.multiply(&base)?;
            }
            out
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::{EmptyEnv, parse};

    /// Linjer, plan og kjeglesnitt deler gradsjekken; forskjellene står i [`Rules`].
    #[test]
    fn the_rules_share_one_degree_check() {
        // Uttrykket, og graden for linjer, plan og kjeglesnitt.
        type Case = (&'static str, Option<u32>, Option<u32>, Option<u32>);
        const CASES: &[Case] = &[
            ("2 pi + sqrt(2)", Some(0), Some(0), Some(0)),
            ("x/2 - 3 y + 1", Some(1), Some(1), Some(1)),
            ("x + z", Some(1), Some(1), Some(1)),
            ("x y", Some(2), Some(2), Some(2)),
            ("x y x", Some(3), Some(3), None),
            ("x^1", Some(1), None, Some(1)),
            ("(x + y)^2", None, None, Some(2)),
            ("x^0", None, None, Some(0)),
            ("x^3", None, None, None),
            ("1/x", None, None, None),
            ("sin(x)", None, None, None),
        ];
        for (text, line, plane, conic) in CASES {
            let expr = parse(text).unwrap();
            let found = [&LINE, &PLANE, &CONIC].map(|rules| degree(&expr, rules));
            assert_eq!(found, [*line, *plane, *conic], "{text}");
        }
    }

    #[test]
    fn coefficients_of_lines_and_conics() {
        let linear = |text: &str| linear(&parse(text).unwrap(), &EmptyEnv);
        assert_eq!(linear("3 (x - 2) - y/4 + x^1"), Some([4.0, -0.25, -6.0]));
        assert_eq!(linear("x y"), None);
        let q = quadratic(&parse("(x - 1)^2 + 2 x y - y").unwrap(), &EmptyEnv);
        assert_eq!(q, Some([1.0, 2.0, 0.0, -2.0, -1.0, 1.0]));
        let one =
            univariate(&parse("0.1 t^2 + 0.2 t^2 - 0.3 t^2 + t - 1").unwrap(), "t", &EmptyEnv);
        assert_eq!(one.and_then(|p| p.coefficients()), Some(vec![-1.0, 1.0]));
    }
}
