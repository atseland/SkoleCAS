//! Pratt-parser.

use std::collections::BTreeSet;

use crate::builtins::{self, COORDINATES};
use crate::lexer::{self, NameKind, ParseContext, Tok, Token};
use crate::{BinaryOp, Constant, Expr, Number, ParseError, RelOp, Span, UnaryOp};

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

const TOO_LONG: &str = "Uttrykket er for langt.";
const TOO_DEEP: &str = "Uttrykket har for mange nivåer.";

const BP_OR: u8 = 1;
const BP_AND: u8 = 2;
const BP_REL: u8 = 4;
const BP_ADD: u8 = 5;
const BP_MUL: u8 = 6;
const BP_UNARY: u8 = 7;
const BP_POW: u8 = 9;
const BP_POSTFIX: u8 = 10;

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
    if src.len() > limits.bytes {
        return Err(ParseError::new(TOO_LONG, Span::new(0, src.len())));
    }
    if src.trim().is_empty() {
        return Err(ParseError::new("Skriv inn et uttrykk.", Span::new(0, src.len())));
    }
    // Konteksten kopieres bare når hodet i inntastingen tilfører noe; den kan ha tusenvis av navn.
    let extended = definition_head(src)
        .filter(|head| head.params.is_some() || !ctx.is_variable(&head.name))
        .map(|head| {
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
            ctx
        });
    let tokens = lexer::lex(src, extended.as_ref().unwrap_or(ctx))?;
    if tokens.len() > limits.tokens {
        return Err(ParseError::new(TOO_LONG, Span::new(0, src.len())));
    }
    if limits.typed
        && let Some(span) = glued_not_equal(src, &tokens)
    {
        return Err(ParseError::new(AMBIGUOUS_NOT_EQUAL, span));
    }
    if let Some(named) = named(&tokens, limits) {
        return named;
    }

    if let Some(at) = top_level_position(&tokens, &Tok::Walrus) {
        let walrus = tokens[at].span;
        let mut left = tokens[..at].to_vec();
        left.push(Token { tok: Tok::Eof, span: walrus });
        let lhs = Parser::new(left, limits).complete()?;
        let rhs = Parser::new(tokens[at + 1..].to_vec(), limits).complete()?;
        return match assign_head(&lhs) {
            Some((name, params)) => Ok(Expr::Assign { name, params, value: Box::new(rhs) }),
            None => Err(ParseError::new(
                "Til venstre for «:=» må det stå et navn, for eksempel «a» eller «f(x)».",
                Span::new(0, walrus.start),
            )),
        };
    }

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

const AMBIGUOUS_NOT_EQUAL: &str = "«!=» rett etter et tall eller navn kan leses på to måter. Skriv «n! = …» for fakultet, eller «n ≠ …» for ulik.";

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

const SEVERAL_RELATIONS: &str = "Kan ikke sette flere likhetstegn eller blande det med ulikheter.";

const MISPLACED_COLON: &str = "«:» brukes bare etter et navn først i uttrykket, for eksempel «k: y = 2x». Bruk «/» for deling.";

