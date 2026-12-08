//! Python-delappen: filene lagres med dokumentet, og filkommandoene følger eksamensreglene.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use skolecas_api::Host;
use skolecas_api::rpc::{FileChooser, call, call_file};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skolecas-python-{}-{n}", std::process::id()));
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

/// «Brukeren» velger alltid denne stien; `None` er avbryt.
struct Chooses(Option<PathBuf>);

impl FileChooser for Chooses {
    fn open_path(&self) -> Option<PathBuf> {
        self.0.clone()
    }

    fn save_path(&self, _: &str) -> Option<PathBuf> {
        self.0.clone()
    }
}

fn files(host: &mut Host) -> Value {
    call(host, "python_files", json!({})).unwrap()["files"].clone()
}

fn set(host: &mut Host, files: Value) -> Result<Value, String> {
    call(host, "python_set_files", json!({ "files": files })).map_err(|e| e.code)
}

fn two() -> Value {
    json!([{ "name": "main.py", "text": "print('hei')\n" }, { "name": "data.csv", "text": "1;2\n" }])
}

#[test]
fn files_are_empty_until_set_and_setting_makes_the_document_unsaved() {
    let mut host = Host::new(None);
    assert_eq!(files(&mut host), json!([]));
    assert!(!host.session.dirty());
    // Å åpne delappen uten å skrive noe gjør ikke dokumentet ulagret.
    set(&mut host, json!([{ "name": "main.py", "text": "" }])).unwrap();
    assert!(!host.session.dirty());
    assert_eq!(files(&mut host), json!([]));
    set(&mut host, two()).unwrap();
    assert!(host.session.dirty());
    assert_eq!(files(&mut host), two());
    // Det samme settet en gang til er ingen endring.
    let revision = host.session.revision();
    set(&mut host, two()).unwrap();
    assert_eq!(host.session.revision(), revision);
}

#[test]
fn bad_sets_are_refused_and_change_nothing() {
    let mut host = Host::new(None);
    set(&mut host, two()).unwrap();
    let revision = host.session.revision();
    let big = "x".repeat((1 << 20) + 1);
    let many: Vec<Value> =
        (0..21).map(|n| json!({ "name": format!("f{n}.py"), "text": "" })).collect();
    for bad in [
        json!([{ "name": "../x.py", "text": "" }]),
        json!([{ "name": "x.exe", "text": "" }]),
        json!([{ "name": "A.py", "text": "" }, { "name": "a.py", "text": "" }]),
        json!([{ "name": "main.py", "text": big }]),
        json!(many),
    ] {
        assert!(set(&mut host, bad).is_err());
    }
    assert_eq!(files(&mut host), two());
    assert_eq!(host.session.revision(), revision);
}

#[test]
fn files_survive_save_open_backup_and_new_document() {
    let dir = TempDir::new();
    let data = dir.join("data");
    let mut host = Host::new(Some(data.clone()));
    set(&mut host, two()).unwrap();
    // Sikkerhetskopien tar dem med.
    host.autosave().unwrap();
    let mut again = Host::new(Some(data.clone()));
    assert!(again.recoverable().is_some());
    again.recover(true).unwrap();
    assert_eq!(files(&mut again), two());
    assert!(again.session.dirty());
    // Lagring og åpning.
    let path = dir.join("a.skcas");
    host.save_to(path.clone()).unwrap();
    assert!(!host.session.dirty());
    let mut other = Host::new(None);
    other.open(path).unwrap();
    assert_eq!(files(&mut other), two());
    assert!(!other.session.dirty());
    // «Nytt» gir et dokument uten Python.
    other.new_document().unwrap();
    assert_eq!(files(&mut other), json!([]));
    assert_eq!(other.session.to_document().unwrap().python, None);
}

#[test]
fn a_document_saved_without_python_opens_as_before() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    let path = dir.join("uten.skcas");
    host.save_to(path.clone()).unwrap();
    let saved = skolecas_doc::load(&path).unwrap();
    assert_eq!(saved.python, None);
    let mut other = Host::new(None);
    other.open(path).unwrap();
    assert_eq!(files(&mut other), json!([]));
    let document = other.session.to_document().unwrap();
    assert_eq!(document.python, None);
}

