//! Kjernen: enhetsstrømmen, presedensen og operatorene mellom og etter operandene.

use super::Limits;
use crate::lexer::{self, Tok, Token};
use crate::{BinaryOp, Expr, Message, ParseError, RelOp, Span, UnaryOp, msg};

pub(super) const BP_OR: u8 = 1;
pub(super) const BP_AND: u8 = 2;
pub(super) const BP_REL: u8 = 4;
pub(super) const BP_ADD: u8 = 5;
pub(super) const BP_MUL: u8 = 6;
pub(super) const BP_UNARY: u8 = 7;
pub(super) const BP_POW: u8 = 9;
pub(super) const BP_POSTFIX: u8 = 10;

fn relation_op(tok: &Tok) -> Option<RelOp> {
    Some(match tok {
        Tok::Lt => RelOp::Lt,
        Tok::Le => RelOp::Le,
        Tok::Gt => RelOp::Gt,
        Tok::Ge => RelOp::Ge,
        Tok::Ne => RelOp::Ne,
        _ => return None,
    })
}

pub(super) fn describe(tok: &Tok) -> Message {
    let symbol = match tok {
        Tok::Num(_) => return msg!("token.number"),
        Tok::Name { .. } | Tok::LogBase(_) => return msg!("token.name"),
        Tok::Const(_) => return msg!("token.constant"),
        Tok::Str(_) => return msg!("token.text"),
        Tok::Plus => "+",
        Tok::Minus => "-",
        Tok::Star => "*",
        Tok::Cross => "×",
        Tok::Slash => "/",
        Tok::Caret => "^",
        Tok::Bang => "!",
        Tok::Percent => "%",
        Tok::Degree => "°",
        Tok::Super { .. } => return msg!("token.exponent"),
        Tok::Sqrt => "√",
        Tok::Cbrt => "∛",
        Tok::Pipe => "|",
        Tok::LParen => "(",
        Tok::RParen => ")",
        Tok::LBrack => "[",
        Tok::RBrack => "]",
        Tok::LBrace => "{",
        Tok::RBrace => "}",
        Tok::LAngle => "⟨",
        Tok::RAngle => "⟩",
        Tok::Comma => ",",
        Tok::Eq => "=",
        Tok::EqEq => "==",
        Tok::Walrus => ":=",
        Tok::Colon => ":",
        Tok::Lt => "<",
        Tok::Le => "≤",
        Tok::Gt => ">",
        Tok::Ge => "≥",
        Tok::Ne => "≠",
        Tok::And => return msg!("token.and"),
        Tok::Or => return msg!("token.or"),
        Tok::Not => return msg!("token.not"),
        Tok::Eof => return msg!("token.end"),
    };
    msg!("token.symbol", symbol = symbol)
}

pub(super) struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    pub(super) depth: usize,
    /// Antall åpne `|` innenfor nåværende parentes.
    pub(super) abs_depth: usize,
    /// Høyden på det høyeste deltreet som er bygd siden [`Parser::expr_inner`] sist nullstilte.
    pub(super) tallest: usize,
    pub(super) limits: &'static Limits,
}

impl Parser {
    pub(super) fn new(tokens: Vec<Token>, limits: &'static Limits) -> Self {
        Parser { tokens, pos: 0, depth: 0, abs_depth: 0, tallest: 0, limits }
    }

    /// Avvis et tre med høyden `height` før det bygges videre på; selv å kaste et for dypt tre
    /// er rekursivt.
    pub(super) fn within_height(&self, height: usize) -> Result<usize, ParseError> {
        if height > self.limits.height {
            return Err(self.error(msg!("parse.tooDeep")));
        }
        Ok(height)
    }

    pub(super) fn peek(&self) -> &Tok {
        &self.tokens[self.pos].tok
    }

    pub(super) fn peek_second(&self) -> &Tok {
        &self.tokens[(self.pos + 1).min(self.tokens.len() - 1)].tok
    }

    pub(super) fn span(&self) -> Span {
        self.tokens[self.pos].span
    }

