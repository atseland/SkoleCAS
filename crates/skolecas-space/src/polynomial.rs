//! Polynomer i inntil tre variabler, ganget ut ledd for ledd fra oppbygningen til et uttrykk, med
//! flyttallskoeffisienter. Dette er den ene utregningen bak gjenkjenningen av plan her og bak
//! linjer, kjeglesnitt og polynomsøk i geometrien.

use std::collections::BTreeMap;

use skolecas_expr::{BinaryOp, Env, Expr, UnaryOp, eval_f64};

/// Så liten del av summen av leddene kan være ren avrunding.
const NOISE: f64 = 1e-14;

/// Flest variabler et polynom kan ha.
const VARIABLES: usize = 3;

/// Eksponentene i et ledd, en per variabel.
pub type Powers = [u32; VARIABLES];

/// Et polynom: hvert ledd med koeffisienten og størrelsen på det den er summen av, så
/// avrundingsrester (`0.1 + 0.2 - 0.3`) kan skilles fra små koeffisienter. Ledd som opphever
/// hverandre, blir stående med koeffisienten null.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Polynomial(BTreeMap<Powers, (f64, f64)>);

fn total(powers: &Powers) -> u32 {
    powers.iter().sum()
}

impl Polynomial {
    fn constant(v: f64) -> Self {
        Polynomial(BTreeMap::from([([0; VARIABLES], (v, v.abs()))]))
    }

    /// Variabel nummer `i`.
    fn variable(i: usize) -> Self {
        let mut powers = [0; VARIABLES];
        powers[i] = 1;
        Polynomial(BTreeMap::from([(powers, (1.0, 1.0))]))
    }

    /// Høyeste samlede grad blant leddene, også dem som har opphevet hverandre.
    pub fn degree(&self) -> u32 {
        self.0.keys().map(total).max().unwrap_or(0)
    }

    fn add(mut self, other: Polynomial, sign: f64) -> Self {
        for (powers, (v, size)) in other.0 {
            let into = self.0.entry(powers).or_insert((0.0, 0.0));
            *into = (into.0 + sign * v, into.1 + size);
        }
        self
    }

    fn multiply(&self, other: &Polynomial, max: u32) -> Option<Self> {
        if self.degree() + other.degree() > max {
            return None;
        }
        let mut out: BTreeMap<Powers, (f64, f64)> = BTreeMap::new();
        for (a, (v, v_size)) in &self.0 {
            for (b, (w, w_size)) in &other.0 {
                let into = out.entry(std::array::from_fn(|i| a[i] + b[i])).or_insert((0.0, 0.0));
                *into = (into.0 + v * w, into.1 + v_size * w_size);
            }
        }
        Some(Polynomial(out))
    }

    fn divide(mut self, divisor: f64) -> Self {
        for (v, size) in self.0.values_mut() {
            *v /= divisor;
            *size /= divisor.abs();
        }
        self
    }

    /// Koeffisienten foran leddet, slik den ble summert.
    pub fn sum(&self, powers: Powers) -> f64 {
        self.0.get(&powers).map_or(0.0, |(v, _)| *v)
    }

    /// Koeffisienten foran leddet, der rene avrundingsrester er null.
    pub fn coefficient(&self, powers: Powers) -> f64 {
        self.0.get(&powers).map_or(0.0, |(v, size)| if v.abs() <= NOISE * size { 0.0 } else { *v })
    }

    /// Leddene med en koeffisient som er mer enn avrunding.
    pub fn terms(&self) -> impl Iterator<Item = (Powers, f64)> {
        self.0.keys().map(|p| (*p, self.coefficient(*p))).filter(|(_, v)| *v != 0.0)
    }
}

/// Nevner uttrykket en av variablene?
pub fn mentions(expr: &Expr, variables: &[&str]) -> bool {
    let symbols = expr.free_symbols();
    variables.iter().any(|v| symbols.contains(*v))
}

/// Hvordan et uttrykk ganges ut.
pub struct Expansion<'a> {
    /// Variablene, høyst tre, i rekkefølgen eksponentene i [`Powers`] står.
    pub variables: &'a [&'a str],
    /// Verdiene til alt annet.
    pub env: &'a dyn Env,
    /// Høyeste grad noe ledd kan få.
    pub max_degree: u32,
    /// Hvilke deluttrykk som regnes ut under ett, uten å ganges ut.
    pub constant: &'a dyn Fn(&Expr) -> bool,
}

