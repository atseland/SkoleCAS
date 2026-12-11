//! Innstillinger, gradmodus sammen med den symbolske motoren, egenskaper, tegning og eksport.

use serde_json::json;
use skolecas_doc::{AngleUnit, Rounding, RoundingMode};

use super::*;
use crate::{
    CalcResult, DocSettings, Host, ImageRequest, InputResult, LayoutState, ObjectPatch, PanelSize,
    ViewUpdate, rpc,
};

fn session() -> Session {
    Session::new()
}

fn change(s: &mut Session, f: impl FnOnce(&mut DocSettings)) {
    let mut settings = s.settings();
    f(&mut settings);
    s.set_settings(settings);
}

fn decimals(s: &mut Session, digits: u8) {
    change(s, |c| c.rounding = Rounding { mode: RoundingMode::Decimals, digits });
}

fn degrees(s: &mut Session) {
    change(s, |c| c.angle_unit = AngleUnit::Degrees);
}

fn cas(s: &mut Session, text: &str, mode: CasMode) -> String {
    let line = s.cas_rows().len() + 1;
    match s.cas_eval(line, text, mode) {
        crate::CasResult::Ok { row } => {
            row.output.unwrap_or_else(|| panic!("{text}: {:?}", row.error)).text
        }
        error => panic!("{text}: {error:?}"),
    }
}

fn calculate(s: &Session, text: &str) -> (String, String) {
    match s.calculate(text, &[]) {
        CalcResult::Ok { answer } => (answer.exact.text, answer.decimal.text),
        error => panic!("{text}: {error:?}"),
    }
}

fn shown_value(s: &Session, name: &str) -> String {
    value(s, name)
}

fn reload(s: &Session) -> Session {
    let bytes = skolecas_doc::to_bytes(&s.to_document().unwrap()).unwrap();
    let mut loaded = session();
    loaded.load_document(&skolecas_doc::from_bytes(&bytes).unwrap()).unwrap();
    loaded
}

#[test]
fn rounding_changes_what_is_shown_only() {
    let mut s = session();
    ok(&mut s, "a = 2/3");
    ok(&mut s, "A = (1.23456, 2)");
    assert_eq!(shown_value(&s, "a"), "0.6666666667");
    assert!(!s.document_state().dirty || s.document_state().can_undo);

    decimals(&mut s, 2);
    assert_eq!(shown_value(&s, "a"), "0.67");
    let point = named(&s, "A");
    assert_eq!(point.text, "A = (1.23456, 2)");
    assert!(point.latex.contains("1.23"), "{}", point.latex);
    assert!(!point.latex.contains("1.2345"), "{}", point.latex);

    // Senere rader regner videre med full presisjon.
    assert_eq!(cas(&mut s, "1/3", CasMode::Numeric), "0.33");
    assert_eq!(cas(&mut s, "$1*300", CasMode::Numeric), "100");
    assert_eq!(calculate(&s, "2/3"), ("2/3".to_owned(), "0.67".to_owned()));

    change(&mut s, |c| c.rounding = Rounding { mode: RoundingMode::SignificantFigures, digits: 3 });
    ok(&mut s, "b = 12345.6");
    ok(&mut s, "c = 2b");
    assert_eq!(shown_value(&s, "c"), "24700");

    let loaded = reload(&s);
    assert_eq!(loaded.settings().rounding.digits, 3);
    assert_eq!(shown_value(&loaded, "c"), "24700");
}

#[test]
fn settings_mark_the_document_as_changed() {
    let mut s = session();
    assert!(!s.dirty());
    decimals(&mut s, 4);
    assert!(s.dirty());
    s.new_document();
    // Et nytt dokument får appens standardvalg, ikke forrige dokuments.
    assert_eq!(s.settings(), DocSettings::default());
    assert!(!s.dirty());
}

