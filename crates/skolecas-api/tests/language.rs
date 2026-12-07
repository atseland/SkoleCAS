//! Tekstene motoren selv skriver, følger språket brukeren har valgt.

use std::io::{Cursor, Read};
use std::path::PathBuf;

use serde_json::{Value, json};
use skolecas_api::{CalcResult, CasMode, CasResult, ExamEventKind, Host, InputResult, Language};
use skolecas_expr::{CATALOG_LANGUAGES, msg, template};

/// Kodene motoren skriver egne tekster med.
const PREFIXES: [&str; 5] = ["word.", "exam.log.", "exam.event.", "export.cas.", "file."];

fn catalog(language: &str) -> std::collections::BTreeMap<String, String> {
    let path = format!("{}/../../ui/src/i18n/{language}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn host(language: Language) -> Host {
    let mut host = Host::with_exam(None, true);
    let mut settings = host.app_settings();
    settings.language = Some(language);
    host.set_app_settings(settings).unwrap();
    host
}

fn solved(host: &mut Host) -> (String, String) {
    match host.session.cas_eval(1, "Løs(a x^2 = 1; x)", CasMode::Exact) {
        CasResult::Ok { row } => {
            let output = row.output.unwrap();
            (output.text, output.latex)
        }
        other => panic!("{other:?}"),
    }
}

fn entry(bytes: Vec<u8>, name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut out).unwrap();
    out
}

#[test]
fn the_engines_own_texts_exist_in_every_language() {
    let codes: Vec<String> = catalog("errors/nb.json")
        .into_keys()
        .filter_map(|key| key.strip_prefix("error.").map(str::to_owned))
        .filter(|code| PREFIXES.iter().any(|p| code.starts_with(p)))
        .collect();
    assert!(codes.len() > 40);
    for language in CATALOG_LANGUAGES {
        let found = catalog(&format!("errors/{language}.json"));
        for code in &codes {
            assert!(!found[&format!("error.{code}")].is_empty(), "{language}: {code}");
        }
    }
    // Det motoren bygger inn, er det samme som språkfilene.
    let word = msg!("word.untitled");
    assert_eq!(template("word.untitled"), Some("Uten navn"));
    assert_eq!(
        CATALOG_LANGUAGES.map(|l| word.in_language(l)),
        ["Uten navn", "Utan namn", "Untitled"]
    );
}

#[test]
fn the_name_of_an_unnamed_document_is_the_same_in_the_engine_and_the_interface() {
    for language in CATALOG_LANGUAGES {
        let interface = catalog(&format!("{language}.json"));
        assert_eq!(interface["document.untitled"], msg!("word.untitled").in_language(language));
    }
}

#[test]
fn titles_and_suggested_names_follow_the_language() {
    let cases =
        [(Language::Nb, "Uten navn"), (Language::Nn, "Utan namn"), (Language::En, "Untitled")];
    for (language, name) in cases {
        let host = host(language);
        assert_eq!(host.title(), format!("{name} – SkoleCAS"));
        assert_eq!(host.suggested_file_name(), format!("{name}.skcas"));
    }
}

#[test]
fn conditional_answers_and_predicates_follow_the_language() {
    let mut host = host(Language::Nb);
    let (text, latex) = solved(&mut host);
    assert!(text.contains(" når "), "{text}");
    assert!(latex.contains(r"\text{ når }"), "{latex}");
    let mut settings = host.app_settings();
    settings.language = Some(Language::En);
    host.set_app_settings(settings).unwrap();
    // Raden regnes ut på nytt med det nye språket, uten å skrives inn igjen.
    let row = host.session.cas_rows().swap_remove(0);
    let output = row.output.unwrap();
    assert!(output.text.contains(" when "), "{}", output.text);
    assert!(!output.latex.contains("når"), "{}", output.latex);
    // Betingelsen felles for løsningene står for seg, med ordet på det valgte språket.
    let condition = row.result[0].condition.as_ref().expect("felles betingelse");
    assert!(condition.text.starts_with("when "), "{:?}", row.result);
    assert!(!row.result[0].value.latex.contains("when"), "{:?}", row.result);
    let said = host.session.a11y_speech(std::slice::from_ref(&condition.text), Language::En);
    assert!(said[0].starts_with("when "), "{said:?}");
    // Opplesningen kjenner igjen svaret.
    let said = host.session.a11y_speech(&[output.text], Language::En);
    assert!(said[0].contains(" when "), "{said:?}");

    host.session.eval_input("g: y = 1");
    host.session.eval_input("h: y = 2");
    let InputResult::Ok { object } = host.session.eval_input("p = ErParallell(g, h)") else {
        panic!("predikatet ble avvist");
    };
    assert_eq!(object.decimal_value.unwrap().text, "true");
    let InputResult::Ok { object } = host.session.eval_input("f(x) = Hvis(x < 0, -x, x)") else {
        panic!("funksjonen ble avvist");
    };
    assert!(object.latex.contains(r"\text{if }"), "{}", object.latex);
    assert!(object.latex.contains(r"\text{otherwise}"), "{}", object.latex);
}

