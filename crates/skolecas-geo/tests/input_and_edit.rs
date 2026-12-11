//! Inntasting og redigering tolker kommandoer likt (GEO-4), og et skrevet navn beholdes (GEO-6).

use skolecas_geo::{Construction, Definition, GeoError, ObjectId, ObjectKind};

fn input(c: &mut Construction, text: &str) -> Result<Vec<ObjectId>, GeoError> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr)
}

fn edit(c: &mut Construction, id: ObjectId, text: &str) -> Result<(), GeoError> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.edit_input(id, expr)
}

fn graphs() -> Construction {
    let mut c = Construction::new();
    for line in [
        "f(x) = x - 2",
        "g(x) = -x",
        "h(x) = x^2 - 4",
        "A = (0, 0)",
        "B = (4, 2)",
        "k = Linje(A, B)",
    ] {
        input(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    c
}

fn id(c: &Construction, name: &str) -> ObjectId {
    c.find(name).unwrap_or_else(|| panic!("{name} mangler"))
}

fn point(c: &Construction, name: &str) -> (f64, f64) {
    let p = c
        .value(id(c, name))
        .and_then(skolecas_geo::GeoValue::as_point)
        .unwrap_or_else(|| panic!("{name}"));
    (p.x, p.y)
}

/// Kommandoer med én løsning gir samme slags objekt enten de skrives inn eller redigeres inn.
#[test]
fn editing_gives_the_same_kind_of_object_as_typing() {
    for command in [
        "Nullpunkt(f)",
        "nullpunkt(f)",
        "Skjæring(f, g)",
        "Skjæring(f, g, 1)",
        "GrafSkjæring(f, g, 1, -5, 5)",
        "Nullpunkt(h, 2)",
        "SkjæringYAkse(f)",
        "Midtpunkt(A, B)",
        "Avstand(A, B)",
        "Linje(A, B)",
        "Deriver(h)",
        "Løs(x^2 = 4)",
        "Median({1, 2, 6})",
    ] {
        let mut typed = graphs();
        let made = input(&mut typed, &format!("P = {command}"))
            .unwrap_or_else(|e| panic!("inntasting av {command}: {e}"));
        assert_eq!(typed.find("P"), made.first().copied(), "{command}");

        let mut edited = graphs();
        input(&mut edited, "P = (7, 7)").unwrap();
        let p = id(&edited, "P");
        edit(&mut edited, p, &format!("P = {command}"))
            .unwrap_or_else(|e| panic!("redigering til {command}: {e}"));

        let a = typed.get(id(&typed, "P")).unwrap();
        let b = edited.get(p).unwrap();
        assert_eq!(a.kind, b.kind, "{command}");
        assert_eq!(a.value, b.value, "{command}");
    }
}

#[test]
fn editing_to_a_command_with_several_solutions_asks_which_one() {
    for command in ["Nullpunkt(h)", "Ekstremalpunkt(h) + 0", "Skjæring(h, k)"] {
        if command.ends_with("+ 0") {
            continue;
        }
        let mut c = graphs();
        input(&mut c, "P = (7, 7)").unwrap();
        let p = id(&c, "P");
        let error = edit(&mut c, p, &format!("P = {command}")).expect_err(command);
        assert!(error.to_string().contains(", 1)"), "{command}: {error}");
        assert_eq!(c.get(p).unwrap().kind, ObjectKind::Point, "{command}");
        assert!(matches!(c.get(p).unwrap().definition, Definition::FreePoint { .. }));
    }
}

#[test]
fn editing_to_an_action_says_why_not() {
    let mut c = graphs();
    let a = id(&c, "A");
    let error = edit(&mut c, a, "Vis(B)").expect_err("handling");
    assert!(error.to_string().contains("endrer objekter"), "{error}");
}

#[test]
fn the_typed_name_goes_to_the_first_point() {
    for (line, count) in [("N = Nullpunkt(h)", 2), ("N = Skjæring(f, g)", 1)] {
        let mut c = graphs();
        let made = input(&mut c, line).unwrap();
        assert_eq!(made.len(), count, "{line}");
        assert_eq!(c.find("N"), Some(made[0]), "{line}");
    }
    let mut c = graphs();
    input(&mut c, "T = Ekstremalpunkt(h)").unwrap();
    assert_eq!(point(&c, "T"), (0.0, -4.0));
    // Navnet brukes selv om punktet finnes fra før.
    input(&mut c, "U = Ekstremalpunkt(h)").unwrap();
    assert_eq!(point(&c, "U"), (0.0, -4.0));
}

#[test]
fn a_graph_command_redefines_an_existing_name_with_one_solution() {
    let mut c = graphs();
    input(&mut c, "N = (7, 7)").unwrap();
    let n = id(&c, "N");
    assert_eq!(input(&mut c, "N = Skjæring(f, g)").unwrap(), [n]);
    assert_eq!(point(&c, "N"), (1.0, -1.0));
    assert_eq!(input(&mut c, "N = Nullpunkt(h)"), Err(GeoError::NameInUse("N".to_owned())));
    assert_eq!(point(&c, "N"), (1.0, -1.0));
}

#[test]
fn a_numbered_solution_that_does_not_apply_keeps_the_ordinary_explanation() {
    let mut c = graphs();
    input(&mut c, "c = Sirkel(A, 2)").unwrap();
    let error = input(&mut c, "Q = Skjæring(f, A, 1)").expect_err("graf og punkt");
    assert!(error.to_string().contains("skjære hverandre"), "{error}");
    let error = input(&mut c, "Q = Nullpunkt(h, 3)").expect_err("bare to nullpunkter");
    assert!(error.to_string().contains("fant ingen punkter"), "{error}");
    let made = input(&mut c, "Q = Skjæring(k, c, 2)").unwrap();
    assert!(matches!(c.get(made[0]).unwrap().definition, Definition::Intersection { .. }));
}

/// Teksten et objekt vises og lagres med, kan skrives inn og redigeres inn igjen, også når
/// grafene er skrevet rett inn i skjæringen.
#[test]
fn the_shown_text_of_an_intersection_can_be_typed_again() {
    const SETUP: [&str; 3] = ["f(x) = x^2", "k = 2", "A = (0, 0)"];
    let fresh = || {
        let mut c = Construction::new();
        for line in SETUP {
            input(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        c
    };
    let text = |c: &Construction, id: ObjectId| {
        skolecas_expr::to_text(&c.definition_expr(id).expect("har en definisjon"))
    };
    for written in [
        "Skjæring(x^2, x + 2)",
        "GrafSkjæring(x^2, x + 2)",
        "Skjæring(f, x + k)",
        "Skjæring(x^2, y = x + 2)",
        "Skjæring(x^2, x + 2, 2)",
        "GraphIntersect(f, x + 2, 1)",
        "GrafSkjæring(x^2, x + 2, 1, -5, 5)",
        "l = Linje(A, Skjæring(x^2, x + 2, 2))",
        "M = Midtpunkt(A, GrafSkjæring(f, x + 2, 2))",
    ] {
        let mut first = fresh();
        let made = input(&mut first, written).unwrap_or_else(|e| panic!("{written}: {e}"));
        for made in made {
            let shown = text(&first, made);
            let mut again = fresh();
            let typed =
                input(&mut again, &shown).unwrap_or_else(|e| panic!("{written} → {shown}: {e}"));
            assert_eq!(typed.len(), 1, "{shown}");
            assert_eq!(text(&again, typed[0]), shown, "{written}");
            assert_eq!(again.value(typed[0]), first.value(made), "{shown}");
            edit(&mut again, typed[0], &shown)
                .unwrap_or_else(|e| panic!("redigering {shown}: {e}"));
            assert_eq!(text(&again, typed[0]), shown, "{written}");
            assert_eq!(again.value(typed[0]), first.value(made), "{shown}");
        }
    }
}

/// Et galt antall eller en gal type i en skjæring med en graf forklares; det er ikke et søk
/// uten treff.
#[test]
fn a_wrong_call_on_a_graph_is_explained_instead_of_finding_nothing() {
    for (written, code) in [
        ("Skjæring(f, 1, 2)", "geo.arguments"),
        ("Skjæring(f, 2)", "geo.arguments"),
        ("GrafSkjæring(f, 2)", "geo.arguments"),
        ("GrafSkjæring(f, 1, 2)", "geo.arguments"),
        ("Skjæring(A, f)", "geo.arguments"),
        ("P = Skjæring(f, 1, 2)", "geo.arguments"),
        ("M = Midtpunkt(A, Skjæring(f, 1, 2))", "geo.arguments"),
    ] {
        let mut c = graphs();
        let error = input(&mut c, written).expect_err(written);
        let message = error.message();
        assert_eq!(message.code, code, "{written}: {message}");
        // Feilen gjelder det som er galt, ikke grafen.
        let shown = message.to_string();
        assert!(!shown.contains("funksjonen f"), "{written}: {shown}");
    }
    // Grafer som bare ikke møtes, sier fortsatt det.
    let mut c = graphs();
    input(&mut c, "p(x) = x - 3").expect("p");
    for written in ["Skjæring(f, p)", "Skjæring(f, p, 1)", "GrafSkjæring(x^2, x - 3)"] {
        let message = input(&mut c, written).expect_err(written).message();
        assert!(message.to_string().to_lowercase().contains("fant ingen"), "{written}: {message}");
    }
}
