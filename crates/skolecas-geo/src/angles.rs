//! Gradmodus ved grensen mot den symbolske motoren, som alltid regner i radianer.
//!
//! På vei inn skrives vinklene med `°` ([`radian_form`]), og navnene står fortsatt for tallene
//! brukeren ser. På vei ut skrives svaret tilbake slik det leses i gradmodus ([`degree_form`]).
//!
//! Algebrafeltet, CAS og Kalkulatoren går alle gjennom denne grensen, så vinkelenheten betyr det
//! samme overalt.

use skolecas_expr::{BinaryOp, Constant, Expr, UnaryOp};

use crate::vectors;

/// Funksjoner som tar en vinkel.
const OF_ANGLE: [&str; 6] = ["sin", "cos", "tan", "cot", "sec", "csc"];
/// Funksjoner som gir en vinkel.
const TO_ANGLE: [&str; 5] = ["asin", "acos", "atan", "acot", "atan2"];

/// Gir kallet en vinkel? Vinkelen mellom tallpar skrevet rett ut regnes som funksjonene over.
fn gives_angle(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { name, args }
        if TO_ANGLE.contains(&name.as_str()) || vectors::is_literal_angle(name, args))
}

fn half_turn() -> Expr {
    Expr::int(180)
}

fn pi() -> Expr {
    Expr::Constant(Constant::Pi)
}

/// Et uttrykk skrevet i gradmodus, gjort om til radianregning med samme verdi: `sin(a)` blir
/// `sin(a°)`, `asin(b)` blir `asin(b)·180/π`, og `30°` er tallet 30.
pub fn radian_form(expr: &Expr) -> Expr {
    match expr {
        Expr::Unary { op: UnaryOp::Degree, expr } => radian_form(expr),
        Expr::Call { name, args } if OF_ANGLE.contains(&name.as_str()) && args.len() == 1 => {
            Expr::call(name.clone(), vec![Expr::unary(UnaryOp::Degree, radian_form(&args[0]))])
        }
        Expr::Call { .. } if gives_angle(expr) => Expr::binary(
            BinaryOp::Mul,
            expr.map_children(radian_form),
            Expr::binary(BinaryOp::Div, half_turn(), pi()),
        ),
        other => other.map_children(radian_form),
    }
}

/// `inverse · 180/π`, slik [`radian_form`] skriver det.
fn written_inverse(expr: &Expr) -> Option<&Expr> {
    let Expr::Binary { op: BinaryOp::Mul, lhs, rhs } = expr else { return None };
    let factor = Expr::binary(BinaryOp::Div, half_turn(), pi());
    (gives_angle(lhs) && **rhs == factor).then_some(&**lhs)
}

/// Står det en funksjon som gir en vinkel i uttrykket?
pub fn has_inverse(expr: &Expr) -> bool {
    gives_angle(expr) || expr.children().into_iter().any(has_inverse)
}

fn arithmetic(expr: &Expr) -> bool {
    use BinaryOp::{Add, Div, Mul, Pow, Sub};
    matches!(expr, Expr::Unary { .. } | Expr::Binary { op: Add | Sub | Mul | Div | Pow, .. })
}

/// Regnestykket med hver trigonometrisk funksjon byttet med en plassholder, så radianmotoren kan
/// forenkle rundt dem uten å tolke dem. `held` får funksjonene slik de leses i gradmodus.
fn skeleton(expr: &Expr, held: &mut Vec<Expr>) -> Expr {
    if let Some(inverse) = written_inverse(expr) {
        let factor = Expr::binary(BinaryOp::Div, half_turn(), pi());
        return Expr::binary(BinaryOp::Mul, skeleton(inverse, held), factor);
    }
    let mut hold = |read: Expr| {
        let at = held.iter().position(|h| *h == read).unwrap_or_else(|| {
            held.push(read);
            held.len() - 1
        });
        Expr::symbol(format!("\u{3}v{at}"))
    };
    let radian = Expr::binary(BinaryOp::Div, pi(), half_turn());
    match expr {
        // En vinkelfunksjon gir grader; radianmotoren ser den som `v·π/180`.
        Expr::Call { name, args } if gives_angle(expr) => {
            let read = Expr::call(name.clone(), args.iter().map(degree_form).collect());
            Expr::binary(BinaryOp::Mul, hold(read), radian)
        }
        Expr::Call { .. } => hold(degree_form(expr)),
        Expr::Unary { op: UnaryOp::Degree, expr } => {
            Expr::binary(BinaryOp::Mul, skeleton(expr, held), radian)
        }
        other => other.map_children(|child| skeleton(child, held)),
    }
}

