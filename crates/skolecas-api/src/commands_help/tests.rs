use std::collections::BTreeSet;

use super::registry::ENTRIES;
use super::*;
use crate::{CalcResult, CasMode, CasResult, CasStatus, Engines, InputResult};

/// Skrivemåten en motor sammenligner med.
fn exact(name: &str) -> String {
    name.to_owned()
}

fn lower(name: &str) -> String {
    name.to_lowercase()
}

type Rule = fn(&str) -> String;

/// Navnene hver motor tolker, med hvordan den sammenligner dem.
fn engines() -> Vec<(&'static str, Rule, Vec<&'static str>)> {
    vec![
        ("geometri", exact as Rule, skolecas_geo::engine_command_names().collect()),
        ("fordelinger", exact, skolecas_num::distribution_command_names().collect()),
        ("innebygde funksjoner", exact, skolecas_expr::builtin_function_names().collect()),
        ("konstanter", exact, skolecas_expr::constant_names().collect()),
        ("CAS", lower, skolecas_cas::command_names().collect()),
        ("regneark", lower, skolecas_geo::spreadsheet::function_names().collect()),
    ]
}

#[test]
fn every_name_the_engines_dispatch_is_documented() {
    let mut missing = Vec::new();
    for (engine, rule, names) in engines() {
        let documented: BTreeSet<String> =
            ENTRIES.iter().flat_map(Entry::all_names).map(rule).collect();
        missing
            .extend(names.iter().filter(|n| !documented.contains(&rule(n))).map(|n| (engine, *n)));
    }
    assert!(missing.is_empty(), "mangler i registeret: {missing:?}");
}

#[test]
fn every_documented_name_is_dispatched_by_an_engine() {
    // Tegnene leses av leksikalanalysen som konstantene.
    const SYMBOLS: [&str; 2] = ["π", "∞"];
    let engines = engines();
    let unknown: Vec<&str> = ENTRIES
        .iter()
        .flat_map(Entry::all_names)
        .filter(|name| !SYMBOLS.contains(name))
        .filter(|name| {
            !engines.iter().any(|(_, rule, names)| names.iter().any(|n| rule(n) == rule(name)))
        })
        .collect();
    assert!(unknown.is_empty(), "ingen motor tolker: {unknown:?}");
}

#[test]
fn entries_are_complete() {
    let mut names = BTreeSet::new();
    for entry in ENTRIES {
        assert!(names.insert(entry.name()), "{} står to ganger", entry.name());
        assert!(entry.text.iter().all(|t| !t.is_empty()), "{}", entry.name());
        assert!(!entry.forms.is_empty(), "{}", entry.name());
        assert!((1..=3).contains(&entry.examples.len()), "{}", entry.name());
        for example in entry.examples {
            assert_ne!(example.contexts, 0);
            assert_eq!(
                example.contexts & !entry.contexts(),
                0,
                "{}: eksempelet {} står i et felt ingen signatur gjelder",
                entry.name(),
                example.line
            );
        }
    }
}

fn session() -> Session {
    Session::with_engines(Engines::symbolic())
}

/// Kjør et eksempel i et felt; `Err` forteller hva som gikk galt. `alias` skrives i stedet for
/// oppføringens navn.
fn run(entry: &Entry, index: usize, field: Field, alias: Option<&str>) -> Result<(), String> {
    let mut s = session();
    let prepared = s.prepare_example(entry.name(), index, field)?;
    assert_eq!(prepared.field, field);
    let line = match alias {
        Some(alias) => spelled(entry, &prepared.line, alias),
        None => prepared.line,
    };
    match field {
        Field::Algebra => match s.eval_input(&line) {
            InputResult::Ok { object } => match object.error {
                None if object.decimal_value.as_ref().is_none_or(|v| v.text != "?") => Ok(()),
                _ => Err(format!("{object:?}")),
            },
            error => Err(format!("{error:?}")),
        },
        Field::Cas => match s.cas_eval(1, &line, CasMode::Exact) {
            CasResult::Ok { row } if row.status == CasStatus::Ok && row.error.is_none() => Ok(()),
            other => Err(format!("{other:?}")),
        },
        Field::Calculator => match s.calculate(&line, false, &[]) {
            // Et svar som bare gjentar kallet, er ikke regnet ut.
            CalcResult::Ok { answer }
                if !line.split_once('(').is_some_and(|(head, _)| {
                    answer.decimal.text.starts_with(&format!("{head}("))
                }) =>
            {
                Ok(())
            }
            other => Err(format!("{other:?}")),
        },
        Field::Sheet => {
            s.sheet_set("A1", &format!("={line}")).map_err(|e| format!("{e:?}"))?;
            let cell = s.sheet_cell("A1").map_err(|e| format!("{e:?}"))?;
            let shown = serde_json::to_value(&cell).map_err(|e| e.to_string())?;
            if shown["kind"] == "number" { Ok(()) } else { Err(shown.to_string()) }
        }
    }
}

