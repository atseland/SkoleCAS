//! Pratt-parser.
//!
//! [`definition`] avgjør hva som er en tilordning, [`pratt`] er presedenskjernen, [`operands`]
//! leser operandene og [`application`] kallene av innebygde funksjoner.

mod application;
mod definition;
mod operands;
mod pratt;

use crate::lexer::{self, ParseContext, Tok, Token};
use crate::{Constant, Expr, ParseError, Span, msg};

pub use definition::{TopEquality, as_check, top_level_equality};
pub(crate) use definition::{assigns_with_equals, equals_defines};

/// Hvor store tekster som tolkes.
struct Limits {
    /// Sjekkes før noe annet, så ingen del av tolkingen får urimelig mye å gjøre.
    bytes: usize,
    tokens: usize,
    /// Nøsting av parenteser, prefiksoperatorer og potenser: parserens egen rekursjon.
    nesting: usize,
    /// Høyden på syntakstreet. Alt som går gjennom treet, er rekursivt, og venstrekjeder som
    /// `1+1+…` og `x!!!…` gjør treet dypt uten å nøste noe. Lange lister gjør det bare bredt.
    height: usize,
    /// Skrevet av brukeren nå: tvetydige skrivemåter avvises i stedet for å tolkes.
    typed: bool,
}

/// Det brukeren skriver inn.
const TYPED: Limits =
    Limits { bytes: 200_000, tokens: 60_000, nesting: 100, height: 1000, typed: true };

/// Kanonisk tekst fra lagrede filer. Grensene ligger godt over [`TYPED`]: kanonisk tekst er
/// lengre enn det som ble skrevet (`2x` blir `2*x`), og store objekter lages også av programmet.
/// Venstrekjeder av potenser får en parentes per nivå (`((x^2)^2)^2`), så nøstingen må kunne
/// være like stor som høyden.
const STORED: Limits =
    Limits { bytes: 4_000_000, tokens: 1_200_000, nesting: 1600, height: 1500, typed: false };

/// Tolk en inntasting uten forhåndsdefinerte navn.
pub fn parse(src: &str) -> Result<Expr, ParseError> {
    parse_with(src, &ParseContext::default())
}

/// Tolk en inntasting der navnene i `ctx` er definert fra før.
pub fn parse_with(src: &str, ctx: &ParseContext) -> Result<Expr, ParseError> {
    parse_within(src, ctx, &TYPED).map_err(|e| crate::decimal_comma::explain(src, e))
}

/// Tolk kanonisk tekst fra en lagret fil, med romslige grenser: det som kunne lagres, skal kunne
/// åpnes igjen.
pub fn parse_stored(src: &str, ctx: &ParseContext) -> Result<Expr, ParseError> {
    parse_within(src, ctx, &STORED)
}

fn parse_within(
    src: &str,
    ctx: &ParseContext,
    limits: &'static Limits,
) -> Result<Expr, ParseError> {
    let too_long = || ParseError::new(msg!("parse.tooLong"), Span::new(0, src.len()));
    if src.len() > limits.bytes {
        return Err(too_long());
    }
    if src.trim().is_empty() {
        return Err(ParseError::new(msg!("parse.empty"), Span::new(0, src.len())));
    }
    let extended = definition::extended_context(src, ctx);
    let tokens = lexer::lex(src, extended.as_ref().unwrap_or(ctx))?;
    if tokens.len() > limits.tokens {
        return Err(too_long());
    }
    if limits.typed
        && let Some(span) = glued_not_equal(src, &tokens)
    {
        return Err(ParseError::new(msg!("parse.ambiguousNotEqual"), span));
    }
    definition::statement(tokens, limits)
}

/// `5!=120`: `!=` skrevet inntil det som står foran, kan like gjerne være fakultet og likhet.
fn glued_not_equal(src: &str, tokens: &[Token]) -> Option<Span> {
    let ends_value = |tok: &Tok| {
        matches!(
            tok,
            Tok::Num(_)
                | Tok::Name { .. }
                | Tok::Const(_)
                | Tok::RParen
                | Tok::RBrack
                | Tok::RBrace
                | Tok::RAngle
                | Tok::Pipe
                | Tok::Bang
                | Tok::Percent
                | Tok::Degree
                | Tok::Super { .. }
        )
    };
    let found = tokens.windows(2).find(|w| {
        w[1].tok == Tok::Ne
            && w[0].span.end == w[1].span.start
            && ends_value(&w[0].tok)
            && src.get(w[1].span.start..).is_some_and(|rest| rest.starts_with("!="))
    })?;
    Some(found[1].span)
}

impl From<Constant> for Expr {
    fn from(c: Constant) -> Self {
        Expr::Constant(c)
    }
}