fn restored(expr: &Expr, held: &[Expr]) -> Expr {
    if let Expr::Symbol(name) = expr
        && let Some(read) =
            name.strip_prefix("\u{3}v").and_then(|n| held.get(n.parse::<usize>().ok()?))
    {
        return read.clone();
    }
    expr.map_children(|child| restored(child, held))
}

/// Et regnestykke lest i gradmodus og forenklet, så `180/π` og `π/180` strykes mot hverandre.
fn cancelled(expr: &Expr) -> Option<Expr> {
    let mut held = Vec::new();
    let bare = skeleton(expr, &mut held);
    let simple = skolecas_cas::simplify(&bare).ok()?;
    Some(restored(&simple, &held))
}

/// Vinkelen i grader til et radianuttrykk.
fn in_degrees(expr: &Expr) -> Expr {
    if let Expr::Unary { op: UnaryOp::Degree, expr } = expr {
        return degree_form(expr);
    }
    let product =
        Expr::binary(BinaryOp::Mul, expr.clone(), Expr::binary(BinaryOp::Div, half_turn(), pi()));
    cancelled(&product).unwrap_or_else(|| {
        Expr::binary(
            BinaryOp::Mul,
            degree_form(expr),
            Expr::binary(BinaryOp::Div, half_turn(), pi()),
        )
    })
}

/// Et radianuttrykk fra den symbolske motoren, skrevet slik det leses i gradmodus.
pub fn degree_form(expr: &Expr) -> Expr {
    if let Some(inverse) = written_inverse(expr) {
        return inverse.map_children(degree_form);
    }
    // Motoren flytter gjerne på faktoren `180/π`; da må den strykes ved forenkling.
    if arithmetic(expr)
        && has_inverse(expr)
        && let Some(read) = cancelled(expr)
    {
        return read;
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
        Expr::Call { .. } if gives_angle(expr) => Expr::binary(
            BinaryOp::Mul,
            expr.map_children(degree_form),
            Expr::binary(BinaryOp::Div, pi(), half_turn()),
        ),
        other => other.map_children(degree_form),
    }
}

/// Motorens svar slik det leses i dokumentets vinkelenhet. `question` er spørsmålet slik det ble
/// stilt; vinkelsvar på likninger får gradtegn.
pub fn read_back(degrees: bool, question: &Expr, answer: &Expr) -> Expr {
    if !degrees {
        return answer.clone();
    }
    skolecas_cas::degree_solutions(question, answer).unwrap_or_else(|| degree_form(answer))
}

/// Desimalformen av et svar skrevet i dokumentets vinkelenhet.
pub fn decimal(degrees: bool, read: &Expr, digits: u8) -> skolecas_cas::Result<Expr> {
    if !degrees {
        return skolecas_cas::numeric(read, digits);
    }
    skolecas_cas::degree_decimal(read, digits)
        .unwrap_or_else(|| skolecas_cas::numeric(&radian_form(read), digits))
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

    /// Motorens svar på `atan2(1, 1)·180/π` har faktoren flyttet rundt; den skal likevel strykes.
    #[test]
    fn the_conversion_factor_cancels_wherever_the_engine_put_it() {
        for (answer, read) in [
            ("180*atan2(1, 1)/π", "atan2(1, 1)"),
            ("360*atan2(1, 1)/π", "2*atan2(1, 1)"),
            ("(π + 180*atan2(1, 1))/π", "atan2(1, 1) + 1"),
            ("180*atan(x)/π", "atan(x)"),
        ] {
            let back = degree_form(&parse(answer).unwrap());
            let written = parse(read).unwrap();
            assert!(!to_text(&back).contains('π'), "{answer}: {}", to_text(&back));
            let (a, b) = (eval_x(&back), eval_x(&written));
            assert!((a - b).abs() < 1e-9, "{answer}: {} gir {a}, ikke {b}", to_text(&back));
        }
    }

    fn eval_x(expr: &Expr) -> f64 {
        let env = skolecas_expr::BindVar { name: "x", value: 0.5, parent: &Degrees };
        eval_f64(expr, &env).unwrap()
    }

    #[test]
    fn the_round_trip_restores_what_was_written() {
        for text in ["sin(30)", "asin(x)", "2*cos(x + 1)", "2*asin(x)"] {
            let written = parse(text).unwrap();
            assert_eq!(to_text(&degree_form(&radian_form(&written))), to_text(&written), "{text}");
        }
    }
}
