//! Forslag mens brukeren skriver, parameterhint og hvilken kommando markøren står i.

use serde::{Deserialize, Serialize};
use skolecas_expr::Expr;
use skolecas_geo::Definition;

use super::{Entry, Field, Form, Kind, Language, MORE, find, localize, registry, signature, utf16};
use crate::{Session, document};

/// Flest forslag mens brukeren skriver, og når brukeren ber om listen.
const SHOWN: usize = 8;
const ASKED: usize = 60;
/// Korteste ord som gir forslag av seg selv.
const MIN_WORD: usize = 2;

/// Alt motoren ikke vet om feltet.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompletionContext {
    pub field: Field,
    pub language: Language,
    /// Navn brukeren nylig har valgt, det siste først.
    pub recent: Vec<String>,
    /// Brukeren ba om listen (Ctrl/Cmd+mellomrom).
    pub force: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SuggestionKind {
    Command,
    Function,
    Constant,
    Object,
    /// Et verktøy brukeren har laget; det står ikke i registeret.
    Tool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// Navnet som huskes som nylig brukt.
    pub id: String,
    pub kind: SuggestionKind,
    /// Det som vises: signaturen, eller navnet på et objekt.
    pub label: String,
    pub description: String,
    /// Teksten som settes inn i stedet for [`Completion::from`]..[`Completion::to`].
    pub insert: String,
    /// Plassholderne i `insert`, i UTF-16 fra starten av den.
    pub placeholders: Vec<[usize; 2]>,
    /// Hvor markøren skal stå i `insert` når det ikke er noen plassholdere.
    pub caret: usize,
    /// Objektets type, når forslaget er et objekt.
    pub object_kind: Option<crate::ObjectKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureHint {
    pub name: String,
    pub label: String,
    /// Plassen til hver parameter i `label`.
    pub params: Vec<[usize; 2]>,
    /// Parameteren markøren står i.
    pub active: usize,
    pub description: String,
    /// Antall andre signaturer for kommandoen i dette feltet.
    pub others: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Completion {
    /// Ordet som erstattes, i UTF-16.
    pub from: usize,
    pub to: usize,
    pub suggestions: Vec<Suggestion>,
    pub signature: Option<SignatureHint>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandAt {
    pub name: String,
}

/// Små bokstaver der æ, ø og å skrives som på et tastatur uten dem.
pub(super) fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        match c {
            'æ' => out.push_str("ae"),
            'ø' => out.push('o'),
            'å' => out.push('a'),
            c => out.push(c),
        }
    }
    out
}

/// Byteposisjonen etter `caret` UTF-16-enheter.
fn byte_at(text: &str, caret: usize) -> usize {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units >= caret {
            return at;
        }
        units += c.len_utf16();
    }
    text.len()
}

fn is_word(c: char) -> bool {
    (c.is_alphanumeric() && !matches!(c, '²' | '³' | 'π' | 'ⁿ')) || c == '_'
}

/// Starten på ordet som slutter ved `at`. Tall foran regnes ikke med (`2sin`).
fn word_start(text: &str, at: usize) -> usize {
    let start = text[..at]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(at, |(i, _)| i);
    let digits = text[start..at].find(char::is_alphabetic).unwrap_or(at - start);
    start + digits
}

/// Står byteposisjonen inne i en tekst i anførselstegn?
fn in_string(text: &str, at: usize) -> bool {
    let mut open = false;
    let mut escaped = false;
    for c in text[..at].chars() {
        if c == '"' && !escaped {
            open = !open;
        }
        escaped = open && c == '\\' && !escaped;
    }
    open
}

/// Står ordet inne i en uutfylt plassholder, `<Variabel>`?
fn in_placeholder(text: &str, start: usize, at: usize) -> bool {
    let before = &text[..start];
    let Some(open) = before.rfind('<') else { return false };
    let named = before[open + 1..].chars().all(|c| is_word(c) || " -()\"".contains(c));
    let rest = &text[at..];
    let closes = rest
        .find('>')
        .is_some_and(|close| rest[..close].chars().all(|c| is_word(c) || " -()\"=".contains(c)));
    named && closes
}

