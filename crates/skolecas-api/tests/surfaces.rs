//! To flater: ett dokument har en 2D-flate og en 3D-flate, hver med egen konstruksjon, egne
//! CAS-rader og egen angrelogg (docs/to-flater.md, spor B bølge 1).

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use skolecas_api::rpc::call;
use skolecas_api::{CasMode, Host, InputResult, Session, SurfaceKind};

const SPACE_FIRST_ID: u64 = 1 << 40;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skolecas-flater-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(host: &mut Host, command: &str, args: Value) -> Value {
    call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
}

fn input(session: &mut Session, text: &str) -> u64 {
    match session.eval_input(text) {
        InputResult::Ok { object } => object.id,
        other => panic!("{text}: {other:?}"),
    }
}

fn names(session: &Session) -> Vec<String> {
    session.objects().into_iter().filter_map(|o| o.name).collect()
}

fn inputs(session: &Session) -> Vec<String> {
    session.cas_rows().into_iter().map(|r| r.input).collect()
}

fn on(session: &mut Session, kind: SurfaceKind) -> &mut Session {
    session.set_surface(kind);
    session
}

#[test]
fn a_new_session_starts_on_the_plane() {
    let s = Session::new();
    assert_eq!(s.selected_surface(), SurfaceKind::Plane);
    assert_eq!(s.document_state().surface, SurfaceKind::Plane);
}

#[test]
fn set_surface_switches_the_surface_and_replies_with_the_state() {
    let mut host = Host::new(None);
    let state = run(&mut host, "set_surface", json!({ "surface": "space" }));
    assert_eq!(state["surface"], "space");
    assert_eq!(run(&mut host, "document_state", json!({}))["surface"], "space");
    let state = run(&mut host, "set_surface", json!({ "surface": "plane" }));
    assert_eq!(state["surface"], "plane");
    // Samme flate en gang til er ufarlig.
    let again = run(&mut host, "set_surface", json!({ "surface": "plane" }));
    assert_eq!(again["surface"], "plane");
    assert!(call(&mut host, "set_surface", json!({ "surface": "tid" })).is_err());
}

#[test]
fn objects_on_one_surface_are_not_seen_on_the_other() {
    let mut s = Session::new();
    input(&mut s, "A = (1, 2)");
    on(&mut s, SurfaceKind::Space);
    assert!(names(&s).is_empty(), "{:?}", names(&s));
    input(&mut s, "B = (1, 2, 3)");
    assert_eq!(names(&s), ["B"]);
    on(&mut s, SurfaceKind::Plane);
    assert_eq!(names(&s), ["A"]);
    // Samme navn kan brukes på begge flater.
    on(&mut s, SurfaceKind::Space);
    input(&mut s, "A = (4, 5, 6)");
    on(&mut s, SurfaceKind::Plane);
    assert_eq!(names(&s), ["A"]);
}

#[test]
fn cas_rows_belong_to_their_own_surface() {
    let mut s = Session::new();
    s.cas_eval(1, "1 + 1", CasMode::Exact);
    assert_eq!(s.cas_rows().len(), 1);
    on(&mut s, SurfaceKind::Space);
    assert!(s.cas_rows().is_empty());
    s.cas_eval(1, "2 + 3", CasMode::Exact);
    s.cas_eval(2, "4 + 5", CasMode::Exact);
    assert_eq!(s.cas_rows().len(), 2);
    on(&mut s, SurfaceKind::Plane);
    assert_eq!(s.cas_rows().len(), 1);
    assert_eq!(s.cas_rows_of(SurfaceKind::Space).len(), 2);
}

#[test]
fn undo_has_its_own_log_per_surface() {
    let mut s = Session::new();
    input(&mut s, "A = (1, 2)");
    on(&mut s, SurfaceKind::Space);
    assert!(!s.document_state().can_undo, "3D har ingenting å angre ennå");
    input(&mut s, "B = (1, 2, 3)");
    assert!(s.document_state().can_undo);
    assert!(s.undo());
    assert!(names(&s).is_empty());
    assert!(!s.document_state().can_undo);
    // Angringen i 3D rørte ikke 2D.
    on(&mut s, SurfaceKind::Plane);
    assert_eq!(names(&s), ["A"]);
    assert!(s.document_state().can_undo);
    assert!(s.undo());
    assert!(names(&s).is_empty());
    // 2D har sitt eget gjentak, og 3D-flatens gjentak ligger fortsatt hos 3D.
    assert!(s.document_state().can_redo);
    on(&mut s, SurfaceKind::Space);
    assert!(s.document_state().can_redo);
    assert!(s.redo());
    assert_eq!(names(&s), ["B"]);
}

