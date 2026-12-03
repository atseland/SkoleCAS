//! Eldre filer kunne ha objekter med navnet til en kommando (`Snitt = 3`). Slike navn er nå
//! reservert, så objektene får nytt navn når filen åpnes, og tekstene som viser til dem, skrives
//! om. Et kall av kommandoen (`Snitt(l)`) blir stående.

use std::collections::BTreeSet;

use crate::{ObjectKind, Record, TextRow, is_reserved_command_name};

#[derive(Debug, Clone)]
struct Repair {
    old: String,
    new: String,
    /// En brukerfunksjon: `navn(…)` er et kall av den.
    function: bool,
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
    /// Hvilke av objektene som må få nytt navn.
    pub fn plan<'a>(objects: impl IntoIterator<Item = (&'a str, ObjectKind)>) -> Self {
        let objects: Vec<_> = objects.into_iter().collect();
        let mut taken: BTreeSet<String> = objects.iter().map(|(n, _)| (*n).to_owned()).collect();
        let lists = objects
            .iter()
            .filter(|(_, kind)| *kind == ObjectKind::List)
            .map(|(n, _)| (*n).to_owned())
            .collect();
        let repairs = objects
            .iter()
            .filter(|(name, _)| is_reserved_command_name(name))
            .map(|(name, kind)| {
                let new = (1..)
                    .map(|n| format!("{name}_{n}"))
                    .find(|n| !taken.contains(n))
                    .expect("uendelig mange navn");
                taken.insert(new.clone());
                Repair { old: (*name).to_owned(), new, function: *kind == ObjectKind::Function }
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
        let command = called.is_some_and(|argument| !r.function || self.takes_list(argument));
        if command {
            return word.to_owned();
        }
        format!("{}{}", r.new, &word[base.len()..])
    }

    fn takes_list(&self, argument: &str) -> bool {
        let first = argument.split(|c| !word_part(c)).next().unwrap_or_default();
        argument.starts_with('{') || self.lists.contains(first)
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