#[test]
fn the_chosen_language_survives_new_open_and_exam() {
    let mut host = host(Language::En);
    solved(&mut host);
    // En fil skrevet på et annet språk bytter ikke språket brukeren har valgt.
    let mut document = host.session.to_document().unwrap();
    document.settings.language = Language::Nb;
    host.session.load_document(&document).unwrap();
    let output = host.session.cas_rows().swap_remove(0).output.unwrap();
    assert!(output.text.contains(" when "), "{}", output.text);
    host.new_document().unwrap();
    assert!(solved(&mut host).0.contains(" when "));
    host.start_exam(false, 0).unwrap();
    assert!(solved(&mut host).0.contains(" when "));
    host.end_exam().unwrap();
    assert!(solved(&mut host).0.contains(" when "));
}

#[test]
fn a_document_written_in_english_is_saved_and_opened_again() {
    let dir = std::env::temp_dir().join(format!("skolecas-language-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("answers.skcas");
    let mut host = host(Language::En);
    solved(&mut host);
    for line in ["g: y = 1", "h: y = 2", "p = ErParallell(g, h)", "f(x) = Hvis(x < 0, -x, x)"] {
        let InputResult::Ok { .. } = host.session.eval_input(line) else { panic!("{line}") };
    }
    host.save_to(path.clone()).unwrap();
    host.new_document().unwrap();
    host.open(path).unwrap();
    let output = host.session.cas_rows().swap_remove(0).output.unwrap();
    assert!(output.text.contains(" when "), "{}", output.text);
    let objects = host.session.objects();
    let value = |name: &str| objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap();
    assert_eq!(value("p").decimal_value.as_ref().unwrap().text, "true");
    assert!(value("f").latex.contains(r"\text{otherwise}"), "{}", value("f").latex);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_calculator_history_has_the_other_wordings() {
    let host = host(Language::Nn);
    let CalcResult::Ok { answer } = host.session.calculate("Løs(a x^2 = 1; x)", &[]) else {
        panic!("avvist");
    };
    assert!(answer.exact.text.contains(" når "));
    let english = answer.translations.iter().find(|t| t.language == Language::En).unwrap();
    assert!(english.exact.text.contains(" when "), "{}", english.exact.text);
    // Et svar uten ord trenger ingen.
    let CalcResult::Ok { answer } = host.session.calculate("1/3", &[]) else { panic!("avvist") };
    assert!(answer.translations.is_empty());
}

#[test]
fn exports_and_files_follow_the_language() {
    let mut host = host(Language::En);
    solved(&mut host);
    let markdown = host.session.export_markdown().unwrap();
    assert!(markdown.starts_with("| # | Input | Mode | Result |"), "{markdown}");
    assert!(markdown.contains("| Exact |") && markdown.contains(" when "), "{markdown}");
    let bytes = skolecas_doc::to_bytes(&host.session.to_document().unwrap()).unwrap();
    assert!(entry(bytes, "README.txt").starts_with("This is a document"));
    let tools: [Value; 0] = [];
    let bytes = skolecas_doc::tools_to_bytes(&tools, Language::Nn).unwrap();
    assert!(entry(bytes, "README.txt").starts_with("Dette er eigendefinerte"));
}

/// Svarer ja på den første filvelgeren og husker navnet den foreslo.
#[derive(Default)]
struct Chooser(std::sync::Mutex<Vec<String>>, PathBuf);

impl skolecas_api::rpc::FileChooser for Chooser {
    fn open_path(&self) -> Option<PathBuf> {
        None
    }

    fn save_path(&self, suggested: &str) -> Option<PathBuf> {
        self.0.lock().unwrap().push(suggested.to_owned());
        Some(self.1.join("ut"))
    }

    fn open_csv_path(&self) -> Option<PathBuf> {
        None
    }
}

#[test]
fn the_exam_log_and_its_file_name_follow_the_language() {
    let dir = std::env::temp_dir().join(format!("skolecas-language-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut started = host(Language::En);
    started.start_exam(true, 0).unwrap();
    started.exam_event(ExamEventKind::FocusLost);
    started.end_exam().unwrap();
    let log = started.exam_log().unwrap();
    for line in ["SkoleCAS – exam log", "Focus lost: 1", "The window lost focus", "outside: on"] {
        assert!(log.contains(line), "{line}: {log}");
    }
    assert!(!log.contains('å') && !log.contains('ø'), "{log}");
    let chooser = Chooser(Default::default(), dir.clone());
    let host = std::sync::Mutex::new(started);
    skolecas_api::rpc::call_file(&host, "exam_save_log", json!({}), &chooser).unwrap();
    assert_eq!(*chooser.0.lock().unwrap(), ["Untitled – exam log.txt"]);
    // Den samme loggen på et annet språk.
    let mut host = host.into_inner().unwrap();
    let mut settings = host.app_settings();
    settings.language = Some(Language::Nn);
    host.set_app_settings(settings).unwrap();
    assert!(host.exam_log().unwrap().contains("Vindauget mista fokus"));
    let _ = std::fs::remove_dir_all(dir);
}
