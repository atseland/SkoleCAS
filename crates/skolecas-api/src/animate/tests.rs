use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::{InputResult, rpc};

const VIEW: Viewport =
    Viewport { xmin: -6.0, xmax: 6.0, ymin: -4.0, ymax: 4.0, width_px: 600.0, height_px: 400.0 };

struct Chosen(Option<PathBuf>);

impl FileChooser for Chosen {
    fn open_path(&self) -> Option<PathBuf> {
        self.0.clone()
    }

    fn save_path(&self, _: &str) -> Option<PathBuf> {
        self.0.clone()
    }
}

fn host(lines: &[&str]) -> Host {
    let mut host = Host::new(None);
    for line in lines {
        match host.session.eval_input(line) {
            InputResult::Ok { .. } => {}
            error => panic!("{line}: {error:?}"),
        }
    }
    host
}

fn id(host: &Host, name: &str) -> u64 {
    host.session.construction().find(name).expect("objektet").0
}

fn request(object: u64, format: &str) -> Value {
    json!({ "request": {
        "view": "graphics", "viewport": { "xmin": -6, "xmax": 6, "ymin": -4, "ymax": 4,
        "widthPx": 600, "heightPx": 400 }, "object": object, "from": -2, "to": 2,
        "frames": 5, "fps": 10, "width": 120, "height": 90, "format": format } })
}

fn export(host: Host, args: Value, file: &str) -> (Vec<u8>, Mutex<Host>) {
    let host = Mutex::new(host);
    let path = std::env::temp_dir().join(format!("skolecas-anim-{}-{file}", std::process::id()));
    {
        let mut host = lock(&host);
        rpc::call(&mut host, "anim_start", args).unwrap();
        loop {
            let at = rpc::call(&mut host, "anim_step", json!({})).unwrap();
            if at["done"] == at["total"] {
                break;
            }
        }
    }
    // Avbrutt filvelger beholder jobben.
    let cancelled = rpc::call_file(&host, "anim_save", json!({}), &Chosen(None)).unwrap();
    assert_eq!(cancelled["done"], false);
    rpc::call_file(&host, "anim_save", json!({}), &Chosen(Some(path.clone()))).unwrap();
    let bytes = fs::read(&path).unwrap();
    let _ = fs::remove_file(path);
    (bytes, host)
}

#[test]
fn a_slider_becomes_a_gif_and_the_document_is_untouched() {
    let host = host(&["a = 1", "f(x) = a*x"]);
    let a = id(&host, "a");
    let revision = host.session.revision();
    let (bytes, host) = export(host, request(a, "gif"), "a.gif");
    assert!(bytes.starts_with(b"GIF89a"));
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(Cursor::new(&bytes)).unwrap();
    assert_eq!((decoder.width(), decoder.height()), (120, 90));
    let mut frames = Vec::new();
    while let Some(frame) = decoder.read_next_frame().unwrap() {
        assert_eq!(frame.delay, 10);
        frames.push(frame.buffer.to_vec());
    }
    assert_eq!(frames.len(), 5);
    assert_ne!(frames[0], frames[4], "bildene følger glideren");
    let host = lock(&host);
    assert_eq!(host.session.revision(), revision);
    assert!(host.animation.is_none());
}

#[test]
fn frames_are_pngs_in_a_zip_and_a_full_turn_does_not_repeat() {
    let mut host = host(&["O = (0, 0)", "A = (2, 0)", "k = Sirkel(O, A)", "P = PunktPå(k, 0)"]);
    let p = id(&host, "P");
    let objects = host.session.animatable(&VIEW);
    assert_eq!(objects.len(), 1);
    let mut args = request(p, "frames");
    args["request"]["from"] = json!(0.0);
    args["request"]["to"] = json!(std::f64::consts::TAU);
    // En hel runde gjentar ikke første bilde: bilde 4 av 5 står 4/5 av veien rundt.
    let round: AnimationRequest = serde_json::from_value(args["request"].clone()).unwrap();
    let turn = host.session.start_animation(round).unwrap();
    assert_eq!(turn.value(0), 0.0);
    assert!((turn.value(4) - 0.8 * std::f64::consts::TAU).abs() < 1e-9);
    assert_eq!(turn.value(5), std::f64::consts::TAU);
    let job = {
        let mut host = Host::new(None);
        host.session.load_document(&export_document(&["a = 1"])).unwrap();
        let a = id(&host, "a");
        let full: AnimationRequest =
            serde_json::from_value(request(a, "gif")["request"].clone()).unwrap();
        host.session.start_animation(full).unwrap()
    };
    assert_eq!((job.value(0), job.value(4)), (-2.0, 2.0));
    let (bytes, _) = export(host, args, "p.zip");
    assert!(bytes.starts_with(b"PK"));
    assert!(bytes.windows(14).any(|w| w == b"bilde_0005.png"));
    assert!(bytes.windows(4).any(|w| w == b"\x89PNG"));
}

fn export_document(lines: &[&str]) -> skolecas_doc::Document {
    host(lines).session.to_document().unwrap()
}

#[test]
fn bad_requests_are_refused() {
    let mut host = host(&["a = 1", "A = (1, 1)"]);
    let a = id(&host, "a");
    let point = id(&host, "A");
    for (field, value) in [
        ("frames", json!(1)),
        ("frames", json!(100_000)),
        ("width", json!(5000)),
        ("fps", json!(0)),
        ("to", json!(-2)),
        ("object", json!(point)),
        ("view", json!("cas")),
    ] {
        let mut args = request(a, "gif");
        args["request"][field] = value;
        assert!(rpc::call(&mut host, "anim_start", args).is_err(), "{field}");
    }
    let host = Mutex::new(host);
    rpc::call(&mut lock(&host), "anim_start", request(a, "gif")).unwrap();
    assert!(rpc::call_file(&host, "anim_save", json!({}), &Chosen(None)).is_err());
    assert_eq!(rpc::call(&mut lock(&host), "anim_cancel", json!({})).unwrap(), true);
    assert!(rpc::call(&mut lock(&host), "anim_step", json!({})).is_err());
}
