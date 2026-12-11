//! Differensiallikninger, matriser i algebrafeltet og vekstformler, gjennom [`Session`].

use skolecas_api::{
    CasMode, CasResult, DrawItem, InputResult, ObjectDto, ObjectKind, Session, Viewport,
};

fn session() -> Session {
    Session::new()
}

#[track_caller]
fn input(s: &mut Session, text: &str) -> ObjectDto {
    // Parametrene i formlene blir glidere.
    match s.eval_input_with(text, skolecas_geo::Sliders::Create) {
        InputResult::Ok { object } => {
            assert!(object.error.is_none(), "{text}: {:?}", object.error);
            *object
        }
        other => panic!("{text}: {other:?}"),
    }
}

fn object(s: &Session, name: &str) -> ObjectDto {
    s.objects().into_iter().find(|o| o.name.as_deref() == Some(name)).expect(name)
}

fn exact(o: &ObjectDto) -> String {
    o.exact_value.as_ref().map_or_else(String::new, |v| v.text.clone())
}

fn decimal(o: &ObjectDto) -> String {
    o.decimal_value.as_ref().map_or_else(String::new, |v| v.text.clone())
}

#[track_caller]
fn cas(s: &mut Session, row: usize, text: &str) -> String {
    match s.cas_eval(row, text, CasMode::Exact) {
        CasResult::Ok { row } => {
            assert!(row.error.is_none(), "{text}: {:?}", row.error);
            row.output.map_or_else(String::new, |o| o.text)
        }
        other => panic!("{text}: {other:?}"),
    }
}

/// Lagre, last inn i en ny økt og sammenlign objektene.
fn reloaded(s: &Session) -> Session {
    let document = s.to_document().expect("lagres");
    let mut loaded = session();
    loaded.load_document(&document).expect("lastes");
    let shown = |s: &Session| -> Vec<(Option<String>, ObjectKind, String, String)> {
        s.objects().iter().map(|o| (o.name.clone(), o.kind, o.text.clone(), exact(o))).collect()
    };
    assert_eq!(shown(&loaded), shown(s));
    loaded
}

#[test]
fn a_solution_with_initial_values_is_a_graph_that_follows_sliders() {
    let mut s = session();
    let f = input(&mut s, "LøsODE(y' = k y, y(0) = 3)");
    assert_eq!(f.kind, ObjectKind::Function);
    assert_eq!(exact(&f), "3*e^x");
    let k = object(&s, "k");
    assert!(s.set_slider(k.id, 2.0, None));
    assert_eq!(exact(&object(&s, "f")), "3*e^(2*x)");
    input(&mut s, "A = (1, f(1))");
    assert!(decimal(&object(&s, "A")).starts_with("(1, 22.1"), "{}", decimal(&object(&s, "A")));
    input(&mut s, "g(x) = LøsODE(y'' + y = 0, y(0) = 0, y'(0) = 1)");
    assert_eq!(exact(&object(&s, "g")), "sin(x)");
    let general = input(&mut s, "LøsODE(y' = y^2)");
    assert_eq!(general.kind, ObjectKind::List);
    assert_eq!(exact(&general), "y = -1/(C_1 + x) ∨ y = 0");
    input(&mut s, "h(t) = LøsODE(dN/dt = 0.5 N, N(0) = 4)");
    assert_eq!(exact(&object(&s, "h")), "4*e^(t/2)");
    reloaded(&s);
}

#[test]
fn cas_rows_solve_differential_equations() {
    let mut s = session();
    assert_eq!(cas(&mut s, 1, "LøsODE(y' = 2y, y(0) = 3)"), "y = 3*e^(2*x)");
    assert_eq!(cas(&mut s, 2, "r := 1/5"), "r = 1/5");
    assert_eq!(
        cas(&mut s, 3, "SolveODE(y' = r y (1 - y/100), y(0) = 10)"),
        "y = 100/(9*e^(-x/5) + 1)"
    );
    assert_eq!(cas(&mut s, 4, "LøsODE(dy/dx = x/y, y(0) = 2)"), "y = sqrt(x^2 + 4)");
    reloaded(&s);
}