impl Expansion<'_> {
    /// Verdien av et konstant deluttrykk; `None` når den ikke er et endelig tall.
    fn value(&self, expr: &Expr) -> Option<f64> {
        eval_f64(expr, self.env).ok().filter(|v| v.is_finite())
    }

    /// `expr` som polynom. `None` når det ikke er et polynom ut fra oppbygningen: et kall eller en
    /// annen funksjon av en variabel, en variabel i en nevner eller eksponent, eller for høy grad.
    pub fn polynomial(&self, expr: &Expr) -> Option<Polynomial> {
        if (self.constant)(expr) {
            return self.value(expr).map(Polynomial::constant);
        }
        let go = |e: &Expr| self.polynomial(e);
        match expr {
            Expr::Symbol(s) => {
                self.variables.iter().take(VARIABLES).position(|v| v == s).map(Polynomial::variable)
            }
            Expr::Unary { op: UnaryOp::Neg, expr } => {
                Polynomial::constant(0.0).add(go(expr)?, -1.0).into()
            }
            // `%` og `°` ganger med en fast faktor.
            Expr::Unary { op: op @ (UnaryOp::Percent | UnaryOp::Degree), expr } => {
                let one = Expr::Unary { op: *op, expr: Box::new(Expr::int(1)) };
                go(expr)?.multiply(&Polynomial::constant(self.value(&one)?), self.max_degree)
            }
            Expr::Binary { op, lhs, rhs } => match op {
                BinaryOp::Add => Some(go(lhs)?.add(go(rhs)?, 1.0)),
                BinaryOp::Sub => Some(go(lhs)?.add(go(rhs)?, -1.0)),
                BinaryOp::Mul => go(lhs)?.multiply(&go(rhs)?, self.max_degree),
                BinaryOp::Div if (self.constant)(rhs) => {
                    let divisor = self.value(rhs).filter(|v| *v != 0.0)?;
                    Some(go(lhs)?.divide(divisor))
                }
                BinaryOp::Pow if (self.constant)(rhs) => {
                    let n = self.value(rhs)?;
                    if n.fract() != 0.0 || !(0.0..=f64::from(self.max_degree)).contains(&n) {
                        return None;
                    }
                    let base = go(lhs)?;
                    (0..n as u32).try_fold(Polynomial::constant(1.0), |out, _| {
                        out.multiply(&base, self.max_degree)
                    })
                }
                _ => None,
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::{EmptyEnv, parse};

    fn expand(text: &str, max_degree: u32) -> Option<Polynomial> {
        let variables = ["x", "y", "z"];
        let constant = |e: &Expr| !mentions(e, &variables);
        Expansion { variables: &variables, env: &EmptyEnv, max_degree, constant: &constant }
            .polynomial(&parse(text).unwrap())
    }

    #[test]
    fn terms_are_multiplied_out_and_cancel() {
        let p = expand("(x + 2 y)^2 - x^2 - 4 y^2 + z/4 - 1", 12).unwrap();
        let terms: Vec<_> = p.terms().collect();
        assert_eq!(terms, [([0, 0, 0], -1.0), ([0, 0, 1], 0.25), ([1, 1, 0], 4.0)]);
        let noise = expand("0.1 x + 0.2 x - 0.3 x", 12).unwrap();
        assert!(noise.sum([1, 0, 0]) != 0.0);
        assert_eq!(noise.coefficient([1, 0, 0]), 0.0);
        assert_eq!(expand("10^(-14) x", 12).unwrap().coefficient([1, 0, 0]), 1e-14);
    }

    #[test]
    fn what_is_not_a_polynomial() {
        for text in ["sin(x)", "1/x", "x/(y - y)", "2^x", "x^(-1)", "x^0.5", "x!", "x^13", "x/0"] {
            assert_eq!(expand(text, 12), None, "{text}");
        }
        assert!(expand("x^6 y^6", 12).is_some() && expand("x^7 y^6", 12).is_none());
        assert!(expand("x^1000000000", 12).is_none());
    }
}
