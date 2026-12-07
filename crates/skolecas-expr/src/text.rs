//! Kanonisk tekstform med færrest mulig parenteser.
//!
//! For uttrykk laget av [`crate::parse`] gjelder `parse(to_text(e)) == e`. Ble uttrykket tolket med
//! en [`crate::ParseContext`], trengs den samme konteksten tilbake. Negative tall og brøker (som
//! bare lages av programkode) skrives som `-3` og `1/2`, og leses tilbake som operasjoner.

use crate::builtins;
use crate::lexer::{self, NameKind, ParseContext, Tok};
use crate::parser::{assigns_with_equals, equals_defines};
use crate::{BinaryOp, Constant, Expr, Number, Piece, RelOp, UnaryOp};

pub(crate) const LEVEL_OR: u8 = 1;
pub(crate) const LEVEL_AND: u8 = 2;
pub(crate) const LEVEL_NOT: u8 = 3;
pub(crate) const LEVEL_REL: u8 = 4;
pub(crate) const LEVEL_ADD: u8 = 5;
pub(crate) const LEVEL_MUL: u8 = 6;
pub(crate) const LEVEL_NEG: u8 = 7;
pub(crate) const LEVEL_POW: u8 = 9;
pub(crate) const LEVEL_POSTFIX: u8 = 10;
pub(crate) const LEVEL_ATOM: u8 = 11;

pub(crate) fn level(e: &Expr) -> u8 {
    match e {
        Expr::Number(Number::Rational { .. }) => LEVEL_MUL,
        Expr::Number(n) if n.is_negative() => LEVEL_NEG,
        Expr::Unary { op, .. } => match op {
            UnaryOp::Neg => LEVEL_NEG,
            UnaryOp::Not => LEVEL_NOT,
            UnaryOp::Factorial | UnaryOp::Percent | UnaryOp::Degree => LEVEL_POSTFIX,
        },
        Expr::Binary { op, .. } => match op {
            BinaryOp::Or => LEVEL_OR,
            BinaryOp::And => LEVEL_AND,
            BinaryOp::Add | BinaryOp::Sub => LEVEL_ADD,
            BinaryOp::Mul | BinaryOp::Cross | BinaryOp::Div => LEVEL_MUL,
            BinaryOp::Pow => LEVEL_POW,
        },
        Expr::Equation { .. } | Expr::Relation { .. } | Expr::Assign { .. } => LEVEL_REL,
        _ => LEVEL_ATOM,
    }
}

/// Uttrykket i kanonisk tekstform.
pub fn to_text(e: &Expr) -> String {
    let mut out = String::new();
    match e {
        Expr::Equation { lhs, rhs } => {
            let op = if assigns_with_equals(lhs) { " == " } else { " = " };
            wrap(&mut out, lhs, LEVEL_ADD);
            out.push_str(op);
            wrap(&mut out, rhs, LEVEL_ADD);
        }
        Expr::Assign { name, params, pieces } => {
            if let Some(parts) = crate::sequence::parts(e) {
                let mut head = String::new();
                symbol(&mut head, name);
                head.push('(');
                symbol(&mut head, parts.param);
                head.push(')');
                return format!("{head} := {}", to_text(&crate::sequence::definition_call(&parts)));
            }
            let [Piece { value, condition: domain }] = pieces.as_slice() else {
                return write_pieces(name, params.as_deref(), pieces);
            };
            let plain = equals_defines(name, params.as_deref())
                && (params.is_some() || reads_as_symbol(name));
            symbol(&mut out, name);
            if let Some(params) = params {
                out.push('(');
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    symbol(&mut out, p);
                }
                out.push(')');
            }
            if params.is_none() && level(value) < LEVEL_ADD {
                // Likninger, ulikheter og logiske uttrykk får navnet med kolon: `k: y = 2*x`.
                out.push_str(": ");
                write(&mut out, value);
            } else if plain {
                out.push_str(" = ");
                wrap(&mut out, value, LEVEL_ADD);
            } else {
                out.push_str(" := ");
                write(&mut out, value);
            }
            if let Some(domain) = domain {
                out.push_str(", ");
                write_domain(&mut out, domain);
            }
        }
        _ => write(&mut out, e),
    }
    out
}

/// En delt forskrift: `f(x) := a, x < 0; b, x >= 0`. Hodet alltid med `:=`, bitene skilt med `;`.
fn write_pieces(name: &str, params: Option<&[String]>, pieces: &[Piece]) -> String {
    let mut out = String::new();
    symbol(&mut out, name);
    if let Some(params) = params {
        out.push('(');
        for (i, p) in params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            symbol(&mut out, p);
        }
        out.push(')');
    }
    out.push_str(" := ");
    for (i, piece) in pieces.iter().enumerate() {
        if i > 0 {
            out.push_str("; ");
        }
        write(&mut out, &piece.value);
        if let Some(condition) = &piece.condition {
            out.push_str(", ");
            write_domain(&mut out, condition);
        }
    }
    out
}

/// Definisjonsmengden som tekst.
pub(crate) fn domain_text(domain: &Expr) -> String {
    let mut out = String::new();
    write_domain(&mut out, domain);
    out
}

/// Definisjonsmengden som en kjede `0 <= x < 5` når den har to grenser.
fn write_domain(out: &mut String, domain: &Expr) {
    if let Expr::Binary { op: BinaryOp::And, lhs, rhs } = domain
        && let (Expr::Relation { rhs: middle, .. }, Expr::Relation { op, lhs: again, rhs: end }) =
            (&**lhs, &**rhs)
        && middle == again
    {
        write(out, lhs);
        out.push_str(relation(*op));
        wrap(out, end, LEVEL_ADD);
    } else {
        write(out, domain);
    }
}