#[test]
fn revision_and_generation_are_the_selected_surfaces() {
    let mut s = Session::new();
    let plane = s.document_state();
    on(&mut s, SurfaceKind::Space);
    let space = s.document_state();
    assert_ne!(plane.generation, space.generation);
    input(&mut s, "B = (1, 2, 3)");
    let edited = s.document_state();
    assert_ne!(edited.revision, space.revision);
    on(&mut s, SurfaceKind::Plane);
    assert_eq!(s.document_state().revision, plane.revision);
    assert_eq!(s.document_state().generation, plane.generation);
}

#[test]
fn a_change_on_the_other_surface_makes_the_document_dirty() {
    let mut s = Session::new();
    assert!(!s.dirty());
    on(&mut s, SurfaceKind::Space);
    input(&mut s, "B = (1, 2, 3)");
    on(&mut s, SurfaceKind::Plane);
    assert!(s.dirty(), "endringen i 3D skal telle, også når 2D er valgt");
}

#[test]
fn space_objects_get_ids_from_two_to_the_fortieth() {
    let mut s = Session::new();
    let plane = input(&mut s, "A = (1, 2)");
    assert!(plane < SPACE_FIRST_ID, "{plane}");
    on(&mut s, SurfaceKind::Space);
    let first = input(&mut s, "B = (1, 2, 3)");
    let second = input(&mut s, "C = (3, 2, 1)");
    assert!(first >= SPACE_FIRST_ID && second > first, "{first} {second}");
    // Id-ene må kunne ligge i et JavaScript-tall.
    assert!(second < (1 << 53));
    // Også i et nytt dokument.
    s.new_document();
    assert_eq!(s.selected_surface(), SurfaceKind::Plane);
    on(&mut s, SurfaceKind::Space);
    assert!(input(&mut s, "B = (1, 2, 3)") >= SPACE_FIRST_ID);
}

#[test]
fn both_surfaces_are_saved_in_one_file_and_come_back() {
    let mut s = Session::new();
    let a = input(&mut s, "A = (1, 2)");
    s.cas_eval(1, "1 + 1", CasMode::Exact);
    on(&mut s, SurfaceKind::Space);
    let b = input(&mut s, "B = (1, 2, 3)");
    s.cas_eval(1, "2 + 3", CasMode::Exact);
    s.cas_eval(2, "4 + 5", CasMode::Exact);
    let document = s.to_document().unwrap();
    assert_eq!(document.tasks[0].plane.objects.len(), 1);
    assert_eq!(document.tasks[0].space.objects.len(), 1);
    assert_eq!(document.tasks[0].plane.cas_rows.len(), 1);
    assert_eq!(document.tasks[0].space.cas_rows.len(), 2);
    assert_eq!(document.format.major, 3);

    let bytes = skolecas_doc::to_bytes(&document).unwrap();
    let reopened = skolecas_doc::from_bytes(&bytes).unwrap();
    let mut loaded = Session::new();
    on(&mut loaded, SurfaceKind::Space);
    loaded.load_document(&reopened).unwrap();
    // Et åpnet dokument starter på 2D.
    assert_eq!(loaded.selected_surface(), SurfaceKind::Plane);
    assert_eq!(names(&loaded), ["A"]);
    assert_eq!(loaded.objects()[0].id, a);
    // Åpning gir objekter uten rad en rad, så radene fra filen står først.
    assert_eq!(inputs(&loaded)[0], "1 + 1");
    assert!(!inputs(&loaded).contains(&"2 + 3".to_owned()));
    on(&mut loaded, SurfaceKind::Space);
    assert_eq!(names(&loaded), ["B"]);
    assert_eq!(loaded.objects()[0].id, b);
    assert!(b >= SPACE_FIRST_ID);
    assert_eq!(inputs(&loaded)[..2], ["2 + 3", "4 + 5"]);
    // Nye 3D-objekter etter åpning fortsetter over de gamle.
    assert!(input(&mut loaded, "C = (3, 2, 1)") > b);
    // Åpnet fil er uendret til noe røres, på begge flater.
    let mut fresh = Session::new();
    fresh.load_document(&reopened).unwrap();
    assert!(!fresh.dirty());
}

