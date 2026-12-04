//! Skrivemåtene som bare har mening i differensiallikninger: `dy/dx`, den ukjente funksjonen
//! `y(x)` og startverdier som `K0 (…)`.

use std::collections::{BTreeMap, BTreeSet};

use super::words::{Word, letter_kind};
use super::{Lexer, NameKind, Tok, Token, char_at, take_while};
use crate::builtins;
use crate::lexical::{is_prime, is_word_letter};

/// En bokstav med tall bak (`K0`) eller som indeks (`N_0`).
fn is_numbered(w: &Word) -> bool {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let mut rest = w.base.chars();
    rest.next();
    match &w.sub {
        Some(sub) => rest.next().is_none() && digits(sub),
        None => digits(rest.as_str()),
    }
}

impl Lexer<'_> {
    /// `K0 (1 + r)` leses som et produkt når konteksten ber om det: i en differensiallikning er
    /// `K0` startverdien, ikke en funksjon.
    pub(super) fn reads_as_numbered_factor(&self, w: &Word) -> bool {
        self.ctx.numbered_products() && w.primes == 0 && is_numbered(w)
    }

    /// `dy/dx` og `d^2y/dx^2` (også `d²y/dx²`) leses som `y'(x)` og `y''(x)`. Gir posisjonen
    /// etter uttrykket, eller `None` når teksten er noe annet eller et av navnene er definert.
    pub(super) fn leibniz(&mut self, start: usize) -> Option<usize> {
        fn eat(src: &str, pos: &mut usize, options: &[&str]) -> bool {
            let found = options.iter().find(|o| src[*pos..].starts_with(**o));
            found.inspect(|o| *pos += o.len()).is_some()
        }
        fn letter(src: &str, pos: &mut usize) -> Option<char> {
            let c = char_at(src, *pos).filter(|c| is_word_letter(*c))?;
            *pos += c.len_utf8();
            Some(c)
        }
        let src = self.src;
        let mut pos = start;
        if !eat(src, &mut pos, &["d"]) {
            return None;
        }
        let second = eat(src, &mut pos, &["^2", "²"]);
        if second {
            pos = take_while(src, pos, char::is_whitespace);
        }
        let dependent = letter(src, &mut pos)?;
        pos = take_while(src, pos, char::is_whitespace);
        if !eat(src, &mut pos, &["/"]) {
            return None;
        }
        pos = take_while(src, pos, char::is_whitespace);
        if !eat(src, &mut pos, &["d"]) {
            return None;
        }
        let independent = letter(src, &mut pos)?;
        if second && !eat(src, &mut pos, &["^2", "²"]) {
            return None;
        }
        let ends = !char_at(src, pos)
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || is_prime(c) || c == '^');
        let defined = ["d".to_owned(), format!("d{dependent}"), format!("d{independent}")]
            .iter()
            .any(|n| self.ctx.is_variable(n) || self.ctx.is_function(n));
        let constant =
            [dependent, independent].iter().any(|c| builtins::constant(&c.to_string()).is_some());
        if !ends || defined || constant || dependent == 'd' || dependent == independent {
            return None;
        }
        let name = format!("{dependent}{}", if second { "''" } else { "'" });
        self.name(name, NameKind::Callable, start, pos);
        self.push(Tok::LParen, start, pos);
        let variable = independent.to_string();
        let kind = letter_kind(&variable, 0);
        self.name(variable, kind, start, pos);
        self.push(Tok::RParen, start, pos);
        Some(pos)
    }

    /// I en differensiallikning er `y` den ukjente funksjonen: `y(x)` og betingelsen `y(0) = 3`
    /// er kall, mens `y (1 - y)` fortsatt er et produkt.
    pub(super) fn unknown_calls(&mut self) {
        let unknowns: BTreeSet<String> = self
            .out
            .iter()
            .filter_map(|t| match &t.tok {
                Tok::Name { name, .. } if name.ends_with('\'') => {
                    Some(name.trim_end_matches('\'').to_owned())
                }
                _ => None,
            })
            .collect();
        if unknowns.is_empty() {
            return;
        }
        // Parentesparene og plassene til de ukjente finnes i ett gjennomløp; å lete fra hvert
        // kall ville tatt kvadratisk tid.
        let mut closing = vec![None; self.out.len()];
        let mut open = Vec::new();
        let mut places: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, t) in self.out.iter().enumerate() {
            match &t.tok {
                Tok::LParen => open.push(i),
                Tok::RParen => {
                    if let Some(start) = open.pop() {
                        closing[start] = Some(i);
                    }
                }
                Tok::Name { name, .. } if unknowns.contains(name) => {
                    places.entry(name.clone()).or_default().push(i);
                }
                _ => {}
            }
        }
        for i in 0..self.out.len() {
            let Tok::Name { name, kind } = &self.out[i].tok else { continue };
            if *kind == NameKind::Builtin
                || !unknowns.contains(name)
                || self.ctx.is_function(name)
                || self.out.get(i + 1).map(|t| &t.tok) != Some(&Tok::LParen)
            {
                continue;
            }
            let Some(end) = closing[i + 1] else { continue };
            let inside = &self.out[i + 2..end];
            let variable = matches!(inside,
                [Token { tok: Tok::Name { name, .. }, .. }] if name == "x" || name == "t");
            let own = places.get(name).is_some_and(|at| {
                at.get(at.partition_point(|&j| j < i + 2)).is_some_and(|&j| j < end)
            });
            let listed = i > 0 && matches!(self.out[i - 1].tok, Tok::Comma | Tok::LBrace);
            let condition = listed && self.out.get(end + 1).map(|t| &t.tok) == Some(&Tok::Eq);
            // `N(500 - N)`: en funksjon av seg selv gir ingen mening, så det er et produkt.
            let new = if own {
                NameKind::Value
            } else if variable || condition {
                NameKind::Callable
            } else {
                continue;
            };
            if let Tok::Name { kind, .. } = &mut self.out[i].tok {
                *kind = new;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{ParseContext, parse, parse_with, to_text};

    fn read(src: &str, ctx: &ParseContext) -> String {
        to_text(&parse_with(src, ctx).unwrap_or_else(|e| panic!("{src}: {e}")))
    }

    #[test]
    fn leibniz_notation() {
        let ctx = ParseContext::new();
        assert_eq!(read("dy/dx = y", &ctx), "y'(x) = y");
        assert_eq!(read("d^2y/dx^2 = 1", &ctx), "y''(x) = 1");
        assert_eq!(read("d²N / dt² = 1", &ctx), "N''(t) = 1");
        // Er et av navnene definert, eller en konstant, er det vanlig brøk.
        assert_eq!(read("de/dx", &ctx), "d*e/d*x");
        let mut named = ParseContext::new();
        named.define_variable("d");
        assert_eq!(read("dy/dx", &named), "d*y/d*x");
    }

    #[test]
    fn the_unknown_function_is_a_call() {
        let ctx = ParseContext::new();
        assert_eq!(read("y' = y (1 - y)", &ctx), "y' = y*(1 - y)");
        assert_eq!(read("SolveODE(y' = y(x), y(0) = 3)", &ctx), "SolveODE(y' = y(x), y(0) = 3)");
        // Uten en derivert i teksten er `y(0)` et produkt.
        assert_eq!(read("y(0) + 1", &ctx), "y*0 + 1");
    }

    #[test]
    fn numbered_names_are_factors_only_when_asked_for() {
        assert_eq!(to_text(&parse("K0 (1 + r)").unwrap()), "K0(1 + r)");
        let mut ctx = ParseContext::new();
        ctx.read_numbered_names_as_factors();
        assert_eq!(read("K0 (1 + r)", &ctx), "K0*(1 + r)");
        assert_eq!(read("N_0 (2)", &ctx), "N_0*2");
        ctx.define_function("K0");
        assert_eq!(read("K0 (1 + r)", &ctx), "K0(1 + r)");
    }
}
