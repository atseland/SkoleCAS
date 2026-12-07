//! Vokter at kommandoregisteret ([`skolecas_expr::commands`]) er den eneste kilden til
//! kommandonavn: ingen kildefil utenfor det skriver et norsk kommandonavn som en egen streng.
//!
//! De norske og felles skrivemåtene sjekkes. De engelske er ofte like variantnavnene i lagrede
//! filer (`"Root"`, `"Centroid"`), som ikke er kommandonavn.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use skolecas_expr::commands::{COMMANDS, Language};

/// Filene som skriver de samme ordene i en annen betydning (eller ennå har sine egne), og hvilke.
const ALLOWED: &[(&str, &[&str])] = &[
    // Variantnavnet i lagrede filer.
    ("skolecas-geo/src/command.rs", &["Tangent"]),
    // Substantiv i skjermlesertekstene: «Linje», «Sirkel».
    (
        "skolecas-api/src/a11y.rs",
        &["Linje", "Linjestykke", "Mangekant", "Sirkel", "Stråle", "Vektor", "Vinkel"],
    ),
    ("skolecas-api/src/a11y/conic.rs", &["Ellipse", "Sirkel"]),
    // Endelsen på navnet til polylinjen fra Python: `måling` gir `målingLinje`.
    ("skolecas-api/src/python_graphics.rs", &["Linje"]),
    // Knappene i CAS-feltet og avvisningen av tegnekommandoene der.
    (
        "skolecas-api/src/cas_engine.rs",
        &[
            "Deriver",
            "Faktoriser",
            "Integrer",
            "Løs",
            "NLøs",
            "NLøsODE",
            "Numerisk",
            "Retningsfelt",
            "Utvid",
        ],
    ),
    // Operasjonen slik den navngis i feilmeldingene om matriser.
    ("skolecas-cas/src/matrix.rs", &["Determinant", "Invers", "Rang", "Trappeform"]),
    // Modusnavn i eksporten; dokumentlaget avhenger ikke av uttrykkslaget.
    (
        "skolecas-doc/src/export.rs",
        &["Deriver", "Faktoriser", "Integrer", "Løs", "NLøs", "Numerisk", "Utvid"],
    ),
    // Kolonneoverskriften i konstruksjonsforklaringen.
    ("skolecas-api/src/protocol.rs", &["Verdi"]),
    // Filtypen i lagringsdialogen.
    ("src-tauri/src/policy.rs", &["Tekst"]),
];

/// Hjelpeteksten har navnene og parameterordene skrevet ut; dens egne tester holder den i takt
/// med motorene.
const SKIPPED: &[&str] = &[
    "skolecas-expr/src/commands.rs",
    "skolecas-api/src/commands_help/localize.rs",
    "skolecas-api/src/commands_help/registry.rs",
];

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "tests" {
                sources(&path, found);
            }
        } else if path.extension().is_some_and(|e| e == "rs") && name != "tests.rs" {
            found.push(path);
        }
    }
}

/// Strengene i programkoden: uten kommentarer og uten testmodulen nederst.
fn literals(source: &str) -> BTreeSet<String> {
    let code = source.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
    let mut found = BTreeSet::new();
    for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
        let mut chars = line.chars();
        let mut text: Option<String> = None;
        let mut previous = ' ';
        while let Some(c) = chars.next() {
            match (&mut text, c) {
                (None, '/') if previous == '/' => break,
                // Tegnet `'"'` åpner ingen streng.
                (None, '"') if previous != '\'' => text = Some(String::new()),
                (Some(_), '"') => found.extend(text.take()),
                (Some(t), '\\') => t.extend(chars.next()),
                (Some(t), c) => t.push(c),
                (None, _) => {}
            }
            previous = c;
        }
    }
    found
}

#[test]
fn command_names_are_only_written_in_the_table() {
    let checked: BTreeSet<&str> = COMMANDS
        .iter()
        .flat_map(|c| c.names)
        .filter(|n| matches!(n.language, Language::Norwegian | Language::Both))
        .map(|n| n.text)
        .filter(|n| n.chars().next().is_some_and(char::is_uppercase))
        .collect();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates/");
    let root = crates.parent().expect("rotmappen");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(crates).expect("crates/").flatten() {
        sources(&entry.path().join("src"), &mut files);
    }
    sources(&root.join("src-tauri/src"), &mut files);
    assert!(files.len() > 50, "fant bare {} filer", files.len());

    let mut found = BTreeMap::new();
    for path in files {
        let shown = path.to_string_lossy().replace('\\', "/");
        if SKIPPED.iter().any(|s| shown.ends_with(s)) {
            continue;
        }
        let allowed = ALLOWED.iter().find(|(file, _)| shown.ends_with(file)).map(|(_, a)| *a);
        let source = std::fs::read_to_string(&path).expect("kildefil");
        let stray: Vec<String> = literals(&source)
            .into_iter()
            .filter(|l| checked.contains(l.as_str()))
            .filter(|l| !allowed.is_some_and(|a| a.contains(&l.as_str())))
            .collect();
        if !stray.is_empty() {
            let from = shown.rsplit_once("/../").map_or(shown.as_str(), |(_, t)| t);
            found.insert(from.to_owned(), stray);
        }
    }
    assert!(found.is_empty(), "kommandonavn skrevet utenfor registeret: {found:#?}");
}
