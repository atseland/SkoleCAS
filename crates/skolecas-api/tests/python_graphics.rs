//! «Send til grafikk» fra Python: `python_to_graphics`.

use serde_json::{Value, json};
use skolecas_api::rpc::call;
use skolecas_api::{Host, InputResult, PythonSeries, PythonSeriesDto, SeriesKind};
use skolecas_geo::{GeoValue, ObjectKind};

fn send(host: &mut Host, series: Value) -> Result<Value, String> {
    call(host, "python_to_graphics", series).map_err(|e| e.code)
}

fn plot(name: &str, points: Value) -> Value {
    json!({ "name": name, "kind": "line", "points": points })
}

fn scatter(name: &str, points: Value) -> Value {
    json!({ "name": name, "kind": "points", "points": points })
}

fn names(value: &Value) -> Vec<&str> {
    value.as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect()
}

fn kind(host: &Host, name: &str) -> Option<ObjectKind> {
    let c = host.session.construction();
    c.find(name).and_then(|id| c.get(id)).map(|o| o.kind)
}

/// Antall elementer i en liste, eller i en polylinjes sted.
fn list_len(host: &Host, name: &str) -> usize {
    let c = host.session.construction();
    match &c.get(c.find(name).unwrap()).unwrap().value {
        GeoValue::List(items) => items.len(),
        other => panic!("{name} er ikke en liste: {other:?}"),
    }
}

fn object_count(host: &Host) -> usize {
    host.session.construction().objects().count()
}

fn series(items: &[(&str, &[[f64; 2]])]) -> PythonSeries {
    let series = items
        .iter()
        .map(|(name, points)| PythonSeriesDto {
            name: (*name).to_owned(),
            kind: SeriesKind::Points,
            points: points.iter().copied().map(Some).collect(),
        })
        .collect();
    PythonSeries { series, view: None }
}

fn ok(host: &mut Host, text: &str) {
    let r = host.session.eval_input(text);
    assert!(matches!(r, InputResult::Ok { .. }), "{text}: {r:?}");
}

#[test]
fn plot_and_scatter_in_one_send_is_one_undo_step() {
    let mut host = Host::new(None);
    let sent = send(
        &mut host,
        json!({ "series": [
            plot("", json!([[0, 0], [1, 1], [2, 4]])),
            scatter("", json!([[0.5, 0.25], [-1.5, 2.25]])),
        ]}),
    )
    .unwrap();
    assert_eq!(names(&sent["created"]), ["data1", "data1Linje", "data2"]);
    assert_eq!(names(&sent["updated"]), Vec::<&str>::new());
    assert_eq!(sent["thinned"], json!([]));
    assert_eq!(sent["ids"].as_array().unwrap().len(), 3);
    assert_eq!(sent["view"], Value::Null);
    assert_eq!(kind(&host, "data1"), Some(ObjectKind::List));
    assert_eq!(kind(&host, "data2"), Some(ObjectKind::List));
    assert_eq!(list_len(&host, "data2"), 2);
    assert!(kind(&host, "data1Linje").is_some());
    assert!(kind(&host, "data2Linje").is_none(), "scatter får ingen polylinje");
    let visible = |name: &str| {
        let c = host.session.construction();
        c.get(c.find(name).unwrap()).unwrap().style.visible
    };
    assert!(!visible("data1"), "punktene under en linje skjules");
    assert!(visible("data1Linje") && visible("data2"));

    assert!(host.session.undo());
    assert_eq!(object_count(&host), 0, "ett angresteg fjerner alt");
}

#[test]
fn names_come_from_labels_with_a_fallback() {
    let mut host = Host::new(None);
    let sent = send(
        &mut host,
        json!({ "series": [
            scatter("Måling 1", json!([[0, 1]])),
            scatter("$y = x^2$", json!([[0, 1]])),
            scatter("sin", json!([[0, 1]])),
            scatter("1. forsøk", json!([[0, 1]])),
            scatter("Måling 1", json!([[5, 5]])),
        ]}),
    )
    .unwrap();
    assert_eq!(names(&sent["created"]), ["Måling1", "data1", "data2", "data3", "Måling12"]);
    // Det skrevne navnet er selve navnet, ikke et produkt av bokstaver.
    ok(&mut host, "Måling1Linje = Polylinje(Måling1)");
}

