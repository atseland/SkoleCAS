//! Kall av innebygde funksjoner, også uten parentes (`sin 2x`) og med potens på navnet
//! (`sin^2(x)`).

use super::pratt::{BP_UNARY, Parser};
use crate::lexer::{self, NameKind, Tok};
use crate::{BinaryOp, Expr, Number, ParseError, builtins, msg};

impl Parser {
    /// Kan neste enhet være argumentet til `sin x`?
    fn starts_application(&self) -> bool {
        matches!(
            self.peek(),
            Tok::Num(_)
                | Tok::Name { .. }
                | Tok::LogBase(_)
                | Tok::Const(_)
                | Tok::Sqrt
                | Tok::Cbrt
                | Tok::Pipe
        )
    }

    /// Argument uten parentes: `sin 2x` er `sin(2x)`, `sin x cos x` er `sin(x)·cos(x)`.
    fn application_argument(&mut self) -> Result<Expr, ParseError> {
        let mut arg = self.expr(BP_UNARY)?;
        let mut links = 0;
        loop {
            let more = match self.peek() {
                Tok::Const(_) => true,
                Tok::Name { kind: NameKind::Value, .. } => true,
                Tok::Name { kind: NameKind::Callable, .. } => *self.peek_second() != Tok::LParen,
                _ => false,
            };
            if !more {
                self.tallest += links;
                return Ok(arg);
            }
            let rhs = self.expr(BP_UNARY)?;
            links += 1;
            self.within_height(self.tallest + links)?;
            arg = Expr::binary(BinaryOp::Mul, arg, rhs);
        }
    }

    /// Eksponenten i `sin^2(x)`.
    fn function_exponent(&mut self) -> Result<Expr, ParseError> {
        match self.peek().clone() {
            Tok::Minus => {
                self.bump();
                self.depth += 1;
                if self.depth > self.limits.nesting {
                    return Err(self.error(msg!("parse.tooDeep")));
                }
                let inner = self.function_exponent();
                self.depth -= 1;
                let inner = inner?;
                self.tallest = self.within_height(self.tallest + 1)?;
                Ok(Expr::negate(inner))
            }
            Tok::Name { name, .. } => {
                self.bump();
                Ok(Expr::Symbol(name))
            }
            _ => self.primary(),
        }
    }

    pub(super) fn builtin(&mut self, name: String, base: Option<Expr>) -> Result<Expr, ParseError> {
        let elementary = builtins::is_elementary(&name);
        if *self.peek() == Tok::LParen {
            let args = self.builtin_arguments(&name)?;
            return self.finish_builtin(name, base, args);
        }
        let mut exponent = None;
        if elementary {
            match self.peek() {
                Tok::Caret => {
                    self.bump();
                    exponent = Some(self.function_exponent()?);
                }
                Tok::Super { digits, negative } => {
                    let value = if digits == "n" {
                        Expr::symbol("n")
                    } else {
                        Expr::Number(lexer::integer(digits))
                    };
                    exponent = Some(if *negative { Expr::negate(value) } else { value });
                    self.bump();
                }
                _ => {}
            }
        }
        let args = if *self.peek() == Tok::LParen && exponent.is_some() {
            Some(self.builtin_arguments(&name)?)
        } else if elementary && self.starts_application() {
            Some(vec![self.application_argument()?])
        } else {
            None
        };
        let Some(args) = args else {
            if base.is_some() {
                return Err(self.error(msg!("parse.logArgument")));
            }
            let symbol = Expr::Symbol(name);
            return Ok(match exponent {
                Some(e) => Expr::binary(BinaryOp::Pow, symbol, e),
                None => symbol,
            });
        };
        match exponent {
            None => self.finish_builtin(name, base, args),
            Some(e) => {
                // `sin^2(x)` legger en potens over kallet.
                self.tallest += 1;
                let minus_one = Expr::negate(Expr::Number(Number::from(1)));
                match builtins::inverse_trig(&name) {
                    Some(inverse) if e == minus_one => {
                        self.finish_builtin(inverse.to_owned(), base, args)
                    }
                    _ => {
                        let call = self.finish_builtin(name, base, args)?;
                        Ok(Expr::binary(BinaryOp::Pow, call, e))
                    }
                }
            }
        }
    }

    /// Argumentene til en innebygd funksjon. `sum` og `product` er også kommandoene, og tar valg
    /// etter semikolon.
    fn builtin_arguments(&mut self, name: &str) -> Result<Vec<Expr>, ParseError> {
        if !matches!(name, "sum" | "product") {
            return self.arguments();
        }
        let span = self.span();
        let groups = self.argument_groups()?;
        match self.command_call(name.to_owned(), groups, span)? {
            Expr::Call { args, .. } => Ok(args),
            other => Ok(vec![other]),
        }
    }

    fn finish_builtin(
        &mut self,
        name: String,
        base: Option<Expr>,
        mut args: Vec<Expr>,
    ) -> Result<Expr, ParseError> {
        if builtins::is_elementary(&name) {
            let allowed = if name == "log" && base.is_none() { 1..=2 } else { 1..=1 };
            if !allowed.contains(&args.len()) {
                return Err(self.error(msg!("arity", name = &name)));
            }
        }
        if let Some(base) = base {
            args.insert(0, base);
        }
        Ok(Expr::Call { name, args })
    }
}
