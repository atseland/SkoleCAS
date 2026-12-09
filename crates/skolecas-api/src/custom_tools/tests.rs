use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};

use super::*;
use crate::ErrorDto;
use crate::commands_help::CompletionContext;
use crate::rpc;
use crate::{ToolClick, Viewport};

fn run(s: &mut Session, line: &str) {
    match s.eval_input(line) {
        InputResult::Ok { .. } => {}
        error => panic!("{line}: {error:?}"),
    }
}

fn named(s: &Session, name: &str) -> crate::ObjectDto {
    s.objects().into_iter().find(|o| o.name.as_deref() == Some(name)).expect("objektet")
}

fn call(host: &mut Host, command: &str, args: Value) -> Result<Value, ErrorDto> {
    rpc::call(host, command, args)
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("skolecas-tools-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// `x` i den loddrette linjen `name`.
fn line_x(s: &Session, name: &str) -> f64 {
    let c = s.construction();
    let line = c.find(name).and_then(|id| c.value(id)).expect("linjen");
    let skolecas_geo::GeoValue::Line(l) = line else { panic!("{line:?}") };
    assert!(l.b.abs() < 1e-9, "{l:?}");
    -l.c / l.a
}

/// Midtnormalen laget av to sirkler, lagret som verktøyet «MinNormal».
fn with_tool(host: &mut Host, library: bool) {
    for line in [
        "A = (0, 0)",
        "B = (4, 0)",
        "c = Sirkel(A, B)",
        "d = Sirkel(B, A)",
        "P = Skjæring(c, d, 1)",
        "Q = Skjæring(c, d, 2)",
        "g = Linje(P, Q)",
    ] {
        run(&mut host.session, line);
    }
    let id = |s: &Session, n: &str| named(s, n).id;
    let g = id(&host.session, "g");
    let found = call(host, "customtool_candidates", json!({ "outputs": [g] })).unwrap();
    let proposed: Vec<u64> = found
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["proposed"] == true)
        .map(|c| c["id"].as_u64().unwrap())
        .collect();
    assert_eq!(proposed, [id(&host.session, "A"), id(&host.session, "B")]);
    let made = call(
        host,
        "customtool_create",
        json!({ "name": "MinNormal", "help": "Midtnormal", "icon": "perpBisector",
                "inputs": proposed, "outputs": [g], "library": library }),
    )
    .unwrap();
    assert_eq!(made["document"][0]["signature"], "MinNormal(A, B)");
}

#[test]
fn a_line_given_by_an_equation_is_a_line_to_a_tool() {
    let mut host = Host::new(None);
    for line in ["A = (0, 1)", "l: y = 2x + 1", "g = Normal(l, A)"] {
        run(&mut host.session, line);
    }
    let (l, g) = (named(&host.session, "l"), named(&host.session, "g"));
    // Algebrafeltet viser den som likningen den er skrevet.
    assert_eq!(l.kind, ObjectKind::Equation);
    let found = call(&mut host, "customtool_candidates", json!({ "outputs": [g.id] })).unwrap();
    let candidate = found.as_array().unwrap().iter().find(|c| c["id"] == l.id).unwrap();
    let inputs = [named(&host.session, "A").id, l.id];
    let made = call(
        &mut host,
        "customtool_create",
        json!({ "name": "Loddrett", "help": "", "icon": "perpendicular",
                "inputs": inputs, "outputs": [g.id],
                "library": false }),
    )
    .unwrap();
    // Dialogen lover det samme som verktøyet krever.
    assert_eq!(candidate["kind"], "line", "{found}");
    assert_eq!(made["document"][0]["inputs"][1]["kind"], "line", "{made}");
}

#[test]
fn the_command_form_makes_outputs_that_follow_and_survive_saving() {
    let mut host = Host::new(None);
    with_tool(&mut host, false);
    run(&mut host.session, "C = (10, 1)");
    run(&mut host.session, "D = (16, 1)");
    let before = host.session.objects().len();
    run(&mut host.session, "m = MinNormal(C, D)");
    assert_eq!(host.session.objects().len(), before + 1);
    assert!((line_x(&host.session, "m") - 13.0).abs() < 1e-9);
    let d = named(&host.session, "D").id;
    assert!(host.session.move_point(d, 20.0, 1.0, 0.01, None));
    assert!((line_x(&host.session, "m") - 15.0).abs() < 1e-9);

    let document = host.session.to_document().unwrap();
    let mut again = Session::new();
    again.load_document(&document).unwrap();
    assert!(!again.dirty());
    assert!((line_x(&again, "m") - 15.0).abs() < 1e-9);
    run(&mut again, "n = MinNormal(A, C)");
    // Verktøyet kan fjernes uten at objektene det laget, forsvinner.
    let mut host = Host::new(None);
    host.session.load_document(&document).unwrap();
    call(&mut host, "customtool_delete", json!({ "scope": "document", "name": "MinNormal" }))
        .unwrap();
    assert!(host.session.dirty());
    assert!((line_x(&host.session, "m") - 15.0).abs() < 1e-9);
    assert!(matches!(host.session.eval_input("k = MinNormal(A, C)"), InputResult::Error { .. }));
}

#[test]
fn wrong_calls_are_refused_without_making_anything() {
    let mut host = Host::new(None);
    with_tool(&mut host, false);
    let before = host.session.objects().len();
    for line in [
        "MinNormal(A)",
        "MinNormal(A, (1, 2))",
        "2*MinNormal(A, B)",
        "MinNormal(A, c)",
        "g = MinNormal(A, B)",
    ] {
        assert!(matches!(host.session.eval_input(line), InputResult::Error { .. }), "{line}");
    }
    assert_eq!(host.session.objects().len(), before);
    let g = named(&host.session, "g").id;
    let patch = crate::ObjectPatch {
        definition: Some("g = MinNormal(A, B)".to_owned()),
        ..Default::default()
    };
    assert!(matches!(host.session.update_objects(&[g], &patch), InputResult::Error { .. }));
    for bad in ["Linje", "sin", "A", "x", "Med mellomrom", "MinNormal", "minnormal"] {
        let args = json!({ "name": bad, "inputs": [named(&host.session, "A").id,
                           named(&host.session, "B").id], "outputs": [g] });
        assert!(call(&mut host, "customtool_create", args).is_err(), "{bad}");
    }
}

#[test]
fn suggestions_mark_the_users_tools() {
    let mut host = Host::new(None);
    with_tool(&mut host, false);
    let context = CompletionContext::default();
    let found = host.session.complete("MinN", 4, &context);
    let tool = found.suggestions.iter().find(|s| s.id == "MinNormal").expect("forslaget");
    assert_eq!(serde_json::to_value(tool.kind).unwrap(), "tool");
    assert_eq!(tool.insert, "MinNormal(<A>, <B>)");
    let hint = host.session.complete("MinNormal(A, ", 13, &context).signature.expect("hint");
    assert_eq!(hint.active, 1);
}

#[test]
fn clicks_and_the_object_list_use_the_tool() {
    let mut host = Host::new(None);
    with_tool(&mut host, false);
    let click = |x: f64, y: f64| ToolClick {
        app: "geometry".to_owned(),
        tool: "custom:MinNormal".to_owned(),
        view: "graphics".to_owned(),
        object: None,
        x,
        y,
        units_per_px: 0.02,
        x_range: None,
    };
    let before = host.session.objects().len();
    assert_eq!(host.session.tool_click(&click(8.0, 3.0)).status, crate::ToolStatus::Pending);
    let done = host.session.tool_click(&click(12.0, 3.0));
    assert_eq!(done.status, crate::ToolStatus::Created);
    assert_eq!(done.created.len(), 3);
    assert!(host.session.undo());
    assert_eq!(host.session.objects().len(), before);
    let vp = Viewport {
        xmin: -6.0,
        xmax: 6.0,
        ymin: -4.0,
        ymax: 4.0,
        width_px: 720.0,
        height_px: 480.0,
    };
    let (a, b) = (named(&host.session, "A").id, named(&host.session, "B").id);
    let first = host.session.a11y_tool_pick("", "custom:MinNormal", a, &vp);
    assert_eq!(first.selected, [a]);
    let made = host.session.a11y_tool_pick("", "custom:MinNormal", b, &vp);
    assert_eq!(made.created.len(), 1);
}

struct Chosen(PathBuf);

impl FileChooser for Chosen {
    fn open_path(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn save_path(&self, _: &str) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

#[test]
fn the_library_and_tool_files_carry_tools_between_documents() {
    let dir = folder("library");
    let file = dir.join("minnormal.skverktøy");
    let mut host = Host::new(Some(dir.clone()));
    with_tool(&mut host, true);
    let host = Mutex::new(host);
    let args = json!({ "scope": "document", "names": ["MinNormal"] });
    rpc::call_file(&host, "customtool_export", args, &Chosen(file.clone())).unwrap();
    assert!(fs::read(&file).unwrap().starts_with(b"PK"));
    // Biblioteket lever videre etter omstart og i nye dokumenter.
    let host = Mutex::new(Host::with_exam(Some(dir.clone()), true));
    {
        let mut host = lock(&host);
        run(&mut host.session, "A = (0, 0)");
        run(&mut host.session, "B = (2, 0)");
        run(&mut host.session, "MinNormal(A, B)");
        host.new_document().unwrap();
        assert_eq!(host.custom_tools().library.len(), 1);
        call(&mut host, "customtool_copy", json!({ "scope": "library", "name": "MinNormal" }))
            .unwrap();
        call(
            &mut host,
            "customtool_update",
            json!({ "scope": "document", "name": "MinNormal", "newName": "Midt" }),
        )
        .unwrap();
        call(
            &mut host,
            "customtool_move",
            json!({ "scope": "document", "name": "Midt", "delta": 1 }),
        )
        .unwrap();
    }
    let import = json!({ "scope": "document" });
    let reply =
        rpc::call_file(&host, "customtool_import", import.clone(), &Chosen(file.clone())).unwrap();
    assert_eq!(reply["added"], json!(["MinNormal"]));
    let reply =
        rpc::call_file(&host, "customtool_import", import.clone(), &Chosen(file.clone())).unwrap();
    assert_eq!(reply["added"], json!([]));

    // Under eksamen er biblioteket borte, og verktøyfiler kan ikke åpnes.
    lock(&host).start_exam(false, 0).unwrap();
    {
        let mut host = lock(&host);
        let shelves = host.custom_tools();
        assert!(shelves.library.is_empty() && shelves.library_hidden);
        run(&mut host.session, "A = (0, 0)");
        run(&mut host.session, "B = (2, 0)");
        // Uten verktøyet leses inntastingen ikke som kommandoen.
        let _ = host.session.eval_input("m = MinNormal(A, B)");
        assert!(!host.session.objects().iter().any(|o| o.kind == ObjectKind::Line));
        assert!(
            call(&mut host, "customtool_copy", json!({ "scope": "library", "name": "MinNormal" }))
                .is_err()
        );
    }
    assert!(rpc::call_file(&host, "customtool_import", import, &Chosen(file)).is_err());
    lock(&host).end_exam().unwrap();
    assert_eq!(lock(&host).custom_tools().library.len(), 1);
    assert_eq!(Host::new(Some(dir.clone())).custom_tools().library.len(), 1);
    let _ = fs::remove_dir_all(dir);
}
