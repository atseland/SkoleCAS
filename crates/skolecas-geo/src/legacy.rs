//! Eldre filer kunne ha objekter med navnet til en kommando (`Snitt = 3`). Slike navn er nå
//! reservert, så objektene får nytt navn når filen åpnes, og tekstene som viser til dem, skrives
//! om. Et kall av kommandoen (`Snitt(l)`) blir stående; har filen en funksjon med samme navn,
//! kjennes kommandoen på antall argumenter eller på at den får en liste.

use std::collections::BTreeSet;

use crate::{ObjectKind, Record, TextRow, is_reserved_command_name};

#[derive(Debug, Clone)]
struct Repair {
    old: String,
    new: String,
    /// En brukerfunksjon med så mange variabler: `navn(…)` er et kall av den.
    parameters: Option<usize>,
}

/// Navnebyttene en lagret konstruksjon trenger.
#[derive(Debug, Clone, Default)]
pub struct NameRepairs {
    repairs: Vec<Repair>,
    /// Listene, så et kommandokall på en liste kjennes fra et kall av en funksjon med samme navn.
    lists: BTreeSet<String>,
}

fn word_start(c: char) -> bool {
    c.is_alphabetic()
}

fn word_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

impl NameRepairs {
    /// Hvilke av objektene (navn, type og lagret definisjon) som må få nytt navn.
    #[expect(
        clippy::expect_used,
        reason = "søket går gjennom uendelig mange navn, og bare endelig mange er tatt"
    )]
    pub fn plan<'a>(objects: impl IntoIterator<Item = (&'a str, ObjectKind, &'a str)>) -> Self {
        let objects: Vec<_> = objects.into_iter().collect();
        let mut taken: BTreeSet<String> = objects.iter().map(|(n, ..)| (*n).to_owned()).collect();
        let lists = objects
            .iter()
            .filter(|(_, kind, _)| *kind == ObjectKind::List)
            .map(|(n, ..)| (*n).to_owned())
            .collect();
        // Ett bytte per navn: to objekter med samme navn avvises uansett ved lasting, og et søk
        // etter ledig navn for hvert av dem ville tatt kvadratisk tid.
        let mut planned = BTreeSet::new();
        let repairs = objects
            .iter()
            .filter(|(name, ..)| is_reserved_command_name(name) && planned.insert(*name))
            .map(|(name, kind, definition)| {
                let new = (1..)
                    .map(|n| format!("{name}_{n}"))
                    .find(|n| !taken.contains(n))
                    .expect("uendelig mange navn");
                taken.insert(new.clone());
                let parameters =
                    (*kind == ObjectKind::Function).then(|| parameter_count(name, definition));
                Repair { old: (*name).to_owned(), new, parameters }
            })
            .collect();
        NameRepairs { repairs, lists }
    }

    pub fn is_empty(&self) -> bool {
        self.repairs.is_empty()
    }

    /// Navnet objektet `name` har etter reparasjonen.
    pub fn name(&self, name: &str) -> String {
        self.repairs
            .iter()
            .find(|r| r.old == name)
            .map_or_else(|| name.to_owned(), |r| r.new.clone())
    }

    /// En definisjon, et argument, et vilkår, en CAS-rad eller en celleformel med de nye navnene.
    pub fn text(&self, text: &str) -> String {
        if self.is_empty() {
            return text.to_owned();
        }
        let mut out = String::new();
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            if c == '"' {
                let end = closing_quote(rest);
                // Henvisningene `%navn` i teksten.
                let mut template = rest[..end].to_owned();
                for r in &self.repairs {
                    template = crate::text::rename(&template, &r.old, &r.new);
                }
                out.push_str(&template);
                rest = &rest[end..];
            } else if word_start(c) {
                let end = rest.find(|c| !word_part(c)).unwrap_or(rest.len());
                let (word, after) = rest.split_at(end);
                out.push_str(&self.word(word, after));
                rest = after;
            } else {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
        out
    }

    fn word(&self, word: &str, after: &str) -> String {
        // `f'` følger funksjonen `f`.
        let base = word.trim_end_matches('\'');
        let Some(r) = self.repairs.iter().find(|r| r.old == base) else {
            return word.to_owned();
        };
        let called = after.trim_start().strip_prefix('(').map(str::trim_start);
        let command = called.is_some_and(|argument| match r.parameters {
            None => true,
            Some(n) => self.takes_list(argument) || argument_count(argument) != n,
        });
        if command {
            return word.to_owned();
        }
        format!("{}{}", r.new, &word[base.len()..])
    }

    fn takes_list(&self, argument: &str) -> bool {
        let first = argument.split(|c| !word_part(c)).next().unwrap_or_default();
        argument.starts_with(['{', '[']) || self.lists.contains(first)
    }

    /// En celleformel med de nye navnene. Der er et cellenavn som `R2` cellen, også når et objekt
    /// hadde navnet, så det skal stå.
    pub fn formula(&self, text: &str) -> String {
        let repairs = self.repairs.iter().filter(|r| crate::sheet::cell_name(&r.old).is_none());
        NameRepairs { repairs: repairs.cloned().collect(), lists: self.lists.clone() }.text(text)
    }

    pub(crate) fn records(&self, records: &[Record]) -> Vec<Record> {
        records
            .iter()
            .map(|r| Record {
                name: self.name(&r.name),
                definition: self.text(&r.definition),
                args: r.args.iter().map(|a| self.text(a)).collect(),
                ..r.clone()
            })
            .collect()
    }

    pub(crate) fn rows(&self, rows: Vec<TextRow>) -> Vec<TextRow> {
        rows.into_iter().map(|r| TextRow { input: self.text(&r.input), ..r }).collect()
    }
}

/// Antall variabler i `navn(x, y) = …`; en funksjon lagret uten variabelliste har én.
fn parameter_count(name: &str, definition: &str) -> usize {
    definition
        .strip_prefix(name)
        .and_then(|rest| rest.trim_start().strip_prefix('('))
        .map_or(1, argument_count)
}

/// Antall argumenter i et kall, gitt teksten etter den åpnende parentesen.
fn argument_count(inside: &str) -> usize {
    let (mut depth, mut count) = (0usize, 1);
    for c in inside.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => count += 1,
            _ => {}
        }
    }
    count
}

/// Lengden av teksten i anførselstegn først i `text`, med begge tegnene.
fn closing_quote(text: &str) -> usize {
    let mut escaped = false;
    for (i, c) in text.char_indices().skip(1) {
        match c {
            '"' if !escaped => return i + 1,
            '\\' => escaped = !escaped,
            _ => escaped = false,
        }
    }
    text.len()
}
