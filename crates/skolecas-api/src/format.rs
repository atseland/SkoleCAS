//! Tall til visning, og tallet i et tallfelt.

use std::cell::Cell;

use skolecas_doc::{Language, Rounding, RoundingMode};
use skolecas_expr::format::{Precision, number_latex, number_text, trim_zeros};
use skolecas_expr::{Expr, LanguageScope, Number, language_scope};
use skolecas_geo::Construction;
use skolecas_geo::spreadsheet::parse_number;

use crate::ValueDto;

thread_local! {
    /// Dokumentets valg for visning av tall, satt av [`scope`].
    static ROUNDING: Cell<Option<Rounding>> = const { Cell::new(None) };
    static RADIANS: Cell<bool> = const { Cell::new(false) };
}

/// Gjelder til verdien slippes; da kommer de forrige valgene tilbake.
#[must_use]
pub(crate) struct FormatScope(Option<Rounding>, bool, Option<LanguageScope>);

impl FormatScope {
    /// Skriv også ordene i svarene på dette språket så lenge verdien lever.
    pub(crate) fn in_language(mut self, language: Language) -> Self {
        self.2 = Some(language_scope(language.code()));
        self
    }
}

impl Drop for FormatScope {
    fn drop(&mut self) {
        ROUNDING.set(self.0);
        RADIANS.set(self.1);
    }
}

/// Vis tall med `rounding` (`None` er standardvisningen), og vinkler i radianer hvis `radians`.
pub(crate) fn scope(rounding: Option<Rounding>, radians: bool) -> FormatScope {
    FormatScope(ROUNDING.replace(rounding), RADIANS.replace(radians), None)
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

/// Dokumentets nøyaktighet slik den gjelder her.
pub(crate) fn precision() -> Precision {
    match ROUNDING.get() {
        None => Precision::Standard,
        Some(Rounding { mode: RoundingMode::SignificantFigures, digits }) => {
            Precision::Significant(digits)
        }
        Some(Rounding { mode: RoundingMode::Decimals, digits }) => Precision::Decimals(digits),
    }
}

/// Tallet i et tallfelt, likt for alle feltene (tabeller, sannsynlighet, dialoger): et datatall
/// slik regnearkcellene leser det (`2.5`, `−3`, `2e-3`), ellers et uttrykk som `sqrt(2)`. `None`
/// når teksten ikke kan leses eller regnes ut til et tall; uendelig kan være svaret.
pub(crate) fn field_value(c: &Construction, text: &str) -> Option<f64> {
    parse_number(text).or_else(|| c.eval(&c.parse(text.trim()).ok()?).ok()).filter(|v| !v.is_nan())
}

/// Uttrykket slik det vises: lange desimaltall rundes av etter dokumentets valg.
pub(crate) fn rounded_expr(expr: &Expr) -> Expr {
    let mut out = expr.clone();
    if ROUNDING.get().is_some() {
        round_numbers(&mut out);
    }
    out
}

/// Uttrykket med alle desimaltall avrundet, også uten et valg i dokumentet.
pub(crate) fn short_expr(expr: &Expr) -> Expr {
    let mut out = expr.clone();
    round_numbers(&mut out);
    out
}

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
        Expr::Assign { pieces, .. } => {
            for piece in pieces {
                round_numbers(&mut piece.value);
            }
        }
        _ => {}
    }
}

/// Desimalene en koordinat fra pekeren har når én skjermpiksel er `units_per_px` enheter, så den
/// følger oppløsningen. To uten et kjent mål.
pub(crate) fn pixel_decimals(units_per_px: f64) -> u8 {
    if units_per_px.is_finite() && units_per_px > 0.0 {
        (-units_per_px.log10()).ceil().clamp(0.0, 12.0) as u8
    } else {
        2
    }
}

/// Desimaltekst med dokumentets nøyaktighet, se [`skolecas_expr::format`].
pub(crate) fn decimal_text(value: f64) -> String {
    number_text(value, precision())
}

fn decimal_latex(value: f64) -> String {
    number_latex(&decimal_text(value))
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
            Value::Tuple(v) => skolecas_expr::fenced("(", ")", &join(v)),
            Value::List(v) => skolecas_expr::fenced(r"\{", r"\}", &join(v)),
        }
    }
}

/// Tallet som uttrykk, avrundet til `decimals` desimaler, slik parseren ville laget det.
pub(crate) fn number_expr(value: f64, decimals: usize) -> Expr {
    let value = if value.is_finite() { value } else { 0.0 };
    let magnitude = value.abs();
    let text = trim_zeros(&format!("{magnitude:.decimals$}")).to_owned();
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
