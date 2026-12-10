//! Besvarelsen som PDF (B9 fase 4, `docs/besvarelse.md` K6, K7, K9–K11, Q8): innholdet i
//! `delivery_view`, toppteksten og vedleggsvalget gjennom lagring, åpning og sikkerhetskopi, og
//! filkommandoen `export_pdf`. Selve utskriften gjør webviewen; den er dekket av
//! `ui/e2e-app/pdf.test.mjs`.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use skolecas_api::rpc::{FileChooser, call, call_file};
use skolecas_api::{CasMode, CasResult, DeliveryView, Host, Message, Session};
use std::sync::Mutex;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("skolecas-delivery-{}-{n}", std::process::id()));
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

fn rpc(host: &mut Host, command: &str, args: Value) -> Value {
    call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e:?}"))
}

fn refused(host: &mut Host, command: &str, args: Value) -> String {
    call(host, command, args).expect_err(command).code
}

fn put(s: &mut Session, text: &str) {
    let n = s.cas_rows().len() + 1;
    if let CasResult::Error { error, .. } = s.cas_eval(n, text, CasMode::Exact) {
        panic!("{text}: {error:?}");
    }
}

fn view(host: &mut Host) -> DeliveryView {
    let raw = rpc(host, "delivery_view", json!({}));
    let view = host.delivery_view().unwrap();
    assert_eq!(raw["revision"], view.revision);
    view
}

/// Oppgave 1: `x + 1`, a) med `2 + 3` (ute, ○) og et svar, b) med `x^2 = 4` uten svar.
/// Oppgave 2: bare `a)`.
fn two_tasks(host: &mut Host) {
    for text in ["x + 1", "a)", "2 + 3", "b)", "x^2 = 4"] {
        put(&mut host.session, text);
    }
    rpc(host, "cas_include", json!({ "row": 3, "input": "2 + 3", "included": false }));
    rpc(host, "answer_set", json!({ "letter": "a", "text": "Svaret er 5." }));
    rpc(host, "task_add", json!({}));
    put(&mut host.session, "a)");
}

fn header(candidate: &str, subject: &str, date: &str) -> Value {
    json!({ "candidate": candidate, "subject": subject, "date": date })
}

#[test]
fn the_delivery_has_every_task_with_the_included_rows_and_the_answers() {
    let mut host = Host::new(None);
    two_tasks(&mut host);
    let v = view(&mut host);
    assert_eq!(
        v.tasks.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["Oppgave 1", "Oppgave 2"]
    );

    let first = &v.tasks[0];
    let letters: Vec<_> = first.sections.iter().map(|s| s.letter.as_deref()).collect();
    assert_eq!(letters, [None, Some("a"), Some("b")]);
    let inputs =
        |i: usize| first.sections[i].rows.iter().map(|r| r.row.input.as_str()).collect::<Vec<_>>();
    assert_eq!(inputs(0), ["x + 1"]);
    assert!(inputs(1).is_empty(), "raden som er ute (○), står ikke i PDF-en");
    assert_eq!(inputs(2), ["x^2 = 4"]);
    assert_eq!(first.sections[1].answer.as_deref(), Some("Svaret er 5."));
    assert!(!first.sections[1].missing);
    assert!(first.sections[2].missing, "b) er ikke besvart (K9)");
    assert!(first.log.is_empty(), "loggen er ikke lagt ved");

    let second = &v.tasks[1];
    assert_eq!(second.sections.len(), 1, "en oppgave uten rader før merket har ingen slik del");
    assert!(second.sections[0].missing);
}

#[test]
fn the_rows_before_the_first_marker_are_left_out_when_none_is_included() {
    let mut host = Host::new(None);
    for text in ["2 + 3", "a)", "x + 1"] {
        put(&mut host.session, text);
    }
    rpc(&mut host, "cas_include", json!({ "row": 1, "input": "2 + 3", "included": false }));
    let v = view(&mut host);
    let letters: Vec<_> = v.tasks[0].sections.iter().map(|s| s.letter.as_deref()).collect();
    assert_eq!(letters, [Some("a")]);
}

