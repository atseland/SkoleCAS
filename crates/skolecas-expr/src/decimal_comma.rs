//! Desimaltegnet er punktum, og komma skiller argumenter og listeledd. Et komma mellom to sifre,
//! uten mellomrom, ser ut som et desimaltegn; når teksten ikke lar seg lese, sier feilmeldingen det.

use crate::{ParseError, Span};

/// Starten på feilmeldingen; resten er tallet skrevet med punktum.
pub(crate) const HINT: &str = "Bruk punktum som desimaltegn: ";

/// Et tall skrevet med komma, og slik det skal skrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecimalComma {
    /// Tallet i teksten, i byte.
    pub span: Span,
    /// Tallet med punktum.
    pub corrected: String,
}

impl DecimalComma {
    pub fn message(&self) -> String {
        format!("{HINT}{}", self.corrected)
    }
}

/// Tallet rundt kommaet i byte `at`, når det ser ut som et desimaltegn.
fn at(src: &str, at: usize) -> Option<DecimalComma> {
    let bytes = src.as_bytes();
    if bytes.get(at) != Some(&b',') {
        return None;
    }
    let start = at - bytes[..at].iter().rev().take_while(|b| b.is_ascii_digit()).count();
    let end = at + 1 + bytes[at + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
    if start == at || end == at + 1 {
        return None;
    }
    // `x1,2` er to ledd, og `1.5,2` er to tall som alt er skrevet med punktum.
    let before = src[..start].chars().next_back();
    if before.is_some_and(|c| c.is_alphabetic() || c == '_' || c == '.' || c == '$')
        || bytes.get(end) == Some(&b'.')
    {
        return None;
    }
    let corrected = format!("{}.{}", &src[start..at], &src[at + 1..end]);
    Some(DecimalComma { span: Span::new(start, end), corrected })
}

/// Det første kommaet i `src`, utenom tekster i anførselstegn, som ser ut som et desimaltegn.
pub fn find_decimal_comma(src: &str) -> Option<DecimalComma> {
    let mut quoted = false;
    src.bytes().enumerate().find_map(|(i, b)| {
        quoted ^= b == b'"';
        (!quoted && b == b',').then(|| at(src, i)).flatten()
    })
}

/// Feilen med forklaringen om desimaltegn, når det er et desimalkomma som ga den.
pub(crate) fn explain(src: &str, error: ParseError) -> ParseError {
    // Parseren stanser ved kommaet. Feil antall argumenter og en `|` uten make meldes andre
    // steder, men kommer av det samme.
    let found = at(src, error.span.start).or_else(|| {
        let indirect = error.message.starts_with("Feil antall argumenter")
            || error.message.starts_with("Absoluttverdien");
        indirect.then(|| find_decimal_comma(src)).flatten()
    });
    match found {
        Some(comma) => ParseError::new(comma.message(), comma.span),
        None => error,
    }
}

#[cfg(test)]
mod tests {
    use crate::parse;

    #[test]
    fn a_comma_that_looks_like_a_decimal_separator_is_explained() {
        for (text, corrected) in [
            ("2,5*4", "2.5"),
            ("x^2,5", "2.5"),
            ("f(x) = 100*1,03^x", "1.03"),
            ("p = 0,3", "0.3"),
            ("a := 2,5", "2.5"),
            ("k: y = 2,5x", "2.5"),
            ("2x+5,5=10", "5.5"),
            ("-1,96", "1.96"),
            ("sin(2,5)", "2.5"),
            ("sqrt(2,25) + 1", "2.25"),
            ("|2,5|", "2.5"),
        ] {
            let error = parse(text).expect_err(text);
            assert_eq!(error.decimal_comma(), Some(corrected), "{text}: {error}");
            let marked = &text[error.span.start..error.span.end];
            assert_eq!(marked.replace(',', "."), corrected, "{text}");
        }
    }

    #[test]
    fn commas_that_separate_things_are_left_alone() {
        for text in ["f(2,5)", "(2,5)", "{1,5}", "Sum(1,5)", "max(2,5)", "[1,5]", "log(2,8)"] {
            assert!(parse(text).is_ok(), "{text}");
        }
        for text in ["2, 5", "x1,5 +", "1.5,2", "(1,5", "a,b", "Tekst(\"1,5 kg\") 2"] {
            let error = parse(text).expect_err(text);
            assert_eq!(error.decimal_comma(), None, "{text}: {error}");
        }
    }
}