#[test]
fn open_file_reads_text_and_checks_names_and_size() {
    let dir = TempDir::new();
    let host = Mutex::new(Host::new(None));
    let open = |name: &str, purpose: &str| {
        call_file(
            &host,
            "python_open_file",
            json!({ "purpose": purpose }),
            &Chooses(Some(dir.join(name))),
        )
    };
    fs::write(dir.join("tall.csv"), "\u{feff}1;2\n").unwrap();
    let reply = open("tall.csv", "data").unwrap();
    assert_eq!(reply, json!({ "cancelled": false, "name": "tall.csv", "text": "1;2\n" }));
    // Navnet må kunne brukes i dokumentet bare for datafiler.
    fs::write(dir.join("a b.exe"), "x").unwrap();
    assert_eq!(open("a b.exe", "data").unwrap_err().code, "file.pythonBadName");
    fs::write(dir.join("prog.exe"), "x").unwrap();
    assert!(open("prog.exe", "program").is_ok());
    fs::write(dir.join("stor.py"), "x".repeat((1 << 20) + 1)).unwrap();
    assert_eq!(open("stor.py", "program").unwrap_err().code, "file.entryTooLarge");
    fs::write(dir.join("rar.py"), [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(open("rar.py", "program").unwrap_err().code, "file.pythonNotText");
    let cancelled =
        call_file(&host, "python_open_file", json!({ "purpose": "data" }), &Chooses(None));
    assert_eq!(cancelled.unwrap(), json!({ "cancelled": true, "name": "", "text": "" }));
    assert!(call_file(&host, "python_open_file", json!({}), &Chooses(None)).is_err());
}

#[test]
fn export_and_save_bytes_write_where_the_user_chose() {
    let dir = TempDir::new();
    let host = Mutex::new(Host::new(None));
    let to = |name: &str| Chooses(Some(dir.join(name)));
    let args = json!({ "name": "data.csv", "text": "a;b\n" });
    let done = call_file(&host, "python_export_file", args, &to("ut.csv")).unwrap();
    assert_eq!(done, json!({ "done": true }));
    assert_eq!(fs::read_to_string(dir.join("ut.csv")).unwrap(), "a;b\n");
    let args = json!({ "name": "data.csv", "text": "x" });
    let cancelled = call_file(&host, "python_export_file", args, &Chooses(None)).unwrap();
    assert_eq!(cancelled, json!({ "done": false }));
    let bad = json!({ "name": "x.exe", "text": "" });
    assert!(call_file(&host, "python_export_file", bad, &to("x")).is_err());

    // «iVBORw0KGgo=» er PNG-signaturen.
    let args = json!({ "name": "figur.png", "base64": "iVBORw0KGgo=" });
    call_file(&host, "python_save_bytes", args, &to("figur.png")).unwrap();
    assert_eq!(fs::read(dir.join("figur.png")).unwrap(), b"\x89PNG\r\n\x1a\n");
    for name in ["../x.png", "a/b.png", ".skjult", "", "a\0b.png"] {
        let args = json!({ "name": name, "base64": "iVBORw0KGgo=" });
        let error = call_file(&host, "python_save_bytes", args, &to("y")).unwrap_err();
        assert_eq!(error.code, "file.pythonBadName", "{name:?}");
    }
    let args = json!({ "name": "a.png", "base64": "a!" });
    assert!(call_file(&host, "python_save_bytes", args, &to("y")).is_err());
    assert!(!dir.join("y").exists());
}

#[test]
fn an_exam_refuses_import_allows_export_and_starts_without_python() {
    let dir = TempDir::new();
    let mut host = Host::with_exam(None, true);
    set(&mut host, two()).unwrap();
    host.start_exam(false, 0).unwrap();
    assert_eq!(files(&mut host), json!([]), "eksamen starter uten Python");
    let host = Mutex::new(host);
    fs::write(dir.join("a.py"), "print(1)").unwrap();
    let args = json!({ "purpose": "program" });
    let refused = call_file(&host, "python_open_file", args, &Chooses(Some(dir.join("a.py"))));
    assert!(refused.is_err());
    let args = json!({ "name": "main.py", "text": "print(2)" });
    call_file(&host, "python_export_file", args, &Chooses(Some(dir.join("ut.py")))).unwrap();
    assert_eq!(fs::read_to_string(dir.join("ut.py")).unwrap(), "print(2)");
}

#[test]
fn python_display_options_default_are_cleaned_and_survive_a_restart() {
    let dir = TempDir::new();
    let data = dir.join("data");
    let mut host = Host::new(Some(data.clone()));
    let settings =
        |host: &mut Host| call(host, "app_settings", json!({})).unwrap()["python"].clone();
    assert_eq!(
        settings(&mut host),
        json!({
            "completion": true, "completionKeywords": true, "liveCheck": true, "wrap": false,
            "layout": "auto", "verbosity": "summary", "fontSize": 15,
            "fontSizeLarge": 24, "split": 50
        })
    );
    let mut all = call(&mut host, "app_settings", json!({})).unwrap();
    all["python"] = json!({
        "wrap": true, "layout": "stacked", "verbosity": "all", "fontSize": 17, "fontSizeLarge": 32,
        "split": 90, "completion": false
    });
    call(&mut host, "set_app_settings", json!({ "settings": all })).unwrap();
    let python = settings(&mut host);
    // 17 finnes ikke og blir standard, 90 holdes innenfor 25 til 75.
    assert_eq!((&python["fontSize"], &python["fontSizeLarge"]), (&json!(15), &json!(32)));
    assert_eq!(python["split"], 75);
    assert_eq!(python["layout"], "stacked");
    assert_eq!(python["completion"], false);
    assert_eq!(settings(&mut Host::new(Some(data.clone()))), python);

    // Et ukjent valg eller en verdi av feil type ødelegger ikke resten av filen.
    let bad = json!({ "python": { "layout": "diagonal", "fontSize": "stor", "wrap": true } });
    fs::write(data.join("settings.json"), bad.to_string()).unwrap();
    let mut host = Host::new(Some(data));
    let python = settings(&mut host);
    assert_eq!(
        (&python["layout"], &python["fontSize"], &python["wrap"]),
        (&json!("auto"), &json!(15), &json!(true))
    );
}

#[test]
fn app_wide_display_options_default_are_cleaned_and_migrate_old_files() {
    let dir = TempDir::new();
    let data = dir.join("data");
    fs::create_dir_all(&data).unwrap();
    let load = |data: &std::path::Path| {
        call(&mut Host::new(Some(data.to_path_buf())), "app_settings", json!({})).unwrap()
    };
    let fresh = load(&data);
    assert_eq!(
        (&fresh["hiddenApps"], &fresh["dyslexia"], &fresh["largeScreen"], &fresh["pythonFigures"]),
        (&json!([]), &json!(false), &json!(false), &json!("asPython"))
    );
    // Gammel fil: Storskjerm lå under python.
    fs::write(data.join("settings.json"), json!({ "python": { "large": true } }).to_string())
        .unwrap();
    assert_eq!(load(&data)["largeScreen"], true);
    // Ukjente id-er filtreres bort, og minst ett arbeidsområde er synlig.
    let hidden = json!({ "hiddenApps": ["python", "nope", "python", "cas"], "dyslexia": "ja" });
    fs::write(data.join("settings.json"), hidden.to_string()).unwrap();
    let loaded = load(&data);
    assert_eq!(loaded["hiddenApps"], json!(["cas", "python"]));
    assert_eq!(loaded["dyslexia"], false);
    let all = json!({ "hiddenApps": ["cas", "graph", "geometry", "threeD", "sheet", "python", "probability", "calculator"] });
    fs::write(data.join("settings.json"), all.to_string()).unwrap();
    assert_eq!(load(&data)["hiddenApps"].as_array().unwrap().len(), 7);
    // En hel fil i formatet fra før redesignet leses som før og settes ikke til side.
    let mut old = fresh.clone();
    let object = old.as_object_mut().unwrap();
    for key in ["hiddenApps", "dyslexia", "largeScreen", "pythonFigures"] {
        object.remove(key);
    }
    object.insert("theme".into(), json!("dark"));
    object.insert("fontSize".into(), json!(18));
    object["python"]["large"] = json!(true);
    fs::write(data.join("settings.json"), old.to_string()).unwrap();
    let loaded = load(&data);
    assert_eq!(
        (&loaded["theme"], &loaded["fontSize"], &loaded["largeScreen"]),
        (&json!("dark"), &json!(18), &json!(true))
    );
    let aside = fs::read_dir(&data)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().contains("damaged"));
    assert!(!aside, "en gyldig gammel fil skal ikke settes til side");
}
