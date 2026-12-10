//! Filer og appdata: alt som kan lagres skal kunne åpnes, skadede filer skal ikke forsvinne, og
//! skriving skal ikke kunne gi halve filer.

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use skolecas_api::Message;
use skolecas_api::rpc::{FileChooser, call, call_file};
use skolecas_api::{Host, InputResult, Language};
use skolecas_doc::{Document, ObjectRecord};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skolecas-files-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// «Brukeren» velger alltid denne stien.
struct Chooses(PathBuf);

impl FileChooser for Chooses {
    fn open_path(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn save_path(&self, _: &str) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

fn input(host: &mut Host, text: &str) {
    match host.session.eval_input(text) {
        InputResult::Ok { .. } => {}
        other => panic!("{}: {other:?}", &text[..text.len().min(60)]),
    }
}

fn definitions(host: &Host) -> Vec<(Option<String>, String)> {
    host.session.objects().into_iter().map(|o| (o.name, o.text)).collect()
}

/// Lagre, åpne i en ny økt og sammenlikne.
fn reopen(host: &mut Host, dir: &TempDir) {
    let path = dir.join("stor.skcas");
    host.save_to(path.clone()).unwrap();
    let mut other = Host::new(None);
    other.open(path).unwrap();
    assert_eq!(definitions(&other), definitions(host));
}

// Store lister og følger overlever lagring og åpning.

fn fill_sheet(host: &mut Host, rows: usize) {
    let csv: String = (1..=rows).map(|k| format!("{k};{}\r\n", k * 2)).collect();
    host.session.sheet_import_csv("A1", &csv).unwrap();
}

#[test]
fn lists_made_from_the_sheet_survive_save_and_open() {
    for (range, points) in [("A1:A600", false), ("A1:A5000", false), ("A1:B2000", true)] {
        let dir = TempDir::new();
        let mut host = Host::new(None);
        fill_sheet(&mut host, 5000);
        let result = host.session.sheet_make_list(range, points);
        assert!(matches!(result, InputResult::Ok { .. }), "{range}: {result:?}");
        reopen(&mut host, &dir);
    }
}

#[test]
fn typed_lists_and_sequences_survive_save_and_open() {
    for count in [600, 5000] {
        let dir = TempDir::new();
        let mut host = Host::new(None);
        let items: Vec<String> = (0..count).map(|k| format!("{k}.5")).collect();
        input(&mut host, &format!("L = {{{}}}", items.join(", ")));
        // Større følger avvises alt når de lages («Uttrykket blir for stort»).
        input(&mut host, &format!("M = Følge(k^2; 1 <= k <= {})", count.min(600)));
        input(&mut host, "s = Sum(L) + Sum(M)");
        reopen(&mut host, &dir);
    }
}

#[test]
fn many_terms_with_implicit_multiplication_survive_save_and_open() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    let terms: Vec<String> = (2..122).map(|k| format!("{k}x(x+0)")).collect();
    input(&mut host, &format!("f(x) = {}", terms.join("+")));
    reopen(&mut host, &dir);
}

// Dype uttrykk fra tråder med vanlig stakk.

fn on_stack<R: Send>(bytes: usize, f: impl FnOnce() -> R + Send) -> R {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(bytes)
            .spawn_scoped(scope, f)
            .unwrap()
            .join()
            .unwrap()
    })
}

// Filkommandoene og autolagringen går på tråder med vanlig stakk i appen.
#[test]
fn deep_expressions_are_saved_and_opened_from_ordinary_threads() {
    let dir = TempDir::new();
    let data = dir.join("data");
    let mut host = Host::new(Some(data.clone()));
    on_stack(64 << 20, || {
        input(&mut host, &format!("s = {}", vec!["1"; 450].join("+")));
        input(&mut host, &format!("f(x) = x{}", "+x".repeat(400)));
    });
    let path = dir.join("dyp.skcas");
    on_stack(2 << 20, || {
        host.autosave().unwrap();
        host.save_to(path.clone()).unwrap();
        Host::new(None).open(path.clone()).unwrap();
    });
}

// Ugyldige filer avvises i stedet for å henge.

fn document_file(dir: &TempDir, document: &Value) -> PathBuf {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("document.json", SimpleFileOptions::default()).unwrap();
    zip.write_all(document.to_string().as_bytes()).unwrap();
    let path = dir.join("fil.skcas");
    fs::write(&path, zip.finish().unwrap().into_inner()).unwrap();
    path
}

