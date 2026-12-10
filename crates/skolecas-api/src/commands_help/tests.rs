use std::collections::BTreeSet;

use skolecas_expr::commands::{self, Owner};

use super::registry::ENTRIES;
use super::*;
use crate::{CalcResult, CasMode, CasResult, CasStatus, InputResult, SurfaceKind};

/// Kommandonavn sammenlignes uten hensyn til store og små bokstaver, likt for alle motorer.
fn folded(name: &str) -> String {
    name.to_lowercase()
}

/// Navnene hver motor tolker.
fn engines() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("geometri", skolecas_geo::engine_command_names().collect()),
        ("fordelinger", skolecas_num::distribution_command_names().collect()),
        ("innebygde funksjoner", skolecas_expr::builtin_function_names().collect()),
        ("konstanter", skolecas_expr::constant_names().collect()),
        ("CAS", skolecas_cas::command_names().collect()),
        ("regneark", skolecas_geo::spreadsheet::function_names().collect()),
    ]
}

#[test]
fn every_name_the_engines_dispatch_is_documented() {
    let mut missing = Vec::new();
    let documented: BTreeSet<String> =
        ENTRIES.iter().flat_map(Entry::all_names).map(folded).collect();
    for (engine, names) in engines() {
        missing.extend(
            names.iter().filter(|n| !documented.contains(&folded(n))).map(|n| (engine, *n)),
        );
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
            !engines.iter().any(|(_, names)| names.iter().any(|n| folded(n) == folded(name)))
        })
        .collect();
    assert!(unknown.is_empty(), "ingen motor tolker: {unknown:?}");
}

/// Parameternavnene CAS viser ved feil bruk, står som en signatur i hjelpen.
#[test]
fn every_cas_usage_is_a_documented_signature() {
    for row in commands::of(Owner::Cas) {
        let entry = ENTRIES
            .iter()
            .find(|e| e.all_names().any(|n| n == row.name()))
            .unwrap_or_else(|| panic!("{} mangler", row.name()));
        assert!(
            entry.forms.iter().any(|f| f.params == row.signature),
            "{}: ingen form med {:?}",
            row.name(),
            row.signature
        );
    }
}