#[test]
fn a_saved_file_holds_each_surface_under_its_own_key() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    input(&mut host.session, "A = (1, 2)");
    on(&mut host.session, SurfaceKind::Space);
    input(&mut host.session, "B = (1, 2, 3)");
    let path = dir.0.join("to.skcas");
    host.save_to(path.clone()).unwrap();
    let mut zip = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    let saved: Value = serde_json::from_reader(zip.by_name("document.json").unwrap()).unwrap();
    assert_eq!(saved["format"]["major"], 3);
    assert_eq!(saved["tasks"][0]["plane"]["objects"][0]["name"], "A");
    assert_eq!(saved["tasks"][0]["space"]["objects"][0]["name"], "B");
    assert!(saved.get("objects").is_none() && saved.get("casRows").is_none());
    let mut again = Host::new(None);
    again.open(path).unwrap();
    assert_eq!(names(&again.session), ["A"]);
    assert!(!again.session.dirty());
}

#[test]
fn plane_only_commands_work_while_the_space_is_selected() {
    let mut host = Host::new(None);
    run(&mut host, "set_surface", json!({ "surface": "space" }));
    // Regnearket hører til 2D, uansett hvilken flate som er valgt.
    run(&mut host, "sheet_set", json!({ "cell": "A1", "text": "3" }));
    // Flaten som var valgt, er fortsatt valgt etter at kommandoen byttet midlertidig til 2D.
    let state = run(&mut host, "document_state", json!({}));
    assert_eq!(state["surface"], "space");
    let cell = run(&mut host, "sheet_cell", json!({ "cell": "A1" }));
    assert!(cell.to_string().contains('3'), "{cell}");
    run(&mut host, "set_surface", json!({ "surface": "plane" }));
    assert_eq!(run(&mut host, "sheet_cell", json!({ "cell": "A1" })), cell);
}

/// En 2D-kommando midt i en bevegelse i 3D bytter flate bare midlertidig: bevegelsen fortsetter
/// og angres som ett steg.
#[test]
fn a_plane_command_does_not_cut_a_gesture_on_the_space() {
    let mut host = Host::new(None);
    host.session.set_surface(SurfaceKind::Space);
    host.session.eval_input_with("f(x) = a x", skolecas_geo::Sliders::Create);
    let a = host.session.objects().into_iter().find(|o| o.name.as_deref() == Some("a")).unwrap().id;
    let value = |s: &Session| {
        let o = s.objects().into_iter().find(|o| o.name.as_deref() == Some("a")).unwrap();
        o.text
    };
    let before = value(&host.session);
    assert!(host.session.set_slider(a, 2.0, Some(7)));
    run(&mut host, "sheet_view", json!({ "row": 0, "rows": 3, "col": 0, "cols": 3 }));
    assert!(host.session.set_slider(a, 3.0, Some(7)));
    assert_eq!(host.session.selected_surface(), SurfaceKind::Space);
    assert!(host.session.undo());
    assert_eq!(value(&host.session), before);
}

#[test]
fn the_set_surface_reply_is_the_document_state() {
    let mut host = Host::new(None);
    let reply = run(&mut host, "set_surface", json!({ "surface": "space" }));
    assert_eq!(reply, run(&mut host, "document_state", json!({})));
}

fn cas_text(result: skolecas_api::CasResult) -> Option<String> {
    match result {
        skolecas_api::CasResult::Ok { row } => row.output.map(|o| o.text),
        skolecas_api::CasResult::Error { .. } => None,
    }
}

