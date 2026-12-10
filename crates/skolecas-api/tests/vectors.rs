//! Vektorer som tupler i CAS-radene: 2D og 3D, eksakt og symbolsk.

use serde_json::to_value;
use skolecas_api::{CasMode, CasResult, Session, SurfaceKind};

/// Radene kjørt i rekkefølge i én økt på flaten `surface`; svaret på den siste som tekst, eller
/// feilkoden. Romvektorer hører til 3D (to flater), planvektorer til 2D.
fn run_on(surface: SurfaceKind, mode: CasMode, rows: &[&str]) -> String {
    let mut session = Session::new();
    session.set_surface(surface);
    let mut last = String::new();
    for (i, text) in rows.iter().enumerate() {
        let CasResult::Ok { row } = session.cas_eval(i + 1, text, mode) else {
            panic!("{text}: kunne ikke leses")
        };
        let row = to_value(row).unwrap();
        last = match row["error"]["code"].as_str() {
            Some(code) => format!("ERR {code}"),
            None => row["output"]["text"].as_str().unwrap_or("").to_owned(),
        };
    }
    last
}

/// Radene i 2D.
fn run(rows: &[&str]) -> String {
    run_on(SurfaceKind::Plane, CasMode::Exact, rows)
}

/// Radene i 3D.
fn space(rows: &[&str]) -> String {
    run_on(SurfaceKind::Space, CasMode::Exact, rows)
}

#[test]
fn arithmetic_on_vectors_in_the_plane() {
    for (rows, expected) in [
        (&["abs((3, 4) - (1, 1))"][..], "sqrt(13)"),
        (&["abs((2a, 1 - a))"], "sqrt(4*a^2 + (1 - a)^2)"),
        // Et punkt eller en liste av punkter er ikke regning; listen har navnet grafikken gir den.
        (&["{(1, 2), (3, 4)}"], "liste1 = {(1, 2), (3, 4)}"),
    ] {
        assert_eq!(run(rows), expected, "{rows:?}");
    }
}

#[test]
fn arithmetic_on_vectors_in_space() {
    for (rows, expected) in [
        (&["(1, 2, 3) + 2 (0, 1, 1)"][..], "(1, 4, 5)"),
        (&["2 (1, 2, 3) - (1, 1, 1)"], "(1, 3, 5)"),
        (&["(2, 4, 6) / 2"], "(1, 2, 3)"),
        (&["-(1, 2, 3)"], "(-1, -2, -3)"),
        // Punktet får navnet «A» i 3D-grafikken, og raden sier det.
        (&["(1, 2, 3)"], "A = (1, 2, 3)"),
    ] {
        assert_eq!(space(rows), expected, "{rows:?}");
    }
}

/// Hvert rom nekter det som hører til det andre, før motoren regner (to flater): to og tre
/// koordinater blandes ikke lenger, så `cas.vectorDimension` kommer ikke an på.
#[test]
fn mixed_dimensions_are_refused_by_the_room() {
    assert_eq!(run(&["(1, 2, 3) + (1, 2)"]), "ERR plane.spaceVector");
    assert_eq!(space(&["(1, 2, 3) + (1, 2)"]), "ERR space.planePoint");
    assert_eq!(run(&["(1, 2, 3) × (1, 2)"]), "ERR plane.spaceVector");
    assert_eq!(space(&["(1, 2, 3) × (1, 2)"]), "ERR space.planePoint");
}

#[test]
fn lengths_and_products_in_space() {
    for (rows, expected) in [
        // Lengden er 7, ikke antall komponenter (3).
        (&["abs((2, 3, 6))"][..], "7"),
        (&["u := (2, 3, 6)", "Lengde(u)"], "7"),
        (&["Skalarprodukt((1, 2, 3), (2, -1, 1))"], "3"),
        (&["u := (1, 2, 3)", "v := (4, 5, 6)", "u · v"], "32"),
        (&["(1, 2, 3) × (4, 0, -1)"], "(-2, 13, -8)"),
        (&["u := (2, 3, 6)", "v := (1, 0, 0)", "u × v"], "(0, 6, -3)"),
        (&["Avstand((1, 2, 3), (4, 6, 3))"], "5"),
        (&["Enhetsvektor((2, 3, 6))"], "(2/7, 3/7, 6/7)"),
        (&["Projeksjon((1, 2, 3), (1, 0, 0))"], "(1, 0, 0)"),
        // Vektoren får navnet grafikken gir den, og raden sier det (V1).
        (&["Vektor((1, 2, 3), (4, 6, 8))"], "u = (3, 4, 5)"),
        (&["Vinkel((1, 0, 0), (0, 1, 0))"], "π/2"),
        (&["Vinkel((1, 1, 0), (1, 0, 0))"], "π/4"),
    ] {
        assert_eq!(space(rows), expected, "{rows:?}");
    }
}