/// Linjen med et annet av oppføringens navn.
fn spelled(entry: &Entry, line: &str, alias: &str) -> String {
    match entry.kind {
        Kind::Constant => line.replace(entry.name(), alias),
        _ => line.replace(&format!("{}(", entry.name()), &format!("{alias}(")),
    }
}

#[test]
fn every_example_runs_in_every_field_it_claims() {
    let mut failures = Vec::new();
    for entry in ENTRIES {
        for (index, example) in entry.examples.iter().enumerate() {
            for field in Field::in_mask(example.contexts) {
                if let Err(why) = run(entry, index, field, None) {
                    failures.push(format!("{field:?} {}: {why}", example.line));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} feil:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn every_field_a_signature_claims_has_an_example() {
    let unproven: Vec<_> = ENTRIES
        .iter()
        .filter_map(|e| {
            let shown = e.examples.iter().fold(0, |mask, x| mask | x.contexts);
            (shown != e.contexts()).then(|| (e.name(), Field::in_mask(e.contexts() & !shown)))
        })
        .collect();
    assert!(unproven.is_empty(), "felt uten eksempel: {unproven:?}");
}

/// Alle navn som foreslås, må virke der oppføringen sier den virker.
#[test]
fn every_suggested_alias_works_in_the_same_fields() {
    let mut failures = Vec::new();
    for entry in ENTRIES {
        for alias in &entry.names[1..] {
            for (index, example) in entry.examples.iter().enumerate() {
                if spelled(entry, example.line, alias) == example.line {
                    continue;
                }
                for field in Field::in_mask(example.contexts) {
                    if run(entry, index, field, Some(alias)).is_err() {
                        failures.push(format!("{field:?} {alias}: {}", example.line));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} feil:\n{}", failures.len(), failures.join("\n"));
}

fn context(field: Field) -> CompletionContext {
    CompletionContext { field, ..Default::default() }
}

/// Forslagene når markøren står sist.
fn at_end(s: &Session, text: &str, context: &CompletionContext) -> Completion {
    s.complete(text, utf16(text), context)
}

fn labels(completion: &Completion) -> Vec<&str> {
    completion.suggestions.iter().map(|x| x.label.as_str()).collect()
}

fn part(text: &str, at: [usize; 2]) -> String {
    String::from_utf16(&text.encode_utf16().collect::<Vec<_>>()[at[0]..at[1]]).unwrap()
}

#[test]
fn a_prefix_suggests_the_command_with_placeholders_in_utf16() {
    let s = session();
    let c = at_end(&s, "Lø", &context(Field::Algebra));
    assert_eq!((c.from, c.to), (0, 2));
    let first = &c.suggestions[0];
    assert_eq!(first.label, "Løs( <Likning>, <Variabel> )");
    assert_eq!(first.insert, "Løs(<Likning>, <Variabel>)");
    let places: Vec<_> = first.placeholders.iter().map(|p| part(&first.insert, *p)).collect();
    assert_eq!(places, ["<Likning>", "<Variabel>"]);
    // Stor forbokstav gir kommandoene først, liten funksjonene.
    assert_eq!(at_end(&s, "Si", &context(Field::Algebra)).suggestions[0].id, "Sirkel");
    assert_eq!(at_end(&s, "si", &context(Field::Algebra)).suggestions[0].id, "sin");
    // Uten æ, ø og å går det også.
    assert_eq!(at_end(&s, "los", &context(Field::Algebra)).suggestions[0].id, "Løs");
    // Ordet midt i et uttrykk, etter et tall og etter æøå.
    let c = at_end(&s, "å + 2sq", &context(Field::Algebra));
    assert_eq!((c.from, c.to), (5, 7));
    assert_eq!(c.suggestions[0].insert, "sqrt(<Tall>)");
}

#[test]
fn english_interface_inserts_english_names() {
    let s = session();
    let english = CompletionContext { language: Language::En, ..context(Field::Algebra) };
    assert_eq!(at_end(&s, "Mid", &english).suggestions[0].insert, "Midpoint(<Punkt>, <Punkt>)");
    assert_eq!(
        at_end(&s, "Mid", &context(Field::Algebra)).suggestions[0].insert,
        "Midtpunkt(<Punkt>, <Punkt>)"
    );
    // Den som skriver det engelske navnet, får det også på norsk grensesnitt.
    assert_eq!(
        at_end(&s, "Solv", &context(Field::Algebra)).suggestions[0].insert,
        "Solve(<Likning>, <Variabel>)"
    );
}

#[test]
fn own_objects_are_suggested_and_finished_words_left_alone() {
    let mut s = session();
    for input in ["areal1 := 3", "volumfunksjon(r) := r^3", "a = 1", "b = 2"] {
        assert!(matches!(s.eval_input(input), InputResult::Ok { .. }), "{input}");
    }
    let algebra = context(Field::Algebra);
    let c = at_end(&s, "2 + are", &algebra);
    assert_eq!(c.suggestions[0].kind, SuggestionKind::Object);
    assert_eq!(c.suggestions[0].insert, "areal1");
    assert_eq!(at_end(&s, "volumf", &algebra).suggestions[0].insert, "volumfunksjon(<r>)");
    let own = at_end(&s, "volumfunksjon(", &algebra).signature.unwrap();
    assert_eq!(own.label, "volumfunksjon( <r> )");
    // Enter skal sende inn det som allerede er ferdig skrevet.
    for text in ["x + pi", "areal1", "ab", "a og", "A1", "b = 2", "Løs(x^2 = 4)", "a + "] {
        assert!(at_end(&s, text, &algebra).suggestions.is_empty(), "{text}");
    }
    let forced = CompletionContext { force: true, ..algebra.clone() };
    assert!(!at_end(&s, "a + ", &forced).suggestions.is_empty());
    assert!(labels(&at_end(&s, "pi", &forced)).contains(&"pi"));
}

#[test]
fn fuzzy_matches_need_to_be_asked_for_and_recent_choices_come_first() {
    let s = session();
    let algebra = context(Field::Algebra);
    assert!(at_end(&s, "nlpkt", &algebra).suggestions.is_empty());
    let forced = CompletionContext { force: true, ..algebra.clone() };
    assert_eq!(at_end(&s, "nlpkt", &forced).suggestions[0].id, "Nullpunkt");
    assert_eq!(at_end(&s, "InvN", &forced).suggestions[0].id, "InversNormal");

    let plain = at_end(&s, "Mi", &algebra);
    let last = plain.suggestions.last().unwrap().id.clone();
    let recent = CompletionContext { recent: vec![last.clone()], ..algebra };
    assert_eq!(at_end(&s, "Mi", &recent).suggestions[0].id, last);
}

#[test]
fn names_defined_in_cas_rows_are_suggested_there() {
    let mut s = session();
    for (row, input) in ["rente := 0.03", "saldo(n) := 100*(1 + rente)^n"].iter().enumerate() {
        let result = s.cas_eval(row + 1, input, CasMode::Exact);
        assert!(matches!(result, CasResult::Ok { .. }), "{result:?}");
    }
    let cas = context(Field::Cas);
    assert_eq!(at_end(&s, "ren", &cas).suggestions[0].insert, "rente");
    assert_eq!(at_end(&s, "sal", &cas).suggestions[0].insert, "saldo(<n>)");
    assert_eq!(at_end(&s, "saldo(", &cas).signature.unwrap().label, "saldo( <n> )");
    assert!(at_end(&s, "ren", &context(Field::Algebra)).suggestions.is_empty());
}

#[test]
fn context_decides_what_is_offered() {
    let s = session();
    assert!(at_end(&s, "Midt", &context(Field::Cas)).suggestions.is_empty());
    assert!(at_end(&s, "Kvart", &context(Field::Algebra)).suggestions.is_empty());
    // Regnearket gir forslag bare i formler.
    assert!(at_end(&s, "Snit", &context(Field::Sheet)).suggestions.is_empty());
    assert_eq!(at_end(&s, "=Snit", &context(Field::Sheet)).suggestions[0].id, "Snitt");
    // Ingenting inne i en tekst eller en plassholder.
    let algebra = context(Field::Algebra);
    assert!(at_end(&s, "Tekst(\"Løs", &algebra).suggestions.is_empty());
    assert!(s.complete("Løs(<Likning>)", 8, &algebra).suggestions.is_empty());
    // Med parentes etter settes bare navnet inn.
    let c = s.complete("Faktori(x)", 7, &algebra);
    assert_eq!(c.suggestions[0].insert, "Faktoriser");
}

#[test]
fn the_parameter_hint_follows_the_caret() {
    let s = session();
    let algebra = context(Field::Algebra);
    let hint = |text: &str| at_end(&s, text, &algebra).signature;
    let second = hint("Løs(x^2 = 4, ").unwrap();
    assert_eq!(second.label, "Løs( <Likning>, <Variabel> )");
    assert_eq!(part(&second.label, second.params[second.active]), "<Variabel>");
    // Komma i indre parenteser og tekst teller ikke, og et punkt skrevet rett ut gjør heller ikke
    // noe fra eller til.
    let outer = hint("Sirkel((1, 2), max(1, ").unwrap();
    assert_eq!((outer.name.as_str(), outer.active), ("max", 1));
    let outer = hint("Sirkel((1, ").unwrap();
    assert_eq!((outer.name.as_str(), outer.active), ("Sirkel", 0));
    // Den signaturen som har plass til argumentet.
    let third = hint("Sirkel(A, B, ").unwrap();
    assert_eq!(part(&third.label, third.params[third.active]), "<Punkt>");
    assert_eq!(third.active, 2);
    let many = hint("Mangekant(A, B, C, D, E, ").unwrap();
    assert_eq!(part(&many.label, many.params[many.active]), "…");
    assert!(hint("Løs(x) + ").is_none());
    assert!(hint("x(x + ").is_none());
    assert!(hint("(1, ").is_none());
}

#[test]
fn command_under_the_caret() {
    let at = |text: &str, caret| complete::command_at(text, caret).map(|c| c.name);
    assert_eq!(at("Løs(x)", 1), Some("Løs".to_owned()));
    assert_eq!(at("Solve(x^2 = 4, x)", 15), Some("Løs".to_owned()));
    assert_eq!(at("1 + 2", 3), None);
    assert_eq!(at("x(A)", 0), Some("x".to_owned()));
    assert_eq!(at("2 pi", 3), Some("pi".to_owned()));
}

#[test]
fn help_search_and_lookup() {
    let found = command_list("nullp", None, Language::Nb);
    assert_eq!(found[0].id, "Nullpunkt");
    assert_eq!(command_list("zeros", None, Language::En)[0].id, "Nullpunkt");
    assert_eq!(command_list("", None, Language::Nb).len(), ENTRIES.len());
    let geometry = command_list("", Some(Category::Geometry), Language::Nb);
    assert!(geometry.iter().all(|i| i.category == Category::Geometry));
    let help = command_help("solve", Language::Nn);
    assert_eq!(help[0].id, "Løs");
    assert!(help[0].description.starts_with("Løyser"));
    assert_eq!(help[0].signatures[0].label, "Løs( <Likning>, <Variabel> )");
}

#[test]
fn examples_never_overwrite_the_users_objects() {
    let mut s = session();
    assert!(matches!(s.eval_input("A = (9, 9)"), InputResult::Ok { .. }));
    let prepared = s.prepare_example("Midtpunkt", 0, Field::Algebra).unwrap();
    assert_eq!(prepared.added, ["A_1 = (0, 0)", "B = (4, 2)"]);
    assert_eq!(prepared.line, "Midtpunkt(A_1, B)");
    assert!(matches!(s.eval_input(&prepared.line), InputResult::Ok { .. }));
    let a = s.objects().into_iter().find(|o| o.name.as_deref() == Some("A")).unwrap();
    assert_eq!(a.text, "A = (9, 9)");
}

#[test]
fn rpc_round_trip() {
    let mut s = session();
    let reply = rpc(
        &mut s,
        "help_complete",
        serde_json::json!({ "text": "Lø", "caret": 2, "context": { "field": "cas" } }),
    )
    .unwrap();
    assert_eq!(reply["suggestions"][0]["insert"], "Løs(<Likning>, <Variabel>)");
}

#[test]
fn spreadsheet_spellings_are_not_suggested_elsewhere() {
    let s = session();
    let offered = at_end(&s, "mini", &context(Field::Algebra));
    assert!(
        offered.suggestions.iter().all(|x| !x.insert.starts_with("minimum")),
        "{:?}",
        labels(&offered)
    );
}

#[test]
fn assumptions_intervals_and_other_new_commands_are_offered() {
    let s = session();
    let cas = context(Field::Cas);
    let hint = |text: &str| {
        let hint = at_end(&s, text, &cas).signature.unwrap();
        part(&hint.label, hint.params[hint.active])
    };
    assert_eq!(hint("Løs(v = sqrt(2 g h), h, "), "<Antakelse>");
    assert_eq!(hint("NLøs(x^3 = 20, 0, "), "<Til>");
    let first = |text: &str| at_end(&s, text, &cas).suggestions[0].insert.clone();
    assert_eq!(first("Delb"), "Delbrøk(<Brøk>)");
    assert_eq!(first("Summ"), "Summer(<Uttrykk>, <Variabel>, <Fra>, <Til>)");
    assert_eq!(first("Fakul"), "Fakultet(<Heltall>)");
    let english = CompletionContext { language: Language::En, ..cas.clone() };
    assert_eq!(
        at_end(&s, "Su", &english)
            .suggestions
            .iter()
            .find(|x| x.id == "Sum")
            .map(|x| x.insert.as_str()),
        Some("Sum(<Uttrykk>, <Variabel>, <Fra>, <Til>)")
    );
    assert_eq!(command_help("Summer", Language::En)[0].name, "Sum");
}

// --- lists ---
/// Navn som står i flere oppføringer, og hvordan motoren avgjør hvilken som menes.
const DISPATCHED: &[(&str, &[&str])] = &[
    // --- dynamics --- med tre punkter er `Median` medianen i trekanten.
    ("Median", &["Median", "Medianlinje"]),
    // Med tall er `Normal` fordelingen, med geometri den vinkelrette linjen.
    ("Normal", &["Normalfordeling", "Vinkelrett"]),
];

#[test]
fn no_name_stands_in_two_entries_unless_dispatched() {
    let mut found: std::collections::BTreeMap<&str, BTreeSet<&str>> = Default::default();
    for entry in ENTRIES {
        for name in entry.all_names() {
            found.entry(name).or_default().insert(entry.name());
        }
    }
    let duplicates: Vec<_> = found
        .into_iter()
        .filter(|(_, entries)| entries.len() > 1)
        .map(|(name, entries)| (name, entries.into_iter().collect::<Vec<_>>()))
        .collect();
    let expected: Vec<_> = DISPATCHED.iter().map(|(n, e)| (*n, e.to_vec())).collect();
    assert_eq!(duplicates, expected);
}

#[test]
fn both_meanings_of_normal_work_and_are_explained() {
    let mut s = session();
    for input in ["A = (0, 0)", "B = (4, 2)", "g = Linje(A, B)", "P = (1, 3)"] {
        assert!(matches!(s.eval_input(input), InputResult::Ok { .. }), "{input}");
    }
    let InputResult::Ok { object } = s.eval_input("h = Normal(g, P)") else { panic!("linjen") };
    assert_eq!(object.text, "h = Vinkelrett(g, P)");
    let InputResult::Ok { object } = s.eval_input("p = Normal(0, 1, 0)") else { panic!("tallet") };
    assert_eq!(object.decimal_value.map(|v| v.text), Some("0.5".to_owned()));
    let help = command_help("Normal", Language::Nb);
    let ids: BTreeSet<&str> = help.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, BTreeSet::from(["Normalfordeling", "Vinkelrett"]));
}

#[test]
fn cas_rows_see_lists_made_by_commands() {
    let mut s = session();
    for input in ["l = {3, 1, 2}", "s = Sorter(l)"] {
        assert!(matches!(s.eval_input(input), InputResult::Ok { .. }), "{input}");
    }
    let CasResult::Ok { row } = s.cas_eval(1, "Sum(s) + Element(s, 1)", CasMode::Exact) else {
        panic!("raden")
    };
    assert_eq!(row.output.map(|v| v.text), Some("7".to_owned()), "{:?}", row.error);
}