fn relation(op: RelOp) -> &'static str {
    match op {
        RelOp::Lt => " < ",
        RelOp::Le => " <= ",
        RelOp::Gt => " > ",
        RelOp::Ge => " >= ",
        RelOp::Ne => " != ",
    }
}

/// Leses navnet som ett symbol uten kontekst?
fn reads_as_symbol(name: &str) -> bool {
    let mut text = String::new();
    symbol(&mut text, name);
    matches!(
        lexer::lex(&text, &ParseContext::default()).as_deref(),
        Ok([first, end]) if end.tok == Tok::Eof && matches!(
            &first.tok,
            Tok::Name { name: n, kind: NameKind::Callable | NameKind::Value } if n == name
        )
    )
}

fn symbol(out: &mut String, name: &str) {
    let bare = name.trim_end_matches('\'');
    match bare.split_once('_') {
        Some((base, sub))
            if sub.starts_with(|c: char| c.is_ascii_digit())
                && !sub.chars().all(|c| c.is_ascii_digit()) =>
        {
            out.push_str(base);
            out.push_str("_{");
            out.push_str(sub);
            out.push('}');
            out.push_str(&name[bare.len()..]);
        }
        _ => out.push_str(name),
    }
}

/// Skriv `e`, med parentes hvis nivået er lavere enn `min`.
fn wrap(out: &mut String, e: &Expr, min: u8) {
    if level(e) < min {
        out.push('(');
        write(out, e);
        out.push(')');
    } else {
        write(out, e);
    }
}

fn list(out: &mut String, open: &str, items: &[Expr], close: &str) {
    out.push_str(open);
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write(out, item);
    }
    out.push_str(close);
}

fn write(out: &mut String, e: &Expr) {
    match e {
        Expr::Number(Number::Integer(s)) => out.push_str(s),
        Expr::Number(Number::Rational { num, den }) => {
            out.push_str(num);
            out.push('/');
            out.push_str(den);
        }
        Expr::Number(Number::Decimal { text, .. }) => out.push_str(text),
        Expr::Symbol(s) => symbol(out, s),
        Expr::Constant(c) => out.push_str(match c {
            Constant::Pi => "π",
            Constant::E => "e",
            Constant::I => "i",
            Constant::Infinity => "∞",
        }),
        Expr::Unary { op, expr } => match op {
            UnaryOp::Neg => {
                out.push('-');
                wrap(out, expr, LEVEL_NEG);
            }
            UnaryOp::Not => {
                out.push_str("not ");
                wrap(out, expr, LEVEL_NOT);
            }
            UnaryOp::Factorial | UnaryOp::Percent | UnaryOp::Degree => {
                wrap(out, expr, LEVEL_POSTFIX);
                out.push(match op {
                    UnaryOp::Factorial => '!',
                    UnaryOp::Percent => '%',
                    _ => '°',
                });
            }
        },
        Expr::Binary { op, lhs, rhs } => {
            let own = level(e);
            let (left, right) = match op {
                BinaryOp::Pow => (LEVEL_POSTFIX, LEVEL_NEG),
                _ => (own, own + 1),
            };
            // `sin^…` ville blitt lest som potens på funksjonsnavnet.
            if *op == BinaryOp::Pow
                && matches!(&**lhs, Expr::Symbol(s) if builtins::is_builtin_function(s))
            {
                out.push('(');
                write(out, lhs);
                out.push(')');
            } else {
                wrap(out, lhs, left);
            }
            out.push_str(match op {
                BinaryOp::Add => " + ",
                BinaryOp::Sub => " - ",
                BinaryOp::Mul => "*",
                BinaryOp::Cross => " × ",
                BinaryOp::Div => "/",
                BinaryOp::Pow => "^",
                BinaryOp::And => " and ",
                BinaryOp::Or => " or ",
            });
            wrap(out, rhs, right);
        }
        Expr::Call { name, args } => {
            symbol(out, name);
            match Expr::call_groups(name, args) {
                (main, Some(options)) => {
                    out.push('(');
                    for (i, item) in main.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        write(out, item);
                    }
                    out.push_str("; ");
                    for (i, item) in options.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        write(out, item);
                    }
                    out.push(')');
                }
                (_, None) => list(out, "(", args, ")"),
            }
        }
        Expr::List(items) => list(out, "{", items, "}"),
        Expr::Tuple(items) => list(out, "(", items, ")"),
        Expr::Equation { lhs, rhs } => {
            wrap(out, lhs, LEVEL_ADD);
            out.push_str(" = ");
            wrap(out, rhs, LEVEL_ADD);
        }
        Expr::Relation { op, lhs, rhs } => {
            wrap(out, lhs, LEVEL_ADD);
            out.push_str(relation(*op));
            wrap(out, rhs, LEVEL_ADD);
        }
        Expr::Assign { .. } => out.push_str(&to_text(e)),
        Expr::Matrix(rows) => {
            out.push('[');
            for (i, row) in rows.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                list(out, "[", row, "]");
            }
            out.push(']');
        }
        Expr::Interval { start, end, start_closed, end_closed } => {
            out.push(if *start_closed { '[' } else { '⟨' });
            let mut first = String::new();
            write(&mut first, start);
            // `[[` ville startet en matrise.
            if *start_closed && first.starts_with('[') {
                first = format!("({first})");
            }
            out.push_str(&first);
            out.push_str(", ");
            write(out, end);
            out.push(if *end_closed { ']' } else { '⟩' });
        }
        Expr::Text(s) => {
            out.push('"');
            for c in s.chars() {
                if c == '"' || c == '\\' {
                    out.push('\\');
                }
                out.push(c);
            }
            out.push('"');
        }
    }
}
