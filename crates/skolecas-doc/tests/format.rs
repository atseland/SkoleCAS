use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use skolecas_doc::*;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// En tom mappe som fjernes igjen.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skolecas-doc-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn file_with(document: &Value) -> Vec<u8> {
    zip_with(&[("document.json", document.to_string().as_bytes())])
}

fn graphics_view(offset: f64, grid_type: GridType) -> GraphicsView {
    GraphicsView {
        viewport: ViewportBounds {
            xmin: -offset,
            xmax: offset,
            ymin: -offset / 2.0,
            ymax: offset / 3.0,
        },
        axes_visible: false,
        grid_visible: false,
        grid_type,
        numbers_visible: false,
        x_label: "t".into(),
        y_label: "s".into(),
        lock_ratio: false,
        ratio: offset,
        background: "#102030".into(),
        viewport_saved: true,
        unknown: later("visning"),
    }
}

/// Et felt appen ikke kjenner.
fn later(value: &str) -> UnknownFields {
    UnknownFields::from([("senere".to_owned(), json!(value))])
}

/// Et dokument der hvert felt har en annen verdi enn standardverdien, med to oppgaver.
fn full_document() -> Document {
    Document {
        format: FormatVersion::CURRENT,
        metadata: Metadata {
            title: "Oppgave 3 – æøå".into(),
            created: 1_700_000_000_000,
            modified: 1_700_000_100_000,
            app_version: "9.8.7".into(),
            unknown: later("metadata"),
        },
        header: Header {
            candidate: "1234".into(),
            subject: "R1".into(),
            date: "2027-05-20".into(),
            unknown: later("topptekst"),
        },
        cas_log_attached: true,
        settings: Settings {
            rounding: Rounding { mode: RoundingMode::SignificantFigures, digits: 5 },
            angle_unit: AngleUnit::Radians,
            language: Language::Nn,
            font_size: 22,
            labeling: Labeling::PointsOnly,
            answer_form: AnswerForm::Decimal,
            chosen: true,
            unknown: later("valg"),
        },
        tasks: vec![full_task(), second_task()],
        unknown: BTreeMap::from([
            // Eldre versjoner skrev dette feltet; det brukes ikke, men blir stående.
            ("examMode".into(), json!({ "enabled": false })),
            ("senere".into(), json!([1, 2])),
        ]),
    }
}

/// En annen oppgave med et objekt med samme navn som i den første.
fn second_task() -> Task {
    Task {
        name: "Oppgave 2".into(),
        plane: SurfaceContent {
            objects: vec![ObjectRecord {
                name: "M".into(),
                kind: "point".into(),
                definition: "M = (5, 6)".into(),
                ..ObjectRecord::default()
            }],
            ..SurfaceContent::default()
        },
        python: Some(PythonProgram { text: "print('to')\n".into(), ..PythonProgram::default() }),
        ..Task::default()
    }
}

