//! Utseende per celle og tallformatering.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    /// Tall til høyre, tekst til venstre (avgjøres av visningen).
    #[default]
    Auto,
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CellFormat {
    /// Fast antall desimaler; `None` gir automatisk avrunding.
    pub decimals: Option<u8>,
    pub bold: bool,
    pub align: Align,
}

impl CellFormat {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Tallet som tekst, med desimalpunktum. Uten `decimals` rundes det til 10 gjeldende siffer, og
/// svært store og små tall skrives som `1.5e20`.
pub fn format_number(v: f64, decimals: Option<u8>) -> String {
    let s = match decimals {
        Some(d) => format!("{v:.*}", usize::from(d.min(15))),
        None => {
            let rounded = round_significant(v, 10);
            let size = rounded.abs();
            if size != 0.0 && !(1e-9..1e15).contains(&size) {
                format!("{rounded:e}")
            } else {
                rounded.to_string()
            }
        }
    };
    match s.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|b| b == b'0' || b == b'.') => rest.to_owned(),
        _ => s,
    }
}

pub(crate) fn round_significant(v: f64, digits: usize) -> f64 {
    format!("{v:.*e}", digits - 1).parse().unwrap_or(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(format_number(0.1 + 0.2, None), "0.3");
        assert_eq!(format_number(1.0 / 3.0, None), "0.3333333333");
        assert_eq!(format_number(42.0, None), "42");
        assert_eq!(format_number(1.5e20, None), "1.5e20");
        assert_eq!(format_number(2.5e-12, None), "2.5e-12");
        assert_eq!(format_number(2.0, Some(2)), "2.00");
        assert_eq!(format_number(-0.001, Some(1)), "0.0");
        assert_eq!(format_number(-0.0, None), "0");
    }
}