#[test]
fn matrices_are_objects() {
    let mut s = session();
    let a = input(&mut s, "A = [[1, 2], [3, 4]]");
    assert_eq!(a.kind, ObjectKind::Matrix);
    assert!(a.latex.contains("bmatrix"), "{}", a.latex);
    assert_eq!(decimal(&input(&mut s, "d = Determinant(A)")), "-2");
    let inverse = input(&mut s, "B = A^(-1)");
    assert_eq!(inverse.kind, ObjectKind::Matrix);
    assert_eq!(decimal(&inverse), "[[-2, 1], [1.5, -0.5]]");
    assert!(inverse.exact_value.as_ref().is_some_and(|v| v.latex.contains("bmatrix")));
    assert_eq!(decimal(&input(&mut s, "C = A*B")), "[[1, 0], [0, 1]]");
    // En kommando med matrisesvar uten navngitt matrise har også desimaltall.
    assert_eq!(decimal(&input(&mut s, "Invers([[1, 2], [3, 4]])")), "[[-2, 1], [1.5, -0.5]]");
    input(&mut s, "M = [[t, 0], [0, 2]]");
    assert_eq!(decimal(&input(&mut s, "e1 = Determinant(M)")), "2");
    let t = object(&s, "t");
    assert!(s.set_slider(t.id, 3.0, None));
    assert_eq!(decimal(&object(&s, "e1")), "6");
    assert_eq!(cas(&mut s, 1, "Determinant(A)"), "-2");
    assert_eq!(cas(&mut s, 2, "A^2"), "[[7, 10], [15, 22]]");
    for bad in ["A + 1", "f(x) = x*A", "Invers([[1, 2], [2, 4]])"] {
        assert!(matches!(s.eval_input(bad), InputResult::Error { .. }), "{bad}");
    }
    let said = s.a11y_describe(&[object(&s, "A").id], skolecas_api::Language::Nb);
    assert!(said[0].starts_with("Matrisen A: matrise med 2 rader"), "{said:?}");
    reloaded(&s);
}

#[test]
fn matrices_and_curves_work_with_texts_protocol_and_colours() {
    let mut s = session();
    input(&mut s, "A = [[1, 2], [3, 4]]");
    input(&mut s, "B = A^(-1)");
    input(&mut s, "T = Tekst(\"Inversen er %B\", (0, 0))");
    let shown = s.draw_list("graphics", &view()).items.into_iter().any(|i| {
        matches!(i, DrawItem::TextBox { ref text, .. } if text == "Inversen er [[-2, 1], [1.5, -0.5]]")
    });
    assert!(shown, "{:?}", s.draw_list("graphics", &view()).items);
    input(&mut s, "F = Retningsfelt(y' = x - y)");
    input(&mut s, "p = NLøsODE(y' = x - y; 0, 1, 3)");
    input(&mut s, "Farge(p, \"rød\")");
    let steps = s.protocol().steps;
    let value = steps.iter().find(|p| p.name == "B").and_then(|p| p.value.clone());
    assert!(value.is_some_and(|v| v.value.latex.contains("bmatrix")));
    assert_eq!(object(&s, "p").color, "#d62828");
    reloaded(&s);
}

#[test]
fn numbered_names_before_a_bracket_are_products() {
    let mut s = session();
    let k = input(&mut s, "K = K0 (1 + r/100)^n");
    assert_eq!(k.text, "K = K0*(1 + r/100)^n");
    assert_eq!(object(&s, "K0").kind, ObjectKind::Number);
    // En definert funksjon med tall i navnet kalles fortsatt.
    input(&mut s, "f1(x) = x^2");
    assert_eq!(decimal(&input(&mut s, "b = f1(3)")), "9");
    reloaded(&s);
}

