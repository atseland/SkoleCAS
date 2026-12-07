//! Er dette en tilordning? Alt som avgjør det, står her.

use std::collections::BTreeSet;

use super::Limits;
use super::pratt::Parser;
use crate::builtins::{self, COORDINATES};
use crate::lexer::{self, ParseContext, Tok, Token};
use crate::sequence::{self, int_literal};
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
    let right = &tokens[at + 1..];
    let walrus_left = || ParseError::new(msg!("parse.walrusLeft"), Span::new(0, walrus.start));
    // `a(n) := formel, a(1) = 2, …`; alle andre komma etter `:=` er feil som før.
    if let Some((name, Some(params))) = assign_head(&lhs)
        && params.len() == 1
    {
        let parts = split_top_level(right);
        if parts.len() > 1 {
            return sequence(name, params, parts, limits);
        }
    }
    let rhs = Parser::new(right.to_vec(), limits).complete()?;
    // `a(1) := 2` er startverdien til en følge.
    if let Expr::Call { name, args } = &lhs
        && let [index] = args.as_slice()
        && int_literal(index).is_some()
        && !builtins::is_builtin_function(name)
    {
        return Ok(Expr::equation(lhs, rhs));
    }
    match assign_head(&lhs) {
        Some((name, params)) => Ok(Expr::Assign { name, params, value: Box::new(rhs) }),
        None => Err(walrus_left()),
    }
}

/// Delene av `tokens` mellom kommaene på øverste nivå, hver med avsluttende `Eof` og stedet for
/// kommaet foran. Én del når det ikke er noen komma.
fn split_top_level(tokens: &[Token]) -> Vec<(Vec<Token>, Option<Span>)> {
    let end = tokens.last().map_or(Span::new(0, 0), |t| t.span);
    let mut parts = vec![(Vec::new(), None)];
    let mut depth = 0i32;
    for t in tokens.iter().filter(|t| t.tok != Tok::Eof) {
        match t.tok {
            Tok::LParen | Tok::LBrack | Tok::LBrace | Tok::LAngle => depth += 1,
            Tok::RParen | Tok::RBrack | Tok::RBrace | Tok::RAngle => depth -= 1,
            _ => {}
        }
        if depth == 0 && t.tok == Tok::Comma {
            parts.push((Vec::new(), Some(t.span)));
        } else if let Some((last, _)) = parts.last_mut() {
            last.push(t.clone());
        }
    }
    for (part, _) in &mut parts {
        part.push(Token { tok: Tok::Eof, span: end });
    }
    parts
}

/// `a(n) := formel, a(1) = 2, a(2) = 4, n >= 3`: formelen og så startverdiene og eventuelt
/// første indeks, som én liste (se [`crate::sequence`]).
fn sequence(
    name: String,
    params: Vec<String>,
    parts: Vec<(Vec<Token>, Option<Span>)>,
    limits: &'static Limits,
) -> Result<Expr, ParseError> {
    let mut items = Vec::with_capacity(parts.len());
    for (part, comma) in parts {
        let item = Parser::new(part, limits).complete()?;
        if let Some(comma) = comma
            && !sequence::is_tail_part(&item, &name, &params[0])
        {
            // Feilen starter ved kommaet, så et desimalkomma (`a(n) := 2,5`) blir forklart.
            return Err(ParseError::new(msg!("parse.sequencePart", name = name), comma));
        }
        items.push(item);
    }
    Ok(Expr::Assign { name, params: Some(params), value: Box::new(Expr::List(items)) })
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
    // `a(1) := 2`: et heltall i stedet for en parameter gjør `a` til en funksjon uten variabler.
    let start = skip(src, pos + 1);
    let digits =
        src[start..].len() - src[start..].trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits > 0 {
        let after = skip(src, start + digits);
        return (src[after..].starts_with(")") && src[skip(src, after + 1)..].starts_with(":="))
            .then_some(Head { name, params: Some(params) });
    }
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
        assert_eq!(code("f(x, 2) := 3"), "parse.walrusLeft");
        assert_eq!(code("f(1, 2) := 3"), "parse.walrusLeft");
        assert_eq!(code("k = x^2 = 4"), "parse.severalRelationsNamed");
        assert_eq!(code("x = x^2 = 4"), "parse.severalRelations");
    }

    #[test]
    fn a_sequence_is_written_in_three_ways() {
        let one = parse("a(n) := 2a(n-1) + 3a(n-2), a(1) = 2, a(2) = 4, n >= 3").unwrap();
        let parts = sequence::parts(&one).expect("en følge");
        assert_eq!((parts.name, parts.param, parts.starts.len()), ("a", "n", 3));
        assert_eq!(to_text(parts.formula), "2*a(n - 1) + 3*a(n - 2)");
        let (starts, from) = sequence::tail(&parts);
        assert_eq!(starts.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(from, [3]);
        // `n >= k` er valgfri.
        let two = parse("a(n) := 2a(n-1) + 3a(n-2), a(1) = 2, a(2) = 4").unwrap();
        assert_eq!(sequence::tail(&sequence::parts(&two).unwrap()).1, Vec::<i64>::new());
        // Teksten leses til det samme igjen.
        assert_eq!(parse(&to_text(&one)).unwrap(), one);
        // Én rad per verdi: startverdien er en likning med `a(1)` til venstre.
        let start = parse("a(1) := 2").unwrap();
        assert_eq!(sequence::start_value(&start).map(|(n, i, _)| (n, i)), Some(("a", 1)));
        assert!(sequence::parts(&start).is_none());
        let formula = parse("a(n) := 2a(n-1) + 3a(n-2)").unwrap();
        assert!(sequence::parts(&formula).is_none());
        assert!(matches!(formula, Expr::Assign { .. }));
    }

    #[test]
    fn what_follows_the_comma_must_be_starting_values() {
        let code = |src: &str| parse(src).unwrap_err().message.code.into_owned();
        assert_eq!(code("a(n) := a(n-1), 5"), "parse.sequencePart");
        assert_eq!(code("a(n) := a(n-1), b(1) = 2"), "parse.sequencePart");
        assert_eq!(code("a(n) := a(n-1), a(x) = 2"), "parse.sequencePart");
        assert!(parse("x := 1, 2").is_err());
        assert!(parse("f(x, y) := 1, 2").is_err());
        assert!(parse("a(n) := 2,5").unwrap_err().decimal_comma().is_some());
        // Komma inne i parenteser er argumenter som før.
        assert!(parse("f(x) := max(x, 2)").is_ok());
        assert!(parse("f(x) := {x, 2}").is_ok());
    }
}
