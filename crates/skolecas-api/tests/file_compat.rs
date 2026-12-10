//! Filer fra nyere underversjoner: felt appen ikke kjenner, skal overleve at filen åpnes og
//! lagres.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use skolecas_api::rpc::call;
use skolecas_api::{CasMode, Host, InputResult, LayoutState, NoticeKind, PanelSize, ViewUpdate};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skolecas-compat-{}-{n}", std::process::id()));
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

fn input(host: &mut Host, text: &str) -> u64 {
    match host.session.eval_input(text) {
        InputResult::Ok { object } => object.id,
        other => panic!("{text}: {other:?}"),
    }
}

fn read(path: &Path) -> Value {
    let mut archive = ZipArchive::new(Cursor::new(fs::read(path).unwrap())).unwrap();
    let mut text = String::new();
    archive.by_name("document.json").unwrap().read_to_string(&mut text).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn write(path: &Path, document: &Value) {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("document.json", SimpleFileOptions::default()).unwrap();
    zip.write_all(document.to_string().as_bytes()).unwrap();
    fs::write(path, zip.finish().unwrap().into_inner()).unwrap();
}

/// Et dokument med noe på hvert sted i filen, slik appen lagrer det.
fn ordinary(dir: &TempDir) -> Value {
    let mut host = Host::new(None);
    input(&mut host, "a = 2");
    input(&mut host, "A = (1, 2)");
    host.session.cas_eval(1, "2 + 1", CasMode::Exact);
    host.session.cas_eval(2, "x^2 - 4", CasMode::Factor);
    host.session.sheet_set("A1", "3").unwrap();
    host.session.sheet_set("B2", "=A1*2").unwrap();
    host.session.sheet_bold("A1", true).unwrap();
    // En celle med bare formatering.
    host.session.sheet_bold("C5", true).unwrap();
    let mut probability = host.session.probability_settings();
    probability.cumulative = true;
    host.session.set_probability_settings(&probability).unwrap();
    let state = host.session.view_state();
    host.session.set_view_state(ViewUpdate {
        generation: state.generation,
        layout: Some(LayoutState {
            app: "cas".into(),
            perspective: false,
            panels: vec![PanelSize { id: "cas".into(), size: 0.3 }],
        }),
        graphics: None,
        graphics2: None,
        camera: None,
    });
    let path = dir.join("vanlig.skcas");
    host.save_to(path.clone()).unwrap();
    read(&path)
}

/// Stedene et ukjent felt legges, som JSON-pekere til objektet det legges i.
const PLACES: &[&str] = &[
    "",
    "/metadata",
    "/header",
    "/tasks/0",
    "/tasks/0/plane",
    "/tasks/0/space",
    "/tasks/0/plane/objects/0",
    "/tasks/0/plane/objects/0/style",
    "/tasks/0/plane/objects/0/toolDefinition",
    "/tasks/0/plane/objects/1",
    "/tasks/0/plane/objects/1/style",
    "/tasks/0/plane/casRows/0",
    "/tasks/0/plane/casRows/0/output",
    "/tasks/0/plane/casRows/1",
    "/tasks/0/spreadsheetLayout",
    "/tasks/0/spreadsheetLayout/formats/A1",
    "/tasks/0/spreadsheetLayout/formats/C5",
    "/tasks/0/probability",
    "/tasks/0/views",
    "/tasks/0/views/graphics",
    "/tasks/0/views/graphics2",
    "/tasks/0/views/view3d",
    "/tasks/0/layout",
    "/tasks/0/layout/panels/0",
    "/settings",
];

fn newer(dir: &TempDir) -> Value {
    let mut document = ordinary(dir);
    document["format"]["minor"] = json!(9);
    for (n, place) in PLACES.iter().enumerate() {
        let object = document
            .pointer_mut(place)
            .and_then(Value::as_object_mut)
            .unwrap_or_else(|| panic!("ingen «{place}»"));
        object.insert("fraSenere".into(), json!({"nr": n}));
    }
    document
}

#[track_caller]
fn assert_kept(saved: &Value, places: &[&str]) {
    let missing: Vec<_> = places
        .iter()
        .filter(|place| {
            let n = PLACES.iter().position(|p| p == *place).unwrap();
            saved.pointer(&format!("{place}/fraSenere/nr")) != Some(&json!(n))
        })
        .collect();
    assert!(missing.is_empty(), "borte etter lagring: {missing:?}");
}

#[test]
fn unknown_fields_survive_open_and_save() {
    let dir = TempDir::new();
    let path = dir.join("ny.skcas");
    write(&path, &newer(&dir));
    let mut host = Host::new(None);
    host.open(path.clone()).unwrap();
    // Eieren får vite at filen kommer fra en nyere versjon.
    let notices = host.take_notices();
    assert!(
        notices
            .iter()
            .any(|n| n.kind == NoticeKind::NewerFormat && n.version.as_deref() == Some("3.9")),
        "{notices:?}"
    );
    host.save_to(path.clone()).unwrap();
    let saved = read(&path);
    assert_kept(&saved, PLACES);
    // Filen merkes med formatet den skrives i, og feltene overlever også neste runde.
    assert_eq!(saved["format"], json!({"major": 3, "minor": 2}));
    let mut again = Host::new(None);
    again.open(path.clone()).unwrap();
    assert!(again.take_notices().iter().all(|n| n.kind != NoticeKind::NewerFormat));
    again.save_to(path.clone()).unwrap();
    assert_kept(&read(&path), PLACES);
}

#[test]
fn unknown_fields_follow_what_they_belong_to_through_edits() {
    let dir = TempDir::new();
    let path = dir.join("ny.skcas");
    write(&path, &newer(&dir));
    let mut host = Host::new(None);
    host.open(path.clone()).unwrap();
    let point = host.session.objects().iter().find(|o| o.name.as_deref() == Some("A")).unwrap().id;
    assert!(host.session.drag_object(point, 1.0, 1.0, 1));
    input(&mut host, "b = 7");
    host.session.sheet_set("C3", "5").unwrap();
    let state = host.session.view_state();
    host.session.set_view_state(ViewUpdate {
        generation: state.generation,
        layout: state.layout,
        graphics: Some(skolecas_doc::ViewportBounds { xmin: 0.0, xmax: 4.0, ymin: 0.0, ymax: 3.0 }),
        graphics2: None,
        camera: Some(skolecas_api::OrbitState {
            azimuth: 1.0,
            elevation: 0.2,
            half: 3.0,
            center: [0.0; 3],
        }),
    });
    let mut settings = host.session.settings();
    settings.graphics.grid_visible = false;
    host.session.set_settings(settings);
    host.save_to(path.clone()).unwrap();
    let saved = read(&path);
    assert_eq!(saved["tasks"][0]["views"]["graphics"]["gridVisible"], json!(false));
    assert_eq!(saved["tasks"][0]["views"]["graphics"]["viewport"]["xmax"], json!(4.0));
    assert_kept(&saved, PLACES);
}

/// Det som hørte til noe som er byttet ut, følger ikke med til det nye.
#[test]
fn unknown_fields_are_not_moved_to_other_content() {
    let dir = TempDir::new();
    let path = dir.join("ny.skcas");
    write(&path, &newer(&dir));
    let mut host = Host::new(None);
    host.open(path.clone()).unwrap();
    let point = host.session.objects().iter().find(|o| o.name.as_deref() == Some("A")).unwrap().id;
    assert!(host.session.delete_object(point));
    input(&mut host, "A = (5, 5)");
    host.session.cas_eval(2, "x^2 - 9", CasMode::Factor);
    host.session.sheet_set("A1", "4").unwrap();
    host.save_to(path.clone()).unwrap();
    let saved = read(&path);
    let new_point = saved["tasks"][0]["plane"]["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "A")
        .unwrap();
    assert_eq!(new_point.get("fraSenere"), None);
    assert_eq!(new_point["style"].get("fraSenere"), None);
    assert_eq!(saved["tasks"][0]["plane"]["casRows"][1].get("fraSenere"), None);
    assert_eq!(saved["tasks"][0]["spreadsheetLayout"]["formats"]["A1"].get("fraSenere"), None);
    assert_kept(
        &saved,
        &["/tasks/0/plane/objects/0", "/tasks/0/plane/casRows/0", "/tasks/0/spreadsheetLayout"],
    );
    // Appens valg for nye dokumenter får ikke dette dokumentets felt.
    let mut other = Host::new(None);
    other.open(path.clone()).unwrap();
    let mut app = other.app_settings();
    app.defaults = other.session.settings();
    other.set_app_settings(app).unwrap();
    other.new_document().unwrap();
    let fresh = dir.join("tom.skcas");
    other.save_to(fresh.clone()).unwrap();
    assert!(!read(&fresh).to_string().contains("fraSenere"));
}

/// Nullstilles formateringen, står det ukjente igjen i en celle med samme innhold, og filen kan
/// leses. En celle uten innhold har bare formateringen å kjennes igjen på.
#[test]
fn unknown_cell_format_fields_after_a_reset() {
    let dir = TempDir::new();
    let path = dir.join("ny.skcas");
    write(&path, &newer(&dir));
    let mut host = Host::new(None);
    host.open(path.clone()).unwrap();
    host.session.sheet_bold("A1", false).unwrap();
    host.session.sheet_bold("C5", false).unwrap();
    host.save_to(path.clone()).unwrap();
    let saved = read(&path);
    assert_kept(&saved, &["/tasks/0/spreadsheetLayout", "/tasks/0/spreadsheetLayout/formats/A1"]);
    assert_eq!(saved.pointer("/tasks/0/spreadsheetLayout/formats/C5"), None);
    let mut again = Host::new(None);
    again.open(path.clone()).unwrap();
    again.save_to(path.clone()).unwrap();
    assert_kept(
        &read(&path),
        &["/tasks/0/spreadsheetLayout", "/tasks/0/spreadsheetLayout/formats/A1"],
    );
}

/// Sikkerhetskopien tar med seg feltene.
#[test]
fn unknown_fields_survive_autosave_and_recovery() {
    let dir = TempDir::new();
    let path = dir.join("ny.skcas");
    write(&path, &newer(&dir));
    let data = dir.join("data");
    fs::create_dir_all(&data).unwrap();
    let mut host = Host::new(Some(data.clone()));
    host.open(path.clone()).unwrap();
    input(&mut host, "b = 7");
    host.autosave().unwrap();
    drop(host);
    let mut host = Host::new(Some(data));
    host.recover(true).unwrap();
    let recovered = dir.join("gjenopprettet.skcas");
    host.save_to(recovered.clone()).unwrap();
    assert_kept(&read(&recovered), PLACES);
}

/// Begrensninger: utsnittet, kameraet og avrundingen er lukkede verdier, og `dynamics` og de
/// leselige verktøyene skrives på nytt av appens egne typer.
#[test]
fn unknown_fields_inside_values_the_app_rewrites_are_not_kept() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    let ids = [
        input(&mut host, "A = (0, 0)"),
        input(&mut host, "B = (2, 0)"),
        input(&mut host, "M = Midtpunkt(A, B)"),
    ];
    let layout = json!({ "app": "cas", "perspective": true,
                         "panels": [{ "id": "cas", "size": 1.0 }] });
    for (command, args) in [
        ("perspective_save", json!({ "name": "p", "scope": "document", "layout": layout })),
        (
            "customtool_create",
            json!({ "name": "Midten", "help": "", "icon": "", "inputs": &ids[..2],
                    "outputs": &ids[2..], "library": false }),
        ),
    ] {
        call(&mut host, command, args).unwrap();
    }
    let path = dir.join("vanlig.skcas");
    host.save_to(path.clone()).unwrap();
    let mut document = read(&path);
    document["format"]["minor"] = json!(9);
    let places = [
        "/tasks/0/views/graphics/viewport",
        "/tasks/0/views/view3d/camera",
        "/settings/rounding",
        "/tasks/0/dynamics",
        "/tasks/0/dynamics/perspectives/0",
        "/tasks/0/customTools/0",
    ];
    for place in places {
        document.pointer_mut(place).unwrap()["fraSenere"] = json!(1);
    }
    let path = dir.join("ny.skcas");
    write(&path, &document);
    let mut host = Host::new(None);
    host.open(path.clone()).unwrap();
    host.save_to(path.clone()).unwrap();
    let saved = read(&path);
    for place in places {
        assert_eq!(saved.pointer(place).unwrap().get("fraSenere"), None, "{place}");
    }
}

/// Begrensninger: innhold appen ikke kan lese, stopper hele filen, mens et ukjent valg blir til
/// standardvalget.
#[test]
fn newer_content_the_app_cannot_read_rejects_the_file_or_takes_the_default() {
    let dir = TempDir::new();
    let mut document = ordinary(&dir);
    document["format"]["minor"] = json!(9);
    let path = dir.join("ny.skcas");
    for (place, value) in [
        ("/tasks/0/plane/objects/0/kind", json!("fraSenere")),
        ("/tasks/0/plane/objects/0/toolDefinition/tool", json!("FraSenere")),
        ("/tasks/0/plane/objects/0/style", Value::Null),
        ("/settings/fontSize", json!(100_000)),
    ] {
        let mut changed = document.clone();
        *changed.pointer_mut(place).unwrap_or_else(|| panic!("ingen «{place}»")) = value;
        write(&path, &changed);
        assert!(Host::new(None).open(path.clone()).is_err(), "{place}");
    }
    document["settings"]["angleUnit"] = json!("fraSenere");
    write(&path, &document);
    let mut host = Host::new(None);
    host.open(path.clone()).unwrap();
    host.save_to(path.clone()).unwrap();
    assert_eq!(read(&path)["settings"]["angleUnit"], json!("degrees"));
}

/// Filer fra før lagrer intervallet i `Nullpunkt(f, 1, -1, 1)`. De åpnes uten å skrives om, og
/// objektet viser feilen som sier hvor definisjonsmengden hører hjemme.
#[test]
fn an_old_interval_command_opens_and_shows_the_error() {
    use skolecas_api::Session;

    let mut s = Session::new();
    for text in ["f(x) = x^2 - 1", "A = Nullpunkt(f, 1)", "B = Ekstremalpunkt(f, 1)", "C = (1, 2)"]
    {
        assert!(matches!(s.eval_input(text), InputResult::Ok { .. }), "{text}");
    }
    let mut document = s.to_document().unwrap();
    for object in &mut document.tasks[0].plane.objects {
        let range = match object.name.as_str() {
            "A" => ["-1", "1"],
            "B" => ["-2", "2"],
            _ => continue,
        };
        object.definition = object
            .definition
            .replace("Nullpunkt(f, 1)", "Nullpunkt(f, 1, -1, 1)")
            .replace("Ekstremalpunkt(f, 1)", "Ekstremalpunkt(f, 1, -2, 2)");
        let args = object.tool_definition.as_mut().and_then(|t| t.get_mut("args")).unwrap();
        args.as_array_mut().unwrap().extend(range.map(|r| json!(r)));
    }
    let mut old = Session::new();
    old.load_document(&document).expect("gamle filer kan åpnes");
    let objects = old.objects();
    for (name, expected) in [("A", "Nullpunkt(f, 1, -1, 1)"), ("B", "Ekstremalpunkt(f, 1, -2, 2)")]
    {
        let object = objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap();
        let error = object.error.as_ref().unwrap_or_else(|| panic!("{name}: ingen feil"));
        assert_eq!(error.code, "cas.intervalRemoved", "{name}");
        // Definisjonen står som den ble lagret.
        assert!(object.text.contains(expected), "{name}: {}", object.text);
    }
    // Resten av dokumentet er uberørt.
    let point = objects.iter().find(|o| o.name.as_deref() == Some("C")).unwrap();
    assert_eq!(point.error, None);
    // Lagrer en gang til uten å skrive om definisjonen.
    let saved = old.to_document().unwrap();
    let a = saved.tasks[0].plane.objects.iter().find(|o| o.name == "A").unwrap();
    assert!(a.definition.contains("Nullpunkt(f, 1, -1, 1)"), "{}", a.definition);
}
