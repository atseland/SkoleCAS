//! Tall som tekst. All visning av tall (algebra, regneark, tabeller, statistikk, sannsynlighet,
//! eksport og opplesning) går gjennom denne modulen, så avrunding og tierpotens har én regel.
//!
//! Desimaltegnet er punktum. Tall utenfor `10^-7 ≤ |v| < 10^15` skrives med tierpotens
//! (`2.5·10^-12`). Udefinerte tall er `?`, uendelig `∞`.

/// Gjeldende siffer når dokumentet ikke har valgt noe annet.
pub const STANDARD_DIGITS: u8 = 10;

/// Minste og største tierpotens (`log10`) som skrives rett ut.
const PLAIN: std::ops::Range<i32> = -7..15;

/// Hvor nøyaktig tall vises.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Precision {
    /// [`STANDARD_DIGITS`] gjeldende siffer.
    #[default]
    Standard,
    /// Høyst så mange desimaler.
    Decimals(u8),
    /// Høyst så mange gjeldende siffer.
    Significant(u8),
}

/// Tallet avrundet til `digits` gjeldende siffer.
pub fn round_significant(value: f64, digits: u8) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let places = usize::from(digits.max(1)) - 1;
    format!("{value:.places$e}").parse().unwrap_or(value)
}

/// Fjern overflødige nuller etter desimalpunktet.
pub fn trim_zeros(text: &str) -> &str {
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text }
}

fn special(value: f64) -> Option<&'static str> {
    if value.is_nan() {
        Some("?")
    } else if value.is_infinite() {
        Some(if value > 0.0 { "∞" } else { "-∞" })
    } else if value == 0.0 {
        Some("0")
    } else {
        None
    }
}

/// Høyst `digits` gjeldende siffer, uten overflødige nuller. Sifre foran desimalpunktet beholdes.
fn significant(value: f64, digits: u8) -> String {
    let digits = i32::from(digits.max(1));
    let magnitude = value.abs().log10().floor() as i32;
    if !PLAIN.contains(&magnitude) {
        let places = (digits - 1) as usize;
        let text = format!("{value:.places$e}");
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        return format!("{}·10^{exponent}", trim_zeros(mantissa));
    }
    let decimals = (digits - 1 - magnitude).max(0) as usize;
    trim_zeros(&format!("{value:.decimals$}")).to_owned()
}

/// Tallet slik det vises med valgt nøyaktighet.
pub fn number_text(value: f64, precision: Precision) -> String {
    if let Some(text) = special(value) {
        return text.to_owned();
    }
    match precision {
        Precision::Standard => significant(value, STANDARD_DIGITS),
        // Rund av først, så sifrene foran desimalpunktet også følger valget.
        Precision::Significant(digits) => {
            significant(round_significant(value, digits), digits.max(1))
        }
        Precision::Decimals(digits) => {
            if value.abs() >= 1e15 {
                return significant(value, STANDARD_DIGITS);
            }
            let places = usize::from(digits.min(15));
            match trim_zeros(&format!("{value:.places$}")) {
                "-0" => "0".to_owned(),
                other => other.to_owned(),
            }
        }
    }
}

/// Høyst `digits` gjeldende siffer av tallet, med standardreglene for tierpotens.
pub fn significant_text(value: f64, digits: u8) -> String {
    number_text(value, Precision::Significant(digits.min(STANDARD_DIGITS)))
}

/// Nøyaktig `decimals` desimaler, også nuller (`2.00`).
pub fn fixed_text(value: f64, decimals: u8) -> String {
    if !value.is_finite() {
        return number_text(value, Precision::Standard);
    }
    if value.abs() >= 1e15 {
        return significant(value, STANDARD_DIGITS);
    }
    let places = usize::from(decimals.min(15));
    let text = format!("{value:.places$}");
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|b| b == b'0' || b == b'.') => rest.to_owned(),
        _ => text,
    }
}

/// Tall på en akse får tierpotens fra denne størrelsen, så merkene ikke går i hverandre.
const TICK_LIMIT: f64 = 1e6;

