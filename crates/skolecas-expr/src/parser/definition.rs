//! Er dette en tilordning? Alt som avgjør det, står her.

use std::collections::BTreeSet;

use super::Limits;
use super::pratt::Parser;
use crate::builtins::{self, COORDINATES};
use crate::domain;
use crate::lexer::{self, ParseContext, Tok, Token};
use crate::sequence::{self, int_literal};
use crate::{Expr, ParseError, Piece, Span, msg};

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
        None => match equals_with_domain(&tokens, limits) {
            Some(defined) => defined,
            None => expression(tokens, limits),
        },
    }
}

/// `hode := verdi`, med `:=` på plass `at`.
fn walrus(tokens: &[Token], at: usize, limits: &'static Limits) -> Result<Expr, ParseError> {
    let walrus = tokens[at].span;
    let mut left = tokens[..at].to_vec();
    left.push(Token { tok: Tok::Eof, span: walrus });
    let lhs = Parser::new(left, limits).complete()?;
    let right = &tokens[at + 1..];
    // `f(x) := a, x < 0; b, x >= 0`: delt forskrift.
    if let Some((name, Some(params))) = assign_head(&lhs)
        && params.len() == 1
        && split_top_level(right, &Tok::Semi).len() > 1
    {
        return pieces(name, params, right, limits);
    }
    let walrus_left = || ParseError::new(msg!("parse.walrusLeft"), Span::new(0, walrus.start));
    // `a(n) := formel, a(1) = 2, …` og `f(x) := formel, 0 <= x < 5`; alle andre komma etter `:=`
    // er feil som før.
    if let Some((name, Some(params))) = assign_head(&lhs)
        && params.len() == 1
    {
        let parts = split_top_level(right, &Tok::Comma);
        if parts.len() > 1 {
            return sequence_or_domain(name, params, parts, limits);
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
        Some((name, params)) => {
            defined(name, params, rhs, Span::new(tokens[0].span.start, end_of(tokens)))
        }
        None => Err(walrus_left()),
    }
}

fn end_of(tokens: &[Token]) -> usize {
    tokens.iter().rev().find(|t| t.tok != Tok::Eof).map_or(0, |t| t.span.end)
}

/// `navn := verdi`. Er verdien `Følge(…)` for en funksjon av én variabel, er det en følge.
fn defined(
    name: String,
    params: Option<Vec<String>>,
    rhs: Expr,
    span: Span,
) -> Result<Expr, ParseError> {
    if let (Some(params), Expr::Call { name: call, args }) = (&params, &rhs)
        && let [param] = params.as_slice()
        && sequence::is_command(call)
    {
        return sequence::definition(&name, param, args).map_err(|m| ParseError::new(m, span));
    }
    Ok(Expr::assign(name, params, rhs))
}

/// Delene etter kommaet i `f(x) := formel, 0 <= x < 5`: en funksjon med definisjonsmengde. Andre
/// deler (startverdier) hører til `Følge`.
fn sequence_or_domain(
    name: String,
    params: Vec<String>,
    parts: Vec<(Vec<Token>, Option<Span>)>,
    limits: &'static Limits,
) -> Result<Expr, ParseError> {
    if parts.len() == 2
        && let Ok(formula) = Parser::new(parts[0].0.clone(), limits).complete()
        && let Some(domain) = domain_part(&parts[1].0, &name, &params[0], limits)
    {
        let domain = domain?;
        return Ok(Expr::Assign {
            name,
            params: Some(params),
            pieces: vec![Piece::new(formula, Some(domain))],
        });
    }
    let at = parts[1].1.unwrap_or(parts[1].0[0].span);
    Err(ParseError::new(msg!("parse.sequenceUseCommand", name = name), at))
}

/// `f(x) = formel, 0 <= x < 5`, uten kolon. `None` når teksten ikke har den formen, så de
/// vanlige feilmeldingene gjelder.
fn equals_with_domain(
    tokens: &[Token],
    limits: &'static Limits,
) -> Option<Result<Expr, ParseError>> {
    if top_level_position(tokens, &Tok::EqEq).is_some() {
        return None;
    }
    if split_top_level(tokens, &Tok::Semi).len() > 1 {
        return equals_pieces(tokens, limits);
    }
    let parts = split_top_level(tokens, &Tok::Comma);
    let [(first, _), (second, _)] = parts.as_slice() else { return None };
    let Ok(Expr::Equation { lhs, rhs }) = Parser::new(first.clone(), limits).complete() else {
        return None;
    };
    let (name, Some(params)) = assign_head(&lhs)? else { return None };
    if params.len() != 1 || !equals_defines(&name, Some(&params)) {
        return None;
    }
    if crate::sequence::calls(&rhs, &name) {
        return None;
    }
    let domain = domain_part(second, &name, &params[0], limits)?;
    Some(domain.map(|domain| Expr::Assign {
        name,
        params: Some(params),
        pieces: vec![Piece::new(*rhs, Some(domain))],
    }))
}

fn domain_problem(
    tokens: &[Token],
    name: &str,
    param: &str,
    problem: domain::Problem,
) -> ParseError {
    let first = tokens.first().map_or(0, |t| t.span.start);
    let last = tokens.iter().rev().find(|t| t.tok != Tok::Eof).map_or(first, |t| t.span.end);
    let span = Span::new(first, last);
    match problem {
        domain::Problem::Variable(_) => {
            ParseError::new(msg!("parse.domainVariable", name = name, param = param), span)
        }
        domain::Problem::Shape => {
            ParseError::new(msg!("parse.domainShape", name = name, param = param), span)
        }
    }
}

/// Delen etter kommaet som definisjonsmengden til `name(param)`, lest til den lagrede formen
/// (se [`crate::domain`]). `None` når delen ikke ser ut som en definisjonsmengde.
fn domain_part(
    tokens: &[Token],
    name: &str,
    param: &str,
    limits: &'static Limits,
) -> Option<Result<Expr, ParseError>> {
    let problem = |p| domain_problem(tokens, name, param, p);
    let eof = |part: &[Token]| {
        let mut part = part.to_vec();
        part.push(Token { tok: Tok::Eof, span: tokens.last().map_or(Span::new(0, 0), |t| t.span) });
        part
    };
    // `x ∈ [0, 5⟩`.
    if let Some(at) = top_level_position(tokens, &Tok::Elem) {
        let symbol = Parser::new(eof(&tokens[..at]), limits).complete();
        let interval = Parser::new(eof(&tokens[at + 1..tokens.len() - 1]), limits).complete();
        return Some(match (symbol, interval) {
            (Ok(Expr::Symbol(s)), Ok(interval)) if s == param => {
                domain::from_interval(&interval, param).map_err(problem)
            }
            (Ok(Expr::Symbol(s)), Ok(_)) => Err(problem(domain::Problem::Variable(s))),
            (Err(e), _) | (_, Err(e)) => Err(e),
            _ => Err(problem(domain::Problem::Shape)),
        });
    }
    let expr = Parser::new(tokens.to_vec(), limits).complete().ok()?;
    match &expr {
        // `D_f = [0, 5⟩`.
        Expr::Equation { lhs, rhs } => {
            let Expr::Symbol(label) = &**lhs else { return None };
            let wanted = format!("D_{name}");
            if !label.starts_with("D_") {
                return None;
            }
            if *label != wanted {
                return Some(Err(ParseError::new(
                    msg!("parse.domainName", name = name),
                    Span::new(tokens[0].span.start, tokens[0].span.end),
                )));
            }
            Some(domain::from_interval(rhs, param).map_err(problem))
        }
        e if domain::is_relations(e) => Some(domain::normalize(e, param).map_err(problem)),
        _ => None,
    }
}

/// Delene av `tokens` mellom skilletegnene `separator` på øverste nivå, hver med avsluttende
/// `Eof` og stedet for skilletegnet foran. Én del når det ikke er noe skilletegn.
fn split_top_level(tokens: &[Token], separator: &Tok) -> Vec<(Vec<Token>, Option<Span>)> {
    let end = tokens.last().map_or(Span::new(0, 0), |t| t.span);
    let mut parts = vec![(Vec::new(), None)];
    let mut depth = 0i32;
    for t in tokens.iter().filter(|t| t.tok != Tok::Eof) {
        match t.tok {
            Tok::LParen | Tok::LBrack | Tok::LBrace | Tok::LAngle => depth += 1,
            Tok::RParen | Tok::RBrack | Tok::RBrace | Tok::RAngle => depth -= 1,
            _ => {}
        }
        if depth == 0 && t.tok == *separator {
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

/// `f(x) = a, x < 0; b, x >= 0`, uten kolon. `None` når teksten ikke har den formen.
fn equals_pieces(tokens: &[Token], limits: &'static Limits) -> Option<Result<Expr, ParseError>> {
    if top_level_position(tokens, &Tok::EqEq).is_some() {
        return None;
    }
    let first = split_top_level(tokens, &Tok::Semi).swap_remove(0).0;
    // Hodet og første bit: `f(x) = a, x < 0`.
    let at = top_level_position(&first, &Tok::Eq)?;
    let mut head = first[..at].to_vec();
    head.push(Token { tok: Tok::Eof, span: first[at].span });
    let lhs = Parser::new(head, limits).complete().ok()?;
    let (name, Some(params)) = assign_head(&lhs)? else { return None };
    if params.len() != 1 || !equals_defines(&name, Some(&params)) {
        return None;
    }
    let rest: Vec<Token> = tokens[at + 1..].to_vec();
    Some(pieces(name, params, &rest, limits))
}

/// Bitene av en delt forskrift: `a, x < 0; b, x >= 0`. Hver bit er en formel og en betingelse.
/// Bitene skal ikke overlappe der grensene er tall; hull er lov. Skrives en grense med en ukjent
/// (`x < k`), kan det ikke kontrolleres, og bitene står i den rekkefølgen eleven skrev dem.
fn pieces(
    name: String,
    params: Vec<String>,
    tokens: &[Token],
    limits: &'static Limits,
) -> Result<Expr, ParseError> {
    let param = &params[0];
    let end = tokens.last().map_or(Span::new(0, 0), |t| t.span);
    let mut out = Vec::new();
    let mut spans = Vec::new();
    for (tokens, _) in split_top_level(tokens, &Tok::Semi) {
        let first = tokens.first().map_or(0, |t| t.span.start);
        let parts = split_top_level(&tokens, &Tok::Comma);
        let shape =
            || ParseError::new(msg!("parse.pieceShape", name = &name), Span::new(first, end.end));
        let piece = match parts.as_slice() {
            [(value, _)] => Piece::new(Parser::new(value.clone(), limits).complete()?, None),
            [(value, _), (condition, _)] => {
                let value = Parser::new(value.clone(), limits).complete()?;
                let condition =
                    domain_part(condition, &name, param, limits).ok_or_else(shape)??;
                Piece::new(value, Some(condition))
            }
            _ => return Err(shape()),
        };
        spans.push(Span::new(first, tokens.last().map_or(first, |t| t.span.end)));
        out.push(piece);
    }
    if out.len() > 1
        && let Some(at) = out.iter().position(|p| p.condition.is_none())
    {
        return Err(ParseError::new(msg!("parse.pieceCondition", name = &name), spans[at]));
    }
    check_overlap(&name, param, &out, &spans)?;
    Ok(Expr::Assign { name, params: Some(params), pieces: out })
}

/// Gir to biter verdier av parameteren der begge gjelder? Bare grenser som er tall kontrolleres.
#[expect(clippy::expect_used, reason = "bounds er Some bare når stykket har betingelse")]
fn check_overlap(
    name: &str,
    param: &str,
    pieces: &[Piece],
    spans: &[Span],
) -> Result<(), ParseError> {
    let bounds: Vec<Option<domain::Bounds>> = pieces
        .iter()
        .map(|p| p.condition.as_ref().and_then(|c| domain::bounds(c, param).ok()))
        .collect();
    for (j, later) in bounds.iter().enumerate() {
        for (i, earlier) in bounds[..j].iter().enumerate() {
            let (Some(a), Some(b)) = (earlier, later) else { continue };
            if a.overlaps(b, &crate::EmptyEnv) == Some(true) {
                let shown =
                    |k: usize| domain::text(pieces[k].condition.as_ref().expect("betingelse"));
                return Err(ParseError::new(
                    msg!(
                        "parse.pieceOverlap",
                        name = name,
                        param = param,
                        first = shown(i),
                        second = shown(j)
                    ),
                    spans[j],
                ));
            }
        }
    }
    Ok(())
}

/// Et uttrykk uten `:=` og kolon.
#[expect(clippy::expect_used, reason = "assigns_with_equals sjekker at assign_head gir Some")]
fn expression(tokens: Vec<Token>, limits: &'static Limits) -> Result<Expr, ParseError> {
    let double = top_level_position(&tokens, &Tok::EqEq).is_some();
    let named = meant_as_name(&tokens);
    let expr = Parser::new(tokens, limits).complete().map_err(|e| with_colon_hint(e, named))?;
    Ok(match expr {
        Expr::Equation { lhs, rhs } if !double && assigns_with_equals(&lhs) => {
            let (name, params) = assign_head(&lhs).expect("sjekket over");
            defined(name, params, *rhs, Span::new(0, 0))?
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
    Some(Parser::new(rest, limits).complete().map(|value| Expr::assign(name, None, value)))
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

/// Likhetstegnet en inntasting har på øverste nivå (utenfor parenteser og klammer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopEquality {
    /// `=`: definisjon eller likning.
    Single(Span),
    /// `==`: sjekken som svarer sann eller usann.
    Double(Span),
}

/// Likhetstegnet på øverste nivå i `src`, eller `None` når teksten ikke har noe eller ikke lar seg
/// lese. `=` og `==` inne i en kommando (`Løs(x = 2)`, `Hvis(a == 5, 1, 2)`) telles ikke. En `$n`
/// leses som et navn, så teksten til en rad med referanser leses uten å bytte den ut.
pub fn top_level_equality(src: &str) -> Option<TopEquality> {
    let plain = src.replace('$', "Z");
    let tokens = lexer::lex(&plain, &ParseContext::default()).ok()?;
    if let Some(at) = top_level_position(&tokens, &Tok::EqEq) {
        return Some(TopEquality::Double(tokens[at].span));
    }
    top_level_position(&tokens, &Tok::Eq).map(|at| TopEquality::Single(tokens[at].span))
}

/// Teksten med `=` på øverste nivå byttet til `==`, så resten av det eleven skrev står som det var.
/// `None` når teksten ikke har en enkel `=` der.
pub fn as_check(src: &str) -> Option<String> {
    let Some(TopEquality::Single(at)) = top_level_equality(src) else { return None };
    Some(format!("{}=={}", &src[..at.start], &src[at.end..]))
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
    fn the_top_level_sign_is_found_outside_commands_and_brackets() {
        let sign = |s: &str| top_level_equality(s);
        assert_eq!(sign("a = 3"), Some(TopEquality::Single(Span::new(2, 3))));
        assert_eq!(sign("a == 3"), Some(TopEquality::Double(Span::new(2, 4))));
        for inside in
            ["Løs(x = 2)", "Hvis(a == 5, 1, 2)", "{x + y = 3, x - y = 1}", "a + 1", "a := 3"]
        {
            assert_eq!(sign(inside), None, "{inside}");
        }
        // `$n` leses som et navn, så teksten kan gjøres om uten å bytte den ut.
        assert_eq!(sign("$2 = 6"), Some(TopEquality::Single(Span::new(3, 4))));
    }

    #[test]
    fn a_single_equals_can_be_rewritten_to_a_check_and_nothing_else_changes() {
        assert_eq!(as_check("a = 3").as_deref(), Some("a == 3"));
        assert_eq!(as_check("  2a=10 ").as_deref(), Some("  2a==10 "));
        assert_eq!(as_check("$2 = 6").as_deref(), Some("$2 == 6"));
        assert_eq!(as_check("1/3 + 1/4 = 7/12").as_deref(), Some("1/3 + 1/4 == 7/12"));
        for none in ["a == 3", "Løs(x = 2)", "a := 3", "x^2"] {
            assert_eq!(as_check(none), None, "{none}");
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
    fn a_sequence_is_written_with_the_sequence_command() {
        let one = parse("a(n) := Følge(2a(n-1) + 3a(n-2), a(1) = 2, a(2) = 4; n >= 3)").unwrap();
        let parts = sequence::parts(&one).expect("en følge");
        assert_eq!((parts.name, parts.param, parts.starts.len()), ("a", "n", 3));
        assert_eq!(to_text(parts.formula), "2*a(n - 1) + 3*a(n - 2)");
        let (starts, from) = sequence::tail(&parts);
        assert_eq!(starts.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(from, [3]);
        // `n >= k` er valgfri.
        let two = parse("a(n) := Følge(2a(n-1) + 3a(n-2), a(1) = 2, a(2) = 4)").unwrap();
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

    fn domain_of(src: &str) -> Option<Expr> {
        match parse(src).unwrap_or_else(|e| panic!("{src}: {e}")) {
            Expr::Assign { mut pieces, .. } if pieces.len() == 1 => pieces.remove(0).condition,
            other => panic!("{src}: {other:?}"),
        }
    }

    #[test]
    fn a_function_has_a_domain_in_every_notation() {
        let want = domain_of("f(x) := x^2, 0 <= x < 5").unwrap();
        for src in [
            "f(x) = x^2, 0 <= x < 5",
            "f(x):=x^2,0<=x<5",
            "f(x) := x^2, x >= 0 and x < 5",
            "f(x) := x^2, 0 ≤ x < 5",
            "f(x) := x^2, x ∈ [0, 5⟩",
            "f(x) = x^2, x ∈ [0, 5⟩",
            "f(x) := x^2, D_f = [0, 5⟩",
            "f(x) = x^2, D_f = [0, 5⟩",
        ] {
            assert_eq!(domain_of(src).as_ref(), Some(&want), "{src}");
        }
        assert_eq!(to_text(&parse("f(x) := x^2, 0 <= x < 5").unwrap()), "f(x) = x^2, 0 <= x < 5");
        // Bare `x > 3` er en ensidig grense, og eksakte grenser er uttrykk.
        for src in ["f(x) := x^2, x > 3", "f(x) := x^2, 3 < x", "f(x) := x^2, x ∈ ⟨3, ∞⟩"] {
            assert_eq!(domain_of(src), domain_of("f(x) := x^2, x > 3"), "{src}");
        }
        assert!(domain_of("f(x) := x^2, 0 < x < e").is_some());
        assert!(domain_of("f(x) := x^2, x <= sqrt(2)").is_some());
        assert!(domain_of("f(x) := x^2").is_none());
        // Teksten leses til det samme igjen.
        for src in ["f(x) := x^2, 0 < x < pi/2", "f(x) = x^2, x >= 3"] {
            let e = parse(src).unwrap();
            assert_eq!(parse(&to_text(&e)).unwrap(), e, "{src}");
        }
    }

    #[test]
    fn a_sequence_needs_the_command_and_its_start_values() {
        for src in [
            "a(n) := Følge(2a(n-1), a(1) = 3)",
            "a(n) := Følge(2a(n-1), a(1) = 3; n >= 2)",
            "a(n) := Følge(3n + 1, a(1) = 4; n >= 1)",
        ] {
            let e = parse(src).unwrap();
            assert!(sequence::parts(&e).is_some(), "{src}");
            assert_eq!(parse(&to_text(&e)).unwrap(), e, "{src}");
        }
        // Eksplisitt formel er en funksjon med definisjonsmengde, med n >= 1 som standard.
        let e = parse("a(n) := Følge(3n + 1; n >= 2)").unwrap();
        assert!(sequence::parts(&e).is_none());
        assert_eq!(e, parse("a(n) := 3n + 1, n >= 2").unwrap());
        assert_eq!(
            parse("a(n) := Følge(3n + 1)").unwrap(),
            parse("a(n) := 3n + 1, n >= 1").unwrap()
        );
        // Følgen gjettes aldri fra formen: komma med startverdier uten `Følge` er en feil.
        let code = |src: &str| parse(src).unwrap_err().message.code.into_owned();
        assert_eq!(code("a(n) := 2a(n-1), a(1) = 3"), "parse.sequenceUseCommand");
        assert_eq!(code("a(n) := Følge(2a(n-1); n >= 2)"), "parse.sequenceStart");
    }

    #[test]
    fn a_domain_must_be_about_the_parameter_of_the_function() {
        let code = |src: &str| parse(src).unwrap_err().message.code.into_owned();
        assert_eq!(code("f(x) := x^2, y > 0"), "parse.domainVariable");
        assert_eq!(code("f(x) := x^2, x != 3"), "parse.domainShape");
        assert_eq!(code("f(x) := x^2, x > 1 and x > 2"), "parse.domainShape");
        assert_eq!(code("f(x) := x^2, D_g = [0, 5⟩"), "parse.domainName");
        assert!(parse("f(x) = 2,5").unwrap_err().decimal_comma().is_some());
        assert!(parse("f(x) := {1, 2}, x > 0").is_ok());
    }

    #[test]
    fn what_follows_the_comma_must_be_starting_values() {
        let code = |src: &str| parse(src).unwrap_err().message.code.into_owned();
        assert_eq!(code("a(n) := Følge(a(n-1), 5; n >= 2)"), "parse.sequencePart");
        assert_eq!(code("a(n) := Følge(a(n-1), b(1) = 2; n >= 2)"), "parse.sequencePart");
        assert_eq!(code("a(n) := Følge(a(n-1), a(x) = 2; n >= 2)"), "parse.sequencePart");
        assert_eq!(code("a(n) := Følge(a(n-1), a(1) = 2; n)"), "parse.sequenceRange");
        assert!(parse("x := 1, 2").is_err());
        assert!(parse("f(x, y) := 1, 2").is_err());
        assert!(parse("a(n) := 2,5").unwrap_err().decimal_comma().is_some());
        // Komma inne i parenteser er argumenter som før.
        assert!(parse("f(x) := max(x, 2)").is_ok());
        assert!(parse("f(x) := {x, 2}").is_ok());
    }
}