/// En oppgave der hvert felt har en annen verdi enn standardverdien.
fn full_task() -> Task {
    Task {
        name: "Oppgave 1 – æøå".into(),
        space: SurfaceContent {
            objects: vec![ObjectRecord {
                name: "S".into(),
                kind: "plane3".into(),
                definition: "S: x + y + z = 1".into(),
                ..ObjectRecord::default()
            }],
            cas_rows: vec![CasRow { input: "x + y + z = 1".into(), ..CasRow::default() }],
            unknown: later("flate"),
        },
        plane: SurfaceContent {
            unknown: UnknownFields::new(),
            objects: vec![
                ObjectRecord {
                    name: "M".into(),
                    kind: "point".into(),
                    definition: "M = (1, 2)".into(),
                    tool_definition: Some(json!({"tool": "Midpoint", "args": ["A", "B"]})),
                    style: Style {
                        color: "#ff0000".into(),
                        thickness: 4.5,
                        point_size: 11.0,
                        line_dash: LineDash::DashDot,
                        fill_opacity: 0.75,
                        label_visible: false,
                        label_mode: LabelMode::NameAndValue,
                        layer: 3,
                        hidden: true,
                        auxiliary: true,
                        fixed: true,
                        dash_auto: false,
                        point_style: PointStyle::Cross,
                        condition: Some("a > 2".into()),
                        unselectable: true,
                        unknown: later("stil"),
                    },
                    caption: Some("Midtpunktet".into()),
                    unknown: later("objekt"),
                },
                ObjectRecord { name: "f".into(), ..ObjectRecord::default() },
            ],
            cas_rows: vec![CasRow {
                input: "solve(x^2 = 2)".into(),
                graphics: None,
                interpretation: Some(Interpretation::Definition),
                flipped: true,
                included: Some(false),
                mode: CasMode::Numeric,
                output: Some(CasOutput {
                    text: "x = 1.41".into(),
                    latex: Some(r"x = 1.41".into()),
                    unknown: later("svar"),
                }),
                unknown: later("rad"),
            }],
        },
        spreadsheet: BTreeMap::from([("A1".into(), "2".into()), ("B7".into(), "=A1^2".into())]),
        spreadsheet_layout: Some(json!({"widths": {"A": 120}})),
        views: Views {
            graphics: graphics_view(3.0, GridType::Polar),
            graphics2: graphics_view(0.1, GridType::Isometric),
            view3d: View3d {
                camera: Camera {
                    azimuth: 1.25,
                    elevation: -0.5,
                    distance: 42.0,
                    target: [1.0, 2.0, 3.0],
                },
                camera_saved: true,
                unknown: later("rom"),
            },
            unknown: later("visninger"),
        },
        layout: Layout {
            sub_app: SubApp::TreD,
            panels: vec![Panel {
                id: "algebra".into(),
                visible: true,
                size: 0.3,
                unknown: later("panel"),
            }],
            perspective: true,
            unknown: later("oppsett"),
        },
        // Valgene står i dokumentet, ikke i oppgaven.
        settings: Settings::default(),
        probability: Some(serde_json::json!({ "distribution": "normal" })),
        dynamics: Some(serde_json::json!({ "perspectives": [] })),
        custom_tools: Some(serde_json::json!([{ "name": "Passer" }])),
        python: Some(PythonProgram {
            text: "print('hei æøå')\n".into(), unknown: later("python")
        }),
        answers: BTreeMap::from([("a".into(), "x = 2 – æøå".into())]),
        figures: BTreeMap::from([(
            "b".into(),
            ViewportBounds { xmin: -1.0, xmax: 4.0, ymin: -2.0, ymax: 3.0 },
        )]),
        unknown: later("oppgave"),
    }
}

/// Den første oppgaven i et dokument som er lest.
fn first(document: &Document) -> &Task {
    &document.tasks[0]
}

/// Et dokument med én oppgave.
fn single(task: Task) -> Document {
    Document { tasks: vec![task], ..Document::default() }
}

/// JSON-en til et 3.0-dokument med én oppgave med innholdet `task`.
fn one_task(task: Value) -> Value {
    json!({"format": {"major": 3}, "tasks": [task]})
}

#[test]
fn every_field_round_trips() {
    let document = full_document();
    assert_eq!(from_bytes(&to_bytes(&document).unwrap()).unwrap(), document);

    let dir = TempDir::new();
    let path = dir.0.join("oppgave.skcas");
    save(&document, &path).unwrap();
    assert_eq!(load(&path).unwrap(), document);
}

#[test]
fn default_and_new_documents_round_trip() {
    for document in [Document::default(), Document::new("Ny")] {
        assert_eq!(from_bytes(&to_bytes(&document).unwrap()).unwrap(), document);
    }
    let mut document = Document::new("Ny");
    assert!(document.metadata.created > 0);
    document.metadata.modified = 0;
    document.touch();
    assert!(document.metadata.modified >= document.metadata.created);
}