#[test]
fn a_defined_name_reads_as_one_symbol_inside_polyline() {
    // `data1` er definert, og `Polylinje(data1)` tolkes som navnet, ikke d·a·t·a1.
    let mut host = Host::new(None);
    send(&mut host, json!({ "series": [plot("", json!([[0, 0], [1, 2], [2, 1]]))] })).unwrap();
    ok(&mut host, "s = Polylinje(data1)");
    ok(&mut host, "P = PunktPå(s, 0.5)");
    ok(&mut host, "v = Verdi(s, 1)");
}

#[test]
fn sending_the_same_label_again_updates_what_builds_on_it() {
    let mut host = Host::new(None);
    send(&mut host, json!({ "series": [scatter("mål", json!([[0, 0], [1, 1], [2, 2]]))] }))
        .unwrap();
    ok(&mut host, "R = RegLin(mål)");
    send(&mut host, json!({ "series": [scatter("mål", json!([[0, 0], [1, 2], [2, 4], [3, 6]]))] }))
        .map(|sent| {
            assert_eq!(names(&sent["updated"]), ["mål"]);
            assert_eq!(names(&sent["created"]), Vec::<&str>::new());
        })
        .unwrap();
    assert_eq!(list_len(&host, "mål"), 4);
    assert!(kind(&host, "R").is_some(), "regresjonen følger med");
    assert!(kind(&host, "mål2").is_none());

    // En `line` med samme navn får polylinjen den manglet; en ny sending lager ingen til.
    let sent =
        send(&mut host, json!({ "series": [plot("mål", json!([[0, 0], [1, 1]]))] })).unwrap();
    assert_eq!(names(&sent["updated"]), ["mål"]);
    assert_eq!(names(&sent["created"]), ["målLinje"]);
    ok(&mut host, "Q = PunktPå(målLinje, 0.5)");
    let again =
        send(&mut host, json!({ "series": [plot("mål", json!([[0, 0], [1, 3]]))] })).unwrap();
    assert_eq!(names(&again["created"]), Vec::<&str>::new());
    assert_eq!(list_len(&host, "mål"), 2);
    assert!(kind(&host, "Q").is_some(), "PunktPå følger med");

    // Alt i en sending er ett steg, også oppdateringen.
    let before = object_count(&host);
    send(&mut host, json!({ "series": [plot("mål", json!([[0, 5], [1, 6], [2, 7]]))] })).unwrap();
    assert!(host.session.undo());
    assert_eq!(object_count(&host), before);
    assert_eq!(list_len(&host, "mål"), 2, "angre gjenoppretter de forrige punktene");
}

#[test]
fn a_name_taken_by_something_else_gets_the_next_variant() {
    let mut host = Host::new(None);
    ok(&mut host, "q = 3");
    ok(&mut host, "r = {1, 2, 3}");
    let sent = send(
        &mut host,
        json!({ "series": [
            scatter("q", json!([[0, 0]])),
            scatter("r", json!([[0, 0]])),
            scatter("q", json!([[1, 1]])),
        ]}),
    )
    .unwrap();
    // `r` er en liste, men ikke av punkter: ikke noe å oppdatere.
    assert_eq!(names(&sent["created"]), ["q2", "r2", "q3"]);
    assert_eq!(kind(&host, "q"), Some(ObjectKind::Number));
    assert_eq!(list_len(&host, "r"), 3);
}

#[test]
fn long_series_are_thinned_with_a_message() {
    let mut host = Host::new(None);
    let wave: Vec<Value> = (0..12_000).map(|i| json!([i, (i as f64 * 0.01).sin()])).collect();
    let sent = send(
        &mut host,
        json!({ "series": [plot("lang", json!(wave)), scatter("kort", json!([[0, 0], [1, 1]]))] }),
    )
    .unwrap();
    assert_eq!(sent["thinned"], json!([{ "name": "lang", "from": 12000, "to": 5000 }]));
    assert_eq!(list_len(&host, "lang"), 5_000);
    assert_eq!(list_len(&host, "kort"), 2);
    ok(&mut host, "Q = PunktPå(langLinje, 0.25)");
    // Nøyaktig på taket tynnes ikke.
    let exact: Vec<Value> = (0..5_000).map(|i| json!([i, i])).collect();
    let sent = send(&mut host, json!({ "series": [scatter("eksakt", json!(exact))] })).unwrap();
    assert_eq!(sent["thinned"], json!([]));
}