#[test]
fn degree_mode_with_the_symbolic_engine() {
    let mut s = session();
    ok(&mut s, "a = sin(30)");
    let radians = shown_value(&s, "a");
    assert!(radians.starts_with("-0.988"), "{radians}");

    degrees(&mut s);
    assert_eq!(shown_value(&s, "a"), "0.5");
    assert_eq!(named(&s, "a").exact_value.unwrap().text, "1/2");
    assert_eq!(cas(&mut s, "sin(30)", CasMode::Exact), "1/2");
    assert_eq!(cas(&mut s, "sin(30°)", CasMode::Exact), "1/2");
    assert_eq!(cas(&mut s, "asin(1/2)", CasMode::Exact), "30");
    assert_eq!(cas(&mut s, "$3*2", CasMode::Exact), "60");
    assert_eq!(cas(&mut s, "sin(60)", CasMode::Numeric), "0.8660254038");

    // En symbolsk avledet funksjon regnes ut i grader: d/dx sin(x°) = π/180·cos(x°).
    ok(&mut s, "f(x) = sin(x)");
    ok(&mut s, "g(x) = Derivative(f)");
    let at_zero = ok(&mut s, "k = g(0)");
    let slope: f64 = at_zero.decimal_value.unwrap().text.parse().unwrap();
    assert!((slope - std::f64::consts::PI / 180.0).abs() < 1e-9, "{slope}");

    // Vinkelobjekter står for tallet i grader.
    ok(&mut s, "α = 30°");
    ok(&mut s, "b = 2 sin(α)");
    assert_eq!(shown_value(&s, "b"), "1");
    assert_eq!(cas(&mut s, "sin(α)", CasMode::Exact), "1/2");

    // Kalkulatoren har samme vinkelenhet som resten av dokumentet, men ser ikke objektene.
    assert_eq!(calculate(&s, "sin(30)").0, "1/2");
    assert_eq!(calculate(&s, "sin(α)").0, "sin(α)");
    assert_eq!(calculate(&s, "asin(1/2)").0, "30");
    assert_eq!(calculate(&s, "f(30)").0, "f(30)");

    let loaded = reload(&s);
    assert_eq!(shown_value(&loaded, "b"), "1");
    assert_eq!(shown_value(&loaded, "a"), "0.5");

    change(&mut s, |c| c.angle_unit = AngleUnit::Standard);
    assert_eq!(shown_value(&s, "a"), radians);
    assert!(calculate(&s, "sin(30)").1.starts_with("-0.988"));
    assert_eq!(calculate(&s, "sin(α)").0, "sin(α)");
    assert_eq!(calculate(&s, "asin(1/2)").0, "π/6");
    assert_eq!(calculate(&s, "f(30)").0, "f(30)");
}

#[test]
fn degree_mode_reaches_the_spreadsheet() {
    let mut host = Host::new(None);
    let run = |host: &mut Host, command: &str, args: serde_json::Value| {
        rpc::call(host, command, args).unwrap()
    };
    run(&mut host, "sheet_set", json!({"cell": "A1", "text": "=sin(30)"}));
    ok(&mut host.session, "d = 2 A1");
    degrees(&mut host.session);
    assert_eq!(value(&host.session, "d"), "1");
    let loaded = reload(&host.session);
    assert_eq!(value(&loaded, "d"), "1");
}

#[test]
fn angles_are_shown_in_the_chosen_unit() {
    let mut s = session();
    ok(&mut s, "A = (0, 0)");
    ok(&mut s, "B = (1, 0)");
    ok(&mut s, "C = (0, 1)");
    ok(&mut s, "β = Vinkel(B, A, C)");
    assert_eq!(shown_value(&s, "β"), "90°");
    change(&mut s, |c| c.angle_unit = AngleUnit::Radians);
    assert_eq!(shown_value(&s, "β"), "1.570796327 rad");
    degrees(&mut s);
    assert_eq!(shown_value(&s, "β"), "90°");
}