fn open_with_deadline(path: PathBuf) -> Result<(), Message> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(Host::new(None).open(path));
    });
    receive.recv_timeout(Duration::from_secs(10)).expect("åpningen ble ikke ferdig")
}

#[test]
fn an_object_without_a_name_is_refused_instead_of_hanging() {
    let dir = TempDir::new();
    let object = ObjectRecord {
        name: String::new(),
        kind: "Number".to_owned(),
        definition: "qq + 1".to_owned(),
        ..ObjectRecord::default()
    };
    let document = Document::of_task(skolecas_doc::Task {
        plane: skolecas_doc::SurfaceContent { objects: vec![object], ..Default::default() },
        ..Default::default()
    });
    let path = dir.join("tom.skcas");
    skolecas_doc::save(&document, &path).unwrap();
    let error = open_with_deadline(path).unwrap_err();
    assert!(error.to_string().contains("navn"), "{error}");
}

// Eldre og nyere filformat.

fn notices(host: &mut Host) -> Vec<Value> {
    call(host, "app_notices", Value::Null).unwrap().as_array().unwrap().clone()
}

#[test]
fn files_from_older_versions_are_refused_with_a_message() {
    // Filformat 2.0 (to flater) leser ikke filer fra før det (Q6 i docs/to-flater.md).
    for format in [json!({ "major": 1 }), json!({ "major": 0, "minor": 3 })] {
        let dir = TempDir::new();
        let path = document_file(
            &dir,
            &json!({
                "format": format,
                "metadata": { "title": "gammel", "created": 1, "modified": 1 },
                "objects": [
                    { "name": "a", "kind": "Number", "definition": "2", "style": {} },
                ],
            }),
        );
        let mut host = Host::new(None);
        let error = host.open(path).unwrap_err();
        assert!(error.to_string().contains("leses ikke lenger"), "{error}");
        assert!(host.session.objects().is_empty());
    }
}

#[test]
fn a_file_with_both_surfaces_opens_and_shows_each_on_its_own() {
    let long_sum = vec!["1"; 400].join(" + ");
    let dir = TempDir::new();
    let path = document_file(
        &dir,
        &json!({
            "format": { "major": 3 },
            "metadata": { "title": "to flater", "created": 1, "modified": 1 },
            "tasks": [{ "plane": { "objects": [
                { "name": "a", "kind": "Number", "definition": "2",
                  "style": { "color": "#000000" } },
                { "name": "b", "kind": "Number", "definition": long_sum, "style": {} },
                { "name": "A", "kind": "Point", "definition": "(a, 1)", "style": {} },
            ] } }],
        }),
    );
    let mut host = Host::new(None);
    host.open(path).unwrap();
    // Objektene vises av motortråden, som har stor stakk.
    let session = &mut host.session;
    assert_eq!(on_stack(64 << 20, move || session.objects().len()), 3);
    assert!(notices(&mut host).is_empty());
}

#[test]
fn newer_files_say_so() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    let newer_major = document_file(&dir, &json!({ "format": { "major": 9 } }));
    let error = host.open(newer_major).unwrap_err();
    assert!(error.to_string().contains("nyere versjon"), "{error}");

    // Nyere underversjon med noe ukjent: feilen forklarer hvorfor.
    let unknown = document_file(
        &dir,
        &json!({
            "format": { "major": 3, "minor": 7 },
            "tasks": [{ "plane": { "objects": [
                { "name": "a", "kind": "hologram", "definition": "2", "style": {} },
            ] } }],
        }),
    );
    let error = host.open(unknown).unwrap_err();
    let shown = error.to_string();
    assert!(shown.contains("nyere versjon") && shown.contains("3.7"), "{error}");

    // Nyere underversjon som kan leses: det meldes fra, og ukjente felt blir med videre.
    let readable = document_file(
        &dir,
        &json!({ "format": { "major": 3, "minor": 7 }, "futureThing": { "answer": 42 } }),
    );
    host.open(readable.clone()).unwrap();
    let found = notices(&mut host);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["kind"], "newerFormat");
    assert_eq!(found[0]["version"], "3.7");
    assert!(notices(&mut host).is_empty(), "meldingen gis én gang");
    host.save_to(readable.clone()).unwrap();
    let mut zip = ZipArchive::new(fs::File::open(readable).unwrap()).unwrap();
    let saved: Value = serde_json::from_reader(zip.by_name("document.json").unwrap()).unwrap();
    assert_eq!(saved["futureThing"]["answer"], 42);
}

// Appdata: skadede filer og atomisk skriving.

