//! Operandene: prefiksoperatorer, tall og navn, og alt som står mellom parenteser.

use super::pratt::{BP_REL, BP_UNARY, Parser, describe};
use crate::lexer::{self, NameKind, Tok};
use crate::{Expr, ParseError, UnaryOp, builtins, msg};

impl Parser {
    pub(super) fn prefix(&mut self) -> Result<Expr, ParseError> {
        match self.peek() {
            Tok::Minus => {
                self.bump();
                Ok(Expr::negate(self.expr(BP_UNARY)?))
            }
            Tok::Plus => {
                self.bump();
                self.expr(BP_UNARY)
            }
            Tok::Not | Tok::Bang => {
                self.bump();
                Ok(Expr::unary(UnaryOp::Not, self.expr(BP_REL)?))
            }
            Tok::Sqrt | Tok::Cbrt => {
                let name = if self.bump() == Tok::Sqrt { "sqrt" } else { "cbrt" };
                let arg = self.expr(BP_UNARY)?;
                Ok(Expr::call(name, vec![arg]))
            }
            _ => self.primary(),
        }
    }

    pub(super) fn primary(&mut self) -> Result<Expr, ParseError> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Num(n) => {
                self.bump();
                Ok(Expr::Number(n))
            }
            Tok::Const(c) => {
                self.bump();
                Ok(Expr::Constant(c))
            }
            Tok::Str(s) => {
                self.bump();
                Ok(Expr::Text(s))
            }
            Tok::Name { name, kind } => {
                self.bump();
                match kind {
                    NameKind::Builtin => self.builtin(name, None),
                    NameKind::Callable if *self.peek() == Tok::LParen => {
                        let args = self.arguments()?;
                        Ok(Expr::Call { name, args })
                    }
                    _ => Ok(Expr::Symbol(name)),
                }
            }
            Tok::LogBase(sub) => {
                self.bump();
                let base = if sub.chars().all(|c| c.is_ascii_digit()) {
                    Expr::Number(lexer::integer(&sub))
                } else {
                    match builtins::constant(&sub) {
                        Some(c) => Expr::Constant(c),
                        None => Expr::Symbol(sub),
                    }
                };
                self.builtin("log".to_owned(), Some(base))
            }
            Tok::LParen => {
                self.bump();
                self.bracketed(Self::after_paren)
            }
            Tok::LBrack => {
                self.bump();
                if *self.peek() == Tok::LBrack {
                    self.bracketed(Self::matrix)
                } else {
                    self.bracketed(|p| p.interval(true))
                }
            }
            Tok::LAngle => {
                self.bump();
                self.bracketed(|p| p.interval(false))
            }
            Tok::LBrace => {
                self.bump();
                self.bracketed(|p| p.sequence(&Tok::RBrace).map(Expr::List))
            }
            Tok::Pipe => {
                self.bump();
                self.abs_depth += 1;
                let inner = self.expr(0)?;
                if !self.eat(&Tok::Pipe) {
                    return Err(ParseError::new(msg!("parse.unterminatedAbs"), span));
                }
                self.abs_depth -= 1;
                Ok(Expr::call("abs", vec![inner]))
            }
            Tok::Eof => Err(self.error(msg!("parse.incomplete"))),
            other => Err(self.error(msg!("parse.unexpected", token = describe(&other)))),
        }
    }

    fn bracketed(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<Expr, ParseError>,
    ) -> Result<Expr, ParseError> {
        let saved = std::mem::replace(&mut self.abs_depth, 0);
        let result = f(self);
        self.abs_depth = saved;
        result
    }

    /// Kommaseparerte uttrykk til og med `close`. Kan være tom.
    fn sequence(&mut self, close: &Tok) -> Result<Vec<Expr>, ParseError> {
        let mut items = Vec::new();
        if self.eat(close) {
            return Ok(items);
        }
        loop {
            items.push(self.expr(0)?);
            if !self.eat(&Tok::Comma) {
                self.expect(close)?;
                return Ok(items);
            }
        }
    }

    pub(super) fn arguments(&mut self) -> Result<Vec<Expr>, ParseError> {
        self.expect(&Tok::LParen)?;
        let saved = std::mem::replace(&mut self.abs_depth, 0);
        let args = self.call_arguments();
        self.abs_depth = saved;
        args
    }

    /// Som [`Self::sequence`] for `)`, men et naket `+` eller `-` som siste argument
    /// (`Grense(f, x, a, +)`) leses som teksten `"+"` eller `"-"`.
    fn call_arguments(&mut self) -> Result<Vec<Expr>, ParseError> {
        let mut items = Vec::new();
        if self.eat(&Tok::RParen) {
            return Ok(items);
        }
        loop {
            let sign = match (self.peek(), self.peek_second()) {
                (Tok::Plus, Tok::RParen) if !items.is_empty() => Some("+"),
                (Tok::Minus, Tok::RParen) if !items.is_empty() => Some("-"),
                _ => None,
            };
            if let Some(sign) = sign {
                self.bump();
                items.push(Expr::Text(sign.to_owned()));
            } else {
                items.push(self.expr(0)?);
            }
            if !self.eat(&Tok::Comma) {
                self.expect(&Tok::RParen)?;
                return Ok(items);
            }
        }
    }

    fn after_paren(&mut self) -> Result<Expr, ParseError> {
        let before = std::mem::take(&mut self.tallest);
        let mut items = vec![self.expr(0)?];
        while self.eat(&Tok::Comma) {
            items.push(self.expr(0)?);
        }
        if items.len() == 2 && matches!(self.peek(), Tok::RBrack | Tok::RAngle) {
            let end_closed = self.bump() == Tok::RBrack;
            let end = items.pop().expect("to elementer");
            let start = items.pop().expect("to elementer");
            self.tallest = self.tallest.max(before);
            return Ok(interval(start, end, false, end_closed));
        }
        self.expect(&Tok::RParen)?;
        if items.len() > 1 {
            self.tallest = self.tallest.max(before);
            return Ok(Expr::Tuple(items));
        }
        // Gruppering lager ikke noe nivå i treet; `expr_inner` legger på ett.
        self.tallest = before.max(self.tallest.saturating_sub(1));
        Ok(items.pop().expect("ett element"))
    }

    fn interval(&mut self, start_closed: bool) -> Result<Expr, ParseError> {
        let start = self.expr(0)?;
        if !self.eat(&Tok::Comma) {
            return Err(self.error(msg!("parse.intervalBounds")));
        }
        let end = self.expr(0)?;
        let end_closed = match self.peek() {
            Tok::RBrack => true,
            Tok::RAngle | Tok::RParen => false,
            _ => return Err(self.error(msg!("parse.intervalUnclosed"))),
        };
        self.bump();
        Ok(interval(start, end, start_closed, end_closed))
    }

    fn matrix(&mut self) -> Result<Expr, ParseError> {
        let mut rows: Vec<Vec<Expr>> = Vec::new();
        loop {
            let span = self.span();
            self.expect(&Tok::LBrack)?;
            let row = self.sequence(&Tok::RBrack)?;
            if row.is_empty() || rows.first().is_some_and(|first| first.len() != row.len()) {
                return Err(ParseError::new(msg!("parse.matrixRows"), span));
            }
            rows.push(row);
            if !self.eat(&Tok::Comma) {
                self.expect(&Tok::RBrack)?;
                return Ok(Expr::Matrix(rows));
            }
        }
    }
}

fn interval(start: Expr, end: Expr, start_closed: bool, end_closed: bool) -> Expr {
    Expr::Interval { start: Box::new(start), end: Box::new(end), start_closed, end_closed }
}