#[test]
fn json_uses_the_agreed_names() {
    let value = serde_json::to_value(full_document()).unwrap();
    assert_eq!(value["format"], json!({"major": 3, "minor": 2}));
    assert_eq!(value["casLogAttached"], true);
    assert_eq!(value["header"]["date"], "2027-05-20");
    let task = &value["tasks"][0];
    assert_eq!(task["answers"]["a"], "x = 2 – æøå");
    assert_eq!(task["figures"]["b"], json!({"xmin": -1.0, "xmax": 4.0, "ymin": -2.0, "ymax": 3.0}));
    assert_eq!(task["plane"]["casRows"][0]["included"], false);
    assert_eq!(task["name"], "Oppgave 1 – æøå");
    assert_eq!(task["plane"]["casRows"][0]["mode"], "numeric");
    assert_eq!(task["layout"]["subApp"], "3d");
    assert_eq!(value["settings"]["language"], "nn");
    assert_eq!(value["header"]["candidate"], "1234");
    assert_eq!(task["plane"]["objects"][0]["toolDefinition"]["tool"], "Midpoint");
    // Valgene står bare i dokumentet.
    assert!(task.get("settings").is_none());
}

#[test]
fn archive_has_readme_and_deflated_document() {
    let mut document = full_document();
    for task in &mut document.tasks {
        task.python = None;
    }
    let bytes = to_bytes(&document).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    assert_eq!(archive.len(), 2);
    let mut readme = String::new();
    archive.by_name("README.txt").unwrap().read_to_string(&mut readme).unwrap();
    assert!(readme.contains("SkoleCAS"));
    let method = archive.by_name("document.json").unwrap().compression();
    assert_eq!(method, zip::CompressionMethod::Deflated);
}

#[test]
fn big_document_round_trips_quickly() {
    let template = full_task().plane.objects.remove(0);
    let mut task = Task::default();
    task.plane.objects = (0..10_000)
        .map(|i| ObjectRecord {
            name: format!("P_{i}"),
            definition: format!("P_{i} = ({i}, {})", i * 7 % 1000),
            ..template.clone()
        })
        .collect();
    let document = Document { tasks: vec![task], ..Document::new("Stor") };
    let dir = TempDir::new();
    let path = dir.0.join("stor.skcas");

    let start = Instant::now();
    save(&document, &path).unwrap();
    let loaded = load(&path).unwrap();
    let elapsed = start.elapsed();

    assert_eq!(loaded, document);
    // Ca. 0.4 s i debug på en M-Mac, 1.2 s på en delt CI-maskin. Grensen skal fange kvadratisk
    // oppførsel (som ville gitt titalls sekunder), ikke variasjon mellom maskiner.
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
    println!("10 000 objekter: {elapsed:?}");
}

#[test]
fn corrupted_files_give_errors() {
    let good = to_bytes(&full_document()).unwrap();
    let truncated = &good[..good.len() / 2];
    for bytes in [&b""[..], b"dette er ikke en zip-fil", truncated] {
        let error = from_bytes(bytes).unwrap_err();
        assert!(matches!(error, DocError::Archive(_)), "{error:?}");
        assert!(error.to_string().contains("skadet"));
    }

    // Skadet innhold i et ellers lesbart arkiv.
    let json = br#"{"format":{"major": 3}}"#;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("document.json", stored).unwrap();
    zip.write_all(json).unwrap();
    let mut bytes = zip.finish().unwrap().into_inner();
    let at = bytes.windows(json.len()).position(|w| w == json).unwrap();
    bytes[at] = b'[';
    assert!(matches!(from_bytes(&bytes), Err(DocError::Archive(_))));
}

#[test]
fn bad_contents_give_errors() {
    let missing = zip_with(&[("README.txt", b"hei")]);
    assert!(matches!(from_bytes(&missing), Err(DocError::MissingDocument)));

    let not_json = zip_with(&[("document.json", b"{")]);
    assert!(matches!(from_bytes(&not_json), Err(DocError::Json(_))));

    for value in [json!({}), json!([]), json!({"format": "en"})] {
        assert!(matches!(from_bytes(&file_with(&value)), Err(DocError::Invalid(_))), "{value}");
    }

    let wrong_type = one_task(json!({"plane": {"objects": 5}}));
    assert!(matches!(from_bytes(&file_with(&wrong_type)), Err(DocError::Json(_))));
    let wrong_type = json!({"format": {"major": 3}, "tasks": {"plane": {}}});
    assert!(matches!(from_bytes(&file_with(&wrong_type)), Err(DocError::Json(_))));

    assert!(matches!(load("/finnes/ikke.skcas"), Err(DocError::Io { .. })));
}

