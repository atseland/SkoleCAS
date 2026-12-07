//! Operatorer, parenteser og andre tegn.

use super::Tok;
use crate::Constant;

/// Operatoren på to tegn som begynner med `c`. Begge tegnene er ett byte.
pub(super) fn pair(c: char, next: Option<char>) -> Option<Tok> {
    Some(match (c, next) {
        (':', Some('=')) => Tok::Walrus,
        ('=', Some('=')) => Tok::EqEq,
        ('<', Some('=')) => Tok::Le,
        ('>', Some('=')) => Tok::Ge,
        ('!', Some('=')) => Tok::Ne,
        ('*', Some('*')) => Tok::Caret,
        ('&', Some('&')) => Tok::And,
        _ => return None,
    })
}

/// Tegnet `c` alene. `None` for ukjente tegn.
pub(super) fn single(c: char) -> Option<Tok> {
    Some(match c {
        'π' => Tok::Const(Constant::Pi),
        '∞' => Tok::Const(Constant::Infinity),
        '+' => Tok::Plus,
        '-' | '−' | '–' => Tok::Minus,
        '*' | '·' | '⋅' | '∙' => Tok::Star,
        '×' => Tok::Cross,
        '/' | '÷' | '∕' => Tok::Slash,
        '^' => Tok::Caret,
        '!' => Tok::Bang,
        '%' => Tok::Percent,
        '°' => Tok::Degree,
        '√' => Tok::Sqrt,
        '∛' => Tok::Cbrt,
        '|' => Tok::Pipe,
        '(' => Tok::LParen,
        ')' => Tok::RParen,
        '[' => Tok::LBrack,
        ']' => Tok::RBrack,
        '{' => Tok::LBrace,
        '}' => Tok::RBrace,
        '⟨' => Tok::LAngle,
        '⟩' => Tok::RAngle,
        ',' => Tok::Comma,
        ';' => Tok::Semi,
        ':' => Tok::Colon,
        '=' => Tok::Eq,
        '<' => Tok::Lt,
        '>' => Tok::Gt,
        '≤' => Tok::Le,
        '≥' => Tok::Ge,
        '≠' => Tok::Ne,
        '∧' => Tok::And,
        '∨' => Tok::Or,
        '¬' => Tok::Not,
        '∈' => Tok::Elem,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_are_two_bytes_and_win_over_single_signs() {
        for text in [":=", "==", "<=", ">=", "!=", "**", "&&"] {
            let mut chars = text.chars();
            let (first, second) = (chars.next().unwrap(), chars.next());
            assert_eq!(text.len(), 2);
            assert!(pair(first, second).is_some(), "{text}");
        }
        assert_eq!(pair('<', Some('>')), None);
        assert_eq!(single('&'), None);
        assert_eq!(single('−'), single('-'));
        assert_eq!(single('#'), None);
    }
}