#[test]
fn lengths_and_products_in_the_plane() {
    for (rows, expected) in [
        // × er bare vektorproduktet av to romvektorer; · er gange og skalarprodukt.
        (&["(1, 2) · (3, 4)"][..], "11"),
        (&["(1, 2) × (3, 4)"], "ERR cas.crossProduct"),
        (&["2 × 3"], "ERR cas.crossProduct"),
        (&["2 × x"], "ERR cas.crossProduct"),
        (&["a × b"], "ERR cas.crossProduct"),
        (&["Avstand((1, 1), (4, t))"], "sqrt((1 - t)^2 + 9)"),
        // En romvektor hører til 3D, også som ledd i regning (Q7).
        (&["(1, 2, 3) × (4, 0, -1)"], "ERR plane.spaceVector"),
        (&["Skalarprodukt((1, 2, 3), (2, -1, 1))"], "ERR plane.spaceVector"),
    ] {
        assert_eq!(run(rows), expected, "{rows:?}");
    }
}

#[test]
fn points_and_polygons_defined_in_rows() {
    let points = ["A := (0, 0, 0)", "B := (2, 3, 0)", "C := (1, 4, 1)"];
    let with = |last: &str| space(&[points[0], points[1], points[2], last]);
    assert_eq!(with("Skalarprodukt(Vektor(B, A), Vektor(B, C))"), "-1");
    assert_eq!(with("Areal(Mangekant(A, B, C))"), "sqrt(38)/2");
    assert_eq!(run(&["Areal(Mangekant((0, 0), (4, 0), (4, 3)))"]), "6");
    assert_eq!(space(&["Areal(Mangekant((0, 0, 0), (2, 0, 0), (2, 3, 0), (0, 3, 0)))"]), "6");
}

#[test]
fn calculus_on_vector_valued_functions() {
    for (rows, expected) in [
        (&["Deriver((t^2, sin(t), 3t); t)"][..], "(2*t, cos(t), 3)"),
        (&["Integral((t, t^2, 3); t, 0, 1)"], "(1/2, 1/3, 3)"),
        (&["Integral((t, t^2, 3); t)"], "(t^2/2, t^3/3, 3*t)"),
        (&["r(t) := (t, t^2, 3t)", "r'(2)"], "(1, 4, 3)"),
        (&["r(t) := (t, t^2, 3t)", "Lengde(r'(t))"], "sqrt(4*t^2 + 10)"),
        // Fartsvektoren og farten til en parameterkurve.
        (&["r(t) := (6t, 7t, 0.1t^2)", "v(t) := Deriver(r(t); t)", "Lengde(v(2))"], "9.228217596"),
        (&["f(t) := abs((t, 2t, 2))", "f(1)"], "3"),
    ] {
        assert_eq!(space(rows), expected, "{rows:?}");
    }
    // Plankurver (to koordinater) regnes i 2D.
    assert_eq!(run(&["Grense((t, sin(t)/t); t, 0)"]), "(0, 1)");
}

#[test]
fn solving_with_vectors() {
    for (rows, expected) in [
        (&["Løs(Avstand((1, 1), (4, t)) = 5; t)"][..], "t = -3 ∨ t = 5"),
        (&["Løs(a (1, 2) + b (3, 1) = (5, 5); a, b)"], "a = 2, b = 1"),
        (&["Løs((a, 2b) = (3, 8); a, b)"], "a = 3, b = 4"),
        (
            &["Ekstremalpunkt(abs((2a, 3 - a) - (2 - a, a)))"],
            "{Bunnpunkt = (12/13, 5*sqrt(13)/13)}",
        ),
    ] {
        assert_eq!(run(rows), expected, "{rows:?}");
    }
    for (rows, expected) in [
        (&["Løs(Skalarprodukt((5, 3 + t, -7), (2t, -3, 5)) = 0; t)"][..], "t = 44/7"),
        (&["Løs(abs((1, t, 2)) = 3; t)"], "t = -2 ∨ t = 2"),
    ] {
        assert_eq!(space(rows), expected, "{rows:?}");
    }
    // |(t, 2t - 1)| = 5 gir 5t² - 4t - 24 = 0; begge røttene stemmer når de settes inn.
    assert_eq!(
        run(&["Løs(abs((t, 2t - 1)) = 5; t)"]),
        "t = 2/5 - 2*sqrt(31)/5 ∨ t = 2/5 + 2*sqrt(31)/5"
    );
    assert_eq!(run(&["Simplify(5 ((2 + 2 sqrt(31))/5)^2 - 4 (2 + 2 sqrt(31))/5 - 24)"]), "0");
}

#[test]
fn a_vector_answer_has_decimals_in_numeric_mode() {
    let rows = ["(1, 2, 3) / 3"];
    assert_eq!(
        run_on(SurfaceKind::Space, CasMode::Numeric, &rows),
        "(0.3333333333, 0.6666666667, 1)"
    );
}