/// En definisjon i en CAS-rad gjelder bare flaten raden står på.
#[test]
fn cas_definitions_do_not_leak_between_surfaces() {
    let mut s = Session::new();
    cas_text(s.cas_eval(1, "qa := 5", CasMode::Exact));
    assert_eq!(cas_text(s.cas_eval(2, "qa + 1", CasMode::Exact)).as_deref(), Some("6"));
    on(&mut s, SurfaceKind::Space);
    // I 3D er qa ukjent, så svaret er ikke 6.
    assert_ne!(cas_text(s.cas_eval(1, "qa + 1", CasMode::Exact)).as_deref(), Some("6"));
    // Og motsatt: en definisjon i 3D når ikke 2D.
    cas_text(s.cas_eval(2, "qb := 7", CasMode::Exact));
    on(&mut s, SurfaceKind::Plane);
    assert_ne!(cas_text(s.cas_eval(3, "qb + 1", CasMode::Exact)).as_deref(), Some("8"));
}

// Rettingsrunde 1.

/// F1: spor brukeren har valgt å beholde i 3D, lagres og leses, også i sikkerhetskopien.
#[test]
fn kept_traces_on_the_space_are_saved_and_read_back() {
    let mut s = Session::new();
    on(&mut s, SurfaceKind::Space);
    // Et punkt i rommet har ingen 2D-form å spore (punkter med to koordinater finnes ikke i 3D),
    // så valget om å beholde spor er det som lagres.
    let a = input(&mut s, "a = 1");
    let p = input(&mut s, "P = (a, a^2, 0)");
    let patch = skolecas_api::ObjectPatch { trace: Some(true), ..Default::default() };
    assert!(matches!(s.update_objects(&[p], &patch), InputResult::Ok { .. }));
    for value in [2.0, -1.0] {
        assert!(s.set_slider(a, value, None));
    }
    let steps = s.trace_info().objects.iter().map(|(_, n)| n).sum::<usize>();
    s.trace_keep(true);
    let document = s.to_document().unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&document).unwrap();
    on(&mut loaded, SurfaceKind::Space);
    assert!(loaded.trace_info().keep);
    assert_eq!(loaded.trace_info().objects.iter().map(|(_, n)| n).sum::<usize>(), steps);
    assert!(!loaded.dirty());
    // Planets spor er ikke rørt.
    on(&mut loaded, SurfaceKind::Plane);
    assert!(!loaded.trace_info().keep && loaded.trace_info().objects.is_empty());
    // Sikkerhetskopien går gjennom samme dokument, også etter en runde gjennom filformatet.
    let again = skolecas_doc::from_bytes(&skolecas_doc::to_bytes(&document).unwrap()).unwrap();
    let mut recovered = Session::new();
    recovered.load_document(&again).unwrap();
    on(&mut recovered, SurfaceKind::Space);
    assert!(recovered.trace_info().keep);
}

struct CsvChooser {
    open: PathBuf,
    save: PathBuf,
}

impl skolecas_api::rpc::FileChooser for CsvChooser {
    fn open_path(&self) -> Option<PathBuf> {
        Some(self.open.clone())
    }

    fn save_path(&self, _: &str) -> Option<PathBuf> {
        Some(self.save.clone())
    }
}

/// F2: CSV-import og -eksport gjelder regnearket på planet, også når 3D er valgt.
#[test]
fn csv_import_and_export_use_the_plane_when_the_space_is_selected() {
    let dir = TempDir::new();
    let chooser = CsvChooser { open: dir.0.join("inn.csv"), save: dir.0.join("ut.csv") };
    fs::write(&chooser.open, "5,6\n7,8\n").unwrap();
    let mut host = Host::new(None);
    host.session.set_surface(SurfaceKind::Space);
    let host = std::sync::Mutex::new(host);
    let done =
        skolecas_api::rpc::call_file(&host, "sheet_import_csv", json!({ "cell": "A1" }), &chooser)
            .unwrap();
    assert_eq!(done["done"], true);
    let mut host = host.into_inner().unwrap();
    assert_eq!(host.session.selected_surface(), SurfaceKind::Space);
    let cell = run(&mut host, "sheet_cell", json!({ "cell": "B2" }));
    assert!(cell.to_string().contains('8'), "{cell}");
    let host = std::sync::Mutex::new(host);
    skolecas_api::rpc::call_file(&host, "sheet_export_csv", json!({}), &chooser).unwrap();
    let written = fs::read_to_string(&chooser.save).unwrap();
    assert!(written.contains("5,6") && written.contains("7,8"), "{written:?}");
    assert_eq!(host.lock().unwrap().session.selected_surface(), SurfaceKind::Space);
}