#[test]
fn properties_apply_to_several_objects_and_survive_saving() {
    let mut s = session();
    let a = ok(&mut s, "A = (1, 1)").id;
    let b = ok(&mut s, "B = (2, 1)").id;
    ok(&mut s, "k = 1");
    let patch: ObjectPatch = serde_json::from_value(json!({
        "color": "#123456", "dash": "dotted", "pointStyle": "cross", "layer": 12,
        "labelContent": "nameAndValue", "condition": "k > 2", "fixed": true,
    }))
    .unwrap();
    assert!(matches!(s.update_objects(&[a, b], &patch), InputResult::Ok { .. }));
    for props in s.object_props(&[a, b]) {
        assert_eq!(
            (props.color.as_str(), props.layer, props.condition.as_str(), props.fixed),
            ("#123456", 9, "k > 2", true)
        );
    }
    assert!(drawn_ids(&s).is_empty());
    assert!(!s.move_point(a, 3.0, 3.0, 0.1, None));
    ok(&mut s, "k = 3");
    assert_eq!(drawn_ids(&s), vec![a, b]);

    let loaded = reload(&s);
    assert_eq!(loaded.object_props(&[a, b]), s.object_props(&[a, b]));

    // Ett angresteg for hele endringen.
    s.undo();
    s.undo();
    assert_eq!(s.object_props(&[a])[0].color, "--geo-ink");
    assert_eq!(s.object_props(&[b])[0].condition, "");

    let bad = ObjectPatch { condition: Some("ukjent_1 > 0".into()), ..ObjectPatch::default() };
    assert!(matches!(s.update_objects(&[a], &bad), InputResult::Error { .. }));
    let colour = ObjectPatch { color: Some("red".into()), ..ObjectPatch::default() };
    assert!(matches!(
        s.update_objects(&[a], &colour),
        InputResult::Error { ref error, .. } if error.message.contains("#rrggbb")
    ));
}

/// Id-ene til punktene i tegnelisten.
fn drawn_ids(s: &Session) -> Vec<u64> {
    s.draw_list("graphics", &viewport())
        .items
        .iter()
        .filter_map(|i| match i {
            DrawItem::Point { object, .. } | DrawItem::Marker { object, .. } => *object,
            _ => None,
        })
        .collect()
}