/// Regnearket får forslag bare i formler.
fn applies(text: &str, at: usize, field: Field) -> bool {
    field != Field::Sheet || text[..at].trim_start().starts_with('=')
}

/// Hvor godt `query` (foldet, ikke tom) passer til navnet. `fuzzy` tar også med navn der bare
/// bokstavene finnes igjen i rekkefølge.
fn score(name: &str, query: &str, written: &str, fuzzy: bool) -> Option<u32> {
    let folded = fold(name);
    if folded == query {
        return Some(100);
    }
    // Stor forbokstav peker mot en kommando, liten mot en funksjon.
    if name.starts_with(written) {
        return Some(86);
    }
    if name.to_lowercase().starts_with(&written.to_lowercase()) {
        return Some(80);
    }
    if folded.starts_with(query) {
        return Some(70);
    }
    if !fuzzy || !folded.starts_with(query.chars().next()?) {
        return None;
    }
    // Forbokstavene i ordene: `in` for InversNormal, `rm` for RegulærMangekant.
    let initials = fold(
        &name
            .chars()
            .enumerate()
            .filter(|(i, c)| *i == 0 || c.is_uppercase())
            .map(|(_, c)| c)
            .collect::<String>(),
    );
    if initials.len() > 1 && initials.starts_with(query) {
        return Some(50);
    }
    let mut rest = folded.chars();
    query.chars().all(|q| rest.any(|c| c == q)).then_some(30)
}

/// Poeng i hjelpesøket; `None` når oppføringen ikke passer. En tom søketekst passer alt.
pub(super) fn search_score(entry: &Entry, query: &str, language: Language) -> Option<u32> {
    if query.is_empty() {
        return Some(0);
    }
    let named = entry
        .names
        .iter()
        .filter_map(|n| {
            let folded = fold(n);
            if folded == query {
                Some(100)
            } else if folded.starts_with(query) {
                Some(80)
            } else {
                folded.contains(query).then_some(60)
            }
        })
        .max();
    named.or_else(|| fold(entry.description(language)).contains(query).then_some(20)).or_else(
        || entry.names.iter().filter_map(|n| score(n, query, query, true)).max().map(|_| 10),
    )
}

/// Hvor langt framme et navn står blant de nylig brukte gir et tillegg.
fn recency(context: &CompletionContext, id: &str) -> u32 {
    context.recent.iter().position(|r| r == id).map_or(0, |i| 15u32.saturating_sub(i as u32))
}

/// Kategoriene som hører naturlig til feltet.
fn at_home(entry: &Entry, field: Field) -> bool {
    use super::Category as C;
    match field {
        Field::Algebra => matches!(entry.category, C::Functions | C::Geometry | C::Algebra),
        Field::Cas => matches!(entry.category, C::Cas | C::Algebra | C::Functions),
        Field::Calculator => matches!(entry.category, C::Functions | C::Probability),
        Field::Sheet => matches!(entry.category, C::Sheet | C::Statistics),
    }
}

/// Et navn brukeren har laget.
struct Own {
    name: String,
    kind: Option<crate::ObjectKind>,
    params: Vec<String>,
}

fn own_names(session: &Session, field: Field) -> Vec<Own> {
    let mut out: Vec<Own> = session
        .construction()
        .objects()
        .map(|o| {
            let params = match &o.definition {
                Definition::Expression(Expr::Assign { params: Some(params), .. }) => params.clone(),
                _ if o.kind == skolecas_geo::ObjectKind::Function => vec!["x".to_owned()],
                _ => Vec::new(),
            };
            Own { name: o.name.clone(), kind: Some(crate::object::kind(o)), params }
        })
        .collect();
    // Det sist lagede først.
    out.reverse();
    if field == Field::Cas {
        for row in document::rows(session.construction()).iter().rev() {
            // `a := 3` eller `f(x) := x^2`.
            let Some((head, _)) = row.input.split_once(":=") else { continue };
            let (name, rest) = head.split_once('(').unwrap_or((head, ""));
            let name = name.trim();
            if name.is_empty() || !name.chars().all(is_word) || out.iter().any(|o| o.name == name) {
                continue;
            }
            let params = rest
                .trim_end()
                .trim_end_matches(')')
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_owned)
                .collect();
            out.push(Own { name: name.to_owned(), kind: None, params });
        }
    }
    if field == Field::Calculator {
        out.push(Own { name: "ans".to_owned(), kind: None, params: Vec::new() });
    }
    out
}

