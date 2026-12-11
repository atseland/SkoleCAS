//! Bitene i en delt forskrift som tallintervaller: hvilken bit som gjelder i `x`, og hvor hver bit
//! begynner og slutter. Grafen, punktsøket og kommandoene som deler opp per bit bruker disse, så
//! regelen «biten der `x` ligger» står bare her.

use crate::domain::{self, Bounds};
use crate::{Env, Piece, eval_f64};

/// Intervallet en bit gjelder på. En ende som mangler, er uendelig og regnes som åpen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub from: f64,
    pub from_closed: bool,
    pub to: f64,
    pub to_closed: bool,
}

impl Span {
    /// Hele tallinja.
    pub const WHOLE: Span =
        Span { from: f64::NEG_INFINITY, from_closed: false, to: f64::INFINITY, to_closed: false };

    pub fn contains(&self, x: f64) -> bool {
        (if self.from_closed { x >= self.from } else { x > self.from })
            && (if self.to_closed { x <= self.to } else { x < self.to })
    }

    /// Finnes det noe tall i intervallet?
    #[expect(
        clippy::float_cmp,
        reason = "et intervall med like endepunkter er tomt når ikke begge er lukket"
    )]
    pub fn is_empty(&self) -> bool {
        self.from > self.to || (self.from == self.to && !(self.from_closed && self.to_closed))
    }

    /// De endelige endene, `(x, lukket)`, nedre først.
    pub fn finite_ends(&self) -> Vec<(f64, bool)> {
        [(self.from, self.from_closed), (self.to, self.to_closed)]
            .into_iter()
            .filter(|(x, _)| x.is_finite())
            .collect()
    }

    /// Intervallet i tall under `env`. `None` når en grense ikke er et tall (en ukjent som `k`).
    pub fn of(bounds: &Bounds, env: &dyn Env) -> Option<Span> {
        let end = |b: &domain::Bound| eval_f64(&b.value, env).ok().filter(|v| !v.is_nan());
        let mut span = Span::WHOLE;
        if let Some(l) = &bounds.lower {
            span.from = end(l)?;
            span.from_closed = l.closed && span.from.is_finite();
        }
        if let Some(u) = &bounds.upper {
            span.to = end(u)?;
            span.to_closed = u.closed && span.to.is_finite();
        }
        Some(span)
    }
}

/// Intervallet biten gjelder på. Ingen betingelse gir hele tallinja. `None` når betingelsen ikke
/// kan leses som grenser om `param`, eller en grense ikke er et tall.
pub fn span(piece: &Piece, param: &str, env: &dyn Env) -> Option<Span> {
    match &piece.condition {
        None => Some(Span::WHOLE),
        Some(condition) => Span::of(&domain::bounds(condition, param).ok()?, env),
    }
}

/// Nummeret til første bit som gjelder i `x`. En betingelse som ikke kan leses eller regnes ut,
/// slipper `x` gjennom. `None` når `x` ligger utenfor alle bitene.
pub fn index_at(pieces: &[Piece], param: &str, x: f64, env: &dyn Env) -> Option<usize> {
    pieces.iter().position(|piece| match &piece.condition {
        None => true,
        Some(condition) => match domain::bounds(condition, param) {
            Ok(bounds) => bounds.admits(x, env) != Some(false),
            Err(_) => true,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EmptyEnv, parse};

    fn pieces(text: &str) -> Vec<Piece> {
        match parse(text).unwrap() {
            crate::Expr::Assign { pieces, .. } => pieces,
            other => panic!("ikke en tilordning: {other:?}"),
        }
    }

    #[test]
    fn spans_follow_the_conditions() {
        let p = pieces("f(x) := x, x < -1; 2, -1 <= x < 1; x, x >= 1");
        let s: Vec<_> = p.iter().map(|p| span(p, "x", &EmptyEnv).unwrap()).collect();
        assert_eq!(s[0].to, -1.0);
        assert!(!s[0].to_closed && s[0].from.is_infinite());
        assert!(s[1].from_closed && !s[1].to_closed);
        assert!(s[2].from_closed && s[2].to.is_infinite());
        assert_eq!(s[1].finite_ends(), vec![(-1.0, true), (1.0, false)]);
    }

    #[test]
    fn the_piece_at_x_is_the_one_whose_interval_holds_it() {
        let p = pieces("f(x) := x, x < -1; 2, -1 <= x < 1; x, x >= 1");
        let at = |x| index_at(&p, "x", x, &EmptyEnv);
        assert_eq!((at(-5.0), at(-1.0), at(0.5), at(1.0)), (Some(0), Some(1), Some(1), Some(2)));
    }

    #[test]
    fn a_hole_has_no_piece() {
        let p = pieces("f(x) := x, x < 0; 2, x > 1");
        assert_eq!(index_at(&p, "x", 0.5, &EmptyEnv), None);
        assert_eq!(index_at(&p, "x", 1.0, &EmptyEnv), None);
        assert_eq!(index_at(&p, "x", 2.0, &EmptyEnv), Some(1));
    }
}