#[test]
fn the_attached_log_has_every_row_also_those_left_out() {
    let mut host = Host::new(None);
    two_tasks(&mut host);
    rpc(&mut host, "delivery_set_log", json!({ "attached": true }));
    let v = view(&mut host);
    assert!(v.cas_log_attached);
    let log: Vec<_> = v.tasks[0].log.iter().map(|r| r.row.input.as_str()).collect();
    assert_eq!(log, ["x + 1", "a)", "2 + 3", "b)", "x^2 = 4"]);
    assert_eq!(v.tasks[1].log.len(), 1);
}

#[test]
fn an_answer_without_a_marker_is_delivered_marked() {
    let mut host = Host::new(None);
    put(&mut host.session, "a)");
    rpc(&mut host, "answer_set", json!({ "letter": "a", "text": "Svar." }));
    rpc(&mut host, "cas_delete", json!({ "row": 1 }));
    let v = view(&mut host);
    let orphans: Vec<_> =
        v.tasks[0].orphans.iter().map(|o| (o.letter.as_str(), o.text.as_str())).collect();
    assert_eq!(orphans, [("a", "Svar.")]);
}

#[test]
fn the_header_and_the_log_choice_make_the_document_unsaved_and_change_the_revision() {
    let mut host = Host::new(None);
    let before = view(&mut host).revision;
    assert!(!host.dirty());
    rpc(&mut host, "delivery_set_header", header(" 123 ", "Matematikk 1T", "10.12.2026"));
    assert!(host.dirty());
    let after = view(&mut host);
    assert_ne!(after.revision, before);
    assert_eq!(after.header.candidate, "123", "mellomrom i endene tas bort");

    let mut again = Host::new(None);
    rpc(&mut again, "delivery_set_log", json!({ "attached": true }));
    assert!(again.dirty());
    // Samme verdi igjen er ingen endring.
    let mut same = Host::new(None);
    rpc(&mut same, "delivery_set_log", json!({ "attached": false }));
    rpc(&mut same, "delivery_set_header", header("", "", ""));
    assert!(!same.dirty());
}

#[test]
fn the_header_and_the_log_choice_follow_saving_opening_and_the_backup() {
    let dir = TempDir::new();
    let data = dir.join("data");
    let mut host = Host::new(Some(data.clone()));
    two_tasks(&mut host);
    rpc(&mut host, "delivery_set_header", header("123", "Matematikk 1T", "10.12.2026"));
    rpc(&mut host, "delivery_set_log", json!({ "attached": true }));
    let expected = view(&mut host);

    host.autosave().unwrap();
    let mut recovered = Host::new(Some(data));
    recovered.recover(true).unwrap();
    let v = view(&mut recovered);
    assert_eq!((v.header, v.cas_log_attached), (expected.header.clone(), true));

    let path = dir.join("prøve.skcas");
    host.save_to(path.clone()).unwrap();
    let mut opened = Host::new(None);
    opened.open(path).unwrap();
    assert!(!opened.dirty());
    let v = view(&mut opened);
    assert_eq!((v.header, v.cas_log_attached), (expected.header, true));
}

#[test]
fn a_header_that_is_too_long_is_refused_when_written_and_when_read() {
    let mut host = Host::new(None);
    let long = "x".repeat(skolecas_doc::MAX_HEADER_CHARS + 1);
    assert_eq!(
        refused(&mut host, "delivery_set_header", header(&long, "", "")),
        "delivery.headerTooLong"
    );
    assert!(!host.dirty());
    // Lesing og lagring av en fil med for lang topptekst: crates/skolecas-doc/tests/format.rs.
}

/// En PDF med `pages` sider. Med `text` har hver side en skrift, som toppteksten gir; uten er
/// sidene tomme, som den første utskriften i WKWebView.
fn pdf(pages: usize, text: bool) -> Vec<u8> {
    use lopdf::{Document, Object, Stream, dictionary};
    let mut doc = Document::with_version("1.4");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    let resources = if text {
        doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } })
    } else {
        doc.add_object(dictionary! {})
    };
    let kids: Vec<Object> = (0..pages)
        .map(|_| {
            let content = doc.add_object(Stream::new(dictionary! {}, Vec::new()));
            doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "Contents" => content,
                "Resources" => resources,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            })
            .into()
        })
        .collect();
    let count = i64::try_from(pages).unwrap();
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

