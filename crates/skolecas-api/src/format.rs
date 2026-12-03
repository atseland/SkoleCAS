//! Tall til visning.

use std::cell::Cell;

use skolecas_doc::{Rounding, RoundingMode};
use skolecas_expr::{Expr, Number};

use crate::ValueDto;

thread_local! {
    /// Dokumentets valg for visning av tall, satt av [`scope`].
    static ROUNDING: Cell<Option<Rounding>> = const { Cell::new(None) };
    static RADIANS: Cell<bool> = const { Cell::new(false) };
}

/// Gjelder til verdien slippes; da kommer de forrige valgene tilbake.
#[must_use]
pub(crate) struct FormatScope(Option<Rounding>, bool);

impl Drop for FormatScope {
    fn drop(&mut self) {
        ROUNDING.set(self.0);
        RADIANS.set(self.1);
    }
}

/// Vis tall med `rounding` (`None` er standardvisningen), og vinkler i radianer hvis `radians`.
pub(crate) fn scope(rounding: Option<Rounding>, radians: bool) -> FormatScope {
    FormatScope(ROUNDING.replace(rounding), RADIANS.replace(radians))
}

/// Skal vinkelobjekter vises i radianer?
pub(crate) fn radians() -> bool {
    RADIANS.get()
}

/// Tekst med full presisjon, til verdier som skal regnes videre med.
pub(crate) fn unrounded<T>(f: impl FnOnce() -> T) -> T {
    let _scope = scope(None, RADIANS.get());
    f()
}

/// Uttrykket slik det vises: lange desimaltall rundes av etter dokumentets valg.
pub(crate) fn rounded_expr(expr: &Expr) -> Expr {
    let mut out = expr.clone();
    if ROUNDING.get().is_some() {
        round_numbers(&mut out);
    }
    out
}

// --- lists ---
/// Uttrykket med alle desimaltall avrundet, også uten et valg i dokumentet.
pub(crate) fn short_expr(expr: &Expr) -> Expr {
    let mut out = expr.clone();
    round_numbers(&mut out);
    out
}
// --- /lists ---

fn round_numbers(expr: &mut Expr) {
    match expr {
        Expr::Number(Number::Decimal { value, .. }) => {
            let text = decimal_text(*value);
            if let Ok(parsed @ Expr::Number(_)) = skolecas_expr::parse(&text) {
                *expr = parsed;
            }
        }
        Expr::Unary { expr, .. } => round_numbers(expr),
        Expr::Binary { lhs, rhs, .. }
        | Expr::Equation { lhs, rhs }
        | Expr::Relation { lhs, rhs, .. } => {
            round_numbers(lhs);
            round_numbers(rhs);
        }
        Expr::Call { args: items, .. } | Expr::List(items) | Expr::Tuple(items) => {
            items.iter_mut().for_each(round_numbers);
        }
        Expr::Assign { value, .. } => round_numbers(value),
        _ => {}
    }
}

/// Antall gjeldende siffer i desimalvisningen.
const DIGITS: i32 = 10;

/// Desimaltekst med høyst [`DIGITS`] gjeldende siffer, uten overflødige nuller.
pub(crate) fn decimal_text(value: f64) -> String {
    if value.is_nan() {
        return "?".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "∞" } else { "-∞" }.to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    match ROUNDING.get() {
        None => significant(value, DIGITS),
        Some(Rounding { mode: RoundingMode::SignificantFigures, digits }) => {
            let digits = i32::from(digits.max(1));
            // Rund av først, så sifrene foran komma også følger valget.
            let rounded = format!("{value:.precision$e}", precision = (digits - 1) as usize);
            significant(rounded.parse().unwrap_or(value), digits)
        }
        Some(Rounding { mode: RoundingMode::Decimals, digits }) => {
            if value.abs() >= 1e15 {
                return significant(value, DIGITS);
            }
            let text = format!("{value:.precision$}", precision = usize::from(digits));
            match trim(&text) {
                "-0" => "0".to_owned(),
                other => other.to_owned(),
            }
        }
    }
}

/// Høyst `digits` gjeldende siffer.
fn significant(value: f64, digits: i32) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let magnitude = value.abs().log10().floor() as i32;
    if !(-7..15).contains(&magnitude) {
        let text = format!("{value:.precision$e}", precision = (digits - 1) as usize);
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        return format!("{}·10^{exponent}", trim(mantissa));
    }
    let decimals = (digits - 1 - magnitude).max(0) as usize;
    trim(&format!("{value:.decimals$}")).to_owned()
}

