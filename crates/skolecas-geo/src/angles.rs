//! Gradmodus ved grensen mot den symbolske motoren, som alltid regner i radianer.
//!
//! På vei inn skrives vinklene med `°` ([`radian_form`]), og navnene står fortsatt for tallene
//! brukeren ser. På vei ut skrives svaret tilbake slik det leses i gradmodus ([`degree_form`]).

use skolecas_expr::{BinaryOp, Constant, Expr, UnaryOp};

/// Funksjoner som tar en vinkel.
const OF_ANGLE: [&str; 6] = ["sin", "cos", "tan", "cot", "sec", "csc"];
/// Funksjoner som gir en vinkel.
const TO_ANGLE: [&str; 5] = ["asin", "acos", "atan", "acot", "atan2"];

fn half_turn() -> Expr {
    Expr::int(180)
}

fn pi() -> Expr {
    Expr::Constant(Constant::Pi)
}

/// Kopi av uttrykket der `f` får bytte ut deluttrykkene.
fn map(expr: &Expr, f: &dyn Fn(&Expr) -> Expr) -> Expr {
    let boxed = |e: &Expr| Box::new(f(e));
    let all = |v: &[Expr]| v.iter().map(f).collect::<Vec<_>>();
    match expr {
        Expr::Number(_) | Expr::Symbol(_) | Expr::Constant(_) | Expr::Text(_) => expr.clone(),
        Expr::Unary { op, expr } => Expr::Unary { op: *op, expr: boxed(expr) },
        Expr::Binary { op, lhs, rhs } => Expr::Binary { op: *op, lhs: boxed(lhs), rhs: boxed(rhs) },
        Expr::Equation { lhs, rhs } => Expr::Equation { lhs: boxed(lhs), rhs: boxed(rhs) },
        Expr::Relation { op, lhs, rhs } => {
            Expr::Relation { op: *op, lhs: boxed(lhs), rhs: boxed(rhs) }
        }
        Expr::Call { name, args } => Expr::Call { name: name.clone(), args: all(args) },
        Expr::List(v) => Expr::List(all(v)),
        Expr::Tuple(v) => Expr::Tuple(all(v)),
        Expr::Assign { name, params, value } => {
            Expr::Assign { name: name.clone(), params: params.clone(), value: boxed(value) }
        }
        Expr::Matrix(rows) => Expr::Matrix(rows.iter().map(|r| all(r)).collect()),
        Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
            start: boxed(start),
            end: boxed(end),
            start_closed: *start_closed,
            end_closed: *end_closed,
        },
    }
}

/// Et uttrykk skrevet i gradmodus, gjort om til radianregning med samme verdi: `sin(a)` blir
/// `sin(a°)`, `asin(b)` blir `asin(b)·180/π`, og `30°` er tallet 30.
pub fn radian_form(expr: &Expr) -> Expr {
    match expr {
        Expr::Unary { op: UnaryOp::Degree, expr } => radian_form(expr),
        Expr::Call { name, args } if OF_ANGLE.contains(&name.as_str()) && args.len() == 1 => {
            Expr::call(name.clone(), vec![Expr::unary(UnaryOp::Degree, radian_form(&args[0]))])
        }
        Expr::Call { name, .. } if TO_ANGLE.contains(&name.as_str()) => Expr::binary(
            BinaryOp::Mul,
            map(expr, &radian_form),
            Expr::binary(BinaryOp::Div, half_turn(), pi()),
        ),
        other => map(other, &radian_form),
    }
}

/// `inverse · 180/π`, slik [`radian_form`] skriver det.
fn written_inverse(expr: &Expr) -> Option<&Expr> {
    let Expr::Binary { op: BinaryOp::Mul, lhs, rhs } = expr else { return None };
    let Expr::Call { name, .. } = &**lhs else { return None };
    let factor = Expr::binary(BinaryOp::Div, half_turn(), pi());
    (TO_ANGLE.contains(&name.as_str()) && **rhs == factor).then_some(&**lhs)
}

/// Vinkelen i grader til et radianuttrykk.
fn in_degrees(expr: &Expr) -> Expr {
    if let Expr::Unary { op: UnaryOp::Degree, expr } = expr {
        return degree_form(expr);
    }
    let product = Expr::binary(
        BinaryOp::Mul,
        degree_form(expr),
        Expr::binary(BinaryOp::Div, half_turn(), pi()),
    );
    skolecas_cas::simplify(&product).unwrap_or(product)
}

/// Et radianuttrykk fra den symbolske motoren, skrevet slik det leses i gradmodus.
pub fn degree_form(expr: &Expr) -> Expr {
    if let Some(inverse) = written_inverse(expr) {
        return map(inverse, &degree_form);
    }
    match expr {
        // `v°` er `v·π/180` i radianregning.
        Expr::Unary { op: UnaryOp::Degree, expr } => Expr::binary(
            BinaryOp::Mul,
            degree_form(expr),
            Expr::binary(BinaryOp::Div, pi(), half_turn()),
        ),
        Expr::Call { name, args } if OF_ANGLE.contains(&name.as_str()) && args.len() == 1 => {
            Expr::call(name.clone(), vec![in_degrees(&args[0])])
        }
        Expr::Call { name, .. } if TO_ANGLE.contains(&name.as_str()) => Expr::binary(
            BinaryOp::Mul,
            map(expr, &degree_form),
            Expr::binary(BinaryOp::Div, pi(), half_turn()),
        ),
        other => map(other, &degree_form),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::{EmptyEnv, Env, eval_f64, parse, to_text};

    struct Degrees;
    impl Env for Degrees {
        fn var(&self, _: &str) -> Option<f64> {
            None
        }
        fn degrees(&self) -> bool {
            true
        }
    }

    /// Begge omskrivingene bevarer verdien.
    #[test]
    fn values_are_kept() {
        for text in [
            "sin(30)",
            "sin(30°) + 2",
            "cos(sin(90) · 60)",
            "asin(0.5)",
            "sin(asin(0.5))",
            "atan2(1, 1) / 2",
            "45° + 1",
        ] {
            let written = parse(text).unwrap();
            let meant = eval_f64(&written, &Degrees).unwrap();
            let radians = radian_form(&written);
            let inside = eval_f64(&radians, &EmptyEnv).unwrap();
            assert!((inside - meant).abs() < 1e-9, "{text}: {} gir {inside}", to_text(&radians));
            let back = degree_form(&radians);
            let shown = eval_f64(&back, &Degrees).unwrap();
            assert!((shown - meant).abs() < 1e-9, "{text}: {} gir {shown}", to_text(&back));
        }
    }

    #[test]
    fn the_round_trip_restores_what_was_written() {
        for text in ["sin(30)", "asin(x)", "2*cos(x + 1)"] {
            let written = parse(text).unwrap();
            assert_eq!(to_text(&degree_form(&radian_form(&written))), to_text(&written), "{text}");
        }
    }
}
