//! Deloppgavemerker i CAS (B9 fase 2, `docs/besvarelse.md` P3): en rad med bare `b)` starter
//! deloppgave b, og radene til neste merke hører til den. Merket er vanlig inndata; det tolkes
//! aldri som uttrykk og får ikke svar. Her står regelen for hva som er et merke, grupperingen av
//! radene i en oppgave og neste ledige bokstav.

use serde::Serialize;

use crate::{Session, SurfaceKind};

/// Bokstaven når `input` er et merke: én bokstav a–z (store eller små) og `)`, med mellomrom
/// rundt (skissen `docs/design/besvarelse/p3-merker.html`). Bokstaven gis som liten.
pub(crate) fn marker(input: &str) -> Option<char> {
    let mut chars = input.trim().chars();
    let (letter, paren) = (chars.next()?, chars.next()?);
    (letter.is_ascii_alphabetic() && paren == ')' && chars.next().is_none())
        .then(|| letter.to_ascii_lowercase())
}

/// En rad i en deloppgave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtaskRow {
    pub surface: SurfaceKind,
    /// Radnummeret i loggen på flaten, fra 1.
    pub row: usize,
}

/// En deloppgave: bokstaven og radene som hører til den, 2D-radene før 3D-radene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subtask {
    /// `None` for radene før første merke.
    pub letter: Option<String>,
    pub rows: Vec<SubtaskRow>,
}

/// Radene i oppgaven ordnet etter deloppgave. Radene uten bokstav står først (når det finnes
/// noen), så bokstavene i den rekkefølgen de først står, i 2D og så i 3D. En bokstav uten rader
/// er med. Samme bokstav to ganger i en logg samler radene under den samme deloppgaven. Tomme
/// rader og selve merkene er ikke med.
pub fn group<'a>(logs: impl IntoIterator<Item = (SurfaceKind, Vec<&'a str>)>) -> Vec<Subtask> {
    let mut groups = vec![Subtask { letter: None, rows: Vec::new() }];
    for (surface, inputs) in logs {
        // Hver logg begynner uten bokstav.
        let mut at = 0;
        for (index, input) in inputs.iter().enumerate() {
            if let Some(letter) = marker(input) {
                let letter = Some(letter.to_string());
                at = match groups.iter().position(|g| g.letter == letter) {
                    Some(found) => found,
                    None => {
                        groups.push(Subtask { letter, rows: Vec::new() });
                        groups.len() - 1
                    }
                };
            } else if !input.trim().is_empty() {
                groups[at].rows.push(SubtaskRow { surface, row: index + 1 });
            }
        }
    }
    if groups[0].rows.is_empty() {
        groups.remove(0);
    }
    groups
}

/// Neste merke Alt+D setter inn: bokstaven etter den høyeste som er brukt i oppgaven, `a` når
/// ingen er brukt, og ingen etter `z`.
pub fn next_letter<'a>(inputs: impl IntoIterator<Item = &'a str>) -> Option<char> {
    match inputs.into_iter().filter_map(marker).max() {
        None => Some('a'),
        Some('z') => None,
        Some(last) => Some((last as u8 + 1) as char),
    }
}

/// Deloppgavene i oppgaven og neste ledige merke, for grensesnittet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subtasks {
    pub groups: Vec<Subtask>,
    /// Merket Alt+D setter inn (`"d"`), eller `None` når z er brukt.
    pub next: Option<String>,
}

impl Session {
    /// Inndataene i CAS-loggen på hver flate, 2D først.
    fn row_inputs(&self) -> Vec<(SurfaceKind, Vec<String>)> {
        SurfaceKind::ALL
            .iter()
            .map(|&kind| {
                let rows = self.construction_of(kind).rows();
                (kind, rows.iter().map(|r| r.input.clone()).collect())
            })
            .collect()
    }

    /// Deloppgavene i oppgaven (P3) og neste ledige merke. Leser bare inndataene, så ingen rad
    /// regnes ut.
    pub fn subtasks(&self) -> Subtasks {
        let logs = self.row_inputs();
        let borrowed =
            logs.iter().map(|(kind, inputs)| (*kind, inputs.iter().map(String::as_str).collect()));
        let all = logs.iter().flat_map(|(_, inputs)| inputs.iter().map(String::as_str));
        Subtasks { groups: group(borrowed), next: next_letter(all).map(|c| c.to_string()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers() {
        for (text, letter) in
            [("b)", Some('b')), (" a) ", Some('a')), ("C)", Some('c')), ("z)", Some('z'))]
        {
            assert_eq!(marker(text), letter, "{text}");
        }
        for text in ["b", ")", "ab)", "b))", "b )", "(b)", "1)", "æ)", "b) x", "f(x)", "$1)", ""] {
            assert_eq!(marker(text), None, "{text}");
        }
    }

    fn rows(surface: SurfaceKind, numbers: &[usize]) -> Vec<SubtaskRow> {
        numbers.iter().map(|&row| SubtaskRow { surface, row }).collect()
    }

    #[test]
    fn grouping_follows_the_sketch() {
        use SurfaceKind::{Plane, Space};
        // Som i p3-merker.html: b) to ganger i 2D, og b) i 3D.
        let plane =
            vec!["k := 5", "a)", "f(x) := x^2", "Løs(f(x) = 0)", "b)", "f'(x)", "", "b)", "f(2)"];
        let space = vec!["A := (1, 2, 0)", "b)", "Avstand(A, (0,0,0))", "c)"];
        let groups = group([(Plane, plane), (Space, space)]);
        let letters: Vec<_> = groups.iter().map(|g| g.letter.as_deref()).collect();
        assert_eq!(letters, [None, Some("a"), Some("b"), Some("c")]);
        let mut first = rows(Plane, &[1]);
        first.extend(rows(Space, &[1]));
        assert_eq!(groups[0].rows, first);
        assert_eq!(groups[1].rows, rows(Plane, &[3, 4]));
        let mut b = rows(Plane, &[6, 9]);
        b.extend(rows(Space, &[3]));
        assert_eq!(groups[2].rows, b);
        assert!(groups[3].rows.is_empty(), "en bokstav uten rader er med");
    }

    #[test]
    fn no_unlettered_group_without_rows() {
        let groups = group([(SurfaceKind::Plane, vec!["a)", "x"]), (SurfaceKind::Space, vec![])]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].letter.as_deref(), Some("a"));
        assert!(group([(SurfaceKind::Plane, vec![])]).is_empty());
    }

    #[test]
    fn next_letter_is_after_the_highest() {
        assert_eq!(next_letter([]), Some('a'));
        assert_eq!(next_letter(["x", "a)", "c)"]), Some('d'));
        assert_eq!(next_letter(["B)"]), Some('c'));
        assert_eq!(next_letter(["z)"]), None);
    }
}