/// Filvelger og utskrift som svarer det testen ber om. Utskriftene gis i rekkefølge; den siste
/// gjentas.
struct Printer {
    path: Option<PathBuf>,
    pdfs: Mutex<Vec<Vec<u8>>>,
    printed: AtomicU64,
    /// Kjøres midt i utskriften, som en endring som kommer mens webviewen skriver ut.
    during: Option<Box<dyn Fn() + Sync>>,
}

impl Printer {
    fn new(path: Option<PathBuf>, pdfs: Vec<Vec<u8>>) -> Self {
        Printer { path, pdfs: Mutex::new(pdfs), printed: AtomicU64::new(0), during: None }
    }
}

impl FileChooser for Printer {
    fn open_path(&self) -> Option<PathBuf> {
        None
    }

    fn save_path(&self, suggested: &str) -> Option<PathBuf> {
        assert!(suggested.ends_with(".pdf"), "{suggested}");
        self.path.clone()
    }

    fn print_pdf(&self) -> Result<Vec<u8>, Message> {
        if let Some(during) = &self.during {
            during();
        }
        self.printed.fetch_add(1, Ordering::Relaxed);
        let mut pdfs = self.pdfs.lock().unwrap();
        Ok(if pdfs.len() > 1 { pdfs.remove(0) } else { pdfs[0].clone() })
    }
}

fn export(
    host: &Mutex<Host>,
    revision: &str,
    pages: usize,
    printer: &Printer,
) -> Result<Value, String> {
    call_file(host, "export_pdf", json!({ "revision": revision, "pages": pages }), printer)
        .map_err(|e| e.code)
}

#[test]
fn export_pdf_writes_what_the_webview_printed() {
    let dir = TempDir::new();
    let path = dir.join("besvarelse.pdf");
    let host = Mutex::new(Host::new(None));
    let revision = host.lock().unwrap().delivery_view().unwrap().revision;
    let printer = Printer::new(Some(path.clone()), vec![pdf(2, true)]);
    assert_eq!(export(&host, &revision, 2, &printer), Ok(json!({ "done": true })));
    assert_eq!(fs::read(&path).unwrap(), pdf(2, true));
    assert_eq!(printer.printed.load(Ordering::Relaxed), 1);
    assert!(!host.lock().unwrap().dirty(), "eksporten endrer ikke dokumentet");

    let cancel = Printer::new(None, vec![Vec::new()]);
    assert_eq!(export(&host, &revision, 2, &cancel), Ok(json!({ "done": false })));
}

#[test]
fn a_blank_print_is_printed_again_and_never_replaces_a_file() {
    let dir = TempDir::new();
    let path = dir.join("besvarelse.pdf");
    let host = Mutex::new(Host::new(None));
    let revision = host.lock().unwrap().delivery_view().unwrap().revision;

    // Den første er tom (som i WKWebView), den andre har teksten: den andre skrives.
    let second = Printer::new(Some(path.clone()), vec![pdf(2, false), pdf(2, true)]);
    assert_eq!(export(&host, &revision, 2, &second), Ok(json!({ "done": true })));
    assert_eq!(second.printed.load(Ordering::Relaxed), 2);
    assert_eq!(fs::read(&path).unwrap(), pdf(2, true));

    // To tomme utskrifter, feil antall sider eller noe som ikke er en PDF: fila står som før.
    fs::write(&path, b"fra for").unwrap();
    let blank = Printer::new(Some(path.clone()), vec![pdf(2, false)]);
    assert_eq!(export(&host, &revision, 2, &blank), Err("export.pdfIncomplete".into()));
    assert_eq!(blank.printed.load(Ordering::Relaxed), 2, "ett nytt forsøk, ikke flere");
    let short = Printer::new(Some(path.clone()), vec![pdf(1, true)]);
    assert_eq!(export(&host, &revision, 2, &short), Err("export.pdfIncomplete".into()));
    // Bare `%PDF-` først er ikke nok.
    let fake = Printer::new(Some(path.clone()), vec![b"%PDF-1.7 test".to_vec()]);
    assert_eq!(export(&host, &revision, 1, &fake), Err("export.pdfFailed".into()));
    let not_pdf = Printer::new(Some(path.clone()), vec![b"<html>".to_vec()]);
    assert_eq!(export(&host, &revision, 1, &not_pdf), Err("export.pdfFailed".into()));
    assert_eq!(fs::read(&path).unwrap(), b"fra for");
}