#[test]
fn unreadable_appdata_is_set_aside_and_reported() {
    for (file, broken) in [
        ("tools.json", "[{ truncated"),
        ("tools.json", "{}"),
        ("settings.json", "{\"language\": \"n"),
        ("settings.json", "{\"theme\": \"dark\", \"fontSize\": \"stor\"}"),
        ("perspectives.json", "[{\"name\""),
        ("recent.json", "{\"files\": ["),
        ("autosave.skcas", "ikke en zip"),
    ] {
        let dir = TempDir::new();
        let stem = file.split('.').next().unwrap();
        fs::write(dir.join(file), broken).unwrap();
        // En eldre skadet kopi skal heller ikke overskrives.
        fs::write(dir.join(&format!("{stem}.damaged")), "eldre").unwrap();
        let mut host = Host::new(Some(dir.0.clone()));
        let found = notices(&mut host);
        assert_eq!(found.len(), 1, "{file}: {found:?}");
        assert_eq!(found[0]["kind"], "damaged", "{file}");
        assert_eq!(found[0]["file"], file);
        let moved = found[0]["movedTo"].as_str().unwrap();
        assert!(moved.ends_with(".damaged"), "{moved}");
        assert_eq!(fs::read_to_string(dir.join(moved)).unwrap(), broken, "{file}");
        assert_eq!(fs::read_to_string(dir.join(&format!("{stem}.damaged"))).unwrap(), "eldre");
        assert!(notices(&mut Host::new(Some(dir.0.clone()))).is_empty(), "{file} meldt to ganger");
    }
}

#[test]
fn a_missing_data_folder_is_not_damage() {
    let dir = TempDir::new();
    assert!(notices(&mut Host::new(Some(dir.join("ny")))).is_empty());
}

/// En hard lenke til fila: skrives den på stedet, endres også lenken. Atomisk skriving bytter ut
/// hele fila, så lenken beholder det gamle innholdet.
fn replaced_atomically(path: &Path, write: impl FnOnce()) {
    fs::write(path, "gammelt innhold").unwrap();
    let link = path.with_extension("lenke");
    fs::hard_link(path, &link).unwrap();
    write();
    assert_ne!(fs::read(path).unwrap(), b"gammelt innhold", "{}", path.display());
    assert_eq!(fs::read(&link).unwrap(), b"gammelt innhold", "{}", path.display());
    fs::remove_file(link).unwrap();
}

#[test]
fn appdata_is_written_atomically() {
    let dir = TempDir::new();
    let mut host = Host::with_exam(Some(dir.0.clone()), true);
    replaced_atomically(&dir.join("settings.json"), || {
        let settings = host.app_settings();
        host.set_app_settings(settings).unwrap();
    });
    replaced_atomically(&dir.join("perspectives.json"), || {
        let layout = json!({ "app": "cas", "perspective": true,
                             "panels": [{ "id": "cas", "size": 1.0 }] });
        call(
            &mut host,
            "perspective_save",
            json!({ "name": "p", "scope": "app", "layout": layout }),
        )
        .unwrap();
    });
    replaced_atomically(&dir.join("tools.json"), || {
        input(&mut host, "A = (0, 0)");
        input(&mut host, "B = (2, 0)");
        input(&mut host, "M = Midtpunkt(A, B)");
        let ids: Vec<u64> = host.session.objects().iter().map(|o| o.id).collect();
        call(
            &mut host,
            "customtool_create",
            json!({ "name": "Midten", "help": "", "icon": "", "inputs": &ids[..2],
                    "outputs": &ids[2..], "library": true }),
        )
        .unwrap();
    });
    replaced_atomically(&dir.join("exam.json"), || {
        host.session.mark_unsaved();
        host.start_exam(false, 0).unwrap();
    });
}

#[test]
fn exports_are_written_atomically() {
    let dir = TempDir::new();
    let host = Mutex::new(Host::new(None));
    input(&mut host.lock().unwrap(), "a = 2");
    host.lock().unwrap().session.sheet_set("A1", "1").unwrap();
    for (command, args) in [
        ("export_csv", json!({})),
        ("export_markdown", json!({})),
        ("sheet_export_csv", json!({})),
        ("save", json!({ "saveAs": true })),
    ] {
        let path = dir.join("ut.fil");
        replaced_atomically(&path, || {
            call_file(&host, command, args, &Chooses(path.clone())).unwrap();
        });
    }
}

