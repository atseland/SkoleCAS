//! Utseende per celle og tallformatering.

use serde::{Deserialize, Serialize};
use skolecas_expr::format::{Precision, fixed_text, number_text};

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

/// Tallet som tekst slik cellen viser det: formatet i cellen går foran `precision`, som er
/// dokumentets valg. Reglene for tierpotens er [`skolecas_expr::format`] sine.
pub(crate) fn format_number(v: f64, decimals: Option<u8>, precision: Precision) -> String {
    match decimals {
        Some(d) => fixed_text(v, d),
        None => number_text(v, precision),
    }
}

/// Tallet som tekst til utklippstavlen: kan limes inn og leses igjen (`1.5e20`), uavhengig av
/// avrundingen i dokumentet.
pub(crate) fn exchange_number(v: f64, decimals: Option<u8>) -> String {
    format_number(v, decimals, Precision::Standard).replace("·10^", "e")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        let standard = |v| format_number(v, None, Precision::Standard);
        assert_eq!(standard(0.1 + 0.2), "0.3");
        assert_eq!(standard(1.0 / 3.0), "0.3333333333");
        assert_eq!(standard(42.0), "42");
        assert_eq!(standard(1.5e20), "1.5·10^20");
        assert_eq!(standard(2.5e-12), "2.5·10^-12");
        assert_eq!(format_number(1.0 / 3.0, None, Precision::Decimals(2)), "0.33");
        assert_eq!(format_number(1.0 / 3.0, Some(4), Precision::Decimals(2)), "0.3333");
        assert_eq!(format_number(2.0, Some(2), Precision::Standard), "2.00");
        assert_eq!(format_number(-0.001, Some(1), Precision::Standard), "0.0");
        assert_eq!(standard(-0.0), "0");
        assert_eq!(exchange_number(2.5e-12, None), "2.5e-12");
    }
}