#[test]
fn newer_major_version_is_refused_in_norwegian() {
    // Innholdet kan ha en helt annen form; versjonen sjekkes først.
    let future = json!({"format": {"major": 4, "minor": 4}, "tasks": "noe helt annet"});
    let error = from_bytes(&file_with(&future)).unwrap_err();
    assert!(matches!(error, DocError::NewerVersion { .. }), "{error:?}");
    let message = error.to_string();
    assert!(message.contains("nyere versjon") && message.contains("4.4"), "{message}");
}

#[test]
fn unknown_fields_and_choices_from_newer_minor_versions_are_ignored() {
    let mut value = serde_json::to_value(full_document()).unwrap();
    value["format"]["minor"] = json!(9);
    value["nyttFelt"] = json!({"a": 1});
    value["metadata"]["forfatter"] = json!("x");
    let task = &mut value["tasks"][0];
    task["plane"]["objects"][0]["style"]["skygge"] = json!(true);
    task["plane"]["objects"][0]["style"]["lineDash"] = json!("wavy");
    task["views"]["graphics"]["gridType"] = json!("hex");
    task["layout"]["subApp"] = json!("statistikk");
    value["settings"]["language"] = json!("se");
    let document = from_bytes(&file_with(&value)).unwrap();
    assert_eq!(document.format, FormatVersion { major: 3, minor: 9 });
    let task = first(&document);
    assert_eq!(task.plane.objects[0].style.line_dash, LineDash::Solid);
    assert_eq!(task.views.graphics.grid_type, GridType::Major);
    assert_eq!(task.layout.sub_app, SubApp::Cas);
    assert_eq!(document.settings.language, Language::Nb);
    assert_eq!(document.settings.font_size, 22);

    // Ved lagring merkes filen med formatet den faktisk skrives i.
    let saved = from_bytes(&to_bytes(&document).unwrap()).unwrap();
    assert_eq!(saved.format, FormatVersion::CURRENT);
}

#[test]
fn a_cas_row_remembers_how_it_is_read() {
    let mut document = full_document();
    document.tasks[0].plane.cas_rows[0].interpretation = Some(Interpretation::Equation);
    let back = from_bytes(&to_bytes(&document).unwrap()).unwrap();
    assert_eq!(first(&back).plane.cas_rows[0].interpretation, Some(Interpretation::Equation));
    // Uten valg skrives ikke feltet, og en fil uten feltet åpnes som før.
    let mut plain = serde_json::to_value(full_document()).unwrap();
    let row = &mut plain["tasks"][0]["plane"]["casRows"][0];
    row.as_object_mut().unwrap().remove("interpretation");
    let read = from_bytes(&file_with(&plain)).unwrap();
    assert_eq!(first(&read).plane.cas_rows[0].interpretation, None);
    let value = serde_json::to_value(&back).unwrap();
    assert_eq!(value["tasks"][0]["plane"]["casRows"][0]["interpretation"], json!("equation"));
    // Et valg fra en nyere versjon som denne ikke kjenner, gir standardlesingen.
    plain["tasks"][0]["plane"]["casRows"][0]["interpretation"] = json!("noeNytt");
    let read = from_bytes(&file_with(&plain)).unwrap();
    assert_eq!(first(&read).plane.cas_rows[0].interpretation, None);
}