/// F3: et nummer fra den ene flaten angrer aldri noe på den andre.
#[test]
fn undo_at_is_bound_to_the_surface_that_gave_the_number() {
    let mut s = Session::new();
    input(&mut s, "A = (1, 2)");
    let plane = s.document_state().revision;
    on(&mut s, SurfaceKind::Space);
    input(&mut s, "B = (1, 2, 3)");
    // Like mange endringer på hver flate, så nummeret under konstruksjonen er det samme.
    let space = s.document_state().revision;
    assert_ne!(plane, space);
    assert!(!s.undo_at(plane));
    assert_eq!(names(&s), ["B"]);
    assert!(s.undo_at(space));
    assert!(names(&s).is_empty());
    on(&mut s, SurfaceKind::Plane);
    assert!(s.undo_at(plane));
}

/// F4: et rent flatebytte forkaster ikke utsnitt- og oppsettoppdateringer; et nytt dokument gjør det.
#[test]
fn a_surface_switch_does_not_stale_view_updates() {
    let mut s = Session::new();
    let before = s.view_state().generation;
    let bounds = skolecas_doc::ViewportBounds { xmin: 0.0, xmax: 4.0, ymin: 0.0, ymax: 3.0 };
    on(&mut s, SurfaceKind::Space);
    assert_eq!(s.view_state().generation, before);
    let update = skolecas_api::ViewUpdate {
        generation: before,
        graphics: Some(bounds),
        ..Default::default()
    };
    assert!(s.set_view_state(update.clone()).accepted);
    assert_eq!(s.view_state().graphics, Some(bounds));
    // Innholdets generasjon er flatens egen.
    let content = s.document_state().generation;
    on(&mut s, SurfaceKind::Plane);
    assert_ne!(s.document_state().generation, content);
    // Et nytt dokument bytter dokumentgenerasjonen.
    s.new_document();
    assert_ne!(s.view_state().generation, before);
    assert!(!s.set_view_state(update).accepted);
}

/// F5: en stor `order` i en fil gir aldri en plan-id i 3D-området, eller omvendt utenfor flaten.
#[test]
fn a_huge_order_keeps_ids_inside_the_surface_range() {
    let mut s = Session::new();
    input(&mut s, "A = (1, 2)");
    on(&mut s, SurfaceKind::Space);
    input(&mut s, "B = (1, 2, 3)");
    let mut document = s.to_document().unwrap();
    let task = &mut document.tasks[0];
    for content in [&mut task.plane, &mut task.space] {
        for object in &mut content.objects {
            let tool = object.tool_definition.as_mut().expect("verktøydefinisjon");
            tool["order"] = json!(1_u64 << 45);
        }
    }
    let mut loaded = Session::new();
    loaded.load_document(&document).unwrap();
    assert!(loaded.objects().iter().all(|o| o.id < SPACE_FIRST_ID), "{:?}", loaded.objects());
    on(&mut loaded, SurfaceKind::Space);
    assert!(
        loaded.objects().iter().all(|o| (SPACE_FIRST_ID..(1 << 53)).contains(&o.id)),
        "{:?}",
        loaded.objects()
    );
}

/// F6: 3D-verktøy og 3D-flytting avvises når planet er valgt.
#[test]
fn space_commands_are_refused_while_the_plane_is_selected() {
    let mut host = Host::new(None);
    let click = json!({ "click": { "tool": "Point3", "object": null, "ground": [1.0, 2.0],
                                    "unitsPerPx": 0.01 } });
    let error = call(&mut host, "space_tool_click", click.clone()).unwrap_err();
    assert_eq!(error.code, "rpc.notSpace");
    let error = call(
        &mut host,
        "space_move_point",
        json!({ "id": 1, "pos": [0.0, 0.0, 0.0], "unitsPerPx": 0.01, "gesture": null }),
    )
    .unwrap_err();
    assert_eq!(error.code, "rpc.notSpace");
    assert!(host.session.objects().is_empty());
    run(&mut host, "set_surface", json!({ "surface": "space" }));
    assert!(call(&mut host, "space_tool_click", click).is_ok());
}
