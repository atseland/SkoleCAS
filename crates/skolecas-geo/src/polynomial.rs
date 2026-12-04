//! Det geometrien leser ut av oppbygningen til et uttrykk uten den symbolske motoren: polynomgrad
//! og koeffisienter. Linjer, plan, kjeglesnitt og grafsøk spør her.

use skolecas_expr::{BinaryOp, Env, Expr, UnaryOp};
use skolecas_space::polynomial::{Expansion, Polynomial, mentions};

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

// Koeffisientene. Selve utmultipliseringen er [`skolecas_space::polynomial`].

/// Koeffisientene `[x², xy, y², x, y, 1]`.
type Quadratic = [f64; 6];

/// Koeffisientene til et uttrykk av høyst andre grad i `x` og `y`. De regnes ut ledd for ledd, så
/// store konstantledd ikke spiser presisjonen i de andre.
pub(crate) fn quadratic(expr: &Expr, env: &dyn Env) -> Option<Quadratic> {
    degree(expr, &CONIC)?;
    let constant = |e: &Expr| degree(e, &CONIC) == Some(0);
    let expansion = Expansion { variables: &["x", "y"], env, max_degree: 2, constant: &constant };
    let p = expansion.polynomial(expr)?;
    Some(
        [[2, 0, 0], [1, 1, 0], [0, 2, 0], [1, 0, 0], [0, 1, 0], [0, 0, 0]]
            .map(|powers| p.sum(powers)),
    )
}

/// Koeffisientene `[a, b, c]` i `a·x + b·y + c` for et uttrykk av grad høyst én.
pub(crate) fn linear(expr: &Expr, env: &dyn Env) -> Option<[f64; 3]> {
    (degree(expr, &LINE)? <= 1).then_some(())?;
    let [.., x, y, one] = quadratic(expr, env)?;
    Some([x, y, one])
}

/// Høyeste grad som behandles som polynom i én variabel.
const MAX_DEGREE: u32 = 60;

/// Et polynom i én variabel.
pub(crate) struct Univariate(Polynomial);

impl Univariate {
    /// Koeffisientene fra grad 0, uten avrundingsrester øverst; tom for nullpolynomet.
    pub(crate) fn coefficients(&self) -> Option<Vec<f64>> {
        let mut out: Vec<f64> =
            (0..=self.0.degree()).map(|n| self.0.coefficient([n, 0, 0])).collect();
        while out.last() == Some(&0.0) {
            out.pop();
        }
        out.iter().all(|v| v.is_finite()).then_some(out)
    }
}

/// `expr` som polynom i `var`, med verdiene fra `env` for alt annet. `None` når det ikke er et
/// polynom ut fra oppbygningen.
pub(crate) fn univariate(expr: &Expr, var: &str, env: &dyn Env) -> Option<Univariate> {
    let variables = [var];
    let constant = |e: &Expr| !mentions(e, &variables);
    let expansion =
        Expansion { variables: &variables, env, max_degree: MAX_DEGREE, constant: &constant };
    expansion.polynomial(expr).map(Univariate)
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

    /// Det som ikke er et polynom, og randtilfellene, for kjeglesnitt og grafsøk.
    #[test]
    fn what_conics_and_searches_refuse() {
        let conic = |text: &str| quadratic(&parse(text).unwrap(), &EmptyEnv);
        assert_eq!(conic("x^0 + y"), None);
        assert_eq!(conic("x/(y - y)"), None);
        assert_eq!(conic("x y/4 - 2^2"), Some([0.0, 0.25, 0.0, 0.0, 0.0, -4.0]));
        let search = |text: &str| {
            univariate(&parse(text).unwrap(), "t", &EmptyEnv).and_then(|p| p.coefficients())
        };
        assert_eq!(search("(t + 1)^3/2 - t^3/2"), Some(vec![0.5, 1.5, 1.5]));
        assert_eq!(search("t - t"), Some(Vec::new()));
        assert_eq!(search("sqrt(4) t^60").map(|c| c.len()), Some(61));
        for text in ["t^61", "t/t", "t/0", "1/0 + t", "t^0.5", "sin(t)", "2^t"] {
            assert_eq!(search(text), None, "{text}");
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