fn trim(text: &str) -> &str {
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text }
}

fn decimal_latex(value: f64) -> String {
    let text = decimal_text(value);
    match text.as_str() {
        "?" => r"\text{?}".to_owned(),
        "∞" => r"\infty".to_owned(),
        "-∞" => r"-\infty".to_owned(),
        _ => match text.split_once("·10^") {
            Some((mantissa, exponent)) => format!(r"{mantissa} \cdot 10^{{{exponent}}}"),
            None => text,
        },
    }
}

/// En utregnet verdi: ett tall, et punkt eller en liste.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Number(f64),
    Tuple(Vec<Value>),
    List(Vec<Value>),
}

impl Value {
    pub(crate) fn dto(&self) -> ValueDto {
        ValueDto { text: self.text(), latex: self.latex() }
    }

    fn text(&self) -> String {
        let join = |v: &[Value]| v.iter().map(Value::text).collect::<Vec<_>>().join(", ");
        match self {
            Value::Number(n) => decimal_text(*n),
            Value::Tuple(v) => format!("({})", join(v)),
            Value::List(v) => format!("{{{}}}", join(v)),
        }
    }

    fn latex(&self) -> String {
        let join = |v: &[Value]| v.iter().map(Value::latex).collect::<Vec<_>>().join(", ");
        match self {
            Value::Number(n) => decimal_latex(*n),
            Value::Tuple(v) => format!(r"\left({}\right)", join(v)),
            Value::List(v) => format!(r"\left\{{{}\right\}}", join(v)),
        }
    }
}

/// Tallet som uttrykk, avrundet til `decimals` desimaler, slik parseren ville laget det.
pub(crate) fn number_expr(value: f64, decimals: usize) -> Expr {
    let value = if value.is_finite() { value } else { 0.0 };
    let magnitude = value.abs();
    let text = trim(&format!("{magnitude:.decimals$}")).to_owned();
    let number = if text.contains('.') {
        Number::Decimal { value: text.parse().unwrap_or(magnitude), text: text.clone() }
    } else {
        Number::Integer(text.clone())
    };
    let expr = Expr::Number(number);
    if value < 0.0 && text.chars().any(|c| ('1'..='9').contains(&c)) {
        Expr::negate(expr)
    } else {
        expr
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::to_text;

    #[test]
    fn decimals() {
        let cases = [
            (0.1 + 0.2, "0.3"),
            (2.0, "2"),
            (-1.5, "-1.5"),
            (std::f64::consts::PI, "3.141592654"),
            (1.0 / 3.0, "0.3333333333"),
            (1e20, "1·10^20"),
            (2.5e-9, "2.5·10^-9"),
            (f64::NAN, "?"),
            (f64::NEG_INFINITY, "-∞"),
        ];
        for (value, expected) in cases {
            assert_eq!(decimal_text(value), expected, "{value}");
        }
    }

    #[test]
    fn chosen_rounding() {
        use RoundingMode::{Decimals, SignificantFigures};
        let cases = [
            (Decimals, 2, 1.0 / 3.0, "0.33"),
            (Decimals, 0, 2.7, "3"),
            (Decimals, 4, 2.0, "2"),
            (Decimals, 2, -0.001, "0"),
            (SignificantFigures, 3, 12345.6, "12300"),
            (SignificantFigures, 3, 0.000123456, "0.000123"),
            (SignificantFigures, 1, 9.7, "10"),
            (SignificantFigures, 2, std::f64::consts::PI, "3.1"),
        ];
        for (mode, digits, value, expected) in cases {
            let _scope = scope(Some(Rounding { mode, digits }), false);
            assert_eq!(decimal_text(value), expected, "{mode:?} {digits} {value}");
            assert_eq!(unrounded(|| decimal_text(1.0 / 3.0)), "0.3333333333");
        }
        assert_eq!(decimal_text(1.0 / 3.0), "0.3333333333");
    }

    #[test]
    fn numbers_look_parsed() {
        let cases = [(3.0, 2, "3"), (-0.25, 2, "-0.25"), (0.30000000000000004, 1, "0.3")];
        for (value, decimals, expected) in cases {
            let expr = number_expr(value, decimals);
            assert_eq!(to_text(&expr), expected);
            assert_eq!(skolecas_expr::parse(expected).unwrap(), expr);
        }
        assert_eq!(to_text(&number_expr(-0.001, 1)), "0");
    }
}