#[test]
fn spreadsheet_sub_app_is_saved_and_read() {
    let mut document = full_document();
    document.tasks[0].layout.sub_app = SubApp::Regneark;
    let back = from_bytes(&to_bytes(&document).unwrap()).unwrap();
    assert_eq!(first(&back).layout.sub_app, SubApp::Regneark);
    let mut value = serde_json::to_value(full_document()).unwrap();
    value["tasks"][0]["layout"]["subApp"] = json!("regneark");
    let read = from_bytes(&file_with(&value)).unwrap();
    assert_eq!(first(&read).layout.sub_app, SubApp::Regneark);
}

#[test]
fn removed_graph_and_geometry_sub_apps_open_in_cas() {
    for removed in ["graf", "geometri"] {
        let mut value = serde_json::to_value(full_document()).unwrap();
        value["tasks"][0]["layout"]["subApp"] = json!(removed);
        let read = from_bytes(&file_with(&value)).unwrap();
        assert_eq!(first(&read).layout.sub_app, SubApp::Cas, "{removed}");
    }
    let mut value = serde_json::to_value(full_document()).unwrap();
    value["tasks"][0]["layout"].as_object_mut().unwrap().remove("subApp");
    assert_eq!(first(&from_bytes(&file_with(&value)).unwrap()).layout.sub_app, SubApp::Cas);
}

#[test]
fn missing_fields_get_defaults() {
    let value = one_task(json!({"plane": {"objects": [{"definition": "a = 1"}]}}));
    let document = from_bytes(&file_with(&value)).unwrap();
    assert_eq!(first(&document).plane.objects[0].style, Style::default());
    assert_eq!(first(&document).name, "");
    assert_eq!(document.settings, Settings::default());
    assert_eq!(document.header, Header::default());
    // Uten oppgaver er listen tom; appen gir dokumentet en oppgave.
    let empty = from_bytes(&file_with(&json!({"format": {"major": 3}}))).unwrap();
    assert!(empty.tasks.is_empty());
}

#[test]
fn older_versions_are_refused() {
    // Før 2.0 hadde dokumentet én flate, og før 3.0 ingen oppgaver (`plane` og `space` på øverste
    // nivå). Slike filer leses ikke (docs/besvarelse.md, P2).
    for major in [0, 1, 2] {
        let old = json!({"format": {"major": major, "minor": 3}, "metadata": {"title": "Gammel"}});
        let error = from_bytes(&file_with(&old)).unwrap_err();
        assert!(matches!(error, DocError::Invalid(_)), "{error:?}");
        assert!(error.to_string().contains(&format!("{major}.3")), "{error}");
    }
    let two = json!({"format": {"major": 2, "minor": 0}, "plane": {"objects": []}});
    let error = from_bytes(&file_with(&two)).unwrap_err();
    assert!(error.to_string().contains("leses ikke lenger"), "{error}");
}

#[test]
fn both_surfaces_are_written_and_read_apart() {
    let document = full_document();
    let value = serde_json::to_value(&document).unwrap();
    let task = &value["tasks"][0];
    assert_eq!(task["plane"]["objects"][0]["name"], "M");
    assert_eq!(task["space"]["objects"][0]["name"], "S");
    assert_eq!(task["space"]["casRows"][0]["input"], "x + y + z = 1");
    assert!(value.get("plane").is_none() && value.get("objects").is_none());
    let back = from_bytes(&to_bytes(&document).unwrap()).unwrap();
    assert_eq!(first(&back).space, first(&document).space);
    assert_eq!(first(&back).plane, first(&document).plane);
    assert_ne!(first(&back).plane.objects, first(&back).space.objects);
}

#[test]
fn tasks_keep_their_order_names_and_own_content() {
    let document = full_document();
    let back = from_bytes(&to_bytes(&document).unwrap()).unwrap();
    let names: Vec<_> = back.tasks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Oppgave 1 – æøå", "Oppgave 2"]);
    // Samme navn i to oppgaver er to objekter.
    assert_eq!(back.tasks[0].plane.objects[0].definition, "M = (1, 2)");
    assert_eq!(back.tasks[1].plane.objects[0].definition, "M = (5, 6)");
    // Valgene gjelder alle oppgavene.
    assert_eq!(back.task(1).unwrap().settings, document.settings);
    assert_eq!(back.tasks[1].settings, Settings::default());
}