/// Ord som er ferdige slik de står, så Enter ikke skal bytte dem ut.
fn is_finished(word: &str, own: &[Own], field: Field) -> bool {
    const WORDS: &[&str] =
        &["og", "eller", "ikke", "and", "or", "not", "sann", "usann", "true", "false", "ans"];
    let constant = registry::ENTRIES
        .iter()
        .any(|e| e.kind == Kind::Constant && e.all_names().any(|n| n == word));
    // `ab` med a og b definert er et produkt.
    let product = word.chars().count() == MIN_WORD
        && word
            .chars()
            .all(|c| matches!(c, 'x' | 'y') || own.iter().any(|o| o.name.chars().eq([c])));
    let cell = {
        let letters = word.chars().take_while(char::is_ascii_uppercase).count();
        (1..=2).contains(&letters)
            && word.len() > letters
            && word[letters..].chars().all(|c| c.is_ascii_digit())
    };
    let answer = word.strip_prefix("ans").is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
    WORDS.contains(&word)
        || constant
        || product
        || cell
        || (field == Field::Calculator && answer)
        || own.iter().any(|o| o.name == word)
}

/// Teksten som settes inn for en form, med plassholderne i den.
fn insertion(
    name: &str,
    form: &Form,
    kind: Kind,
    called: bool,
    language: Language,
) -> (String, Vec<[usize; 2]>, usize) {
    // Står parentesen der allerede, settes bare navnet inn.
    if kind == Kind::Constant || called {
        return (name.to_owned(), Vec::new(), utf16(name));
    }
    let mut text = format!("{name}(");
    let mut places = Vec::new();
    let options = if form.variadic() {
        None
    } else {
        skolecas_expr::commands::options_after(name, form.named())
    };
    for (i, param) in form.named().iter().enumerate() {
        let param = localize::param(param, language);
        if options == Some(i) {
            text.push_str("; ");
        } else if i > 0 {
            text.push_str(", ");
        }
        let from = utf16(&text);
        // En parameter i anførselstegn er en tekst brukeren skriver mellom dem.
        let quoted = param.strip_prefix('"').and_then(|p| p.strip_suffix('"'));
        match quoted {
            Some(inner) => {
                text.push('"');
                let from = utf16(&text);
                text.push('<');
                text.push_str(inner);
                text.push('>');
                places.push([from, utf16(&text)]);
                text.push('"');
            }
            None => {
                text.push('<');
                text.push_str(param);
                text.push('>');
                places.push([from, utf16(&text)]);
            }
        }
    }
    text.push(')');
    let caret = utf16(&text);
    (text, places, caret)
}

