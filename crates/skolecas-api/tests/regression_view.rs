//! Regresjonsvisningen i CAS-panelet (docs/regresjon.md): tabellen skriver raden `data := {…}`,
//! modellene regnes ut med forklaringsgrad, forhåndsvisningen lager ingen objekter, og «Bruk
//! modellen» skriver en rad som følger dataene.

use skolecas_api::{
    CasMode, CasResult, CasRowDto, DrawItem, Language, ModelKind, ModelOptions, Session, Viewport,
};

fn rows(points: &[(&str, &str)]) -> Vec<[String; 2]> {
    points.iter().map(|(x, y)| [x.to_string(), y.to_string()]).collect()
}

fn ok(result: CasResult) -> CasRowDto {
    match result {
        CasResult::Ok { row } => *row,
        CasResult::Error { error, .. } => panic!("{error:?}"),
    }
}

fn options() -> ModelOptions {
    ModelOptions { degree: 2, natural: false, custom: String::new() }
}

const VP: Viewport =
    Viewport { xmin: -1.0, xmax: 6.0, ymin: -1.0, ymax: 12.0, width_px: 700.0, height_px: 650.0 };

#[test]
fn the_table_writes_one_data_row() {
    let mut s = Session::new();
    // En tom tabell lager ingen rad.
    assert_eq!(s.regression_data_set(None, &rows(&[("", "")])).unwrap(), None);
    assert!(s.cas_rows().is_empty());

    // Desimaltegnet er punktum: `2,5` gir forklaringen, ingen rad.
    let comma = s.regression_data_set(None, &rows(&[("1", "2,5")])).unwrap_err();
    assert_eq!(comma.code, "decimalComma");
    assert!(s.cas_rows().is_empty());

    let id = s.regression_data_set(None, &rows(&[("1", "2.5")])).unwrap().unwrap();
    let all = s.cas_rows();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].input, "data := {(1, 2.5)}");
    assert_eq!(all[0].object, Some(id));

    // Nye og rettede verdier går i samme rad; halvtomme rader blir en feil, ikke en rad.
    let same = s.regression_data_set(Some(id), &rows(&[("1", "2"), ("2", "4"), ("", "")]));
    assert_eq!(same.unwrap(), Some(id));
    assert_eq!(s.cas_rows()[0].input, "data := {(1, 2), (2, 4)}");
    assert!(s.regression_data_set(Some(id), &rows(&[("1", "2"), ("2", "")])).is_err());
    assert_eq!(s.cas_rows().len(), 1);

    // «+ Nytt»: et nytt datasett får neste navn.
    let second = s.regression_data_set(None, &rows(&[("0", "1")])).unwrap().unwrap();
    assert_ne!(second, id);
    assert_eq!(s.cas_rows()[1].input, "data_2 := {(0, 1)}");
    let sets: Vec<_> = s.regression_datasets().into_iter().map(|d| d.name).collect();
    assert_eq!(sets, ["data", "data_2"]);
    // Med egen farge.
    let color =
        |id: u64| s.construction().objects().find(|o| o.id.0 == id).unwrap().style.color.clone();
    assert_ne!(color(id), color(second));

    // Et tømt datasett er fortsatt et datasett, så tabellen holder på det.
    s.regression_data_set(Some(id), &rows(&[("", "")])).unwrap();
    let emptied = s.regression_datasets().into_iter().find(|d| d.id == id).expect("tømt datasett");
    assert!(emptied.rows.is_empty());
    assert_eq!(s.regression_data_set(Some(id), &rows(&[("3", "4")])).unwrap(), Some(id));
    assert_eq!(s.cas_rows()[0].input, "data := {(3, 4)}");
}

#[test]
fn models_are_listed_with_r_squared_or_a_reason() {
    let mut s = Session::new();
    let points = rows(&[("1", "2"), ("2", "4.1"), ("3", "5.9"), ("4", "8.2")]);
    let id = s.regression_data_set(None, &points).unwrap().unwrap();
    let models = s.regression_models(id, &options()).unwrap();
    let kinds: Vec<_> = models.iter().map(|m| m.kind).collect();
    assert_eq!(kinds, skolecas_api::MODEL_KINDS);
    let get = |kind| models.iter().find(|m| m.kind == kind).unwrap();
    assert_eq!(get(ModelKind::Linear).command, "RegLin(data)");
    assert_eq!(get(ModelKind::Polynomial).command, "RegPoly(data; 2)");
    assert!(get(ModelKind::Proportional).r_squared.unwrap() > 0.99);
    // Harmonisk trenger variasjon som passer en sinus; uten den står grunnen.
    let sine = get(ModelKind::Sine);
    assert!(sine.r_squared.is_some() || sine.error.is_some());
    // Den egne modellen er ikke skrevet ennå.
    let custom = get(ModelKind::Custom);
    assert_eq!((custom.r_squared, &custom.error), (None, &None));

    // Ingen av forsøkene blir objekter eller rader.
    let before = s.construction().objects().count();
    let custom = ModelOptions { custom: "a x + b".into(), natural: true, degree: 9 };
    let models = s.regression_models(id, &custom).unwrap();
    let get = |kind| models.iter().find(|m| m.kind == kind).unwrap();
    assert!(get(ModelKind::Custom).r_squared.unwrap() > 0.99);
    assert_eq!(get(ModelKind::Exponential).command, "RegEkspE(data)");
    // Graden holdes innenfor 2–7.
    assert_eq!(get(ModelKind::Polynomial).command, "RegPoly(data; 7)");
    assert_eq!(s.construction().objects().count(), before);
    assert_eq!(s.cas_rows().len(), 1);

    // Data som ikke passer en modell: grunnen står ved modellen.
    let zero = s.regression_data_set(None, &rows(&[("0", "1"), ("1", "2")])).unwrap().unwrap();
    let models = s.regression_models(zero, &options()).unwrap();
    let inverse = models.iter().find(|m| m.kind == ModelKind::InverseProportional).unwrap();
    assert_eq!(inverse.r_squared, None);
    assert!(inverse.error.as_ref().is_some_and(|e| e.code.contains("zeroX")), "{inverse:?}");
}