#[test]
fn non_finite_points_are_skipped_and_empty_series_refused() {
    let mut host = Host::new(None);
    // JSON har ikke NaN; direkte fra Rust brukes ekte NaN og ∞.
    let request = series(&[(
        "xs",
        &[[0.0, 0.0], [f64::NAN, 1.0], [1.0, f64::INFINITY], [2.0, 2.0], [f64::NEG_INFINITY, 0.0]],
    )]);
    let sent = host.session.python_to_graphics(request).unwrap();
    assert_eq!(sent.created, ["xs"]);
    assert_eq!(list_len(&host, "xs"), 2);

    let before = object_count(&host);
    let all_bad = series(&[("ok", &[[0.0, 0.0]]), ("y", &[[f64::NAN, 1.0]])]);
    let error = host.session.python_to_graphics(all_bad).unwrap_err();
    assert_eq!(error.code, "python.emptySeries");
    assert_eq!(object_count(&host), before, "ingenting sendes når en serie er tom");
    assert_eq!(
        send(&mut host, json!({ "series": [scatter("z", json!([]))] })),
        Err("python.emptySeries".into())
    );
    assert_eq!(send(&mut host, json!({ "series": [] })), Err("python.noSeries".into()));
}

#[test]
fn the_view_is_set_without_an_undo_step() {
    let mut host = Host::new(None);
    let view = json!({ "xmin": 0.0, "xmax": 100.0, "ymin": -2.0, "ymax": 5.0 });
    let sent = send(&mut host, json!({ "series": [scatter("p", json!([[1, 1]]))], "view": view }))
        .unwrap();
    assert_eq!(sent["view"], view);
    let state = call(&mut host, "view_state", json!({})).unwrap();
    assert_eq!(state["graphics"], view);
    // Å angre fjerner objektene, men utsnittet blir stående.
    assert!(host.session.undo());
    let state = call(&mut host, "view_state", json!({})).unwrap();
    assert_eq!(state["graphics"], view);

    // Ugyldig utsnitt (min over maks) settes ikke, og svaret sier det.
    let bad = json!({ "xmin": 5.0, "xmax": 1.0, "ymin": 0.0, "ymax": 1.0 });
    let sent =
        send(&mut host, json!({ "series": [scatter("q", json!([[1, 1]]))], "view": bad })).unwrap();
    assert_eq!(sent["view"], Value::Null);
    let state = call(&mut host, "view_state", json!({})).unwrap();
    assert_eq!(state["graphics"], view);
}