fn suggestions(
    session: &Session,
    word: &str,
    called: bool,
    context: &CompletionContext,
) -> Vec<Suggestion> {
    let query = fold(word);
    let field = context.field;
    let own = own_names(session, field);
    if !context.force && (word.chars().count() < MIN_WORD || is_finished(word, &own, field)) {
        return Vec::new();
    }
    // (poeng, rekkefølge, forslag)
    let mut found: Vec<(u32, (usize, String, usize), Suggestion)> = Vec::new();

    for (age, o) in own.iter().enumerate() {
        let matched =
            if query.is_empty() { Some(60) } else { score(&o.name, &query, word, context.force) };
        let Some(points) = matched else { continue };
        let (insert, placeholders, caret) = if o.params.is_empty() || called {
            (o.name.clone(), Vec::new(), utf16(&o.name))
        } else {
            let params: Vec<&str> = o.params.iter().map(String::as_str).collect();
            call_text(&o.name, &params)
        };
        let label = if o.params.is_empty() {
            o.name.clone()
        } else {
            format!("{}({})", o.name, o.params.join(", "))
        };
        found.push((
            points + 8 + recency(context, &o.name),
            (age, String::new(), 0),
            Suggestion {
                id: o.name.clone(),
                kind: SuggestionKind::Object,
                label,
                description: String::new(),
                insert,
                placeholders,
                caret,
                object_kind: o.kind,
            },
        ));
    }

    for entry in registry::ENTRIES {
        let forms = entry.forms_in(field);
        if forms.is_empty() {
            continue;
        }
        let preferred = entry.preferred(context.language);
        // Navnet brukeren er i ferd med å skrive; det foretrukne vinner ved like treff.
        let best = if query.is_empty() {
            Some((10, preferred))
        } else {
            entry
                .names
                .iter()
                .filter_map(|n| {
                    let points = score(n, &query, word, context.force)?;
                    Some((points * 2 + u32::from(*n == preferred), *n))
                })
                .max_by_key(|(points, _)| *points)
                .map(|(points, n)| (points / 2, n))
        };
        let Some((points, matched)) = best else { continue };
        // Samme navn på et annet språk byttes til det foretrukne bare når begge passer.
        let name = if score(preferred, &query, word, false).is_some() || query.is_empty() {
            preferred
        } else {
            matched
        };
        let home = if at_home(entry, field) { 3 } else { 0 };
        let total = points + home + recency(context, entry.name());
        for (i, form) in forms.into_iter().enumerate() {
            let (insert, placeholders, caret) =
                insertion(name, form, entry.kind, called, context.language);
            let label = signature(name, form, entry.kind, context.language).0;
            let kind = match entry.kind {
                Kind::Command => SuggestionKind::Command,
                Kind::Function => SuggestionKind::Function,
                Kind::Constant => SuggestionKind::Constant,
            };
            found.push((
                total,
                (name.chars().count(), fold(name), i),
                Suggestion {
                    id: entry.name().to_owned(),
                    kind,
                    label,
                    description: entry.description(context.language).to_owned(),
                    insert,
                    placeholders,
                    caret,
                    object_kind: None,
                },
            ));
            if called {
                break;
            }
        }
    }

    // Brukerens egne verktøy hører til algebrafeltet.
    for (order, tool) in session.tools.visible().enumerate() {
        if field != Field::Algebra {
            break;
        }
        let matched = if query.is_empty() {
            Some(40)
        } else {
            score(&tool.name, &query, word, context.force)
        };
        let Some(points) = matched else { continue };
        let params: Vec<&str> = tool.inputs.iter().map(|i| i.name.as_str()).collect();
        let (insert, placeholders, caret) = if called {
            (tool.name.clone(), Vec::new(), utf16(&tool.name))
        } else {
            call_text(&tool.name, &params)
        };
        found.push((
            points + 6 + recency(context, &tool.name),
            (order, fold(&tool.name), 0),
            Suggestion {
                id: tool.name.clone(),
                kind: SuggestionKind::Tool,
                label: format!("{}({})", tool.name, params.join(", ")),
                description: tool.help.clone(),
                insert,
                placeholders,
                caret,
                object_kind: None,
            },
        ));
    }

    found.sort_by(|(a, x, _), (b, y, _)| b.cmp(a).then_with(|| x.cmp(y)));
    found.truncate(if context.force { ASKED } else { SHOWN });
    found.into_iter().map(|(_, _, s)| s).collect()
}

/// Kallet av en egen funksjon, med variablene som plassholdere.
fn call_text(name: &str, params: &[&str]) -> (String, Vec<[usize; 2]>, usize) {
    let form = Form { contexts: 0, params: &[] };
    let (mut text, ..) = insertion(name, &form, Kind::Function, false, Language::default());
    text.pop();
    let mut places = Vec::new();
    for (i, p) in params.iter().enumerate() {
        if i > 0 {
            text.push_str(", ");
        }
        let from = utf16(&text);
        text.push('<');
        text.push_str(p);
        text.push('>');
        places.push([from, utf16(&text)]);
    }
    text.push(')');
    let caret = utf16(&text);
    (text, places, caret)
}

/// En åpen parentes foran markøren.
struct Open {
    bracket: char,
    /// Navnet foran en `(`.
    name: Option<(usize, usize)>,
    commas: usize,
}