#[cfg(unix)]
#[test]
fn a_failed_write_leaves_the_settings_as_they_were() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new();
    let data = dir.join("data");
    fs::create_dir(&data).unwrap();
    let mut host = Host::new(Some(data.clone()));
    fs::set_permissions(&data, fs::Permissions::from_mode(0o555)).unwrap();
    let before = host.app_settings();
    let mut settings = before.clone();
    settings.language = Some(Language::Nn);
    let result = host.set_app_settings(settings);
    let layout = json!({ "app": "cas", "perspective": true,
                         "panels": [{ "id": "cas", "size": 1.0 }] });
    let saved = call(
        &mut host,
        "perspective_save",
        json!({ "name": "p", "scope": "app", "layout": layout }),
    );
    fs::set_permissions(&data, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(result.is_err() && saved.is_err());
    assert_eq!(host.app_settings(), before);
    assert_eq!(call(&mut host, "perspectives", Value::Null).unwrap()["app"], json!([]));
}

// En ubesvart sikkerhetskopi.

#[test]
fn an_unanswered_backup_survives_saving_and_closing() {
    let dir = TempDir::new();
    let data = dir.join("data");
    let mut first = Host::new(Some(data.clone()));
    input(&mut first, "a = 41");
    first.autosave().unwrap();

    let mut second = Host::new(Some(data.clone()));
    assert!(second.recoverable().is_some());
    input(&mut second, "b = 1");
    second.save_to(dir.join("annen.skcas")).unwrap();
    assert!(second.recoverable().is_some(), "lagring forkastet spørsmålet");
    assert!(Host::new(Some(data.clone())).recoverable().is_some(), "lagring slettet kopien");
    // Lukking uten å lagre.
    second.discard_autosave().unwrap();
    assert!(Host::new(Some(data.clone())).recoverable().is_some(), "lukking slettet kopien");

    second.recover(true).unwrap();
    assert!(second.session.objects().iter().any(|o| o.name.as_deref() == Some("a")));

    let mut third = Host::new(Some(data.clone()));
    third.recover(false).unwrap();
    assert!(Host::new(Some(data)).recoverable().is_none());
}

// CSV-eksport av tekst som ser ut som formler.

#[test]
fn sheet_csv_export_neutralises_formulas_in_text() {
    let mut host = Host::new(None);
    for (cell, text) in [
        ("A1", "'=HYPERLINK(\"x\")"),
        ("B1", "'+cmd"),
        ("C1", "'@SUM(1)"),
        ("D1", "'- punkt"),
        ("E1", "-2.5"),
        ("F1", "=-3"),
        ("G1", "'-4,5"),
        ("H1", "vanlig = tekst"),
    ] {
        host.session.sheet_set(cell, text).unwrap();
    }
    let csv = host.session.sheet_csv();
    assert_eq!(
        csv.trim_end(),
        "\"'=HYPERLINK(\"\"x\"\")\",'+cmd,'@SUM(1),'- punkt,-2.5,-3,\"'-4,5\",vanlig = tekst"
    );
    // Lest inn igjen er tekstene de samme.
    let mut other = Host::new(None);
    other.session.sheet_import_csv("A1", &csv).unwrap();
    for cell in ["A1", "B1", "C1", "D1", "E1", "F1", "H1"] {
        let text = |h: &Host| h.session.sheet_cell(cell).unwrap().text;
        assert_eq!(text(&other), text(&host), "{cell}");
    }
}

// Delvis uleselige filer, de dypeste uttrykkene og navnereparasjon.

#[test]
fn a_partly_unreadable_file_is_reported_only_once() {
    let dir = TempDir::new();
    let layout = r#"{"app":"cas","perspective":true,"panels":[{"id":"cas","size":1.0}]}"#;
    let content = format!(r#"[{{"name":"god","layout":{layout}}},{{"name":7}}]"#);
    fs::write(dir.join("perspectives.json"), &content).unwrap();
    let mut first = Host::new(Some(dir.0.clone()));
    let found = notices(&mut first);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["kind"], "partial");
    assert_eq!(fs::read_to_string(dir.join("perspectives.damaged")).unwrap(), content);
    let mut second = Host::new(Some(dir.0.clone()));
    assert!(notices(&mut second).is_empty());
    assert!(!dir.join("perspectives-2.damaged").exists());
    let kept = call(&mut second, "perspectives", Value::Null).unwrap();
    assert_eq!(kept["app"][0]["name"], "god");
}