#[test]
fn english_command_names() {
    let mut s = Session::new();
    s.set_language(Language::En);
    let id = s.regression_data_set(None, &rows(&[("1", "2"), ("2", "4")])).unwrap().unwrap();
    let models = s.regression_models(id, &options()).unwrap();
    assert_eq!(models[1].command, "FitLine(data)");
}

#[test]
fn the_overlay_is_dashed_and_creates_nothing() {
    let mut s = Session::new();
    let points = rows(&[("1", "2"), ("2", "4"), ("3", "6.5"), ("4", "8")]);
    let id = s.regression_data_set(None, &points).unwrap().unwrap();
    let before = s.construction().objects().count();
    let list = s.regression_overlay(id, Some((ModelKind::Linear, &options())), Some(1), &VP);
    assert_eq!(s.construction().objects().count(), before);
    let lines: Vec<_> = list
        .items
        .iter()
        .filter_map(|i| match i {
            DrawItem::Polyline { style, object, .. } => Some((style.dash.is_some(), *object)),
            _ => None,
        })
        .collect();
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|&(dashed, object)| dashed && object.is_none()));
    // Raden som er valgt i tabellen, ringes inn i grafikken.
    let ring = list.items.iter().find_map(|i| match i {
        DrawItem::Marker { pos, object: None, .. } => Some(*pos),
        _ => None,
    });
    assert_eq!(ring, Some([2.0, 4.0]));
}

#[test]
fn measured_points_cannot_be_dragged() {
    let mut s = Session::new();
    let id = s.regression_data_set(None, &rows(&[("1", "2"), ("2", "4")])).unwrap().unwrap();
    // Å dra listen flytter ingenting (Q7).
    assert!(!s.drag_object(id, 1.0, 1.0, 1));
    assert_eq!(s.cas_rows()[0].input, "data := {(1, 2), (2, 4)}");
    let list = s.draw_list("graphics", &VP);
    let draggable = list.items.iter().any(|i| {
        matches!(
            i,
            DrawItem::Point { draggable: true, .. } | DrawItem::Marker { draggable: true, .. }
        )
    });
    assert!(!draggable);
}

#[test]
fn apply_writes_a_function_row_that_follows_the_data() {
    let mut s = Session::new();
    let id = s.regression_data_set(None, &rows(&[("1", "2"), ("2", "4")])).unwrap().unwrap();
    let row = ok(s.regression_apply(id, ModelKind::Linear, &options()));
    assert_eq!(row.input, "f(x) := RegLin(data)");
    let again = ok(s.regression_apply(id, ModelKind::Proportional, &options()));
    assert_eq!(again.input, "g(x) := RegProp(data)");
    let check = |s: &mut Session| {
        let n = s.cas_rows().len() + 1;
        ok(s.cas_eval(n, "f(10)", CasMode::Exact)).result[0].value.text.clone()
    };
    assert_eq!(check(&mut s), "20");
    s.regression_data_set(Some(id), &rows(&[("1", "2"), ("2", "5")])).unwrap();
    assert_eq!(s.cas_rows()[0].input, "data := {(1, 2), (2, 5)}");
    assert_eq!(check(&mut s), "29");
    // Tømmes tabellen, blir dataraden og modellene stående.
    s.regression_data_set(Some(id), &rows(&[("", "")])).unwrap();
    assert_eq!(s.cas_rows()[0].input, "data := {}");
    assert!(s.cas_rows().iter().any(|r| r.input == "f(x) := RegLin(data)"));
}