#[test]
fn too_many_tasks_are_refused() {
    let many = Document { tasks: vec![Task::default(); MAX_TASKS + 1], ..Document::default() };
    assert!(matches!(to_bytes(&many), Err(DocError::TooLarge(_))));
    let value = json!({"format": {"major": 3}, "tasks": vec![json!({}); MAX_TASKS + 1]});
    assert!(matches!(from_bytes(&file_with(&value)), Err(DocError::Json(_))));
}

/// Kodene i feilen fra å lese `task` som eneste oppgave.
fn refusal(task: Value) -> DocError {
    from_bytes(&file_with(&json!({"format": {"major": 3, "minor": 1}, "tasks": [task]})))
        .expect_err("avvist")
}

#[test]
fn a_header_that_is_too_long_is_refused_on_open_and_on_save() {
    let long = "x".repeat(MAX_HEADER_CHARS + 1);
    let file =
        json!({"format": {"major": 3, "minor": 2}, "header": {"subject": long}, "tasks": [{}]});
    let error = from_bytes(&file_with(&file)).expect_err("avvist");
    assert!(matches!(&error, DocError::TooLarge(m) if m.is("file.headerTooLong")), "{error:?}");
    let mut bad = Document { tasks: vec![Task::default()], ..Document::default() };
    bad.header.candidate = long;
    assert!(matches!(to_bytes(&bad), Err(DocError::TooLarge(m)) if m.is("file.headerTooLong")));
}

#[test]
fn answers_that_could_not_be_saved_again_are_refused_on_open() {
    // Et svar under noe annet enn en bokstav kunne verken vises eller slettes; fila avvises med
    // nøkkelen i meldingen i stedet for at teksten forsvinner.
    for key in ["", "A", "ab", "1", "æ"] {
        let error = refusal(json!({"answers": {key: "tekst"}}));
        assert!(
            matches!(&error, DocError::Invalid(m) if m.is("file.answerKeyInvalid")),
            "{key}: {error:?}"
        );
    }
    // Et svar som er for langt, kuttes ikke; fila avvises nå i stedet for ved neste lagring.
    let long = "x".repeat(MAX_ANSWER_CHARS + 1);
    let error = refusal(json!({"answers": {"a": long}}));
    assert!(matches!(&error, DocError::TooLarge(m) if m.is("file.answerTooLong")), "{error:?}");
    // Ved lagring gjelder det samme.
    let mut task = Task::default();
    task.answers.insert("ab".into(), "tekst".into());
    let bad = Document { tasks: vec![task], ..Document::default() };
    assert!(matches!(to_bytes(&bad), Err(DocError::Invalid(_))));
    // Et utsnitt er bare et valg av visning: under en ugyldig nøkkel droppes det.
    let view = json!({"xmin": -1.0, "xmax": 1.0, "ymin": -1.0, "ymax": 1.0});
    let file = json!({"format": {"major": 3, "minor": 1}, "tasks": [{"figures": {"": view, "b": view, "B": view, "bb": view}}]});
    let read = from_bytes(&file_with(&file)).unwrap();
    assert_eq!(read.tasks[0].figures.keys().collect::<Vec<_>>(), ["", "b"]);
}

#[test]
fn saving_replaces_the_file_and_leaves_no_temp_files() {
    let dir = TempDir::new();
    let path = dir.0.join("a.skcas");
    save(&Document::new("første"), &path).unwrap();
    save(&full_document(), &path).unwrap();
    assert_eq!(load(&path).unwrap(), full_document());
    assert_eq!(dir.entries(), ["a.skcas"]);

    // En mislykket lagring rører verken filen eller mappen.
    let mut bad = full_document();
    bad.tasks[1].views.graphics.viewport.xmin = f64::NAN;
    assert!(matches!(save(&bad, &path), Err(DocError::Invalid(_))));
    let mut bad = full_document();
    bad.tasks[0].plane.objects[0].style.thickness = f32::INFINITY;
    assert!(matches!(save(&bad, &path), Err(DocError::Invalid(_))));
    assert_eq!(load(&path).unwrap(), full_document());

    // Navnet er opptatt av en mappe, så det siste steget feiler.
    fs::create_dir(dir.0.join("mappe.skcas")).unwrap();
    assert!(matches!(
        save(&Document::default(), dir.0.join("mappe.skcas")),
        Err(DocError::Io { .. })
    ));
    assert_eq!(dir.entries(), ["a.skcas", "mappe.skcas"]);
}