/// Parentesene som er åpne ved byteposisjonen `at`, den innerste sist.
fn open_brackets(text: &str, at: usize) -> Vec<Open> {
    let mut stack: Vec<Open> = Vec::new();
    let mut quoted = false;
    let mut escaped = false;
    for (i, c) in text[..at].char_indices() {
        if quoted {
            quoted = escaped || c != '"';
            escaped = c == '\\' && !escaped;
            continue;
        }
        match c {
            '"' => quoted = true,
            '(' | '[' | '{' => {
                let end = text[..i].trim_end().len();
                let start = word_start(text, end);
                let name = (c == '(' && start < end).then_some((start, end));
                stack.push(Open { bracket: c, name, commas: 0 });
            }
            ')' | ']' | '}' => {
                stack.pop();
            }
            // Semikolon skiller argumenter i regnearket.
            ',' | ';' => {
                if let Some(top) = stack.last_mut() {
                    top.commas += 1;
                }
            }
            _ => {}
        }
    }
    stack
}

/// Oppføringene navnet kan stå for i feltet.
fn called_entries(name: &str, field: Field) -> Vec<&'static Entry> {
    let in_field = |e: &&Entry| !e.forms_in(field).is_empty();
    find(name).into_iter().filter(in_field).collect()
}

/// Hintet for en funksjon brukeren selv har laget.
fn own_hint(own: &Own, active: usize) -> SignatureHint {
    let params: Vec<&str> = own.params.iter().map(String::as_str).collect();
    let (call, places, _) = call_text(&own.name, &params);
    // Samme luft innenfor parentesene som i de andre signaturene.
    let open = utf16(&own.name) + 1;
    let inner = &call[own.name.len() + 1..call.len() - 1];
    SignatureHint {
        name: own.name.clone(),
        label: format!("{}( {inner} )", own.name),
        active: active.min(places.len() - 1),
        params: places.iter().map(|[a, b]| [a + 1, b + 1]).filter(|p| p[0] > open).collect(),
        description: String::new(),
        others: 0,
    }
}

fn hint(
    session: &Session,
    text: &str,
    at: usize,
    context: &CompletionContext,
) -> Option<SignatureHint> {
    let stack = open_brackets(text, at);
    let own = own_names(session, context.field);
    // Den nærmeste parentesen som hører til en funksjon eller kommando; `((1, 2), 3)` går utover.
    let mut found = None;
    for open in stack.iter().rev().filter(|o| o.bracket == '(') {
        let Some((start, end)) = open.name else { continue };
        let name = &text[start..end];
        if let Some(function) = own.iter().find(|o| o.name == name && !o.params.is_empty()) {
            return Some(own_hint(function, open.commas));
        }
        if context.field == Field::Algebra
            && let Some(tool) = session.tools.find(name)
        {
            let params = tool.inputs.iter().map(|i| i.name.clone()).collect();
            let function = Own { name: name.to_owned(), kind: None, params };
            let mut hint = own_hint(&function, open.commas);
            hint.description.clone_from(&tool.help);
            return Some(hint);
        }
        // `x(` er som regel multiplikasjon.
        if matches!(name, "x" | "y" | "z") {
            continue;
        }
        let entries = called_entries(name, context.field);
        if !entries.is_empty() {
            found = Some((name, open.commas, entries));
            break;
        }
    }
    let (name, active, entries) = found?;
    let forms: Vec<(&Entry, &Form)> = entries
        .iter()
        .flat_map(|e| e.forms_in(context.field).into_iter().map(move |f| (*e, f)))
        .filter(|(_, f)| !f.params.is_empty())
        .collect();
    // Den første formen med plass til argumentet; ellers den lengste.
    let fits = |f: &Form| f.variadic() || f.named().len() > active;
    let (entry, form) = forms
        .iter()
        .find(|(_, f)| fits(f))
        .or_else(|| forms.iter().max_by_key(|(_, f)| f.params.len()))
        .copied()?;
    let (label, mut params) = signature(name, form, entry.kind, context.language);
    let mut active = active;
    if form.variadic() {
        // De overskytende argumentene hører til «…».
        let end = utf16(&label) - utf16(" )");
        params.push([end - utf16(MORE), end]);
        active = active.min(params.len() - 1);
    }
    Some(SignatureHint {
        name: name.to_owned(),
        label,
        active,
        params,
        description: entry.description(context.language).to_owned(),
        others: forms.len() - 1,
    })
}

