//! Er dette en tilordning? Alt som avgjør det, står her.

use std::collections::BTreeSet;

use super::Limits;
use super::pratt::Parser;
use crate::builtins::{self, COORDINATES};
use crate::lexer::{self, ParseContext, Tok, Token};
use crate::{Expr, ParseError, Span, msg};

/// Regelen for når `navn = verdi` og `navn(p, …) = verdi` på øverste nivå er en tilordning:
/// navnet er ikke en koordinat, og parametrene, om det er noen, er ulike variabler. Tolkingen,
/// gjenkjenningen av hodet og utskriften spør alle her.
pub(crate) fn equals_defines(name: &str, params: Option<&[String]>) -> bool {
    !COORDINATES.contains(&name) && params.is_none_or(|p| distinct_params(name, p))
}

/// Blir `lhs = …` på øverste nivå en tilordning?
pub(crate) fn assigns_with_equals(lhs: &Expr) -> bool {
    assign_head(lhs).is_some_and(|(name, params)| equals_defines(&name, params.as_deref()))
}

/// Parametrene i et funksjonshode: minst én, ingen like, og ingen med funksjonens navn.
fn distinct_params(name: &str, params: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    !params.is_empty() && params.iter().all(|p| p != name && seen.insert(p))
}

/// Tolk enhetene i en hel inntasting: `navn: verdi`, `hode := verdi`, eller et uttrykk der
/// likheten på øverste nivå kan være en tilordning.
pub(super) fn statement(tokens: Vec<Token>, limits: &'static Limits) -> Result<Expr, ParseError> {
    if let Some(named) = named(&tokens, limits) {
        return named;
    }
    match top_level_position(&tokens, &Tok::Walrus) {
        Some(at) => walrus(&tokens, at, limits),
        None => expression(tokens, limits),
    }
}

/// `hode := verdi`, med `:=` på plass `at`.
fn walrus(tokens: &[Token], at: usize, limits: &'static Limits) -> Result<Expr, ParseError> {
    let walrus = tokens[at].span;
    let mut left = tokens[..at].to_vec();
    left.push(Token { tok: Tok::Eof, span: walrus });
    let lhs = Parser::new(left, limits).complete()?;
    let rhs = Parser::new(tokens[at + 1..].to_vec(), limits).complete()?;
    match assign_head(&lhs) {
        Some((name, params)) => Ok(Expr::Assign { name, params, value: Box::new(rhs) }),
        None => Err(ParseError::new(msg!("parse.walrusLeft"), Span::new(0, walrus.start))),
    }
}

/// Et uttrykk uten `:=` og kolon.
fn expression(tokens: Vec<Token>, limits: &'static Limits) -> Result<Expr, ParseError> {
    let double = top_level_position(&tokens, &Tok::EqEq).is_some();
    let named = meant_as_name(&tokens);
    let expr = Parser::new(tokens, limits).complete().map_err(|e| with_colon_hint(e, named))?;
    Ok(match expr {
        Expr::Equation { lhs, rhs } if !double && assigns_with_equals(&lhs) => {
            let (name, params) = assign_head(&lhs).expect("sjekket over");
            Expr::Assign { name, params, value: rhs }
        }
        other => other,
    })
}

/// `navn: verdi` gir en likning, ulikhet eller et annet uttrykk et navn. `None` når teksten ikke
/// har et kolon på øverste nivå etter første enhet.
fn named(tokens: &[Token], limits: &'static Limits) -> Option<Result<Expr, ParseError>> {
    if tokens.get(1).map(|t| &t.tok) != Some(&Tok::Colon) {
        return None;
    }
    let name = match &tokens[0].tok {
        Tok::Name { name, .. } if !builtins::is_builtin_function(name) => name.clone(),
        _ => {
            return Some(Err(ParseError::new(msg!("parse.misplacedColon"), tokens[1].span)));
        }
    };
    let rest = tokens[2..].to_vec();
    Some(Parser::new(rest, limits).complete().map(|value| Expr::Assign {
        name,
        params: None,
        value: Box::new(value),
    }))
}