#[test]
fn autosave_can_be_written_recovered_and_discarded() {
    let dir = TempDir::new();
    let app = dir.0.join("data");
    assert!(autosave_path(&app).starts_with(&app));
    assert_eq!(recover_autosave(&app).unwrap(), None);
    discard_autosave(&app).unwrap();

    write_autosave(&full_document(), &app).unwrap();
    assert_eq!(recover_autosave(&app).unwrap(), Some(full_document()));
    discard_autosave(&app).unwrap();
    assert_eq!(recover_autosave(&app).unwrap(), None);

    fs::write(autosave_path(&app), "søppel").unwrap();
    assert!(recover_autosave(&app).is_err());
}

#[test]
fn recent_files_are_limited_ordered_and_persisted() {
    let dir = TempDir::new();
    let app = dir.0.join("data");
    assert!(RecentFiles::load(&app).files().is_empty());

    let mut recent = RecentFiles::default();
    for i in 0..15 {
        recent.add(format!("/tmp/{i}.skcas"));
    }
    recent.add("/tmp/10.skcas");
    assert_eq!(recent.files().len(), MAX_RECENT_FILES);
    assert_eq!(recent.files()[0], PathBuf::from("/tmp/10.skcas"));
    assert_eq!(recent.files()[1], PathBuf::from("/tmp/14.skcas"));
    assert_eq!(recent.files().iter().filter(|p| p.ends_with("10.skcas")).count(), 1);

    recent.save(&app).unwrap();
    assert_eq!(RecentFiles::load(&app), recent);

    recent.remove(&PathBuf::from("/tmp/10.skcas"));
    assert_eq!(recent.files().len(), MAX_RECENT_FILES - 1);

    fs::write(app.join("recent.json"), "{ødelagt").unwrap();
    assert!(RecentFiles::load(&app).files().is_empty());
}

#[test]
fn markdown_export_escapes_table_syntax() {
    let rows = [
        CasRow {
            input: "abs(x) | 2*x_1\ny".into(),
            mode: CasMode::Exact,
            output: None,
            graphics: None,
            interpretation: None,
            flipped: false,
            included: None,
            unknown: UnknownFields::new(),
        },
        full_task().plane.cas_rows.remove(0),
    ];
    assert_eq!(
        export_cas_rows_markdown(&rows, &[], &[], skolecas_doc::Language::Nb),
        "| # | Inndata | Modus | Resultat |\n|---|---|---|---|\n\
         | 1 | abs(x) \\| 2\\*x\\_1<br>y | Eksakt |  |\n\
         | 2 | solve(x^2 = 2) | Numerisk | x = 1.41 |\n"
    );
}

#[test]
fn markdown_export_shows_a_subtask_marker_as_a_heading() {
    let row = |input: &str| CasRow { input: input.into(), ..full_task().plane.cas_rows.remove(0) };
    let rows = [row("1+1"), row("b)"), row("2+2")];
    let subtasks = [None, Some("b".to_owned()), None];
    let out = export_cas_rows_markdown(&rows, &[], &subtasks, skolecas_doc::Language::Nb);
    let head = "| # | Inndata | Modus | Resultat |\n|---|---|---|---|\n";
    // Merket teller i nummereringen (som `$n`), men står som overskrift, ikke som en rad uten svar.
    assert_eq!(
        out,
        format!(
            "{head}| 1 | 1+1 | Numerisk | x = 1.41 |\n\n### b)\n\n{head}| 3 | 2+2 | Numerisk | x = 1.41 |\n"
        )
    );
    assert!(!out.contains("| 2 |"), "{out}");
    // Et merke øverst gir ingen tom tabell foran overskriften.
    let out = export_cas_rows_markdown(&rows[1..], &[], &subtasks[1..], skolecas_doc::Language::Nb);
    assert!(out.starts_with("### b)\n\n| #"), "{out}");
}