#[test]
fn saved_and_reopened_keeps_lists_polylines_and_view() {
    let dir = std::env::temp_dir().join(format!("skolecas-pygraphics-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("graf.skcas");
    let mut host = Host::new(None);
    let view = json!({ "xmin": -1.0, "xmax": 9.0, "ymin": -1.0, "ymax": 9.0 });
    send(
        &mut host,
        json!({ "series": [plot("kurve", json!([[0, 0], [1, 1], [4, 2]]))], "view": view }),
    )
    .unwrap();
    host.session.save_to(path.clone()).unwrap();

    let mut other = Host::new(None);
    other.session.open(path).unwrap();
    assert_eq!(list_len(&other, "kurve"), 3);
    assert!(kind(&other, "kurveLinje").is_some());
    let state = call(&mut other, "view_state", json!({})).unwrap();
    assert_eq!(state["graphics"], view);
    // Sendes samme navn på nytt i den åpnede filen, oppdateres listen og polylinjen følger.
    let sent =
        send(&mut other, json!({ "series": [plot("kurve", json!([[0, 0], [2, 2]]))] })).unwrap();
    assert_eq!(names(&sent["updated"]), ["kurve"]);
    assert_eq!(names(&sent["created"]), Vec::<&str>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_line_with_one_point_still_sends() {
    let mut host = Host::new(None);
    let sent = send(&mut host, json!({ "series": [plot("en", json!([[1, 2]]))] })).unwrap();
    assert_eq!(names(&sent["created"]), ["en", "enLinje"]);
}

/// Antall deler i stedet til en polylinje.
fn parts(host: &Host, name: &str) -> Vec<usize> {
    let c = host.session.construction();
    match &c.get(c.find(name).unwrap()).unwrap().value {
        GeoValue::Locus(lines) => lines.iter().map(Vec::len).collect(),
        other => panic!("{name} er ikke et sted: {other:?}"),
    }
}

#[test]
fn breaks_in_a_line_split_the_polyline() {
    let mut host = Host::new(None);
    // Brudd først, midt i, flere på rad og sist: ingen tomme deler.
    let sent = send(
        &mut host,
        json!({ "series": [plot("br", json!([
            null, [0, 0], [1, 1], null, null, [2, 2], [3, 3], [4, 4], null, [5, 5], null
        ]))] }),
    )
    .unwrap();
    assert_eq!(names(&sent["created"]), ["br", "brLinje"]);
    assert_eq!(sent["thinned"], json!([]));
    assert_eq!(parts(&host, "brLinje"), [2, 3, 1]);
    // Verdi og skjæring fungerer med flere deler.
    ok(&mut host, "Q = PunktPå(brLinje, 0.5)");
    ok(&mut host, "f(x) = x");
    ok(&mut host, "S = Skjæring(brLinje, f)");
    // Scatter hopper over bruddene.
    send(&mut host, json!({ "series": [scatter("sp", json!([[0, 0], null, [1, 1]]))] })).unwrap();
    assert_eq!(list_len(&host, "sp"), 2);
    assert!(kind(&host, "spLinje").is_none());
}

#[test]
fn nan_in_a_line_is_a_break_and_a_resend_keeps_the_list() {
    let mut host = Host::new(None);
    let nan = f64::NAN;
    let request = |pts: &[[f64; 2]]| PythonSeries {
        series: vec![PythonSeriesDto {
            name: "t".into(),
            kind: SeriesKind::Line,
            points: pts.iter().copied().map(Some).collect(),
        }],
        view: None,
    };
    host.session
        .python_to_graphics(request(&[[0.0, 0.0], [1.0, nan], [2.0, 2.0], [3.0, 3.0]]))
        .unwrap();
    assert_eq!(parts(&host, "tLinje"), [1, 2]);
    let sent = host.session.python_to_graphics(request(&[[0.0, 0.0], [1.0, 1.0]])).unwrap();
    assert_eq!(sent.updated, ["t"], "listen med brudd gjenkjennes som punktliste");
    assert_eq!(parts(&host, "tLinje"), [2]);
}

#[test]
fn thinning_with_breaks_keeps_every_part_and_the_cap() {
    let mut host = Host::new(None);
    // 4 deler à 3000 punkter, med 3 brudd: 12000 punkter over taket.
    let mut points: Vec<Value> = Vec::new();
    for part in 0..4 {
        if part > 0 {
            points.push(Value::Null);
        }
        points.extend((0..3_000).map(|i| json!([part * 10_000 + i, (i as f64 * 0.01).sin()])));
    }
    let sent = send(&mut host, json!({ "series": [plot("lang", json!(points))] })).unwrap();
    let lens = parts(&host, "langLinje");
    assert_eq!(lens.len(), 4, "alle bruddene bevares");
    assert!(lens.iter().all(|&n| n >= 2));
    assert_eq!(lens.iter().sum::<usize>() + 3, list_len(&host, "lang"));
    assert!(list_len(&host, "lang") <= 5_000);
    assert_eq!(sent["thinned"][0]["from"], 12_000);
    assert_eq!(sent["thinned"][0]["to"], lens.iter().sum::<usize>());
}

#[test]
fn many_tiny_parts_still_hold_the_cap() {
    let mut host = Host::new(None);
    let mut points: Vec<Value> = Vec::new();
    for i in 0..4_000 {
        if i > 0 {
            points.push(Value::Null);
        }
        points.extend([json!([i, 0]), json!([i, 1]), json!([i, 2])]);
    }
    send(&mut host, json!({ "series": [plot("sm", json!(points))] })).unwrap();
    assert!(list_len(&host, "sm") <= 5_000);
    assert!(parts(&host, "smLinje").len() > 500);
}