/// Navnet i `k = …`, når det ikke er en koordinat.
fn meant_as_name(tokens: &[Token]) -> Option<String> {
    let Tok::Name { name, .. } = &tokens.first()?.tok else { return None };
    (tokens.get(1)?.tok == Tok::Eq && equals_defines(name, None)).then(|| name.clone())
}

/// `k = x^2 = 4` er den vanlige måten å prøve å gi en likning et navn på; feilen sier hvordan det
/// gjøres.
fn with_colon_hint(error: ParseError, name: Option<String>) -> ParseError {
    match name {
        Some(name) if error.message.is("parse.severalRelations") => {
            ParseError::new(msg!("parse.severalRelationsNamed", name = name), error.span)
        }
        _ => error,
    }
}

/// Navn og eventuelle parametre hvis `lhs` kan stå til venstre for `:=`.
fn assign_head(lhs: &Expr) -> Option<(String, Option<Vec<String>>)> {
    match lhs {
        Expr::Symbol(name) if !builtins::is_builtin_function(name) => Some((name.clone(), None)),
        Expr::Call { name, args } if !builtins::is_builtin_function(name) => {
            let params = args
                .iter()
                .map(|a| match a {
                    Expr::Symbol(s) => Some(s.clone()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            Some((name.clone(), Some(params)))
        }
        _ => None,
    }
}

/// Konteksten utvidet med navnene hodet i inntastingen definerer. `None` når hodet ikke tilfører
/// noe; konteksten kopieres bare ellers, for den kan ha tusenvis av navn.
pub(super) fn extended_context(src: &str, ctx: &ParseContext) -> Option<ParseContext> {
    let head = definition_head(src)
        .filter(|head| head.params.is_some() || !ctx.is_variable(&head.name))?;
    let mut ctx = ctx.clone();
    match &head.params {
        Some(params) => {
            for p in params {
                ctx.define_variable(p.clone());
            }
            ctx.define_function(head.name);
        }
        None => ctx.define_variable(head.name),
    }
    Some(ctx)
}

struct Head {
    name: String,
    params: Option<Vec<String>>,
}

/// Gjenkjenn `navn(p, q) =`, `navn(p) :=`, `navn :=` og `navn:` i starten av teksten, slik at
/// navnene kan leses som hele ord.
fn definition_head(src: &str) -> Option<Head> {
    fn skip(src: &str, pos: usize) -> usize {
        src.len() - src[pos..].trim_start().len()
    }
    fn word(src: &str, pos: usize) -> Option<(String, usize)> {
        let c = src[pos..].chars().next()?;
        if !c.is_alphabetic() || c == 'π' {
            return None;
        }
        let w = lexer::scan_word(src, pos).ok()?;
        Some((w.full(), w.end))
    }

    let (name, mut pos) = word(src, skip(src, 0))?;
    if builtins::is_reserved(&name) {
        return None;
    }
    pos = skip(src, pos);
    if src[pos..].starts_with(':') {
        return Some(Head { name, params: None });
    }
    if !src[pos..].starts_with('(') {
        return None;
    }
    let mut params = Vec::new();
    loop {
        let (p, end) = word(src, skip(src, pos + 1))?;
        if builtins::canonical(&p).is_some() || builtins::keyword(&p).is_some() {
            return None;
        }
        // `pi` og greske navn beholder sin vanlige betydning.
        if p == "pi" || builtins::greek_by_name(&p).is_some() {
            return None;
        }
        params.push(p);
        pos = skip(src, end);
        match src[pos..].chars().next()? {
            ',' => continue,
            ')' => break,
            _ => return None,
        }
    }
    pos = skip(src, pos + 1);
    let rest = &src[pos..];
    let walrus = rest.starts_with(":=");
    let equals = rest.starts_with('=') && !rest.starts_with("==");
    (walrus || (equals && equals_defines(&name, Some(&params))))
        .then_some(Head { name, params: Some(params) })
}

fn top_level_position(tokens: &[Token], wanted: &Tok) -> Option<usize> {
    let mut depth = 0i32;
    for (i, t) in tokens.iter().enumerate() {
        match t.tok {
            Tok::LParen | Tok::LBrack | Tok::LBrace | Tok::LAngle => depth += 1,
            Tok::RParen | Tok::RBrack | Tok::RBrace | Tok::RAngle => depth -= 1,
            _ => {}
        }
        if depth == 0 && t.tok == *wanted {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, to_text};

    fn assigned(src: &str) -> Option<(String, Option<Vec<String>>)> {
        match parse(src).unwrap_or_else(|e| panic!("{src}: {e}")) {
            Expr::Assign { name, params, .. } => Some((name, params)),
            _ => None,
        }
    }

    #[test]
    fn the_rule_for_equals() {
        let p = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(equals_defines("a", None));
        assert!(equals_defines("f", Some(&p(&["x", "y"]))));
        for coordinate in COORDINATES {
            assert!(!equals_defines(coordinate, None));
            assert!(!equals_defines(coordinate, Some(&p(&["t"]))));
        }
        assert!(!equals_defines("f", Some(&p(&[]))));
        assert!(!equals_defines("f", Some(&p(&["x", "x"]))));
        assert!(!equals_defines("f", Some(&p(&["f"]))));
    }

    /// Tolkingen, gjenkjenningen av hodet og utskriften svarer likt.
    #[test]
    fn every_reader_of_the_rule_agrees() {
        let cases = [
            ("a = 3", true, "a = 3"),
            ("x = 3", false, "x = 3"),
            ("f(x) = x^2", true, "f(x) = x^2"),
            ("areal(r) = r^2", true, "areal(r) = r^2"),
            ("areal(r, r) = 1", false, "a*r*e*a*l(r, r) = 1"),
            ("f(2) = 4", false, "f(2) = 4"),
            ("y(t) = 2", false, "y*t = 2"),
            ("a == 3", false, "a == 3"),
            ("x := 3", true, "x := 3"),
            ("f(x, x) := 1", true, "f(x, x) := 1"),
            ("k: y = 2x", true, "k: y = 2*x"),
        ];
        for (src, assigns, canonical) in cases {
            assert_eq!(assigned(src).is_some(), assigns, "{src}");
            let e = parse(src).unwrap();
            assert_eq!(to_text(&e), canonical, "{src}");
            assert_eq!(parse(&to_text(&e)).unwrap(), e, "{src}");
        }
    }

    #[test]
    fn a_head_extends_the_context_only_when_it_adds_something() {
        let mut ctx = ParseContext::new();
        assert!(extended_context("a + 1", &ctx).is_none());
        assert!(extended_context("sin(x) = 1", &ctx).is_none());
        assert!(extended_context("f(pi) = 1", &ctx).is_none());
        assert!(extended_context("f(alpha) := 1", &ctx).is_none());
        assert!(extended_context("f(x) == 1", &ctx).is_none());
        let longer = extended_context("fart(tid) = 2", &ctx).unwrap();
        assert!(longer.is_function("fart") && longer.is_variable("tid"));
        assert!(extended_context("navn: 1", &ctx).unwrap().is_variable("navn"));
        ctx.define_variable("navn");
        assert!(extended_context("navn := 1", &ctx).is_none());
    }

    #[test]
    fn errors_around_names() {
        let code = |src: &str| parse(src).unwrap_err().message.code.into_owned();
        assert_eq!(code("2: 3"), "parse.misplacedColon");
        assert_eq!(code("sin: 3"), "parse.misplacedColon");
        assert_eq!(code("2 := 3"), "parse.walrusLeft");
        assert_eq!(code("f(2) := 3"), "parse.walrusLeft");
        assert_eq!(code("k = x^2 = 4"), "parse.severalRelationsNamed");
        assert_eq!(code("x = x^2 = 4"), "parse.severalRelations");
    }
}