#[test]
fn degree_signs_follow_through_defined_functions() {
    let mut s = session();
    let mut settings = serde_json::to_value(s.settings()).unwrap();
    settings["angleUnit"] = "degrees".into();
    s.set_settings(serde_json::from_value(settings).unwrap());
    input(&mut s, "f(x) = sin(x) - 0.5");
    assert_eq!(exact(&input(&mut s, "Løs(f(x) = 0, 0 <= x <= 360; x)")), "x = 30° ∨ x = 150°");
    assert_eq!(cas(&mut s, 1, "Løs(f(x) = 0, 0 <= x <= 360; x)"), "x = 30° ∨ x = 150°");
    assert_eq!(cas(&mut s, 2, "g(x) := 2cos(x) - 1"), "g(x) = 2*cos(x) - 1");
    assert_eq!(cas(&mut s, 3, "Løs(g(x) = 0, 0 <= x <= 360; x)"), "x = 60° ∨ x = 300°");
    assert_eq!(cas(&mut s, 4, "h(x) := x - 30"), "h(x) = x - 30");
    assert_eq!(cas(&mut s, 5, "Løs(h(x) = 0; x)"), "x = 30");
}

#[test]
fn degree_mode_solutions_mean_the_same() {
    let mut s = session();
    let mut settings = serde_json::to_value(s.settings()).unwrap();
    settings["angleUnit"] = "degrees".into();
    s.set_settings(serde_json::from_value(settings).unwrap());
    // y' = cos x med x i grader: y(90) = 180/π.
    input(&mut s, "f(x) = LøsODE(y' = cos(x), y(0) = 0)");
    let value: f64 = decimal(&input(&mut s, "a = f(90)")).parse().expect("tall");
    assert!((value - 180.0 / std::f64::consts::PI).abs() < 0.01, "{value}");
    input(&mut s, "g(x) = LøsODE(y'' + y = 0, y(0) = 0, y'(0) = 1)");
    let value: f64 = decimal(&input(&mut s, "b = g(1)")).parse().expect("tall");
    assert!((value - 1.0f64.sin()).abs() < 0.01, "{value}");
}

fn view() -> Viewport {
    Viewport { xmin: -5.0, xmax: 5.0, ymin: -4.0, ymax: 4.0, width_px: 600.0, height_px: 480.0 }
}

/// Polylinjene som tegner objektet.
fn lines(s: &Session, name: &str) -> Vec<Vec<[f64; 2]>> {
    let id = object(s, name).id;
    s.draw_list("graphics", &view())
        .items
        .into_iter()
        .filter_map(|item| match item {
            DrawItem::Polyline { points, object: Some(o), .. } if o == id => Some(points),
            _ => None,
        })
        .collect()
}

/// Kurven følger fasiten i alle punktene.
#[track_caller]
fn follows(line: &[[f64; 2]], exact: impl Fn(f64) -> f64) {
    assert!(line.len() > 20, "{} punkter", line.len());
    for &[x, y] in line {
        assert!((y - exact(x)).abs() < 1e-6 * (1.0 + exact(x).abs()), "x = {x}: {y}");
    }
}

#[test]
fn numeric_solutions_are_curves_that_follow_sliders() {
    let mut s = session();
    let curve = input(&mut s, "p = NLøsODE(y' = a y; 0, 1, 2)");
    // Med sluttverdi er løsningen et sted (se `a_solution_with_an_end_value_is_a_locus`).
    assert_eq!(curve.kind, ObjectKind::Locus);
    let a = object(&s, "a").id;
    let drawn = lines(&s, "p");
    assert_eq!(drawn.len(), 1);
    follows(&drawn[0], f64::exp);
    assert!(s.set_slider(a, -0.5, None));
    follows(&lines(&s, "p")[0], |x| (-0.5 * x).exp());
    assert!((lines(&s, "p")[0].last().unwrap()[0] - 2.0).abs() < 1e-9);
    // Gjennom et punkt, begge veier over hele utsnittet.
    input(&mut s, "A = (1, 2)");
    input(&mut s, "q = NLøsODE(y' = x - y; A)");
    let line = lines(&s, "q").remove(0);
    follows(&line, |x| x - 1.0 + 2.0 * (1.0 - x).exp());
    assert!(line[0][0] < 0.0 && line.last().unwrap()[0] > 4.9);
    // Med startbetingelse og en annen skrivemåte.
    input(&mut s, "r = NLøsODE(dN/dt = 0.2 N; N(0) = 1, 4)");
    follows(&lines(&s, "r")[0], |t| (0.2 * t).exp());
    let loaded = reloaded(&s);
    assert_eq!(lines(&loaded, "q"), lines(&s, "q"));
}