    /// Gå ett steg frem. Står stille på `Eof`.
    pub(super) fn bump(&mut self) -> Tok {
        let tok = self.tokens[self.pos].tok.clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    pub(super) fn eat(&mut self, tok: &Tok) -> bool {
        let found = self.peek() == tok;
        if found {
            self.bump();
        }
        found
    }

    pub(super) fn error(&self, message: Message) -> ParseError {
        ParseError::new(message, self.span())
    }

    pub(super) fn expect(&mut self, tok: &Tok) -> Result<(), ParseError> {
        if self.eat(tok) {
            Ok(())
        } else {
            let found = describe(self.peek());
            Err(self.error(msg!("parse.expected", expected = describe(tok), found = found)))
        }
    }

    pub(super) fn complete(mut self) -> Result<Expr, ParseError> {
        let expr = self.expr(0)?;
        match self.peek() {
            Tok::Eof => Ok(expr),
            Tok::Num(_) => Err(self.error(msg!("parse.missingOperator"))),
            Tok::RParen | Tok::RBrack | Tok::RBrace | Tok::RAngle => {
                Err(self.error(msg!("parse.unmatched", token = describe(self.peek()))))
            }
            Tok::Walrus => Err(self.error(msg!("parse.walrusOnly"))),
            Tok::Colon => Err(self.error(msg!("parse.misplacedColon"))),
            other => Err(self.error(msg!("parse.unexpected", token = describe(other)))),
        }
    }

    pub(super) fn expr(&mut self, min_bp: u8) -> Result<Expr, ParseError> {
        self.depth += 1;
        if self.depth > self.limits.nesting {
            return Err(self.error(msg!("parse.tooDeep")));
        }
        let result = self.expr_inner(min_bp);
        self.depth -= 1;
        result
    }

    fn expr_inner(&mut self, min_bp: u8) -> Result<Expr, ParseError> {
        let outer = std::mem::take(&mut self.tallest);
        let mut lhs = self.prefix()?;
        // Høyden på `lhs`: ett nivå over det høyeste deltreet, og ett til for hver runde i løkken.
        let mut height = self.within_height(self.tallest + 1)?;
        loop {
            self.tallest = 0;
            let (op, bp) = match self.peek() {
                Tok::Or => (BinaryOp::Or, BP_OR),
                Tok::And => (BinaryOp::And, BP_AND),
                Tok::Plus => (BinaryOp::Add, BP_ADD),
                Tok::Minus => (BinaryOp::Sub, BP_ADD),
                Tok::Star => (BinaryOp::Mul, BP_MUL),
                Tok::Cross => (BinaryOp::Cross, BP_MUL),
                Tok::Slash => (BinaryOp::Div, BP_MUL),
                Tok::Caret => (BinaryOp::Pow, BP_POW),
                Tok::Eq | Tok::EqEq | Tok::Lt | Tok::Le | Tok::Gt | Tok::Ge | Tok::Ne => {
                    if BP_REL < min_bp {
                        break;
                    }
                    let (compared, links) = self.comparison(lhs)?;
                    lhs = compared;
                    height = self.within_height(height.max(self.tallest) + 1 + links)?;
                    continue;
                }
                Tok::Bang | Tok::Percent | Tok::Degree | Tok::Super { .. } => {
                    if BP_POSTFIX < min_bp {
                        break;
                    }
                    lhs = self.postfix(lhs);
                    height = self.within_height(height + 1)?;
                    continue;
                }
                _ if self.starts_factor() => {
                    if BP_MUL < min_bp {
                        break;
                    }
                    let rhs = self.expr(BP_UNARY)?;
                    height = self.within_height(height.max(self.tallest) + 1)?;
                    lhs = Expr::binary(BinaryOp::Mul, lhs, rhs);
                    continue;
                }
                _ => break,
            };
            if bp < min_bp {
                break;
            }
            self.bump();
            let next = if op == BinaryOp::Pow { BP_UNARY } else { bp + 1 };
            let rhs = self.expr(next)?;
            height = self.within_height(height.max(self.tallest) + 1)?;
            // `3 × x` er vanlig gange; bare mellom to uttrykk kan `×` være et kryssprodukt.
            let op = match (op, &lhs, &rhs) {
                (BinaryOp::Cross, Expr::Number(_), _) | (BinaryOp::Cross, _, Expr::Number(_)) => {
                    BinaryOp::Mul
                }
                _ => op,
            };
            lhs = Expr::binary(op, lhs, rhs);
        }
        self.tallest = outer.max(height);
        Ok(lhs)
    }

    /// Kan neste enhet være en faktor i implisitt multiplikasjon?
    fn starts_factor(&self) -> bool {
        match self.peek() {
            Tok::Name { .. }
            | Tok::LogBase(_)
            | Tok::Const(_)
            | Tok::LParen
            | Tok::Sqrt
            | Tok::Cbrt => true,
            Tok::Pipe => self.abs_depth == 0,
            // `2 [[1, 2], [3, 4]]`; en enkel `[` starter et intervall og ganges ikke.
            Tok::LBrack => *self.peek_second() == Tok::LBrack,
            _ => false,
        }
    }

    /// Sammenlikningen, og hvor mange nivåer en kjede av dem la til.
    fn comparison(&mut self, lhs: Expr) -> Result<(Expr, usize), ParseError> {
        let tok = self.bump();
        let mut links = 0;
        let result = if matches!(tok, Tok::Eq | Tok::EqEq) {
            Expr::equation(lhs, self.expr(BP_ADD)?)
        } else {
            let op = relation_op(&tok).expect("kalles bare på sammenlikninger");
            let mut previous = self.expr(BP_ADD)?;
            let mut chain = Expr::relation(op, lhs, previous.clone());
            while let Some(op) = relation_op(self.peek()) {
                self.bump();
                let next = self.expr(BP_ADD)?;
                let link = Expr::relation(op, previous, next.clone());
                links = self.within_height(links + 1)?;
                chain = Expr::binary(BinaryOp::And, chain, link);
                previous = next;
            }
            chain
        };
        if matches!(self.peek(), Tok::Eq | Tok::EqEq) || relation_op(self.peek()).is_some() {
            return Err(self.error(msg!("parse.severalRelations")));
        }
        Ok((result, links))
    }

    fn postfix(&mut self, lhs: Expr) -> Expr {
        match self.bump() {
            Tok::Bang => Expr::unary(UnaryOp::Factorial, lhs),
            Tok::Percent => Expr::unary(UnaryOp::Percent, lhs),
            Tok::Degree => Expr::unary(UnaryOp::Degree, lhs),
            Tok::Super { digits, negative } => {
                let mut exponent = if digits == "n" {
                    Expr::symbol("n")
                } else {
                    Expr::Number(lexer::integer(&digits))
                };
                if negative {
                    exponent = Expr::negate(exponent);
                }
                Expr::binary(BinaryOp::Pow, lhs, exponent)
            }
            _ => unreachable!("kalles bare på postfiksoperatorer"),
        }
    }
}