#[test]
fn constant_values_fit_with_undefined_r_squared() {
    let mut s = Session::new();
    let points = rows(&[("1", "5"), ("2", "5"), ("3", "5")]);
    let id = s.regression_data_set(None, &points).unwrap().unwrap();
    let models = s.regression_models(id, &options()).unwrap();
    let get = |kind| models.iter().find(|m| m.kind == kind).unwrap();
    // y = kx treffer ikke de like verdiene: R² er ikke definert, men modellen kan brukes.
    let proportional = get(ModelKind::Proportional);
    assert!(proportional.fitted && proportional.error.is_none(), "{proportional:?}");
    assert_eq!(proportional.r_squared, None);
    // En vannrett linje treffer dem.
    assert_eq!(get(ModelKind::Linear).r_squared, Some(1.0));
    let overlay = s.regression_overlay(id, Some((ModelKind::Proportional, &options())), None, &VP);
    assert!(overlay.items.iter().any(|i| matches!(i, DrawItem::Polyline { .. })));
    let row = ok(s.regression_apply(id, ModelKind::Proportional, &options()));
    assert_eq!(row.input, "f(x) := RegProp(data)");
    assert_eq!(value_at(&mut s, "f", "7"), "15");
}

#[test]
fn a_list_with_exact_values_can_be_opened_and_stays_exact() {
    let mut s = Session::new();
    let row = ok(s.cas_eval(1, "data := {(1/2, 2), (1, 4), (3/2, log(2, 64))}", CasMode::Exact));
    let id = row.object.unwrap();
    let set = s.regression_datasets().into_iter().find(|d| d.id == id).expect("datasettet");
    assert_eq!(set.rows[0], ["1/2".to_owned(), "2".to_owned()]);
    // Åpning endrer ingenting; en retting beholder uttrykkene.
    assert_eq!(s.cas_rows()[0].input, "data := {(1/2, 2), (1, 4), (3/2, log(2, 64))}");
    let mut edited = set.rows.clone();
    edited[1][1] = "4.5".into();
    s.regression_data_set(Some(id), &edited).unwrap();
    assert_eq!(s.cas_rows()[0].input, "data := {(1/2, 2), (1, 4.5), (3/2, log(2, 64))}");
    let models = s.regression_models(id, &options()).unwrap();
    assert!(models.iter().find(|m| m.kind == ModelKind::Linear).unwrap().fitted);
}

#[test]
fn too_many_points_are_refused_whole() {
    let mut s = Session::new();
    let id = s.regression_data_set(None, &rows(&[("1", "2")])).unwrap().unwrap();
    let many: Vec<[String; 2]> = (0..1001).map(|i| [i.to_string(), "1".to_owned()]).collect();
    let error = s.regression_data_set(Some(id), &many).unwrap_err();
    assert!(error.code.contains("tooManyPoints"), "{error:?}");
    assert_eq!(s.cas_rows()[0].input, "data := {(1, 2)}");
    // Akkurat grensen går.
    assert!(s.regression_data_set(Some(id), &many[..1000]).is_ok());
}

#[test]
fn a_subtask_marker_holding_the_data_is_not_overwritten() {
    let mut s = Session::new();
    let id = s.regression_data_set(None, &rows(&[("1", "2"), ("2", "4")])).unwrap().unwrap();
    ok(s.regression_apply(id, ModelKind::Linear, &options()));
    // Dataraden skrives om til et deloppgavemerke; det holder listen skjult for modellen.
    ok(s.cas_eval(1, "b)", CasMode::Exact));
    assert!(s.construction().get(skolecas_geo::ObjectId(id)).is_some(), "listen holdes skjult");
    assert!(s.regression_datasets().iter().all(|d| d.id != id));
    assert!(s.regression_data_set(Some(id), &rows(&[("1", "3")])).is_err());
    assert_eq!(s.cas_rows()[0].input, "b)");
}

/// Funksjonsverdien `name(x)` regnet i en ny CAS-rad.
fn value_at(s: &mut Session, name: &str, x: &str) -> String {
    let n = s.cas_rows().len() + 1;
    ok(s.cas_eval(n, &format!("{name}({x})"), CasMode::Exact)).result[0].value.text.clone()
}

#[test]
fn a_custom_model_keeps_its_constants_when_applied() {
    // En tidligere rad `a := 100` settes ikke inn for konstanten `a` i modellen.
    let mut s = Session::new();
    ok(s.cas_eval(1, "a := 100", CasMode::Exact));
    let points = rows(&[("0", "1"), ("1", "3"), ("2", "5"), ("3", "7")]);
    let id = s.regression_data_set(None, &points).unwrap().unwrap();
    let custom = ModelOptions { custom: "a x + b".into(), ..options() };
    let models = s.regression_models(id, &custom).unwrap();
    let preview = models.iter().find(|m| m.kind == ModelKind::Custom).unwrap();
    assert!((preview.r_squared.unwrap() - 1.0).abs() < 1e-9, "{preview:?}");
    let row = ok(s.regression_apply(id, ModelKind::Custom, &custom));
    let f = row.object.expect("funksjonen");
    let applied = s.construction().regression_r_squared(skolecas_geo::ObjectId(f));
    assert!((applied.unwrap() - 1.0).abs() < 1e-9, "{applied:?}");
    let name = row.input[..1].to_owned();
    assert_eq!(value_at(&mut s, &name, "10"), "21");
}