/// Et «pent» mellomrom mellom delestreker: minste tall på formen 1, 2 eller 5 ganger en
/// tierpotens som er minst `raw`. `tolerance` er hvor stor andel `raw` kan ligge over tallet uten
/// at det neste velges. `raw` må være positiv og endelig.
pub fn nice_step(raw: f64, tolerance: f64) -> f64 {
    let power = 10f64.powf(raw.log10().floor());
    let factor = [1.0, 2.0, 5.0].into_iter().find(|f| f * power >= raw * (1.0 - tolerance));
    factor.unwrap_or(10.0) * power
}

/// Tallmerket på en akse: så mange desimaler som steget mellom merkene krever.
pub fn tick_text(value: f64, step: f64) -> String {
    if !value.is_finite() || value.abs() < step.abs() * 1e-6 {
        return if value.is_finite() {
            "0".to_owned()
        } else {
            number_text(value, Precision::Standard)
        };
    }
    let step_exp = (step.abs().log10() + 1e-9).floor() as i32;
    if value.abs() >= TICK_LIMIT || step_exp < -6 {
        let places = (value.abs().log10().floor() as i32 - step_exp).clamp(0, 15) as usize;
        let text = format!("{value:.places$e}");
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        return format!("{}·10^{exponent}", trim_zeros(mantissa));
    }
    format!("{value:.places$}", places = (-step_exp).max(0) as usize)
}

/// LaTeX for en tekst laget av funksjonene her.
pub fn number_latex(text: &str) -> String {
    match text {
        "?" => r"\text{?}".to_owned(),
        "∞" => r"\infty".to_owned(),
        "-∞" => r"-\infty".to_owned(),
        _ => match text.split_once("·10^") {
            Some((mantissa, exponent)) => format!(r"{mantissa} \cdot 10^{{{exponent}}}"),
            None => text.to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_rule_for_powers_of_ten() {
        let standard = |v| number_text(v, Precision::Standard);
        for (value, expected) in [
            (0.1 + 0.2, "0.3"),
            (1.0 / 3.0, "0.3333333333"),
            (1.5e20, "1.5·10^20"),
            (2.5e-12, "2.5·10^-12"),
            (1e-7, "0.0000001"),
            (1e-8, "1·10^-8"),
            (1e14, "100000000000000"),
            (1e15, "1·10^15"),
            (-0.0, "0"),
            (f64::NAN, "?"),
            (f64::NEG_INFINITY, "-∞"),
        ] {
            assert_eq!(standard(value), expected, "{value}");
        }
    }

    #[test]
    fn chosen_precision() {
        use Precision::{Decimals, Significant};
        for (precision, value, expected) in [
            (Decimals(2), 1.0 / 3.0, "0.33"),
            (Decimals(2), -0.001, "0"),
            (Decimals(2), 2.5e-12, "0"),
            (Decimals(2), 3e20, "3·10^20"),
            (Significant(3), 12345.6, "12300"),
            (Significant(1), 9.7, "10"),
        ] {
            assert_eq!(number_text(value, precision), expected, "{precision:?} {value}");
        }
        assert_eq!(fixed_text(2.0, 2), "2.00");
        assert_eq!(fixed_text(-0.001, 1), "0.0");
        assert_eq!(significant_text(1343.9163793441, 5), "1343.9");
        assert_eq!(round_significant(1.9899999999999998, 5), 1.99);
        assert_eq!(number_latex("1.5·10^20"), r"1.5 \cdot 10^{20}");
        for (value, step, expected) in [
            (3.0 * 0.1, 0.1, "0.3"),
            (-1.5, 0.5, "-1.5"),
            (20.0, 10.0, "20"),
            (3.0 * 1e-7, 1e-7, "3·10^-7"),
            (2_500_000.0, 500_000.0, "2.5·10^6"),
            (1_000_001.0, 1.0, "1.000001·10^6"),
            (1e-20, 1.0, "0"),
        ] {
            assert_eq!(tick_text(value, step), expected, "{value} {step}");
        }
    }
}
