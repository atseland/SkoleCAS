//! Egne farger skrevet som `#rgb` eller `#rrggbb`: formen godtas likt overalt.

/// Sifrene etter `#`, når teksten er en farge på en av de to formene.
pub fn hex_digits(text: &str) -> Option<&str> {
    text.strip_prefix('#')
        .filter(|d| matches!(d.len(), 3 | 6) && d.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Fargen på formen `#rrggbb`, den fargevelgeren i grensesnittet forstår. Store og små bokstaver
/// beholdes.
pub fn long_hex(text: &str) -> Option<String> {
    let digits = hex_digits(text)?;
    if digits.len() == 6 {
        return Some(text.to_owned());
    }
    Some(digits.chars().fold("#".to_owned(), |mut out, c| {
        out.extend([c, c]);
        out
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_forms_and_nothing_else() {
        assert_eq!(long_hex("#AbC").as_deref(), Some("#AAbbCC"));
        assert_eq!(long_hex("#a1b2c3").as_deref(), Some("#a1b2c3"));
        for bad in ["", "#", "abc", "#ab", "#abcd", "#abcdef0", "#abg", "#æøå"] {
            assert_eq!(hex_digits(bad), None, "{bad}");
        }
    }
}
