//! Tekster med verdier: `"Areal = %Areal(t)"`. Etter `%` står et navn, eventuelt med en parentes
//! (`%a`, `%A`, `%x(A)`, `%Avstand(A, B)`); `%%` er et vanlig prosenttegn, og et `%` som ikke
//! kan leses som en verdi, står slik det er skrevet.
//!
//! Objektene verdiene bygger på, er foreldre til teksten, så den følger dem, og navnebytte når inn
//! i teksten. Tallene formateres av den som viser teksten.

use std::collections::BTreeSet;

use skolecas_expr::{Expr, ParseContext, eval_f64, parse_with};

use crate::construction::{State, parse_context};
use crate::expression::{self, GeoEnv};
use crate::{Construction, ObjectId};

/// En del av en tekst slik den skal vises.
#[derive(Debug, Clone, PartialEq)]
pub enum TextPiece {
    Literal(String),
    /// Et objekt referert med navnet.
    Object(ObjectId),
    /// Verdien av et uttrykk; `NaN` når det er udefinert.
    Number(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Segment<'a> {
    Literal(&'a str),
    /// Uttrykket etter `%`.
    Reference(&'a str),
}

/// Lengden i byte av navnet først i `s`, med indeks i klammer og merketegn.
fn name_length(s: &str) -> usize {
    if !s.starts_with(char::is_alphabetic) {
        return 0;
    }
    let mut braces = 0;
    for (i, c) in s.char_indices() {
        match c {
            '{' if s[..i].ends_with('_') => braces += 1,
            '}' if braces > 0 => braces -= 1,
            c if braces > 0 || c.is_alphanumeric() || c == '_' || c == '\'' => {}
            _ => return i,
        }
    }
    s.len()
}

/// Lengden av parentesen først i `s`, med innholdet; 0 når den ikke lukkes.
fn group_length(s: &str) -> usize {
    if !s.starts_with('(') {
        return 0;
    }
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    0
}

fn split(template: &str) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    let mut plain = 0;
    let mut at = 0;
    while let Some(found) = template[at..].find('%') {
        let sign = at + found;
        let rest = &template[sign + 1..];
        if rest.starts_with('%') {
            out.push(Segment::Literal(&template[plain..=sign]));
            at = sign + 2;
            plain = at;
            continue;
        }
        let name = name_length(rest);
        if name == 0 {
            at = sign + 1;
            continue;
        }
        let length = name + group_length(&rest[name..]);
        out.push(Segment::Literal(&template[plain..sign]));
        out.push(Segment::Reference(&rest[..length]));
        at = sign + 1 + length;
        plain = at;
    }
    out.push(Segment::Literal(&template[plain..]));
    out.retain(|s| *s != Segment::Literal(""));
    out
}

fn context(state: &State) -> ParseContext {
    parse_context(state.objects.values().map(|o| (o.name.as_str(), o.kind)))
}

/// Verdien en henvisning står for, og objektene den bygger på. `None` når den ikke kan leses.
fn resolve(state: &State, ctx: &ParseContext, source: &str) -> Option<(Expr, Vec<ObjectId>)> {
    let mut own = ctx.clone();
    crate::sheet::define_cells(&mut own, source);
    let expr = parse_with(source, &own).ok()?;
    if let Expr::Symbol(name) = &expr
        && let Ok(object) = state.by_name(name)
    {
        return Some((expr, vec![object.id]));
    }
    let checked = expression::check_numeric(state, &expr).ok()?;
    Some((expr, checked.parents))
}

/// Objektene verdiene i teksten bygger på.
pub(crate) fn parents(state: &State, template: &str, out: &mut BTreeSet<ObjectId>) {
    let segments = split(template);
    if !segments.iter().any(|s| matches!(s, Segment::Reference(_))) {
        return;
    }
    let ctx = context(state);
    for segment in segments {
        if let Segment::Reference(source) = segment
            && let Some((_, found)) = resolve(state, &ctx, source)
        {
            out.extend(found);
        }
    }
}

/// Hva et navn i en henvisning skal bli.
pub(crate) enum Renamed {
    Keep,
    To(String),
    /// Det navnet sto for, finnes ikke lenger; henvisningen blir et spørsmålstegn.
    Gone,
}

/// Teksten etter at navnene i henvisningene er byttet, alle samtidig: `change` får hvert navn
/// slik det sto, uten merketegn.
pub(crate) fn rewrite_names(template: &str, change: &dyn Fn(&str) -> Renamed) -> String {
    // `None` når et navn i henvisningen er borte.
    let renamed = |source: &str| {
        let mut out = String::new();
        let mut rest = source;
        while let Some(c) = rest.chars().next() {
            let length = name_length(rest);
            if length == 0 {
                out.push(c);
                rest = &rest[c.len_utf8()..];
                continue;
            }
            let word = &rest[..length];
            // `f'` følger funksjonen `f`.
            let base = word.trim_end_matches('\'');
            match change(base) {
                Renamed::Keep => out.push_str(word),
                Renamed::To(new) => {
                    out.push_str(&new);
                    out.push_str(&word[base.len()..]);
                }
                Renamed::Gone => return None,
            }
            rest = &rest[length..];
        }
        Some(out)
    };
    let mut out = String::new();
    let mut at = 0;
    for segment in split(template) {
        if let Segment::Reference(source) = segment {
            // Henvisningene ligger inne i `template`, så plassen kan regnes ut av pekerne.
            let start = source.as_ptr() as usize - template.as_ptr() as usize;
            match renamed(source) {
                Some(new) => {
                    out.push_str(&template[at..start]);
                    out.push_str(&new);
                }
                // Prosenttegnet foran går også.
                None => {
                    out.push_str(&template[at..start - 1]);
                    out.push('?');
                }
            }
            at = start + source.len();
        }
    }
    out.push_str(&template[at..]);
    out
}

/// Teksten etter at objektet `old` har fått navnet `new`.
pub(crate) fn rename(template: &str, old: &str, new: &str) -> String {
    rewrite_names(template, &|name| match name == old {
        true => Renamed::To(new.to_owned()),
        false => Renamed::Keep,
    })
}

/// Navnene henvisningene i teksten bruker.
pub(crate) fn names(template: &str) -> Vec<String> {
    let found = std::cell::RefCell::new(Vec::new());
    rewrite_names(template, &|name| {
        found.borrow_mut().push(name.to_owned());
        Renamed::Keep
    });
    found.into_inner()
}

impl Construction {
    /// Delene av en tekst, med verdiene slik de er nå.
    pub fn text_pieces(&self, template: &str) -> Vec<TextPiece> {
        let segments = split(template);
        let wanted = segments.iter().any(|s| matches!(s, Segment::Reference(_)));
        let ctx = wanted.then(|| context(&self.state));
        segments
            .into_iter()
            .map(|segment| match segment {
                Segment::Literal(text) => TextPiece::Literal(text.to_owned()),
                Segment::Reference(source) => {
                    let found = ctx.as_ref().and_then(|ctx| resolve(&self.state, ctx, source));
                    match found {
                        Some((Expr::Symbol(name), _)) if self.state.by_name(&name).is_ok() => {
                            let id = self.state.by_name(&name).map(|o| o.id);
                            id.map_or_else(
                                |_| TextPiece::Literal(format!("%{source}")),
                                TextPiece::Object,
                            )
                        }
                        Some((expr, _)) => TextPiece::Number(
                            eval_f64(&expr, &GeoEnv::new(&self.state)).unwrap_or(f64::NAN),
                        ),
                        None => TextPiece::Literal(format!("%{source}")),
                    }
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_found_and_percent_signs_left_alone() {
        use Segment::{Literal, Reference};
        assert_eq!(
            split("Areal = %Areal(t)!"),
            [Literal("Areal = "), Reference("Areal(t)"), Literal("!"),]
        );
        assert_eq!(split("%a%B_{12}"), [Reference("a"), Reference("B_{12}")]);
        assert_eq!(split("50 % og 100%% %"), [Literal("50 % og 100%"), Literal(" %")]);
        assert_eq!(split("%f(g(x), 1) (a)"), [Reference("f(g(x), 1)"), Literal(" (a)")]);
        assert_eq!(rename("a: %a + %Areal(a) %ab 2%a'", "a", "k"), "a: %k + %Areal(k) %ab 2%k'");
    }

    #[test]
    fn texts_follow_and_survive_renaming() {
        let mut c = Construction::new();
        let mut input = |text: &str| {
            let expr = c.parse(text).unwrap();
            c.input(expr).unwrap()[0]
        };
        input("A = (0, 0)");
        let b = input("B = (4, 0)");
        input("C = (0, 3)");
        let t = input("t = Mangekant(A, B, C)");
        let text = input("T = Tekst(\"Areal %Areal(t), %B og %ukjent\", (1, 1))");
        assert_eq!(c.get(text).unwrap().parents(), [b, t]);
        let pieces = c.text_pieces("%Areal(t)|%B|%ukjent");
        assert_eq!(pieces[0], TextPiece::Number(6.0));
        assert_eq!(pieces[2], TextPiece::Object(b));
        assert_eq!(pieces[4], TextPiece::Literal("%ukjent".to_owned()));
        c.rename(t, "trekant").unwrap();
        let written = skolecas_expr::to_text(&c.definition_expr(text).unwrap());
        assert!(written.contains("%Areal(trekant)"), "{written}");
        c.delete(b).unwrap();
        assert!(c.get(text).is_none());
    }
}