#[test]
fn export_pdf_writes_only_to_a_pdf_and_never_over_the_open_document() {
    let dir = TempDir::new();
    let host = Mutex::new(Host::new(None));
    let revision = host.lock().unwrap().delivery_view().unwrap().revision;

    // Uten endelse får fila `.pdf`.
    let bare = Printer::new(Some(dir.join("besvarelse")), vec![pdf(1, true)]);
    assert_eq!(export(&host, &revision, 1, &bare), Ok(json!({ "done": true })));
    assert!(dir.join("besvarelse.pdf").exists());
    assert!(!dir.join("besvarelse").exists());
    let upper = Printer::new(Some(dir.join("store.PDF")), vec![pdf(1, true)]);
    assert_eq!(export(&host, &revision, 1, &upper), Ok(json!({ "done": true })));

    // En annen endelse (velgeren i Windows håndhever ikke filtypen) avvises før utskriften.
    let document = dir.join("prøve.skcas");
    fs::write(&document, b"dokumentet").unwrap();
    let skcas = Printer::new(Some(document.clone()), vec![pdf(1, true)]);
    assert_eq!(export(&host, &revision, 1, &skcas), Err("export.pdfNotPdfPath".into()));
    assert_eq!(skcas.printed.load(Ordering::Relaxed), 0);
    assert_eq!(fs::read(&document).unwrap(), b"dokumentet");

    // Dokumentet som er åpent, skrives ikke over, heller ikke når det heter `.pdf`.
    let open = dir.join("dokument.pdf");
    host.lock().unwrap().save_to(open.clone()).unwrap();
    let saved = fs::read(&open).unwrap();
    let revision = host.lock().unwrap().delivery_view().unwrap().revision;
    let over = Printer::new(Some(open.clone()), vec![pdf(1, true)]);
    assert_eq!(export(&host, &revision, 1, &over), Err("export.pdfOverDocument".into()));
    assert_eq!(fs::read(&open).unwrap(), saved);
}

#[test]
fn export_pdf_refuses_an_old_view() {
    let dir = TempDir::new();
    let path = dir.join("besvarelse.pdf");
    fs::write(&path, b"fra for").unwrap();
    let host = Mutex::new(Host::new(None));
    let revision = host.lock().unwrap().delivery_view().unwrap().revision;

    let old = Printer::new(Some(path.clone()), vec![pdf(1, true)]);
    assert_eq!(export(&host, "0000000000000000", 1, &old), Err("export.pdfOutdated".into()));

    // En endring mens webviewen skriver ut: PDF-en viser ikke lenger dokumentet.
    let host = std::sync::Arc::new(host);
    let changing = std::sync::Arc::clone(&host);
    let mut during = Printer::new(Some(path.clone()), vec![pdf(1, true)]);
    during.during = Some(Box::new(move || {
        changing.lock().unwrap().delivery_set_log(true);
    }));
    assert_eq!(export(&host, &revision, 1, &during), Err("export.pdfOutdated".into()));
    assert_eq!(fs::read(&path).unwrap(), b"fra for");
}

#[test]
fn the_delivery_takes_calls_from_every_task_of_the_document_but_not_from_a_replaced_one() {
    let mut host = Host::new(None);
    two_tasks(&mut host);
    let list = host.task_list();
    let (first, second) = (list.tasks[0].id, list.tasks[1].id);
    assert_eq!(list.active, second);
    // Toppteksten gjelder hele dokumentet: også et kall fra oppgaven som ikke er valgt.
    let mut args = header("1", "", "");
    args["task"] = json!(first);
    rpc(&mut host, "delivery_set_header", args);
    let mut args = json!({ "attached": true });
    args["task"] = json!(second);
    rpc(&mut host, "delivery_set_log", args);

    // Et kall som var underveis da dokumentet ble byttet, treffer ikke det nye.
    rpc(&mut host, "new_document", json!({}));
    let mut args = header("2", "", "");
    args["task"] = json!(first);
    assert_eq!(refused(&mut host, "delivery_set_header", args), "task.notActive");
    let mut args = json!({ "attached": false });
    args["task"] = json!(second);
    assert_eq!(refused(&mut host, "delivery_set_log", args), "task.notActive");
    let v = view(&mut host);
    assert_eq!((v.header.candidate.as_str(), v.cas_log_attached), ("", false));
}