/// `navn: verdi` gir en likning, ulikhet eller et annet uttrykk et navn. `None` når teksten ikke
/// har et kolon på øverste nivå etter første enhet.
fn named(tokens: &[Token], limits: &'static Limits) -> Option<Result<Expr, ParseError>> {
    if tokens.get(1).map(|t| &t.tok) != Some(&Tok::Colon) {
        return None;
    }
    let name = match &tokens[0].tok {
        Tok::Name { name, .. } if !builtins::is_builtin_function(name) => name.clone(),
        _ => {
            return Some(Err(ParseError::new(MISPLACED_COLON, tokens[1].span)));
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
    (tokens.get(1)?.tok == Tok::Eq && !COORDINATES.contains(&name.as_str())).then(|| name.clone())
}

/// `k = x^2 = 4` er den vanlige måten å prøve å gi en likning et navn på; feilen sier hvordan det
/// gjøres.
fn with_colon_hint(error: ParseError, name: Option<String>) -> ParseError {
    match name {
        Some(name) if error.message == SEVERAL_RELATIONS => ParseError::new(
            format!(
                "{SEVERAL_RELATIONS} Skriv «{name}: …» for å gi en likning eller ulikhet et navn."
            ),
            error.span,
        ),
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

/// Blir `lhs = …` på øverste nivå en tilordning?
pub(crate) fn assigns_with_equals(lhs: &Expr) -> bool {
    match assign_head(lhs) {
        Some((name, None)) => !COORDINATES.contains(&name.as_str()),
        Some((name, Some(params))) => {
            !COORDINATES.contains(&name.as_str()) && distinct_params(&name, &params)
        }
        None => false,
    }
}

pub(crate) fn distinct_params(name: &str, params: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    !params.is_empty() && params.iter().all(|p| p != name && seen.insert(p))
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
    let plain_ok = !COORDINATES.contains(&name.as_str()) && distinct_params(&name, &params);
    (walrus || (equals && plain_ok)).then_some(Head { name, params: Some(params) })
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

fn describe(tok: &Tok) -> &'static str {
    match tok {
        Tok::Num(_) => "et tall",
        Tok::Name { .. } | Tok::LogBase(_) => "et navn",
        Tok::Const(_) => "en konstant",
        Tok::Str(_) => "en tekst",
        Tok::Plus => "«+»",
        Tok::Minus => "«-»",
        Tok::Star => "«*»",
        Tok::Slash => "«/»",
        Tok::Caret => "«^»",
        Tok::Bang => "«!»",
        Tok::Percent => "«%»",
        Tok::Degree => "«°»",
        Tok::Super { .. } => "en eksponent",
        Tok::Sqrt => "«√»",
        Tok::Cbrt => "«∛»",
        Tok::Pipe => "«|»",
        Tok::LParen => "«(»",
        Tok::RParen => "«)»",
        Tok::LBrack => "«[»",
        Tok::RBrack => "«]»",
        Tok::LBrace => "«{»",
        Tok::RBrace => "«}»",
        Tok::LAngle => "«⟨»",
        Tok::RAngle => "«⟩»",
        Tok::Comma => "«,»",
        Tok::Eq => "«=»",
        Tok::EqEq => "«==»",
        Tok::Walrus => "«:=»",
        Tok::Colon => "«:»",
        Tok::Lt => "«<»",
        Tok::Le => "«≤»",
        Tok::Gt => "«>»",
        Tok::Ge => "«≥»",
        Tok::Ne => "«≠»",
        Tok::And => "«og»",
        Tok::Or => "«eller»",
        Tok::Not => "«ikke»",
        Tok::Eof => "slutten av uttrykket",
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
    /// Antall åpne `|` innenfor nåværende parentes.
    abs_depth: usize,
    /// Høyden på det høyeste deltreet som er bygd siden [`Parser::expr_inner`] sist nullstilte.
    tallest: usize,
    limits: &'static Limits,
}

impl Parser {
    fn new(tokens: Vec<Token>, limits: &'static Limits) -> Self {
        Parser { tokens, pos: 0, depth: 0, abs_depth: 0, tallest: 0, limits }
    }

    /// Avvis et tre med høyden `height` før det bygges videre på; selv å kaste et for dypt tre
    /// er rekursivt.
    fn within_height(&self, height: usize) -> Result<usize, ParseError> {
        if height > self.limits.height {
            return Err(self.error(TOO_DEEP));
        }
        Ok(height)
    }

    fn peek(&self) -> &Tok {
        &self.tokens[self.pos].tok
    }

    fn peek_second(&self) -> &Tok {
        &self.tokens[(self.pos + 1).min(self.tokens.len() - 1)].tok
    }

    fn span(&self) -> Span {
        self.tokens[self.pos].span
    }

    /// Gå ett steg frem. Står stille på `Eof`.
    fn bump(&mut self) -> Tok {
        let tok = self.tokens[self.pos].tok.clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        let found = self.peek() == tok;
        if found {
            self.bump();
        }
        found
    }

    fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError::new(message, self.span())
    }

    fn expect(&mut self, tok: &Tok) -> Result<(), ParseError> {
        if self.eat(tok) {
            Ok(())
        } else {
            Err(self.error(format!(
                "Forventet {}, men fant {}.",
                describe(tok),
                describe(self.peek())
            )))
        }
    }

    fn complete(mut self) -> Result<Expr, ParseError> {
        let expr = self.expr(0)?;
        match self.peek() {
            Tok::Eof => Ok(expr),
            Tok::Num(_) => Err(self.error("Mangler en operator foran tallet.")),
            Tok::RParen | Tok::RBrack | Tok::RBrace | Tok::RAngle => {
                Err(self.error(format!("{} har ingen tilhørende start.", describe(self.peek()))))
            }
            Tok::Walrus => Err(self.error("«:=» kan bare brukes etter et navn først i uttrykket.")),
            Tok::Colon => Err(self.error(MISPLACED_COLON)),
            other => Err(self.error(format!("Uventet {}.", describe(other)))),
        }
    }

    fn expr(&mut self, min_bp: u8) -> Result<Expr, ParseError> {
        self.depth += 1;
        if self.depth > self.limits.nesting {
            return Err(self.error(TOO_DEEP));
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
            return Err(self.error(SEVERAL_RELATIONS));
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

    fn prefix(&mut self) -> Result<Expr, ParseError> {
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

    fn primary(&mut self) -> Result<Expr, ParseError> {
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
                    return Err(ParseError::new(
                        "Absoluttverdien mangler en avsluttende «|».",
                        span,
                    ));
                }
                self.abs_depth -= 1;
                Ok(Expr::call("abs", vec![inner]))
            }
            Tok::Eof => Err(self.error("Uttrykket er ikke fullført.")),
            other => Err(self.error(format!("Uventet {}.", describe(&other)))),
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

    fn arguments(&mut self) -> Result<Vec<Expr>, ParseError> {
        self.expect(&Tok::LParen)?;
        let saved = std::mem::replace(&mut self.abs_depth, 0);
        let args = self.sequence(&Tok::RParen);
        self.abs_depth = saved;
        args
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
            return Err(self.error("Et intervall må ha to grenser skilt med komma."));
        }
        let end = self.expr(0)?;
        let end_closed = match self.peek() {
            Tok::RBrack => true,
            Tok::RAngle | Tok::RParen => false,
            _ => return Err(self.error("Intervallet mangler en avsluttende «]» eller «⟩».")),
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
                return Err(ParseError::new(
                    "Alle radene i en matrise må ha like mange elementer.",
                    span,
                ));
            }
            rows.push(row);
            if !self.eat(&Tok::Comma) {
                self.expect(&Tok::RBrack)?;
                return Ok(Expr::Matrix(rows));
            }
        }
    }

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
                    return Err(self.error(TOO_DEEP));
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

    fn builtin(&mut self, name: String, base: Option<Expr>) -> Result<Expr, ParseError> {
        let elementary = builtins::is_elementary(&name);
        if *self.peek() == Tok::LParen {
            let args = self.arguments()?;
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
            Some(self.arguments()?)
        } else if elementary && self.starts_application() {
            Some(vec![self.application_argument()?])
        } else {
            None
        };
        let Some(args) = args else {
            if base.is_some() {
                return Err(self.error("Logaritmen mangler et argument."));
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

    fn finish_builtin(
        &mut self,
        name: String,
        base: Option<Expr>,
        mut args: Vec<Expr>,
    ) -> Result<Expr, ParseError> {
        if builtins::is_elementary(&name) {
            let allowed = if name == "log" && base.is_none() { 1..=2 } else { 1..=1 };
            if !allowed.contains(&args.len()) {
                return Err(self.error(format!("Feil antall argumenter til «{name}».")));
            }
        }
        if let Some(base) = base {
            args.insert(0, base);
        }
        Ok(Expr::Call { name, args })
    }
}

fn interval(start: Expr, end: Expr, start_closed: bool, end_closed: bool) -> Expr {
    Expr::Interval { start: Box::new(start), end: Box::new(end), start_closed, end_closed }
}

impl From<Constant> for Expr {
    fn from(c: Constant) -> Self {
        Expr::Constant(c)
    }
}