pub(super) fn complete(
    session: &Session,
    text: &str,
    caret: usize,
    context: &CompletionContext,
) -> Completion {
    let at = byte_at(text, caret);
    let caret = utf16(&text[..at]);
    let mut out = Completion { from: caret, to: caret, ..Completion::default() };
    if !applies(text, at, context.field) {
        return out;
    }
    out.signature = hint(session, text, at, context);
    if in_string(text, at) {
        return out;
    }
    let start = word_start(text, at);
    let word = &text[start..at];
    // Midt i et ord byttes ingenting ut av seg selv.
    let inside = text[at..].chars().next().is_some_and(is_word);
    // Et tall uten bokstaver etter er ikke et ord som kan fullføres.
    let number = word.is_empty() && text[..at].chars().next_back().is_some_and(is_word);
    if in_placeholder(text, start, at) || number || (inside && !context.force) {
        return out;
    }
    let called = text[at..].starts_with('(');
    out.from = utf16(&text[..start]);
    out.suggestions = suggestions(session, word, called, context);
    out
}

/// Kommandoen markøren står på, eller ellers den den står inne i.
pub(super) fn command_at(text: &str, caret: usize) -> Option<CommandAt> {
    let at = byte_at(text, caret);
    let end = text[at..].find(|c| !is_word(c)).map_or(text.len(), |i| at + i);
    let word = &text[word_start(text, end)..end];
    // Har navnet flere betydninger, vises alle; ellers nøkkelen til oppføringen.
    let named = |name: &str| {
        let name = match find(name).as_slice() {
            [] => return None,
            [only] => only.name(),
            _ => name,
        };
        Some(CommandAt { name: name.to_owned() })
    };
    // `x` alene er variabelen, ikke koordinatfunksjonen.
    let meant = word.chars().count() > 1 || text[end..].starts_with('(');
    if meant
        && !in_string(text, at)
        && let Some(found) = named(word)
    {
        return Some(found);
    }
    open_brackets(text, at)
        .iter()
        .rev()
        .find_map(|open| open.name.and_then(|(start, end)| named(&text[start..end])))
}

/// Bytt ut navnene i et eksempel som brukeren allerede har gitt noe annet, så ingenting
/// overskrives. Returnerer oppsettslinjene og linjen.
#[expect(
    clippy::expect_used,
    reason = "søket går gjennom uendelig mange navn, og bare endelig mange er tatt"
)]
pub(super) fn rename_taken(session: &Session, setup: &[&str], line: &str) -> (Vec<String>, String) {
    let mut taken: Vec<String> = session.construction().objects().map(|o| o.name.clone()).collect();
    let defined: Vec<&str> = setup
        .iter()
        .filter_map(|l| l.split_once('='))
        .map(|(head, _)| head.split('(').next().unwrap_or_default().trim())
        .collect();
    let mut renames: Vec<(String, String)> = Vec::new();
    for name in &defined {
        if !taken.iter().any(|t| t == name) {
            continue;
        }
        let fresh = (1..)
            .map(|n| format!("{name}_{n}"))
            .find(|candidate| !taken.contains(candidate) && !defined.contains(&candidate.as_str()))
            .expect("uendelig mange navn");
        taken.push(fresh.clone());
        renames.push(((*name).to_owned(), fresh));
    }
    let apply = |text: &str| rename(text, &renames);
    (setup.iter().map(|l| apply(l)).collect(), apply(line))
}

/// Bytt hele ord utenfor anførselstegn.
pub(crate) fn rename(text: &str, renames: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    let mut quoted = false;
    while let Some(c) = rest.chars().next() {
        if !quoted && is_word(c) {
            let end = rest.find(|c| !(is_word(c) || c == '\'')).unwrap_or(rest.len());
            let word = &rest[..end];
            let called = rest[end..].starts_with('(');
            let new = renames
                .iter()
                .find(|(old, _)| old == word)
                // `x(B)` er koordinaten, ikke et objekt.
                .filter(|_| !(called && matches!(word, "x" | "y" | "z")))
                .map_or(word, |(_, new)| new.as_str());
            out.push_str(new);
            rest = &rest[end..];
        } else {
            quoted ^= c == '"';
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}