/// Ingen signatur i hjelpen har et antall argumenter som ingen motor tar, etter
/// kommandoregisteret.
#[test]
fn every_documented_signature_fits_an_arity_in_the_command_table() {
    let mut wrong = Vec::new();
    for entry in ENTRIES {
        for name in entry.all_names() {
            let rows: Vec<_> = commands::COMMANDS
                .iter()
                .filter(|c| c.spellings().any(|s| folded(s) == folded(name)))
                .collect();
            for form in entry.forms.iter().filter(|f| !f.variadic()) {
                if !rows.is_empty() && !rows.iter().any(|r| r.arity.accepts(form.params.len())) {
                    wrong.push((name, form.params));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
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
    Session::new()
}

/// Kjør et eksempel i et felt; `Err` forteller hva som gikk galt. `alias` skrives i stedet for
/// oppføringens navn.
fn run(entry: &Entry, index: usize, field: Field, alias: Option<&str>) -> Result<(), String> {
    run_in(entry, index, field, alias, Language::Nb)
}

/// Som [`run_on`] på 2D-flaten, og for et eksempel som hører til rommet (2D-flaten nekter det), på
/// 3D-flaten. Eksempelet må virke på en av dem.
fn run_in(
    entry: &Entry,
    index: usize,
    field: Field,
    alias: Option<&str>,
    language: Language,
) -> Result<(), String> {
    let plane = run_on(SurfaceKind::Plane, entry, index, field, alias, language);
    let Err(why) = plane else { return Ok(()) };
    run_on(SurfaceKind::Space, entry, index, field, alias, language)
        .map_err(|space| format!("{why} (3D: {space})"))
}

fn run_on(
    surface: SurfaceKind,
    entry: &Entry,
    index: usize,
    field: Field,
    alias: Option<&str>,
    language: Language,
) -> Result<(), String> {
    let mut s = session();
    s.set_surface(surface);
    let prepared =
        s.prepare_example(entry.name(), index, field, language).map_err(|e| e.to_string())?;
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
        Field::Calculator => match s.calculate(&line, &[]) {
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

/// De engelske eksemplene bruker engelske navn, og virker like godt.
#[test]
fn every_english_example_runs_with_english_names() {
    let mut failures = Vec::new();
    for entry in ENTRIES {
        for (index, example) in entry.examples.iter().enumerate() {
            for field in Field::in_mask(example.contexts) {
                if let Err(why) = run_in(entry, index, field, None, Language::En) {
                    let shown = localize::example(example.line, Language::En);
                    failures.push(format!("{field:?} {shown}: {why}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} feil:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn help_in_english_has_no_norwegian_words() {
    let help = command_help("solve", Language::En);
    assert_eq!(help[0].signatures[0].label, "Solve( <Equation>; <Variable> )");
    assert_eq!(help[0].examples[0].line, "Solve(x^2 - 5x + 6 = 0)");
    let mut norwegian = Vec::new();
    for item in command_list("", None, Language::En) {
        for help in command_help(&item.id, Language::En) {
            let shown = help.signatures.iter().map(|s| &s.label);
            let lines = help.examples.iter().flat_map(|e| e.setup.iter().chain([&e.line]));
            norwegian
                .extend(shown.chain(lines).filter(|t| t.contains(['æ', 'ø', 'å', 'Ø'])).cloned());
        }
    }
    assert!(norwegian.is_empty(), "{norwegian:#?}");
    assert_eq!(
        command_list("", Some(Category::Geometry), Language::En)
            .iter()
            .filter(|i| i.name == "Toppunkt")
            .count(),
        0
    );
}

/// Hvert parameterord i registeret er oversatt, eller et symbol som er likt overalt.
#[test]
fn every_parameter_word_is_translated() {
    // `x`, `a1`, `f(x, y)` og «…».
    let symbol =
        |w: &str| w.chars().nth(1).is_none_or(|second| second.is_ascii_digit() || second == '(');
    let missing: BTreeSet<&str> = ENTRIES
        .iter()
        .flat_map(|e| e.forms.iter())
        .flat_map(|f| f.params.iter().copied())
        .filter(|w| !symbol(w) && !localize::WORDS.iter().any(|row| row[0] == *w))
        .collect();
    assert!(missing.is_empty(), "uten oversettelse: {missing:?}");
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
    assert_eq!(first.label, "Løs( <Likning>; <Variabel> )");
    assert_eq!(first.insert, "Løs(<Likning>; <Variabel>)");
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
    assert_eq!(at_end(&s, "Mid", &english).suggestions[0].insert, "Midpoint(<Point>, <Point>)");
    assert_eq!(
        at_end(&s, "Mid", &context(Field::Algebra)).suggestions[0].insert,
        "Midtpunkt(<Punkt>, <Punkt>)"
    );
    // Den som skriver det engelske navnet, får det også på norsk grensesnitt.
    assert_eq!(
        at_end(&s, "Solv", &context(Field::Algebra)).suggestions[0].insert,
        "Solve(<Likning>; <Variabel>)"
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
    // CAS-feltet er den eneste inntastingen i planet (Utforsk er fjernet): geometrikommandoer
    // foreslås og forklares der med formene fra algebrafeltet (E2).
    let cas = context(Field::Cas);
    assert_eq!(at_end(&s, "Midt", &cas).suggestions[0].id, "Midtpunkt");
    assert!(at_end(&s, "Sirkel(", &cas).signature.is_some());
    assert!(at_end(&s, "AntallH", &context(Field::Algebra)).suggestions.is_empty());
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
    assert_eq!(second.label, "Løs( <Likning>; <Variabel> )");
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
    assert_eq!(at("Solve(x^2 = 4; x)", 15), Some("Løs".to_owned()));
    assert_eq!(at("1 + 2", 3), None);
    assert_eq!(at("x(A)", 0), Some("x".to_owned()));
    assert_eq!(at("2 pi", 3), Some("pi".to_owned()));
}

#[test]
fn the_full_list_starts_with_what_pupils_use_and_keeps_constants_apart() {
    let all = command_list("", None, Language::Nb);
    let common: Vec<&str> = all
        .iter()
        .take_while(|i| i.group == Some(HelpGroup::Common))
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(common, registry::COMMON);
    assert_eq!(common[..4], ["Løs", "Forenkle", "Utvid", "Faktoriser"]);
    let constants = |list: &[HelpItem]| -> Vec<String> {
        list.iter()
            .skip_while(|i| i.group != Some(HelpGroup::Constants))
            .map(|i| i.id.clone())
            .collect()
    };
    assert_eq!(constants(&all), ["e", "i", "inf", "pi"]);
    // Resten står etter kategori og navn, hver kommando én gang.
    assert_eq!(all.len(), ENTRIES.len());
    let rest: Vec<_> = all.iter().filter(|i| i.group.is_none()).collect();
    assert!(rest.windows(2).all(|w| w[0].category <= w[1].category));
    // I én kategori er listen alfabetisk, med konstantene til slutt.
    let algebra = command_list("", Some(Category::Algebra), Language::Nb);
    assert!(algebra.iter().all(|i| i.group != Some(HelpGroup::Common)));
    assert_eq!(algebra[0].id, "Delbrøk");
    assert_eq!(constants(&algebra), ["e", "i", "inf", "pi"]);
    // Et søk rangerer etter treffet.
    assert!(command_list("pi", None, Language::Nb).iter().all(|i| i.group.is_none()));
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
    assert_eq!(help[0].signatures[0].label, "Løs( <Likning>; <Variabel> )");
}

#[test]
fn examples_never_overwrite_the_users_objects() {
    let mut s = session();
    assert!(matches!(s.eval_input("A = (9, 9)"), InputResult::Ok { .. }));
    let prepared = s.prepare_example("Midtpunkt", 0, Field::Algebra, Language::Nb).unwrap();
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
    assert_eq!(reply["suggestions"][0]["insert"], "Løs(<Likning>; <Variabel>)");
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
    assert_eq!(hint("Løs(v = sqrt(2 g h); "), "<Variabel>");
    assert_eq!(hint("NLøs(x^3 = 20, "), "<Antakelse>");
    let first = |text: &str| at_end(&s, text, &cas).suggestions[0].insert.clone();
    assert_eq!(first("Delb"), "Delbrøk(<Brøk>)");
    assert_eq!(first("Summ"), "Summer(<Uttrykk>; <Variabel>, <Fra>, <Til>)");
    assert_eq!(first("Fakul"), "Fakultet(<Heltall>)");
    let english = CompletionContext { language: Language::En, ..cas.clone() };
    assert_eq!(
        at_end(&s, "Su", &english)
            .suggestions
            .iter()
            .find(|x| x.id == "Sum")
            .map(|x| x.insert.as_str()),
        Some("Sum(<Expression>; <Variable>, <From>, <To>)")
    );
    assert_eq!(command_help("Summer", Language::En)[0].name, "Sum");
}

/// Navn som står i flere oppføringer, og hvordan motoren avgjør hvilken som menes.
const DISPATCHED: &[(&str, &[&str])] = &[
    // Med tall er `Normal` fordelingen, med geometri den vinkelrette linjen.
    ("Normal", &["Normalfordeling", "Vinkelrett"]),
    // Hjørnene i en mangekant og toppunktene til et kjeglesnitt.
    ("Vertex", &["Hjørne", "KjeglesnittToppunkt"]),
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

/// Navn leksikalanalysen med hensikt ikke leser som et kall når de står alene foran en parentes:
/// koordinatene (`x(x + 1)` er et produkt når `x` ikke gjelder et punkt), `r2`, som også er en
/// celle, og skrivemåter bare regnearkformler har.
const NOT_CALLS: &[&str] = &[
    "x",
    "y",
    "z",
    "r2",
    // Listen og matrisen skrives med `Liste(…)` og `Matrise(…)`, og leses som verdier, ikke kall.
    "liste",
    "list",
    "matrise",
    "matrix",
    // Bare regnearket.
    "minimum",
    "maksimum",
    "count",
    "antall",
    "stddev",
    "stdavs",
    "stddevp",
    "var",
    "varp",
    "q1",
    "q3",
    "quartile1",
    "quartile3",
    "kvartil1",
    "kvartil3",
    "countif",
    "antallhvis",
];

/// Navnet kallet fikk, når `written(u)` ble lest som ett kall.
fn read_as_call(s: &Session, written: &str) -> Option<String> {
    match s.construction().parse(&format!("{written}(u)")) {
        Ok(skolecas_expr::Expr::Call { name, .. }) => Some(name),
        _ => None,
    }
}

/// Den innebygde funksjonen et alias står for.
fn builtin_name(lower: &str) -> &str {
    match lower {
        "arcsin" => "asin",
        "arccos" => "acos",
        "arctan" => "atan",
        "fakultet" => "factorial",
        "hvis" => "if",
        other => other,
    }
}

/// Hver skrivemåte en motor godtar, også med bare små eller bare store bokstaver, må leses som ett
/// kall. Ellers blir den et produkt av bokstaver med status «ok».
#[test]
fn every_command_name_of_every_engine_is_read_as_a_call() {
    let s = session();
    let constants: BTreeSet<&str> = skolecas_expr::constant_names().collect();
    let mut failures = Vec::new();
    for (engine, names) in engines() {
        if engine == "konstanter" {
            continue;
        }
        for name in names {
            for written in [name.to_owned(), name.to_lowercase(), name.to_uppercase()] {
                let lower = written.to_lowercase();
                // Koordinatene og konstantene med store bokstaver er andre navn.
                if constants.contains(lower.as_str()) || NOT_CALLS.contains(&lower.as_str()) {
                    continue;
                }
                match read_as_call(&s, &written) {
                    Some(found) if builtin_name(&found.to_lowercase()) == builtin_name(&lower) => {}
                    other => failures.push(format!("{engine} {written}: {other:?}")),
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} navn:\n{}", failures.len(), failures.join("\n"));
}

/// Alle skrivemåter, med små bokstaver, virker i de samme feltene som med de registrerte.
#[test]
fn every_command_works_in_lower_case_in_every_field() {
    let mut failures = Vec::new();
    for entry in ENTRIES {
        for name in entry.all_names() {
            let lower = name.to_lowercase();
            // `root(…)` er n-te rot og har sin egen test; `r2` er en celle.
            if lower == "root" || lower == "r2" {
                continue;
            }
            for (index, example) in entry.examples.iter().enumerate() {
                if spelled(entry, example.line, &lower) == example.line {
                    continue;
                }
                for field in Field::in_mask(example.contexts) {
                    // Bare skrivemåter som virker med registrert skrivemåte, prøves.
                    if run(entry, index, field, Some(name)).is_ok()
                        && let Err(why) = run(entry, index, field, Some(&lower))
                    {
                        failures.push(format!("{field:?} {lower}: {} -> {why}", example.line));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} feil:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn statistics_of_lists_work_with_lower_case_names_outside_the_sheet() {
    let mut s = session();
    assert!(matches!(s.eval_input("L = {1, 2, 3, 10}"), InputResult::Ok { .. }));
    for (name, want) in [("median", "5/2"), ("mean", "4"), ("gjennomsnitt", "4")] {
        let CasResult::Ok { row } = s.cas_eval(1, &format!("{name}({{1,2,3,10}})"), CasMode::Exact)
        else {
            panic!("raden {name}")
        };
        assert_eq!(row.output.map(|v| v.text), Some(want.to_owned()), "{name}: {:?}", row.error);
        let InputResult::Ok { object } = s.eval_input(&format!("{name}(L)")) else {
            panic!("algebra {name}")
        };
        assert!(object.error.is_none(), "{name}: {object:?}");
        let CalcResult::Ok { answer } = s.calculate(&format!("{name}({{1,2,3,10}})"), &[]) else {
            panic!("kalkulator {name}")
        };
        assert_eq!(answer.exact.text, want, "{name}");
    }
}

#[test]
fn small_cas_names_are_not_read_as_products_of_letters() {
    let mut s = session();
    for (input, want) in [("series(k; k, 1, 5)", "15"), ("identity(2)", "[[1, 0], [0, 1]]")] {
        let CasResult::Ok { row } = s.cas_eval(1, input, CasMode::Exact) else { panic!("{input}") };
        assert_eq!(row.output.map(|v| v.text), Some(want.to_owned()), "{input}: {:?}", row.error);
    }
    let InputResult::Ok { object } = s.eval_input("transpose([[1,2],[3,4]])") else { panic!() };
    assert!(object.text.contains("Transpose("), "{}", object.text);
    let CalcResult::Ok { answer } = s.calculate("series(k;k,1,5)", &[]) else { panic!() };
    assert_eq!(answer.decimal.text, "15");
}

/// To kommandoer skiller seg aldri bare på store og små bokstaver, så regelen er entydig.
#[test]
fn no_two_spellings_differ_only_in_case() {
    let mut spellings: std::collections::BTreeMap<String, BTreeSet<&str>> = Default::default();
    for (engine, names) in engines() {
        // De innebygde funksjonene og regnearket har sine egne skrivemåter med små bokstaver.
        if matches!(engine, "innebygde funksjoner" | "konstanter" | "regneark") {
            continue;
        }
        for name in names.into_iter().filter(|n| !skolecas_expr::is_builtin_function(n)) {
            spellings.entry(name.to_lowercase()).or_default().insert(name);
        }
    }
    // To skrivemåter av samme fordeling.
    spellings.remove("hypergeometric");
    let clashes: Vec<_> = spellings.into_values().filter(|s| s.len() > 1).collect();
    assert!(clashes.is_empty(), "{clashes:?}");
}

/// `root(a, n)` er n-te rot, `Root(f)` nullpunktene. Skrevet med liten forbokstav og ett argument
/// forklares forskjellen, i stedet for at kallet blir stående urørt.
#[test]
fn root_with_one_argument_explains_the_two_meanings() {
    let mut s = session();
    let explains = |message: &str| message.contains("Nullpunkt") && message.contains("root(8, 3)");
    let InputResult::Error { error, .. } = s.eval_input("root(x^2 - 1)") else { panic!("algebra") };
    assert!(explains(&error.message), "{error}");
    let CalcResult::Error { error, .. } = s.calculate("root(8)", &[]) else { panic!("kalkulator") };
    assert!(explains(&error.message), "{error}");
    let CasResult::Error { error, .. } = s.cas_eval(1, "root(x^2 - 1)", CasMode::Exact) else {
        panic!("CAS")
    };
    assert!(explains(&error.message), "{error}");
    // Begge skrivemåtene virker som før.
    assert!(matches!(s.eval_input("a = root(8, 3)"), InputResult::Ok { .. }));
    let CasResult::Ok { row } = s.cas_eval(1, "Root(x^2 - 1)", CasMode::Exact) else {
        panic!("Root")
    };
    assert_eq!(row.status, CasStatus::Ok, "{row:?}");
}

/// En løsning skrevet i algebrafeltet får et navn som sier hva den er, og kommandoen den
/// registrerte skrivemåten.
#[test]
fn a_solution_typed_in_algebra_is_not_an_anonymous_list() {
    let mut s = session();
    let InputResult::Ok { object } = s.eval_input("løs(x^2 = 4)") else { panic!("løsningen") };
    assert_eq!(object.name.as_deref(), Some("L"));
    assert!(object.text.starts_with("L = Løs("), "{}", object.text);
    let InputResult::Ok { object } = s.eval_input("NLøs(x^3 = 20)") else { panic!("numerisk") };
    assert_eq!(object.name.as_deref(), Some("L_1"));
    // Et valgt navn beholdes.
    let InputResult::Ok { object } = s.eval_input("S = Solve(x^2 = 9)") else { panic!("S") };
    assert_eq!(object.name.as_deref(), Some("S"));
}

/// Ingen navn i den engelske listen, signaturene eller eksemplene er en norsk skrivemåte etter
/// kommandoregisteret.
#[test]
fn help_in_english_calls_no_command_by_a_norwegian_name() {
    let spelled = |wanted: fn(commands::Language) -> bool| -> BTreeSet<&str> {
        let names = commands::COMMANDS.iter().flat_map(|c| c.names);
        names.filter(|n| wanted(n.language)).map(|n| n.text).collect()
    };
    // `Normal` er norsk for den vinkelrette linjen, men også fordelingens engelske navn.
    let english = spelled(|l| matches!(l, commands::Language::English | commands::Language::Both));
    let norwegian: BTreeSet<&str> =
        spelled(|l| l == commands::Language::Norwegian).difference(&english).copied().collect();
    let called = |text: &str| -> Vec<String> {
        // Tekster i anførselstegn er ikke kall.
        let code: String = text.split('"').step_by(2).collect();
        let mut parts: Vec<&str> = code.split('(').collect();
        parts.pop();
        parts
            .iter()
            .filter_map(|p| p.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next())
            .map(str::to_owned)
            .collect()
    };
    let mut found = BTreeSet::new();
    for item in command_list("", None, Language::En) {
        let mut shown = vec![item.name.clone()];
        for help in command_help(&item.id, Language::En) {
            shown.extend(help.signatures.iter().flat_map(|s| called(&s.label)));
            let lines = help.examples.iter().flat_map(|e| e.setup.iter().chain([&e.line]));
            shown.extend(lines.flat_map(|l| called(l)));
        }
        found.extend(shown.into_iter().filter(|n| norwegian.contains(n.as_str())));
    }
    assert!(found.is_empty(), "norske navn i den engelske hjelpen: {found:?}");
}

/// Parameterordene i hjelpen er de samme som brukshjelpen i CAS-feilene viser.
#[test]
fn parameter_words_match_the_ones_in_error_messages() {
    let mut differing = BTreeSet::new();
    for language in Language::ALL {
        let path = format!(
            "{}/../../ui/src/i18n/errors/{}.json",
            env!("CARGO_MANIFEST_DIR"),
            language.code()
        );
        let catalog: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for row in commands::COMMANDS {
            for (word, message) in row.signature.iter().zip(row.parameters()) {
                // Bokstaver sendes som de er.
                let Some(shown) = catalog.get(&format!("error.{}", message.code)) else { continue };
                if message.code == "raw" {
                    continue;
                }
                let help = localize::param(word, language);
                if help.to_lowercase() != shown.to_lowercase() {
                    differing.insert((language.code(), help, shown.clone()));
                }
            }
        }
    }
    assert!(differing.is_empty(), "{differing:#?}");
}

#[test]
fn python_help_stays_outside_the_registry() {
    // Navnene finnes i Python-hjelpen, men er ikke registrert som kommandoer.
    let python = command_list("", Some(Category::Python), Language::Nb);
    assert!(python.len() >= 40);
    assert!(python.iter().all(|i| i.category == Category::Python && i.id.starts_with("python:")));
    for name in ["sum", "min", "max", "abs", "round", "sin", "sqrt"] {
        let id = format!("python:{name}");
        let hit = python.iter().any(|i| i.id == id || i.id.ends_with(&format!(".{name}")));
        assert!(hit, "{name} mangler i Python-hjelpen");
    }
    for id in ["python:sum", "python:math.sqrt"] {
        let help = command_help(id, Language::En);
        assert_eq!(help.len(), 1, "{id}");
        assert_eq!(help[0].category, Category::Python);
        assert!(help[0].examples.iter().all(|e| !e.line.is_empty() && e.setup.is_empty()));
    }
    assert!(command_help("python:finnes-ikke", Language::Nb).is_empty());
    // Ordene på Python-siden er uendret: registeret, forslagene og søket kjenner dem ikke.
    assert!(ENTRIES.iter().all(|e| e.category != Category::Python));
    assert!(!is_registered("math.sqrt"));
    let cas_sum: Vec<_> = command_help("sum", Language::Nb);
    assert!(cas_sum.iter().all(|h| h.category != Category::Python && !h.id.starts_with("python:")));
    for all in [command_list("sum", None, Language::Nb), command_list("", None, Language::Nb)] {
        assert!(all.iter().all(|i| i.category != Category::Python));
    }
    // Søk i kategorien finner også navn i en modul («sqrt» gir math.sqrt).
    let found = command_list("sqrt", Some(Category::Python), Language::Nb);
    assert!(found.iter().any(|i| i.id == "python:math.sqrt"));
    assert!(!found.is_empty() && found.iter().all(|i| i.category == Category::Python));
}
