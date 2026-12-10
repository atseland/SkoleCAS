//! Ressursgrenser ved lesing, atomisk skriving og CSV-eksport.

use std::fs;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use skolecas_doc::*;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skolecas-robust-{}-{n}", std::process::id()));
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

fn packed(json: &str) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("document.json", options).unwrap();
    zip.write_all(json.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

fn refused(what: &str, bytes: &[u8]) {
    let error = from_bytes(bytes).expect_err(what).to_string();
    assert!(error.contains("for stor"), "{what}: {error}");
}

fn document_with(field: &str, item: &str, count: usize) -> String {
    let mut items = format!("{item},").repeat(count);
    items.pop();
    format!(r#"{{"format":{{"major": 3}},"tasks":[{{"{field}":[{items}]}}]}}"#)
}

/// Som [`document_with`], men listen står på en flate.
fn surface_with(surface: &str, field: &str, item: &str, count: usize) -> String {
    let mut items = format!("{item},").repeat(count);
    items.pop();
    format!(r#"{{"format":{{"major": 3}},"tasks":[{{"{surface}":{{"{field}":[{items}]}}}}]}}"#)
}

// Ressursgrenser ved lesing og lagring.

#[test]
fn small_files_that_expand_to_much_memory_are_refused() {
    // Mellomrom pakkes nesten bort.
    let padded = format!(r#"{{"format":{{"major": 3}}{}}}"#, " ".repeat(100 << 20));
    let bytes = packed(&padded);
    assert!(bytes.len() < 1 << 20);
    refused("utpakket størrelse", &bytes);
    refused("tomme objekter", &packed(&surface_with("plane", "objects", "{}", 150_000)));
    refused("tomme objekter i 3D", &packed(&surface_with("space", "objects", "{}", 150_000)));
    refused("tomme rader", &packed(&surface_with("plane", "casRows", "{}", 50_000)));
    refused("mange verdier", &packed(&document_with("dynamics", "0", 4_000_000)));
    let cells: Vec<String> = (0..600_000).map(|k| format!(r#""k{k}":"""#)).collect();
    let sheet = format!(
        r#"{{"format":{{"major": 3}},"tasks":[{{"spreadsheet":{{{}}}}}]}}"#,
        cells.join(",")
    );
    refused("mange celler", &packed(&sheet));
    let tasks = vec!["{}"; MAX_TASKS + 1].join(",");
    refused(
        "mange oppgaver",
        &packed(&format!(r#"{{"format":{{"major": 3}},"tasks":[{tasks}]}}"#)),
    );
}

#[test]
fn an_oversized_file_is_refused_before_it_is_read() {
    let dir = TempDir::new();
    let path = dir.0.join("stor.skcas");
    fs::File::create(&path).unwrap().set_len(200 << 20).unwrap();
    let error = load(&path).unwrap_err().to_string();
    assert!(error.contains("for stor"), "{error}");
}

#[test]
fn what_cannot_be_opened_is_not_saved() {
    let dir = TempDir::new();
    let path = dir.0.join("fil.skcas");
    save(&Document::new("god"), &path).unwrap();
    let before = fs::read(&path).unwrap();
    let task = Task {
        plane: SurfaceContent {
            objects: vec![ObjectRecord::default(); 150_000],
            ..Default::default()
        },
        ..Task::default()
    };
    // Grensen gjelder hver oppgave, også en som ikke er den første.
    let many = Document { tasks: vec![Task::default(), task], ..Document::new("t") };
    let error = save(&many, &path).unwrap_err().to_string();
    assert!(error.contains("for stor"), "{error}");
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn a_large_but_reasonable_document_still_opens() {
    let objects = vec![ObjectRecord::default(); 20_000];
    let cells = (0..100_000).map(|k| (format!("A{k}"), "1".to_owned())).collect();
    let plane = SurfaceContent { objects, ..Default::default() };
    let task = Task { plane, spreadsheet: cells, ..Task::default() };
    let document = Document { tasks: vec![task], ..Document::new("t") };
    let back = from_bytes(&to_bytes(&document).unwrap()).unwrap();
    assert_eq!(back.tasks[0].plane.objects.len(), 20_000);
    assert_eq!(back.tasks[0].spreadsheet.len(), 100_000);
}

// Lenker og skrivebeskyttede filer.

#[cfg(unix)]
#[test]
fn saving_through_a_symlink_updates_the_file_it_points_to() {
    use std::os::unix::fs::symlink;
    let dir = TempDir::new();
    let real = dir.0.join("ekte.skcas");
    save(&Document::new("før"), &real).unwrap();
    let link = dir.0.join("snarvei.skcas");
    symlink("ekte.skcas", &link).unwrap();
    save(&Document::new("etter"), &link).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(load(&real).unwrap().metadata.title, "etter");
    // En lenke til en fil som ikke finnes ennå.
    let dangling = dir.0.join("ny-snarvei.skcas");
    symlink("ny.skcas", &dangling).unwrap();
    save(&Document::new("ny"), &dangling).unwrap();
    assert_eq!(load(dir.0.join("ny.skcas")).unwrap().metadata.title, "ny");
    assert_eq!(dir.entries(), ["ekte.skcas", "ny-snarvei.skcas", "ny.skcas", "snarvei.skcas"]);
}

#[cfg(unix)]
#[test]
fn a_write_protected_file_is_left_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new();
    let path = dir.0.join("låst.skcas");
    save(&Document::new("før"), &path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    assert!(save(&Document::new("etter"), &path).is_err());
    assert_eq!(load(&path).unwrap().metadata.title, "før");
    assert_eq!(dir.entries(), ["låst.skcas"]);
}

// CSV-eksport av tekst som ser ut som formler.

#[test]
fn object_csv_export_neutralises_formulas() {
    let object = |name: &str, definition: &str, caption: &str| ObjectRecord {
        name: name.to_owned(),
        definition: definition.to_owned(),
        caption: Some(caption.to_owned()),
        ..ObjectRecord::default()
    };
    let csv = export_objects_csv(&[
        object("a", "-3", "=1+1"),
        object("b", "-x^2", "@SUM(A1)"),
        object("c", "+2.5", "+cmd|' /C calc'!A0"),
        object("d", "\t=1", "- merk, vel"),
    ]);
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(rows[0], "a,,-3,'=1+1,#1565c0,false");
    assert_eq!(rows[1], "b,,'-x^2,'@SUM(A1),#1565c0,false");
    assert_eq!(rows[2], "c,,+2.5,'+cmd|' /C calc'!A0,#1565c0,false");
    assert_eq!(rows[3], "d,,'\t=1,\"'- merk, vel\",#1565c0,false");
}
