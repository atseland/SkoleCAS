//! Python-kategorien i kommandohjelpen. Innholdet ligger i `ui/src/components/pythonHelp.json`,
//! som også e2e-testen kjører eksemplene fra; den fila er eneste kilde.
//!
//! Python-navnene (`sum`, `min`, `sqrt` …) ligger bevisst utenfor `registry::ENTRIES`: kommandonavn
//! sammenlignes uten hensyn til store og små bokstaver, og de ville kollidert med CAS-kommandoene.
//! De vises bare når hjelpen spør om kategorien `python`, og id-ene har forstavelsen `python:`.

use std::sync::OnceLock;

use serde::Deserialize;
use skolecas_doc::Language;

use super::complete::fold;
use super::{Category, ExampleDto, HelpDto, HelpItem, SignatureDto};

const SOURCE: &str = include_str!("../../../../ui/src/components/pythonHelp.json");

/// Forstavelsen på id-ene til Python-oppføringene.
pub(super) const PREFIX: &str = "python:";

/// Tekst på bokmål, nynorsk og engelsk.
#[derive(Deserialize)]
struct Localized<T> {
    nb: T,
    nn: T,
    en: T,
}

impl<T> Localized<T> {
    fn get(&self, language: Language) -> &T {
        match language {
            Language::Nb => &self.nb,
            Language::Nn => &self.nn,
            Language::En => &self.en,
        }
    }
}

/// Programmet i et eksempel: felles for alle språk, eller ett per språk.
#[derive(Deserialize)]
#[serde(untagged)]
enum Code {
    Shared(Vec<String>),
    Per(Localized<Vec<String>>),
}

#[derive(Deserialize)]
struct Signature {
    label: String,
}

#[derive(Deserialize)]
struct Example {
    code: Code,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    name: String,
    aliases: Vec<String>,
    description: Localized<String>,
    signatures: Vec<Signature>,
    examples: Vec<Example>,
}

#[derive(Deserialize)]
struct Source {
    entries: Vec<Entry>,
}

#[expect(
    clippy::expect_used,
    reason = "pythonHelp.json er bakt inn med include_str og skrives av oss"
)]
fn entries() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        serde_json::from_str::<Source>(SOURCE).expect("pythonHelp.json er gyldig").entries
    })
}

/// Oppføringen som har denne id-en (med forstavelsen), eller et av navnene.
fn lookup(id: &str) -> Option<&'static Entry> {
    let bare = id.strip_prefix(PREFIX)?;
    entries().iter().find(|e| e.id == bare).or_else(|| {
        entries().iter().find(|e| e.name == bare || e.aliases.iter().any(|a| a == bare))
    })
}

pub(super) fn is_id(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// Full hjelp for en Python-oppføring; tom liste hvis den ikke finnes.
pub(super) fn help(id: &str, language: Language) -> Vec<HelpDto> {
    let Some(entry) = lookup(id) else { return Vec::new() };
    vec![HelpDto {
        id: format!("{PREFIX}{}", entry.id),
        name: entry.name.clone(),
        aliases: entry.aliases.clone(),
        category: Category::Python,
        description: entry.description.get(language).clone(),
        signatures: entry
            .signatures
            .iter()
            .map(|s| SignatureDto { label: s.label.clone(), fields: Vec::new() })
            .collect(),
        // `line` er hele programmet, med linjeskift; eksemplene settes inn i Python-editoren.
        examples: entry
            .examples
            .iter()
            .enumerate()
            .map(|(index, e)| ExampleDto {
                index,
                line: match &e.code {
                    Code::Shared(lines) => lines.join("\n"),
                    Code::Per(per) => per.get(language).join("\n"),
                },
                setup: Vec::new(),
                fields: Vec::new(),
            })
            .collect(),
    }]
}

/// Hvor godt oppføringen treffer søket (`query` er brettet); `None` når den ikke treffer.
fn score(entry: &Entry, query: &str, language: Language) -> Option<u32> {
    if query.is_empty() {
        return Some(0);
    }
    let names = std::iter::once(&entry.name).chain(&entry.aliases).map(|n| fold(n));
    let best = names
        .flat_map(|n| {
            // `math.sqrt` skal også treffes av «sqrt».
            let last = n.rsplit('.').next().unwrap_or(&n).to_owned();
            [n, last]
        })
        .filter_map(|n| match () {
            () if n == query => Some(100),
            () if n.starts_with(query) => Some(80),
            () if n.contains(query) => Some(60),
            () => None,
        })
        .max();
    best.or_else(|| fold(entry.description.get(language)).contains(query).then_some(20))
}

/// Oppføringene som treffer søket, de beste først, ellers i rekkefølgen i fila.
pub(super) fn list(query: &str, language: Language) -> Vec<HelpItem> {
    let query = fold(query.trim());
    let mut found: Vec<(u32, &Entry)> =
        entries().iter().filter_map(|e| Some((score(e, &query, language)?, e))).collect();
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    found
        .into_iter()
        .map(|(_, e)| HelpItem {
            id: format!("{PREFIX}{}", e.id),
            name: e.name.clone(),
            category: Category::Python,
            description: e.description.get(language).clone(),
            group: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_exists_in_all_languages() {
        for entry in entries() {
            for language in Language::ALL {
                assert!(!entry.description.get(language).trim().is_empty(), "{}", entry.id);
                for example in &entry.examples {
                    let code = match &example.code {
                        Code::Shared(lines) => lines,
                        Code::Per(per) => per.get(language),
                    };
                    assert!(code.iter().any(|l| !l.trim().is_empty()), "{}", entry.id);
                }
            }
            assert!(!entry.signatures.is_empty() && !entry.examples.is_empty(), "{}", entry.id);
        }
        assert!(entries().len() >= 40);
    }
}