#[expect(clippy::float_cmp, reason = "glideren har nøyaktig verdien 2")]
#[test]
fn inequalities_texts_and_sliders_are_drawn_and_exported() {
    let mut s = session();
    let region = ok(&mut s, "y < 2x + 1").id;
    let disc = ok(&mut s, "x^2 + y^2 <= 4").id;
    let f = ok(&mut s, "f(x) = x^2").id;
    ok(&mut s, "Tekst(\"<Hei> & hå\", (1, 2))");
    ok(&mut s, "LaTeX(\"\\\\frac{1}{2}\", (-1, 2))");
    let k = ok(&mut s, "k = 2").id;
    let patch = ObjectPatch {
        slider_shown: Some(true),
        slider_at: Some([-4.0, 4.0]),
        ..ObjectPatch::default()
    };
    assert!(matches!(s.update_objects(&[k], &patch), InputResult::Ok { .. }));

    let list = s.draw_list("graphics", &viewport());
    let dashed = |id| {
        list.items.iter().any(|i| {
            matches!(i, DrawItem::Polyline { object, style, .. }
                if *object == Some(id) && style.dash.is_some())
        })
    };
    assert!(dashed(region) && !dashed(disc));
    for id in [region, disc] {
        assert!(list.items.iter().any(|i| matches!(i, DrawItem::Region { object, rings, .. }
            if *object == Some(id) && !rings.is_empty())));
    }
    assert!(list.items.iter().any(|i| matches!(i, DrawItem::TextBox { latex: true, plain, .. }
        if plain == "1/2")));
    assert!(list.items.iter().any(|i| matches!(i, DrawItem::Slider { text, value, .. }
        if text == "k = 2" && *value == 2.0)));
    assert!(s.move_slider(k, -3.0, 3.0, 1));

    let request = ImageRequest {
        view: "graphics".into(),
        viewport: viewport(),
        scale: 2.0,
        transparent: false,
    };
    let svg = s.export_svg(&request).unwrap();
    assert!(svg.starts_with("<svg xmlns=") && svg.trim_end().ends_with("</svg>"));
    assert!(svg.contains(r#"width="1000" height="1000" viewBox="0 0 500 500""#), "{svg}");
    assert!(svg.contains(&format!(r#"data-object="{f}""#)));
    assert!(svg.contains("&lt;Hei&gt; &amp; hå"));
    assert!(svg.contains(r##"fill="#ffffff"/>"##));
    let clear = s.export_svg(&ImageRequest { transparent: true, ..request.clone() }).unwrap();
    assert!(!clear.contains(r##"<rect width="100%""##));
    assert!(s.export_svg(&ImageRequest { scale: 1000.0, ..request }).is_err());

    assert!(s.export_csv().unwrap().starts_with("name,kind,definition"));
    cas(&mut s, "1 + 1", CasMode::Exact);
    assert!(s.export_markdown().unwrap().contains("| 1 | 1 + 1 |"));
}

#[test]
fn graphics_settings_shape_the_grid() {
    let mut s = session();
    let items = |s: &Session| s.draw_list("graphics", &viewport()).items;
    let plain = items(&s).len();
    change(&mut s, |c| {
        c.graphics.grid_visible = false;
        c.graphics.axes_visible = false;
        c.graphics.background = "#102030".into();
    });
    assert!(matches!(items(&s).as_slice(), [DrawItem::Background { color }] if color == "#102030"));
    // Objektene tegnes selv uten rutenett og akser.
    ok(&mut s, "A = (1, 1)");
    assert_eq!(items(&s).len(), 2);
    change(&mut s, |c| {
        c.graphics = Default::default();
        c.graphics.grid_type = skolecas_doc::GridType::MajorAndMinor;
    });
    assert!(items(&s).len() > plain);
    change(&mut s, |c| c.graphics.grid_type = skolecas_doc::GridType::Polar);
    assert!(items(&s).iter().any(|i| matches!(i, DrawItem::Circle { object: None, .. })));
}

#[test]
fn axis_names_follow_the_settings_and_are_saved_with_the_file() {
    let names = |s: &Session| -> Vec<(crate::dto::AxisId, String)> {
        s.draw_list("graphics", &viewport())
            .items
            .into_iter()
            .filter_map(|i| match i {
                DrawItem::Text { axis: Some(axis), text, .. } => Some((axis, text)),
                _ => None,
            })
            .collect()
    };
    let mut s = session();
    let x = crate::dto::AxisId::X;
    let y = crate::dto::AxisId::Y;
    assert_eq!(names(&s), [(x, "x".to_owned()), (y, "y".to_owned())]);
    change(&mut s, |c| c.graphics.x_label = "tid (s)".into());
    assert_eq!(names(&s), [(x, "tid (s)".to_owned()), (y, "y".to_owned())]);
    assert!(s.dirty());
    // Navnet hører til visningen: den andre grafikken har sine egne.
    assert_eq!(
        s.draw_list("graphics2", &viewport())
            .items
            .iter()
            .filter(|i| {
                matches!(i, DrawItem::Text { axis: Some(_), text, .. } if text == "tid (s)")
            })
            .count(),
        0
    );
    assert_eq!(names(&reload(&s)), names(&s));
    // Tomt navn gir standardnavnet igjen.
    change(&mut s, |c| c.graphics.x_label.clear());
    assert_eq!(names(&s)[0], (x, "x".to_owned()));
}

#[test]
fn the_view_is_stored_with_the_document() {
    let mut s = session();
    let view = s.view_state();
    assert!(view.layout.is_none() && view.graphics.is_none());
    let update = ViewUpdate {
        generation: view.generation,
        layout: Some(LayoutState {
            app: "threeD".into(),
            perspective: true,
            panels: vec![PanelSize { id: "graphics".into(), size: 2.5 }],
        }),
        graphics: Some(skolecas_doc::ViewportBounds { xmin: 1.0, xmax: 5.0, ymin: 2.0, ymax: 4.0 }),
        graphics2: None,
        // Se `crate::camera`.
        camera: None,
    };
    assert!(s.set_view_state(update.clone()).accepted);
    assert!(!s.dirty());
    let loaded = reload(&s);
    let restored = loaded.view_state();
    assert_eq!(restored.layout, update.layout);
    assert_eq!(restored.graphics, update.graphics);
    assert!(restored.graphics2.is_none());
    // En oppdatering fra forrige dokument forkastes.
    s.new_document();
    assert!(!s.set_view_state(update).accepted);
    assert!(s.view_state().layout.is_none());
}

#[test]
fn files_without_chosen_settings_get_the_defaults() {
    let old = skolecas_doc::Document::new("Gammel");
    assert_eq!(old.settings.angle_unit, AngleUnit::Degrees);
    let mut s = session();
    s.load_document(&old).unwrap();
    assert_eq!(s.settings(), DocSettings::default());
}

#[test]
fn app_settings_and_exam_mode_through_the_commands() {
    let dir = std::env::temp_dir().join(format!("skolecas-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut host = Host::new(Some(dir.clone()));
    let settings = json!({"language": "nn", "theme": "dark", "fontSize": 99, "defaults":
        {"angleUnit": "degrees", "rounding": {"mode": "decimals", "digits": 3}}});
    let saved = rpc::call(&mut host, "set_app_settings", json!({ "settings": settings })).unwrap();
    assert_eq!(saved["fontSize"], 28);
    assert_eq!(host.session.settings().angle_unit, AngleUnit::Degrees);

    // Et urørt dokument beholder nummeret sitt, så grensesnittets utsnitt fortsatt tas imot.
    let generation = host.session.view_state().generation;
    rpc::call(&mut host, "set_app_settings", json!({ "settings": settings })).unwrap();
    assert_eq!(host.session.view_state().generation, generation);
    assert!(!host.session.dirty());

    let mut host = Host::with_exam(Some(dir.clone()), true);
    assert_eq!(host.app_settings().language, Some(crate::Language::Nn));
    assert_eq!(host.session.settings().rounding.digits, 3);

    let status = rpc::call(&mut host, "exam_start", json!({ "blockPaste": true })).unwrap();
    assert_eq!(status["active"], true);
    assert_eq!(rpc::call(&mut host, "recent_files", json!({})).unwrap(), json!([]));
    let summary = rpc::call(&mut host, "exam_end", json!({})).unwrap();
    assert_eq!(summary["focusLosses"], 0);
    let _ = std::fs::remove_dir_all(dir);
}

/// Et språk appen ikke har, fra en eldre eller nyere fil, teller som ikke valgt.
#[test]
fn an_unknown_language_in_the_app_settings_keeps_the_rest() {
    let read: crate::AppSettings =
        serde_json::from_value(json!({ "language": "se", "theme": "dark" })).unwrap();
    assert_eq!((read.language, read.theme.as_deref()), (None, Some("dark")));
    let read: crate::AppSettings = serde_json::from_value(json!({ "language": "en" })).unwrap();
    assert_eq!(read.language, Some(crate::Language::En));
    assert_eq!(serde_json::to_value(read).unwrap()["language"], "en");
}

/// Egne farger godtas likt overalt, og lagres på formen fargevelgeren forstår.
#[test]
fn short_colours_are_accepted_and_stored_long() {
    let mut s = session();
    let a = ok(&mut s, "A = (1, 1)").id;
    let patch: ObjectPatch = serde_json::from_value(json!({ "color": "#a1c" })).unwrap();
    assert!(matches!(s.update_objects(&[a], &patch), InputResult::Ok { .. }));
    assert_eq!(s.object_props(&[a])[0].color, "#aa11cc");
    change(&mut s, |c| c.graphics.background = "#123".into());
    assert_eq!(s.settings().graphics.background, "#112233");
    change(&mut s, |c| c.graphics.background = "rød".into());
    assert_eq!(s.settings().graphics.background, "");
}