#[test]
fn a_solution_with_an_end_value_is_a_locus() {
    let mut s = session();
    let p = input(&mut s, "p = NLøsODE(y' = y; 0, 1, 2)");
    assert_eq!(p.kind, ObjectKind::Locus);
    // Uten sluttverdi forblir den en kurve over utsnittet.
    assert_eq!(input(&mut s, "q = NLøsODE(y' = y; 0, 1)").kind, ObjectKind::Curve);
    // Stedet har punkt på, skjæring og `Verdi`, og stilen følger med fila.
    let on = input(&mut s, "P = PunktPå(p, 0.5)");
    assert_eq!(on.kind, ObjectKind::Point);
    let hit = input(&mut s, "Skjæring(p, Linje((0, 3), (1, 3)))");
    assert_eq!(hit.kind, ObjectKind::Point);
    let v = input(&mut s, "v = Verdi(p, 1)");
    assert!(
        (v.decimal_value.as_ref().unwrap().text.parse::<f64>().unwrap() - 1f64.exp()).abs() < 1e-5
    );
    let drawn = lines(&s, "p");
    assert_eq!(drawn.len(), 1);
    follows(&drawn[0], f64::exp);
    // Utsnittet påvirker ikke punktene.
    let wide = Viewport { xmin: -50.0, xmax: 50.0, ymin: -50.0, ymax: 50.0, ..view() };
    let id = object(&s, "p").id;
    let again: Vec<_> = s
        .draw_list("graphics", &wide)
        .items
        .into_iter()
        .filter_map(|item| match item {
            DrawItem::Polyline { points, object: Some(o), .. } if o == id => Some(points),
            _ => None,
        })
        .collect();
    assert_eq!(again, drawn);
    let loaded = reloaded(&s);
    assert_eq!(object(&loaded, "p").kind, ObjectKind::Locus);
    assert_eq!(lines(&loaded, "p"), drawn);
}

#[test]
fn the_slope_field_is_drawn_and_updates() {
    let mut s = session();
    let field = input(&mut s, "F = Retningsfelt(y' = k x - y)");
    assert_eq!(field.kind, ObjectKind::Curve);
    let k = object(&s, "k").id;
    for value in [1.0, -2.0] {
        s.set_slider(k, value, None);
        let drawn = lines(&s, "F");
        assert!(drawn.len() > 200, "{}", drawn.len());
        for line in &drawn {
            let [a, b] = line.as_slice() else { panic!("{line:?}") };
            let (x, y) = (f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1]));
            let slope = (b[1] - a[1]) / (b[0] - a[0]);
            let want = value * x - y;
            assert!((slope - want).abs() < 1e-6 * (1.0 + want.abs()), "({x}, {y}): {slope}");
        }
    }
    // Feltet får ingen etikett og kan ikke pekes på.
    let texts = s
        .draw_list("graphics", &view())
        .items
        .iter()
        .filter(|i| matches!(i, DrawItem::Text { text, .. } if text == "F"))
        .count();
    assert_eq!(texts, 0);
    reloaded(&s);
    for bad in ["Retningsfelt()", "NLøsODE(y' = y; 0)", "NLøsODE(y' = y; 0, q(1))"] {
        assert!(matches!(s.eval_input(bad), InputResult::Error { .. }), "{bad}");
    }
}