#[test]
fn csv_export_quotes_fields() {
    let objects = [ObjectRecord {
        name: "A".into(),
        kind: "point".into(),
        definition: "A = (1, 2)".into(),
        caption: Some("kalt \"A\"\nher".into()),
        ..ObjectRecord::default()
    }];
    assert_eq!(
        export_objects_csv(&objects),
        "name,kind,definition,caption,color,hidden\r\n\
         A,point,\"A = (1, 2)\",\"kalt \"\"A\"\"\nher\",#1565c0,false\r\n"
    );
}

fn program(text: &str) -> Task {
    Task {
        python: Some(PythonProgram { text: text.into(), ..PythonProgram::default() }),
        ..Task::default()
    }
}

#[test]
fn each_task_has_its_own_python_entry_and_no_text_in_json() {
    let document = Document {
        tasks: vec![program("print(1)"), Task::default(), program("print(3)")],
        ..Document::default()
    };
    let bytes = to_bytes(&document).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    for (entry, expected) in [("python/1/main.py", "print(1)"), ("python/3/main.py", "print(3)")] {
        let mut text = String::new();
        zip.by_name(entry).unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, expected);
    }
    assert!(zip.by_name("python/2/main.py").is_err());
    let mut json = String::new();
    zip.by_name("document.json").unwrap().read_to_string(&mut json).unwrap();
    let value: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["tasks"][0]["python"], json!({}));
    assert!(value["tasks"][1].get("python").is_none());
    assert_eq!(from_bytes(&bytes).unwrap(), document);
}

#[test]
fn documents_without_python_have_no_python_field_or_entries() {
    let bytes = to_bytes(&single(Task::default())).unwrap();
    let zip = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    assert!(zip.file_names().all(|n| !n.is_ok_and(|n| n.starts_with("python"))));
    let plain = one_task(json!({}));
    assert_eq!(first(&from_bytes(&file_with(&plain)).unwrap()).python, None);
}

#[test]
fn a_python_program_missing_from_the_archive_is_empty() {
    let value = one_task(json!({"python": {}}));
    let bytes = zip_with(&[("document.json", value.to_string().as_bytes())]);
    let program = first(&from_bytes(&bytes).unwrap()).python.clone().unwrap();
    assert_eq!(program.text, "");
}

#[test]
fn export_names_are_checked() {
    assert!(valid_python_file_name("figur 1.csv"));
    for name in ["../x.py", "a/b.py", "a\\b.py", "x.exe", ".py", "x", "x..py"] {
        assert!(!valid_python_file_name(name), "{name}");
    }
}

#[test]
fn too_large_or_unreadable_python_is_refused() {
    let big = "x".repeat(MAX_PYTHON_FILE_BYTES as usize + 1);
    let error = to_bytes(&single(program(&big))).unwrap_err();
    assert!(matches!(error, DocError::TooLarge(_)), "{error:?}");
    // En oppføring som er større enn den skal, stoppes ved lesing også når arkivet lyver.
    let value = one_task(json!({"python": {}}));
    let bytes = zip_with(&[
        ("document.json", value.to_string().as_bytes()),
        ("python/1/main.py", big.as_bytes()),
    ]);
    assert!(matches!(from_bytes(&bytes), Err(DocError::TooLarge(_))));
    let bytes = zip_with(&[
        ("document.json", value.to_string().as_bytes()),
        ("python/1/main.py", &[0xff, 0xfe]),
    ]);
    assert!(matches!(from_bytes(&bytes), Err(DocError::Invalid(_))));
}
