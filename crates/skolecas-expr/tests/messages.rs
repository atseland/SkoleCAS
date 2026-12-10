//! Feilkatalogen mot kildekoden: hver kode motoren kan sende, har tekst på alle språk, og
//! parametrene i teksten er de koden fyller ut.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use skolecas_expr::msg;

const LANGUAGES: [&str; 3] = ["nb", "nn", "en"];

/// Koder uten parametre i selve kallet, fordi mottakeren legger dem til med `with`.
const FILLED_LATER: [&str; 7] = [
    "file.tooManyValues",
    "file.tooManyObjects",
    "file.tooManyRows",
    "file.tooManyCells",
    "file.tooManyTasks",
    "file.headerTooLong",
    "file.answerTooLong",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn catalog(language: &str) -> BTreeMap<String, String> {
    let path = root().join(format!("ui/src/i18n/errors/{language}.json"));
    let text = fs::read_to_string(path).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Navnene i `{navn}` i en tekst.
fn placeholders(template: &str) -> BTreeSet<String> {
    template
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _)| name)
        .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(str::to_owned)
        .collect()
}

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

fn all_sources() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(root().join("crates")).unwrap() {
        let folder = entry.unwrap().path().join("src");
        if folder.is_dir() {
            sources(&folder, &mut found);
        }
    }
    sources(&root().join("src-tauri/src"), &mut found);
    found
}

/// Et kall av `msg!`: koden og navnene på parametrene.
struct Call {
    at: String,
    code: String,
    params: BTreeSet<String>,
}

/// Les argumentene fra etter koden til parentesen lukkes, og gi navnene i `navn = verdi`.
fn parameters(rest: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    let mut argument = String::new();
    let mut take = |argument: &mut String| {
        if let Some((name, value)) = argument.split_once('=')
            && !value.starts_with('=')
        {
            names.insert(name.trim().to_owned());
        }
        argument.clear();
    };
    for c in rest.chars() {
        if quoted {
            quoted = escaped || c != '"';
            escaped = !escaped && c == '\\';
        } else {
            match c {
                '"' => quoted = true,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => break,
                ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    take(&mut argument);
                    continue;
                }
                _ => {}
            }
        }
        argument.push(c);
    }
    take(&mut argument);
    names
}

fn calls() -> Vec<Call> {
    let mut found = Vec::new();
    for path in all_sources() {
        let text = fs::read_to_string(&path).unwrap();
        for (at, _) in text.match_indices("msg!(") {
            let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
            if text[line_start..at].trim_start().starts_with("//") {
                continue;
            }
            let rest = text[at + "msg!(".len()..].trim_start();
            let Some(rest) = rest.strip_prefix('"') else { continue };
            let (code, rest) = rest.split_once('"').unwrap();
            let line = text[..at].matches('\n').count() + 1;
            found.push(Call {
                at: format!("{}:{line}", path.display()),
                code: code.to_owned(),
                params: parameters(rest),
            });
        }
    }
    found
}

#[test]
fn every_language_has_the_same_codes_and_parameters() {
    let nb = catalog("nb");
    assert!(nb.len() > 100, "katalogen er lest");
    for language in LANGUAGES {
        let other = catalog(language);
        let missing: Vec<&String> = nb.keys().filter(|k| !other.contains_key(*k)).collect();
        let extra: Vec<&String> = other.keys().filter(|k| !nb.contains_key(*k)).collect();
        assert!(missing.is_empty() && extra.is_empty(), "{language}: {missing:?} / {extra:?}");
        for (key, template) in &other {
            assert!(key.starts_with("error."), "{language}: {key}");
            assert!(!template.trim().is_empty(), "{language}: {key}");
            assert_eq!(placeholders(template), placeholders(&nb[key]), "{language}: {key}");
        }
    }
}

#[test]
fn every_code_in_the_source_has_a_text_with_the_same_parameters() {
    let nb = catalog("nb");
    let calls = calls();
    assert!(calls.len() > 300, "kildekoden er lest");
    let mut wrong = Vec::new();
    for call in &calls {
        let Some(template) = nb.get(&format!("error.{}", call.code)) else {
            wrong.push(format!("{}: «{}» mangler tekst", call.at, call.code));
            continue;
        };
        let expected = placeholders(template);
        let later = call.params.is_empty() && FILLED_LATER.contains(&call.code.as_str());
        if call.params != expected && !later {
            wrong.push(format!(
                "{}: «{}» fylles ut med {:?}, teksten har {expected:?}",
                call.at, call.code, call.params
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_text_in_the_catalog_is_left_unused() {
    let used: BTreeSet<String> = calls().into_iter().map(|c| format!("error.{}", c.code)).collect();
    let unused: Vec<String> = catalog("nb").into_keys().filter(|k| !used.contains(k)).collect();
    assert!(unused.is_empty(), "{unused:#?}");
}

#[test]
fn a_message_is_shown_in_bokmal_with_its_parts_translated() {
    let message = msg!("unknownName", name = "q");
    assert_eq!(message.to_string(), "Ukjent navn «q».");
    // Ukjente koder vises som de er.
    assert_eq!(skolecas_expr::Message::new("finnes.ikke").to_string(), "finnes.ikke");
}
