//! Leksikalsk analyse, inkludert oppdeling av ord til implisitt multiplikasjon.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::builtins::{self, Keyword};
use crate::commands;
use crate::{Constant, Number, ParseError, Span, msg};

/// Navn som allerede er definert, og som derfor leses som hele ord.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParseContext {
    /// Delte navn under de egne; egne definisjoner går foran.
    base: Option<Arc<ParseContext>>,
    functions: BTreeSet<String>,
    variables: BTreeSet<String>,
    /// Variabler som er punkter/vektorer: `x(A)`, `y(A)`, `z(A)` blir koordinatkall.
    points: BTreeSet<String>,
    /// Navn som er kall foran en parentes, også når de ellers er variabler.
    calls: BTreeSet<String>,
    /// Navn av typen `K0` og `N_0` foran en parentes er produkter når de ikke er funksjoner.
    numbered_products: bool,
    /// Kommandoenes registrerte skrivemåter.
    commands: BTreeSet<String>,
    /// Skrivemåten et navn i annen skrivemåte får, etter navnet med små bokstaver.
    folded_commands: BTreeMap<String, String>,
}

impl ParseContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// En kontekst som ser alle navnene i `base` uten å kopiere dem, og kan få egne i tillegg.
    pub fn over(base: Arc<ParseContext>) -> Self {
        ParseContext { base: Some(base), ..Self::default() }
    }

    /// Registrer en funksjon: `navn(` blir et kall.
    pub fn define_function(&mut self, name: impl Into<String>) {
        let name = name.into();
        // Et tomt navn ville passet overalt uten å bruke opp noe av teksten.
        if name.is_empty() {
            return;
        }
        self.variables.remove(&name);
        self.functions.insert(name);
    }

    /// Registrer en kommando som også er et cellenavn (`R2`): `navn(` er alltid et kall, også
    /// når navnet etterpå defineres som variabel for cellen.
    pub fn define_cell_command(&mut self, name: impl Into<String>) {
        let name = name.into();
        self.define_function(name.clone());
        self.calls.insert(name);
    }

    fn is_cell_command(&self, name: &str) -> bool {
        self.calls.contains(name) || self.base.as_ref().is_some_and(|b| b.is_cell_command(name))
    }

    /// Registrer et objekt eller en variabel: `navn(` blir multiplikasjon.
    pub fn define_variable(&mut self, name: impl Into<String>) {
        let name = name.into();
        if name.is_empty() {
            return;
        }
        self.functions.remove(&name);
        self.variables.insert(name);
    }

    /// Registrer et punkt eller en vektor (også en variabel): `x(A)` blir kallet `x(A)`,
    /// mens `x(x + 1)` og `x(a)` for et tall `a` fortsatt er multiplikasjon.
    pub fn define_point(&mut self, name: impl Into<String>) {
        let name = name.into();
        self.define_variable(name.clone());
        self.points.insert(name);
    }

    /// Registrer en kommando. Foran `(` leses navnet uten hensyn til store og små bokstaver, og
    /// kallet får den registrerte skrivemåten. Brukerens egne navn går foran.
    pub fn define_command(&mut self, name: impl Into<String>) {
        let name = name.into();
        let capital = |s: &str| s.starts_with(char::is_uppercase);
        let lower = name.to_lowercase();
        if self.folded_commands.get(&lower).is_none_or(|old| !capital(old) && capital(&name)) {
            self.folded_commands.insert(lower, name.clone());
        }
        self.commands.insert(name);
    }

    /// Den registrerte skrivemåten av kommandoen `written` står for: den skrevne når den er
    /// registrert, ellers den med de samme bokstavene.
    pub fn command_spelling(&self, written: &str) -> Option<&str> {
        self.exact_command(written).or_else(|| self.folded_command(&written.to_lowercase()))
    }

    /// Er noen kommandoer registrert? Uten dem leses navnene bare slik de står.
    fn knows_commands(&self) -> bool {
        !self.commands.is_empty() || self.base.as_ref().is_some_and(|b| b.knows_commands())
    }

    fn exact_command(&self, written: &str) -> Option<&str> {
        self.commands
            .get(written)
            .map(String::as_str)
            .or_else(|| self.base.as_ref()?.exact_command(written))
    }

    fn folded_command(&self, lower: &str) -> Option<&str> {
        self.folded_commands
            .get(lower)
            .map(String::as_str)
            .or_else(|| self.base.as_ref()?.folded_command(lower))
    }

    /// Les en bokstav med tall foran en parentes, som `K0 (1 + r)`, som et produkt når navnet
    /// ikke er en definert funksjon.
    pub fn read_numbered_names_as_factors(&mut self) {
        self.numbered_products = true;
    }

    fn numbered_products(&self) -> bool {
        self.numbered_products || self.base.as_ref().is_some_and(|b| b.numbered_products())
    }

    pub fn is_point(&self, name: &str) -> bool {
        self.points.contains(name) || self.base.as_ref().is_some_and(|b| b.is_point(name))
    }

    pub fn is_function(&self, name: &str) -> bool {
        self.functions.contains(name)
            || !self.variables.contains(name)
                && self.base.as_ref().is_some_and(|b| b.is_function(name))
    }

    pub fn is_variable(&self, name: &str) -> bool {
        self.variables.contains(name)
            || !self.functions.contains(name)
                && self.base.as_ref().is_some_and(|b| b.is_variable(name))
    }

    fn names(&self) -> Box<dyn Iterator<Item = &String> + '_> {
        let own = self.functions.iter().chain(&self.variables);
        match &self.base {
            Some(base) => Box::new(own.chain(base.names())),
            None => Box::new(own),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameKind {
    /// Innebygd funksjon.
    Builtin,
    /// `navn(` er et funksjonskall.
    Callable,
    /// `navn(` er multiplikasjon.
    Value,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tok {
    Num(Number),
    Name {
        name: String,
        kind: NameKind,
    },
    /// `log_b`.
    LogBase(String),
    Const(Constant),
    Str(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Bang,
    Percent,
    Degree,
    /// Hevet skrift, f.eks. `²` eller `⁻¹`.
    Super {
        digits: String,
        negative: bool,
    },
    Sqrt,
    Cbrt,
    Pipe,
    LParen,
    RParen,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    LAngle,
    RAngle,
    Comma,
    Eq,
    EqEq,
    Walrus,
    /// `:` mellom et navn og det det står for: `k: x^2 + y^2 = 4`.
    Colon,
    Lt,
    Le,
    Gt,
    Ge,
    Ne,
    And,
    Or,
    Not,
    Eof,
}

#[derive(Debug, Clone)]
pub(crate) struct Token {
    pub tok: Tok,
    pub span: Span,
}

/// Et ord med eventuell indeks og apostrofer.
pub(crate) struct Word {
    pub base: String,
    pub sub: Option<String>,
    pub primes: usize,
    pub end: usize,
}

impl Word {
    /// Kanonisk skrivemåte: `base_indeks''`.
    pub fn full(&self) -> String {
        join_name(&self.base, self.sub.as_deref(), self.primes)
    }
}

fn join_name(base: &str, sub: Option<&str>, primes: usize) -> String {
    let mut s = base.to_owned();
    if let Some(sub) = sub {
        s.push('_');
        s.push_str(sub);
    }
    s.extend(std::iter::repeat_n('\'', primes));
    s
}

fn is_prime(c: char) -> bool {
    matches!(c, '\'' | '’' | '′')
}

fn is_word_letter(c: char) -> bool {
    c.is_alphabetic() && c != 'π' && !builtins::is_greek(c) && superscript(c).is_none()
}

fn superscript(c: char) -> Option<char> {
    Some(match c {
        '⁰' => '0',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁷' => '7',
        '⁸' => '8',
        '⁹' => '9',
        '⁻' => '-',
        'ⁿ' => 'n',
        _ => return None,
    })
}

fn char_at(src: &str, pos: usize) -> Option<char> {
    src.get(pos..).and_then(|s| s.chars().next())
}

fn take_while(src: &str, mut pos: usize, f: impl Fn(char) -> bool) -> usize {
    while let Some(c) = char_at(src, pos) {
        if !f(c) {
            break;
        }
        pos += c.len_utf8();
    }
    pos
}

/// Les et ord som starter på `start` (som må være en bokstav).
pub(crate) fn scan_word(src: &str, start: usize) -> Result<Word, ParseError> {
    let first = char_at(src, start).expect("ordet starter inne i teksten");
    let mut pos = start + first.len_utf8();
    if builtins::is_greek(first) {
        pos = take_while(src, pos, |c| c.is_ascii_digit());
    } else {
        pos = take_while(src, pos, |c| is_word_letter(c) || c.is_ascii_digit());
    }
    let base = src[start..pos].to_owned();
    let mut sub = None;
    let mut primes = 0;
    loop {
        match char_at(src, pos) {
            Some(c) if is_prime(c) => {
                primes += 1;
                pos += c.len_utf8();
            }
            Some('_') if sub.is_none() => {
                let (text, end) = scan_subscript(src, pos)?;
                sub = Some(text);
                pos = end;
            }
            _ => break,
        }
    }
    Ok(Word { base, sub, primes, end: pos })
}

fn scan_subscript(src: &str, underscore: usize) -> Result<(String, usize), ParseError> {
    let start = underscore + 1;
    let error = || ParseError::new(msg!("parse.index"), Span::new(underscore, start));
    match char_at(src, start) {
        Some('{') => {
            let inner = start + 1;
            let end = take_while(src, inner, char::is_alphanumeric);
            if end == inner || char_at(src, end) != Some('}') {
                return Err(error());
            }
            Ok((src[inner..end].to_owned(), end + 1))
        }
        Some(c) if c.is_ascii_digit() => {
            let end = take_while(src, start, |c| c.is_ascii_digit());
            Ok((src[start..end].to_owned(), end))
        }
        Some(c) if c.is_alphabetic() => {
            let end = take_while(src, start, char::is_alphanumeric);
            Ok((src[start..end].to_owned(), end))
        }
        _ => Err(error()),
    }
}

/// Klassifiser en enkelt bokstav, ev. med siffer og indeks.
fn letter_kind(full: &str, primes: usize) -> NameKind {
    let first = full.chars().next().unwrap_or('x');
    if primes > 0 || !(builtins::is_greek(first) || builtins::FACTOR_LETTERS.contains(first)) {
        NameKind::Callable
    } else {
        NameKind::Value
    }
}

fn is_single_letter(base: &str) -> bool {
    let mut chars = base.chars();
    chars.next().is_some() && chars.all(|c| c.is_ascii_digit())
}

/// En bokstav med tall bak (`K0`) eller som indeks (`N_0`).
fn is_numbered(w: &Word) -> bool {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let mut rest = w.base.chars();
    rest.next();
    match &w.sub {
        Some(sub) => rest.next().is_none() && digits(sub),
        None => digits(rest.as_str()),
    }
}

fn is_command_name(base: &str) -> bool {
    base.chars().count() >= 3
        && base.starts_with(char::is_uppercase)
        && base.chars().any(char::is_lowercase)
}

struct Lexer<'a> {
    src: &'a str,
    ctx: &'a ParseContext,
    out: Vec<Token>,
    /// Antall biter delt av ukjente ord, og oppslaget som lages når de blir mange.
    splits: usize,
    known: Option<Known<'a>>,
}

/// Så mange biter letes opp navn for navn; flere enn dette lønner det seg å ordne navnene for.
const SCANNED_SPLITS: usize = 64;

/// De kjente navnene, ordnet så det lengste i starten av et ord kan slås opp.
struct Known<'a> {
    names: BTreeSet<&'a str>,
    lengths: BTreeSet<usize>,
}

impl<'a> Known<'a> {
    fn new(ctx: &'a ParseContext) -> Self {
        let own = ctx.names().map(String::as_str);
        let names: BTreeSet<&str> = own.chain(builtins::EMBEDDED.iter().copied()).collect();
        let lengths = names.iter().map(|n| n.len()).filter(|&len| len > 0).collect();
        Known { names, lengths }
    }

    fn longest_prefix(&self, text: &str) -> Option<usize> {
        let mut fitting = self.lengths.range(..=text.len()).rev();
        fitting.find(|&&len| text.get(..len).is_some_and(|p| self.names.contains(p))).copied()
    }
}

impl Lexer<'_> {
    fn push(&mut self, tok: Tok, start: usize, end: usize) {
        self.out.push(Token { tok, span: Span::new(start, end) });
    }

    fn name(&mut self, name: String, kind: NameKind, start: usize, end: usize) {
        self.push(Tok::Name { name, kind }, start, end);
    }

    /// Prøv å lese ordet som ett navn med fast eller kjent betydning.
    fn whole_word(&self, w: &Word) -> Option<Tok> {
        let full = w.full();
        let named = |kind| Some(Tok::Name { name: full.clone(), kind });
        if self.ctx.is_function(&full) {
            return named(NameKind::Callable);
        }
        if self.ctx.is_variable(&full) {
            return named(NameKind::Value);
        }
        if w.sub.is_none() && w.primes == 0 {
            if let Some(f) = builtins::canonical(&w.base) {
                return Some(Tok::Name { name: f.to_owned(), kind: NameKind::Builtin });
            }
            if let Some(c) = builtins::constant(&w.base) {
                return Some(Tok::Const(c));
            }
            if let Some(k) = builtins::keyword(&w.base) {
                return Some(match k {
                    Keyword::And => Tok::And,
                    Keyword::Or => Tok::Or,
                    Keyword::Not => Tok::Not,
                });
            }
        }
        if w.base == "log"
            && w.primes == 0
            && let Some(sub) = &w.sub
        {
            return Some(Tok::LogBase(sub.clone()));
        }
        if let Some(g) = builtins::greek_by_name(&w.base) {
            let name = join_name(&g.to_string(), w.sub.as_deref(), w.primes);
            let kind = letter_kind(&name, w.primes);
            return Some(Tok::Name { name, kind });
        }
        if is_command_name(&w.base) {
            return named(NameKind::Callable);
        }
        if is_single_letter(&w.base) {
            if self.ctx.numbered_products() && w.primes == 0 && is_numbered(w) {
                return named(NameKind::Value);
            }
            return named(letter_kind(&full, w.primes));
        }
        None
    }

    /// `median(`: et kommando- eller funksjonsnavn foran en parentes, skrevet med andre store og
    /// små bokstaver enn det registrerte. `None` for brukerens egne navn og ord med fast
    /// betydning slik de står.
    fn other_spelling(&self, w: &Word) -> Option<(String, NameKind)> {
        if !self.ctx.knows_commands()
            || w.sub.is_some()
            || w.primes > 0
            || builtins::is_reserved(&w.base)
            || self.ctx.is_function(&w.base)
            || self.ctx.is_variable(&w.base)
            || !self.src[w.end..].trim_start().starts_with('(')
        {
            return None;
        }
        if let Some(command) = self.ctx.command_spelling(&w.base) {
            return Some((command.to_owned(), NameKind::Callable));
        }
        builtins::canonical_in_any_case(&w.base).map(|f| (f.to_owned(), NameKind::Builtin))
    }

    /// `løs(`: et kommandonavn med små bokstaver foran en parentes.
    fn is_command_call(&self, w: &Word) -> bool {
        w.sub.is_none()
            && w.primes == 0
            && commands::is_lowercase_command_word(&w.base)
            && self.src[w.end..].trim_start().starts_with('(')
    }

    fn word(&mut self, start: usize) -> Result<usize, ParseError> {
        let w = scan_word(self.src, start)?;
        if w.sub.is_none()
            && w.primes == 0
            && self.ctx.is_cell_command(&w.base)
            && self.src[w.end..].trim_start().starts_with('(')
        {
            self.name(w.full(), NameKind::Callable, start, w.end);
            return Ok(w.end);
        }
        if let Some((name, kind)) = self.other_spelling(&w) {
            self.name(name, kind, start, w.end);
            return Ok(w.end);
        }
        match self.whole_word(&w) {
            Some(tok) => self.push(tok, start, w.end),
            None if self.is_command_call(&w) => {
                self.name(w.full(), NameKind::Callable, start, w.end);
            }
            None => self.split_word(&w, start),
        }
        Ok(w.end)
    }

    /// Lengden på det lengste kjente navnet først i `rest`.
    fn known_prefix(&mut self, rest: &str) -> Option<usize> {
        let ctx = self.ctx;
        self.splits += 1;
        if self.splits > SCANNED_SPLITS {
            return self.known.get_or_insert_with(|| Known::new(ctx)).longest_prefix(rest);
        }
        let names = ctx.names().map(String::as_str).chain(builtins::EMBEDDED.iter().copied());
        names.filter(|n| !n.is_empty() && rest.starts_with(n)).map(str::len).max()
    }

    /// Del et ukjent ord: lengste kjente navn først, ellers én bokstav (med siffer).
    fn split_word(&mut self, w: &Word, start: usize) {
        let base = w.base.as_str();
        let mut pos = 0;
        while pos < base.len() {
            let rest = &base[pos..];
            let c = rest.chars().next().expect("ikke tom rest");
            if c.is_ascii_digit() {
                // Siffer etter et funksjonsnavn: `sin2`.
                let len = take_while(rest, 0, |c| c.is_ascii_digit());
                let tok = Tok::Num(integer(&rest[..len]));
                self.push(tok, start + pos, start + pos + len);
                pos += len;
                continue;
            }
            let len = match self.known_prefix(rest) {
                Some(len) => len,
                None => take_while(rest, c.len_utf8(), |c| c.is_ascii_digit()),
            };
            let last = pos + len == base.len();
            let piece = Word {
                base: rest[..len].to_owned(),
                sub: if last { w.sub.clone() } else { None },
                primes: if last { w.primes } else { 0 },
                end: 0,
            };
            let end = if last { w.end } else { start + pos + len };
            match self.whole_word(&piece) {
                Some(tok) => self.push(tok, start + pos, end),
                // Et kjent navn uten fast betydning her, f.eks. `pi_1`.
                None => self.name(piece.full(), NameKind::Value, start + pos, end),
            }
            pos += len;
        }
    }

    fn number(&mut self, start: usize) -> Result<usize, ParseError> {
        let digit = |c: char| c.is_ascii_digit();
        let int_end = take_while(self.src, start, digit);
        if char_at(self.src, int_end) != Some('.') {
            let tok = Tok::Num(integer(&self.src[start..int_end]));
            self.push(tok, start, int_end);
            return Ok(int_end);
        }
        let end = take_while(self.src, int_end + 1, digit);
        if end == int_end + 1 {
            return Err(ParseError::new(msg!("parse.digitsAfterPoint"), Span::new(start, end)));
        }
        if char_at(self.src, end) == Some('.') {
            return Err(ParseError::new(msg!("parse.twoPoints"), Span::new(start, end + 1)));
        }
        let text = &self.src[start..end];
        let value: f64 = text.parse().unwrap_or(f64::INFINITY);
        if !value.is_finite() {
            return Err(ParseError::new(msg!("parse.numberTooBig"), Span::new(start, end)));
        }
        self.push(Tok::Num(Number::Decimal { value, text: text.to_owned() }), start, end);
        Ok(end)
    }

    fn string(&mut self, start: usize) -> Result<usize, ParseError> {
        let mut text = String::new();
        let mut chars = self.src[start + 1..].char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => {
                    let end = start + 1 + i + 1;
                    self.push(Tok::Str(text), start, end);
                    return Ok(end);
                }
                '\\' => match chars.next() {
                    Some((_, e)) => text.push(e),
                    None => break,
                },
                c => text.push(c),
            }
        }
        Err(ParseError::new(msg!("parse.unterminatedText"), Span::new(start, self.src.len())))
    }

    fn superscripts(&mut self, start: usize) -> Result<usize, ParseError> {
        let end = take_while(self.src, start, |c| superscript(c).is_some());
        let plain: String = self.src[start..end].chars().filter_map(superscript).collect();
        let (negative, digits) = match plain.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, plain.as_str()),
        };
        let valid =
            digits == "n" || (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()));
        if !valid {
            return Err(ParseError::new(msg!("parse.superscript"), Span::new(start, end)));
        }
        self.push(Tok::Super { digits: digits.to_owned(), negative }, start, end);
        Ok(end)
    }

    /// `dy/dx` og `d^2y/dx^2` (også `d²y/dx²`) leses som `y'(x)` og `y''(x)`. Gir posisjonen
    /// etter uttrykket, eller `None` når teksten er noe annet eller et av navnene er definert.
    fn leibniz(&mut self, start: usize) -> Option<usize> {
        fn eat(src: &str, pos: &mut usize, options: &[&str]) -> bool {
            let found = options.iter().find(|o| src[*pos..].starts_with(**o));
            found.inspect(|o| *pos += o.len()).is_some()
        }
        fn letter(src: &str, pos: &mut usize) -> Option<char> {
            let c = char_at(src, *pos).filter(|c| is_word_letter(*c))?;
            *pos += c.len_utf8();
            Some(c)
        }
        let src = self.src;
        let mut pos = start;
        if !eat(src, &mut pos, &["d"]) {
            return None;
        }
        let second = eat(src, &mut pos, &["^2", "²"]);
        if second {
            pos = take_while(src, pos, char::is_whitespace);
        }
        let dependent = letter(src, &mut pos)?;
        pos = take_while(src, pos, char::is_whitespace);
        if !eat(src, &mut pos, &["/"]) {
            return None;
        }
        pos = take_while(src, pos, char::is_whitespace);
        if !eat(src, &mut pos, &["d"]) {
            return None;
        }
        let independent = letter(src, &mut pos)?;
        if second && !eat(src, &mut pos, &["^2", "²"]) {
            return None;
        }
        let ends = !char_at(src, pos)
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || is_prime(c) || c == '^');
        let defined = ["d".to_owned(), format!("d{dependent}"), format!("d{independent}")]
            .iter()
            .any(|n| self.ctx.is_variable(n) || self.ctx.is_function(n));
        let constant =
            [dependent, independent].iter().any(|c| builtins::constant(&c.to_string()).is_some());
        if !ends || defined || constant || dependent == 'd' || dependent == independent {
            return None;
        }
        let name = format!("{dependent}{}", if second { "''" } else { "'" });
        self.name(name, NameKind::Callable, start, pos);
        self.push(Tok::LParen, start, pos);
        let variable = independent.to_string();
        let kind = letter_kind(&variable, 0);
        self.name(variable, kind, start, pos);
        self.push(Tok::RParen, start, pos);
        Some(pos)
    }

    /// I en differensiallikning er `y` den ukjente funksjonen: `y(x)` og betingelsen `y(0) = 3`
    /// er kall, mens `y (1 - y)` fortsatt er et produkt.
    fn unknown_calls(&mut self) {
        let unknowns: BTreeSet<String> = self
            .out
            .iter()
            .filter_map(|t| match &t.tok {
                Tok::Name { name, .. } if name.ends_with('\'') => {
                    Some(name.trim_end_matches('\'').to_owned())
                }
                _ => None,
            })
            .collect();
        if unknowns.is_empty() {
            return;
        }
        // Parentesparene og plassene til de ukjente finnes i ett gjennomløp; å lete fra hvert
        // kall ville tatt kvadratisk tid.
        let mut closing = vec![None; self.out.len()];
        let mut open = Vec::new();
        let mut places: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, t) in self.out.iter().enumerate() {
            match &t.tok {
                Tok::LParen => open.push(i),
                Tok::RParen => {
                    if let Some(start) = open.pop() {
                        closing[start] = Some(i);
                    }
                }
                Tok::Name { name, .. } if unknowns.contains(name) => {
                    places.entry(name.clone()).or_default().push(i);
                }
                _ => {}
            }
        }
        for i in 0..self.out.len() {
            let Tok::Name { name, kind } = &self.out[i].tok else { continue };
            if *kind == NameKind::Builtin
                || !unknowns.contains(name)
                || self.ctx.is_function(name)
                || self.out.get(i + 1).map(|t| &t.tok) != Some(&Tok::LParen)
            {
                continue;
            }
            let Some(end) = closing[i + 1] else { continue };
            let inside = &self.out[i + 2..end];
            let variable = matches!(inside,
                [Token { tok: Tok::Name { name, .. }, .. }] if name == "x" || name == "t");
            let own = places.get(name).is_some_and(|at| {
                at.get(at.partition_point(|&j| j < i + 2)).is_some_and(|&j| j < end)
            });
            let listed = i > 0 && matches!(self.out[i - 1].tok, Tok::Comma | Tok::LBrace);
            let condition = listed && self.out.get(end + 1).map(|t| &t.tok) == Some(&Tok::Eq);
            // `N(500 - N)`: en funksjon av seg selv gir ingen mening, så det er et produkt.
            let new = if own {
                NameKind::Value
            } else if variable || condition {
                NameKind::Callable
            } else {
                continue;
            };
            if let Tok::Name { kind, .. } = &mut self.out[i].tok {
                *kind = new;
            }
        }
    }

    /// `x ( A )` der `A` er et definert punkt: gjør `x` om til et kall.
    fn coordinate_calls(&mut self) {
        for i in 0..self.out.len().saturating_sub(3) {
            let is_coord = matches!(&self.out[i].tok,
                Tok::Name { name, kind: NameKind::Value } if matches!(name.as_str(), "x" | "y" | "z"));
            let is_point_arg = self.out[i + 1].tok == Tok::LParen
                && matches!(&self.out[i + 2].tok, Tok::Name { name, .. } if self.ctx.is_point(name))
                && self.out[i + 3].tok == Tok::RParen;
            if is_coord
                && is_point_arg
                && let Tok::Name { kind, .. } = &mut self.out[i].tok
            {
                *kind = NameKind::Callable;
            }
        }
    }

    fn run(mut self) -> Result<Vec<Token>, ParseError> {
        let mut pos = 0;
        while let Some(c) = char_at(self.src, pos) {
            let next = char_at(self.src, pos + c.len_utf8());
            if c.is_whitespace() {
                pos += c.len_utf8();
                continue;
            }
            if c.is_ascii_digit() || (c == '.' && next.is_some_and(|n| n.is_ascii_digit())) {
                pos = self.number(pos)?;
                continue;
            }
            if c == '"' {
                pos = self.string(pos)?;
                continue;
            }
            if superscript(c).is_some() {
                pos = self.superscripts(pos)?;
                continue;
            }
            if c == 'd'
                && let Some(end) = self.leibniz(pos)
            {
                pos = end;
                continue;
            }
            if c.is_alphabetic() && c != 'π' {
                pos = self.word(pos)?;
                continue;
            }
            // To tegn.
            let two = match (c, next) {
                (':', Some('=')) => Some(Tok::Walrus),
                ('=', Some('=')) => Some(Tok::EqEq),
                ('<', Some('=')) => Some(Tok::Le),
                ('>', Some('=')) => Some(Tok::Ge),
                ('!', Some('=')) => Some(Tok::Ne),
                ('*', Some('*')) => Some(Tok::Caret),
                ('&', Some('&')) => Some(Tok::And),
                _ => None,
            };
            if let Some(tok) = two {
                self.push(tok, pos, pos + 2);
                pos += 2;
                continue;
            }
            let end = pos + c.len_utf8();
            let tok = match c {
                'π' => Tok::Const(Constant::Pi),
                '∞' => Tok::Const(Constant::Infinity),
                '+' => Tok::Plus,
                '-' | '−' | '–' => Tok::Minus,
                '*' | '·' | '×' | '⋅' | '∙' => Tok::Star,
                '/' | '÷' | '∕' => Tok::Slash,
                '^' => Tok::Caret,
                '!' => Tok::Bang,
                '%' => Tok::Percent,
                '°' => Tok::Degree,
                '√' => Tok::Sqrt,
                '∛' => Tok::Cbrt,
                '|' => Tok::Pipe,
                '(' => Tok::LParen,
                ')' => Tok::RParen,
                '[' => Tok::LBrack,
                ']' => Tok::RBrack,
                '{' => Tok::LBrace,
                '}' => Tok::RBrace,
                '⟨' => Tok::LAngle,
                '⟩' => Tok::RAngle,
                ',' => Tok::Comma,
                ':' => Tok::Colon,
                '=' => Tok::Eq,
                '<' => Tok::Lt,
                '>' => Tok::Gt,
                '≤' => Tok::Le,
                '≥' => Tok::Ge,
                '≠' => Tok::Ne,
                '∧' => Tok::And,
                '∨' => Tok::Or,
                '¬' => Tok::Not,
                other => {
                    return Err(ParseError::new(
                        msg!("parse.unknownCharacter", char = other),
                        Span::new(pos, end),
                    ));
                }
            };
            self.push(tok, pos, end);
            pos = end;
        }
        let len = self.src.len();
        self.push(Tok::Eof, len, len);
        self.coordinate_calls();
        self.unknown_calls();
        Ok(self.out)
    }
}

pub(crate) fn integer(digits: &str) -> Number {
    let trimmed = digits.trim_start_matches('0');
    Number::Integer(if trimmed.is_empty() { "0".to_owned() } else { trimmed.to_owned() })
}

pub(crate) fn lex(src: &str, ctx: &ParseContext) -> Result<Vec<Token>, ParseError> {
    Lexer { src, ctx, out: Vec::new(), splits: 0, known: None }.run()
}