/// Hele veien gjennom motoren for de dypeste uttrykkene som godtas, på en tråd med `stack` byte.
fn through_the_engine(stack: usize) {
    let dir = TempDir::new();
    on_stack(stack, || {
        let mut host = Host::new(Some(dir.join("data")));
        for text in [
            format!("s = {}", vec!["1"; 999].join("+")),
            format!("t = 1{}", "!".repeat(998)),
            format!("f(x) = {}", "x ".repeat(998)),
            format!("g(x) = x{}", " ²".repeat(998)),
            format!("h(x) = x{}", "+x".repeat(998)),
        ] {
            input(&mut host, &text);
        }
        let view = json!({ "view": "graphics", "viewport": {
            "xmin": -2.0, "xmax": 2.0, "ymin": -2.0, "ymax": 2.0,
            "widthPx": 400.0, "heightPx": 400.0 } });
        host.session.objects();
        call(&mut host, "draw_list", view.clone()).unwrap();
        host.autosave().unwrap();
        let path = dir.join("dyp.skcas");
        host.save_to(path.clone()).unwrap();
        let mut other = Host::new(None);
        other.open(path).unwrap();
        assert_eq!(definitions(&other), definitions(&host));
        call(&mut other, "draw_list", view).unwrap();
        call(&mut other, "cas_rows", Value::Null).unwrap();
    });
}

#[test]
fn the_deepest_typed_expressions_go_through_the_engine() {
    through_the_engine(64 << 20);
    // Romslig margin til motortråden.
    through_the_engine(32 << 20);
}

#[test]
fn the_deepest_stored_expressions_can_be_opened_and_shown() {
    let nested = format!("{}1{}", "(".repeat(1490), " + 1)".repeat(1490));
    let powers = format!("{}x{}", "(".repeat(1490), "^2)".repeat(1490));
    let dir = TempDir::new();
    let path = document_file(
        &dir,
        &json!({
            "format": { "major": 3 },
            "tasks": [{ "plane": { "objects": [
                { "name": "a", "kind": "Number", "definition": nested, "style": {} },
                { "name": "f", "kind": "Function", "definition": format!("f(x) = {powers}"),
                  "style": {} },
            ] } }],
        }),
    );
    on_stack(32 << 20, || {
        let mut host = Host::new(None);
        host.open(path).unwrap();
        assert_eq!(host.session.objects().len(), 2);
        host.save_to(dir.join("igjen.skcas")).unwrap();
    });
}

// Uleselig eksamensfil.

#[test]
fn an_unreadable_exam_file_is_set_aside_and_the_exam_goes_on() {
    let dir = TempDir::new();
    let garbage = "{ ikke json";
    fs::write(dir.join("exam.json"), garbage).unwrap();
    let mut first = Host::with_exam(Some(dir.0.clone()), true);
    assert!(first.exam_active());
    assert_eq!(fs::read_to_string(dir.join("exam.damaged")).unwrap(), garbage);
    let found = notices(&mut first);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((&found[0]["kind"], &found[0]["file"]), (&json!("damaged"), &json!("exam.json")));
    let written: Value = serde_json::from_slice(&fs::read(dir.join("exam.json")).unwrap()).unwrap();
    assert!(written["events"].is_array(), "{written}");
    let mut second = Host::with_exam(Some(dir.0.clone()), true);
    assert!(second.exam_active());
    assert!(notices(&mut second).is_empty());
    second.end_exam().unwrap();
    assert!(!Host::with_exam(Some(dir.0.clone()), true).exam_active());
}

#[test]
fn an_exam_file_that_cannot_be_read_at_all_keeps_the_exam_going() {
    let dir = TempDir::new();
    // En mappe der filen skal ligge, kan ikke leses som fil.
    fs::create_dir(dir.join("exam.json")).unwrap();
    fs::write(dir.join("exam.json").join("innhold"), "x").unwrap();
    let mut host = Host::with_exam(Some(dir.0.clone()), true);
    assert!(host.exam_active());
    assert_eq!(notices(&mut host).len(), 1);
}

// Navnereparasjonen ved lasting letet etter et ledig navn fra starten for hvert objekt.
#[test]
fn many_objects_sharing_a_command_name_are_refused_quickly() {
    let dir = TempDir::new();
    let object = json!({ "name": "Snitt", "kind": "Number", "definition": "1", "style": {} });
    let objects = vec![object; 20_000];
    let path = document_file(
        &dir,
        &json!({ "format": { "major": 3 }, "tasks": [{ "plane": { "objects": objects } }] }),
    );
    let error = open_with_deadline(path).unwrap_err();
    assert!(error.to_string().contains("Snitt"), "{error}");
}
