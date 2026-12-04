//! Tegnklassene ordene deles etter. Den som deler opp tekst før parseren får den (regnearkets
//! formler), spør her, så ordene begynner og slutter på samme sted.

/// En gresk bokstav; den er et ord for seg og henger ikke sammen med latinske.
pub fn is_greek(c: char) -> bool {
    ('\u{0370}'..='\u{03FF}').contains(&c) && c.is_alphabetic()
}

/// En apostrof, som i `f'`.
pub fn is_prime(c: char) -> bool {
    matches!(c, '\'' | '’' | '′')
}

/// En bokstav som henger sammen med bokstavene ved siden av i et ord: ikke gresk, `π` eller hevet.
pub fn is_word_letter(c: char) -> bool {
    c.is_alphabetic() && c != 'π' && !is_greek(c) && superscript(c).is_none()
}

/// Tegnet et hevet tegn står for.
pub(crate) fn superscript(c: char) -> Option<char> {
    Some(match c {
        '⁰' => '0',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁷' => '7',
        '⁸' => '8',
        '⁹' => '9',
        '⁻' => '-',
        'ⁿ' => 'n',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_letters_leave_out_greek_pi_and_superscripts() {
        assert!(['a', 'Z', 'æ', 'ø', 'å'].into_iter().all(is_word_letter));
        assert!(['α', 'π', 'ⁿ', '²', '⁻', '1', '_', '$'].into_iter().all(|c| !is_word_letter(c)));
        assert!(is_greek('α') && is_greek('π') && !is_greek('a'));
        assert!(['\'', '’', '′'].into_iter().all(is_prime) && !is_prime('"'));
    }
}
