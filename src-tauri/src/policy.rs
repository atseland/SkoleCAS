//! Filtypene i filvelgerne, uten vindu og app, så de kan prøves for seg. Eksamensreglene, også for
//! vinduet, ligger i motoren (`skolecas_api::exam_policy`).

use std::path::Path;

use skolecas_api::Language;

/// Navn og endelser i en filvelger.
pub(crate) type Filter = (&'static str, &'static [&'static str]);

pub(crate) const FILTER: Filter = ("SkoleCAS", &["skcas"]);
pub(crate) fn tool_filter(language: Language) -> Filter {
    (language.pick("SkoleCAS-verktøy", "SkoleCAS-verktøy", "SkoleCAS tools"), &["skverktøy"])
}
pub(crate) const CSV_FILTER: Filter = ("CSV", &["csv", "tsv", "txt"]);
/// Programmet og filene ved siden av det i Python-delappen.
pub(crate) const PYTHON_FILTER: Filter = ("Python", &["py", "csv", "txt", "tsv", "json", "dat"]);

/// Filtypen i lagredialogen, etter endelsen på det foreslåtte navnet.
pub(crate) fn filter(suggested: &str, language: Language) -> Filter {
    match Path::new(suggested).extension().and_then(|e| e.to_str()) {
        Some("svg") => ("SVG", &["svg"]),
        Some("png") => ("PNG", &["png"]),
        Some("md") => ("Markdown", &["md"]),
        Some("pdf") => ("PDF", &["pdf"]),
        Some("csv") => ("CSV", &["csv"]),
        Some("py") => ("Python", &["py"]),
        Some("tsv") => ("TSV", &["tsv"]),
        Some("json") => ("JSON", &["json"]),
        Some("dat") => ("DAT", &["dat"]),
        Some("txt") => (language.pick("Tekst", "Tekst", "Text"), &["txt"]),
        Some("gif") => ("GIF", &["gif"]),
        Some("zip") => ("Zip", &["zip"]),
        Some("skverktøy") => tool_filter(language),
        _ => FILTER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_follows_the_suggested_name() {
        for (name, extension) in [
            ("a.skcas", "skcas"),
            ("a.svg", "svg"),
            ("a.png", "png"),
            ("a.md", "md"),
            ("a.pdf", "pdf"),
            ("a.csv", "csv"),
            ("a.py", "py"),
            ("a.tsv", "tsv"),
            ("a.json", "json"),
            ("a.dat", "dat"),
            ("a – eksamenslogg.txt", "txt"),
            ("a.gif", "gif"),
            ("a.zip", "zip"),
            ("verktøy.skverktøy", "skverktøy"),
            ("uten endelse", "skcas"),
        ] {
            assert_eq!(filter(name, Language::Nb).1, [extension], "{name}");
        }
    }

    #[test]
    fn the_filter_names_follow_the_language() {
        assert_eq!(filter("a.txt", Language::Nb).0, "Tekst");
        assert_eq!(filter("a.txt", Language::En).0, "Text");
        assert_eq!(filter("v.skverktøy", Language::En).0, "SkoleCAS tools");
        assert_eq!(tool_filter(Language::Nn).0, "SkoleCAS-verktøy");
    }
}
