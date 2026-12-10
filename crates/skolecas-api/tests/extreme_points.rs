//! `Toppunkt`, `Bunnpunkt`, `Terrassepunkt` og `Ekstremalpunkt` på funksjoner, og kjeglesnittets
//! toppunkt under det nye navnet `KjeglesnittToppunkt` (med `Toppunkt` som gammel skrivemåte).

use serde_json::to_value;
use skolecas_api::{CasMode, CasResult, InputResult, Session};
use skolecas_doc::Document;

/// Radene kjørt i rekkefølge i én økt; svaret på den siste som tekst, eller feilkoden.
fn run(rows: &[&str]) -> String {
    let mut session = Session::new();
    let mut last = String::new();
    for (i, text) in rows.iter().enumerate() {
        let CasResult::Ok { row } = session.cas_eval(i + 1, text, CasMode::Exact) else {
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

#[test]
fn maximum_minimum_and_terrace_points_are_told_apart_by_the_sign_of_the_slope() {
    for (row, expected) in [
        ("Toppunkt(x^3 - 3x)", "{(-1, 2)}"),
        ("Bunnpunkt(x^3 - 3x)", "{(1, -2)}"),
        // `f'' = 0` i alle tre: andrederiverttesten ville svikte.
        ("Terrassepunkt(x^3)", "{(0, 0)}"),
        ("Bunnpunkt(x^4)", "{(0, 0)}"),
        ("Toppunkt(x^4)", "{}"),
        ("Terrassepunkt(x^4)", "{}"),
        ("Toppunkt(-x^4)", "{(0, 0)}"),
        ("Terrassepunkt(-x^3 + 1)", "{(0, 1)}"),
        // Et nullpunkt i `f'` uten fortegnsskifte, ikke ved origo.
        ("Terrassepunkt((x - 1)^3 + 2)", "{(1, 2)}"),
        // Knekk og spiss er ikke terrassepunkter.
        ("Terrassepunkt(abs(x))", "{}"),
        ("Bunnpunkt(abs(x))", "{(0, 0)}"),
        ("Terrassepunkt(x^(1/3))", "{}"),
        ("Toppunkt(2)", "{}"),
        ("Ekstremalpunkt(ln(1 + x^2))", "{Bunnpunkt = (0, 0)}"),
    ] {
        assert_eq!(run(&[row]), expected, "{row}");
    }
}

/// Kommandoen på en funksjon som har definisjonsmengden `from <= x <= to`.
fn on(command: &str, body: &str, from: &str, to: &str) -> String {
    run(&[&format!("f(x) := {body}, {from} <= x <= {to}"), &format!("{command}(f)")])
}

#[test]
fn a_closed_domain_makes_the_end_points_maxima_or_minima() {
    for (command, body, from, to, expected) in [
        ("Toppunkt", "x^2", "-1", "2", "{(-1, 1), (2, 4)}"),
        ("Bunnpunkt", "x^2", "-1", "2", "{(0, 0)}"),
        // Venstre endepunkt med synkende `f` er et toppunkt, med stigende `f` et bunnpunkt.
        ("Toppunkt", "-x", "0", "3", "{(0, 0)}"),
        ("Bunnpunkt", "-x", "0", "3", "{(3, -3)}"),
        ("Bunnpunkt", "x", "0", "3", "{(0, 0)}"),
        ("Toppunkt", "x", "0", "3", "{(3, 3)}"),
        // Et stasjonært endepunkt rapporteres bare som endepunkt.
        ("Bunnpunkt", "x^3", "0", "2", "{(0, 0)}"),
        ("Terrassepunkt", "x^3", "0", "2", "{}"),
        ("Terrassepunkt", "x^3", "-1", "2", "{(0, 0)}"),
        // Endepunkter som ikke er hele tall, og som står eksakt.
        ("Toppunkt", "-x", "1/2", "3", "{(1/2, -1/2)}"),
        ("Toppunkt", "ln(x)", "1", "2", "{(2, ln(2))}"),
        ("Ekstremalpunkt", "x^3", "-1", "2", "{Bunnpunkt = (-1, -1), Toppunkt = (2, 8)}"),
    ] {
        assert_eq!(
            on(command, body, from, to),
            expected,
            "{command}(f), f = {body} på [{from}, {to}]"
        );
    }
    // Et åpent endepunkt er aldri et punkt.
    assert_eq!(run(&["f(x) := ln(x), 0 < x <= 2", "Bunnpunkt(f)"]), "{}");
}

#[test]
fn a_domain_gives_exact_points_when_the_whole_line_does() {
    assert_eq!(on("Toppunkt", "x sqrt(2 - ln(x))", "1", "5"), "{(e^(3/2), sqrt(2)*e^(3/2)/2)}");
    // Uendelig mange løsninger på tallinja gir eksakte punkter i intervallet.
    assert_eq!(on("Toppunkt", "sin(x)", "0", "10"), "{(π/2, 1), (5*π/2, 1)}");
    // Med definisjonsmengde er svaret den endelige listen, eksakt, også nullpunktene.
    assert_eq!(run(&["f(x) := sin(x), 0 <= x <= 2π", "Nullpunkt(f)"]), "x = 0 ∨ x = π ∨ x = 2*π");
}

#[test]
fn zeros_over_the_whole_line_are_the_general_solution() {
    // Samme form som `Løs`.
    assert_eq!(run(&["Nullpunkt(sin(x))"]), run(&["Løs(sin(x) = 0)"]));
    assert_eq!(run(&["Nullpunkt(2sin(x) - 1)"]), run(&["Løs(2sin(x) - 1 = 0)"]));
    // En ende av definisjonsmengden gir en grense på `k`.
    assert_eq!(run(&["f(x) := sin(x), x >= 0", "Nullpunkt(f)"]), "x = k·π (k ∈ ℤ, k ≥ 0)");
    // Topp- og bunnpunkter har samme generelle form.
    assert_eq!(
        run(&["Ekstremalpunkt(sin(x))"]),
        "Toppunkt = (π/2 + k·2π, 1) ∨ Bunnpunkt = (3*π/2 + k·2π, -1) (k ∈ ℤ)"
    );
    assert_eq!(run(&["Toppunkt(sin(x))"]), "(π/2 + k·2π, 1) (k ∈ ℤ)");
    assert_eq!(run(&["Bunnpunkt(sin(x))"]), "(3*π/2 + k·2π, -1) (k ∈ ℤ)");
    // Terrassepunkter har ingen generell form.
    assert_eq!(run(&["Terrassepunkt(sin(x))"]), "ERR cas.infinitelyManyPoints");
}

#[test]
fn the_interval_form_is_gone_and_says_where_the_domain_goes() {
    for row in [
        "Ekstremalpunkt(x^2, 0, 5)",
        "Toppunkt(x^2, 0, 5)",
        "Bunnpunkt(x^2; 0, 5)",
        "Terrassepunkt(x^3; -1, 2)",
        "Vendepunkt(x^3; -1, 2)",
        "Nullpunkt(x^2 - 1, -1, 1)",
        "Extremum(x^2, 0, 5)",
        "Toppunkt(x^2, 3, 1)",
    ] {
        assert_eq!(run(&[row]), "ERR cas.intervalRemoved", "{row}");
    }
}

/// Valgene står etter semikolon: et komma foran dem er en feil med riktig skrivemåte.
#[test]
fn options_after_a_comma_are_refused_with_the_semicolon_form() {
    let mut session = Session::new();
    for text in ["Bunnpunkt(x^2, 0, 5)", "Terrassepunkt(x^3, x)", "Vendepunkt(x^3, x)"] {
        let result = to_value(session.cas_eval(1, text, CasMode::Exact)).unwrap();
        assert_eq!(result["code"], "parse.optionsSemicolon", "{text}: {result}");
    }
    assert_eq!(run(&["Bunnpunkt(x^3 - 3x; x)"]), "{(1, -2)}");
    assert_eq!(run(&["Nullpunkt(x^2 - 1; x)"]), "x = -1 ∨ x = 1");
    assert_eq!(run(&["Ekstremalpunkt(x^3 - 3x; x)"]), "{Toppunkt = (-1, 2), Bunnpunkt = (1, -2)}");
}

#[test]
fn the_interval_form_is_gone_in_the_algebra_field_too() {
    let mut s = Session::new();
    input(&mut s, "f(x) = x^2");
    for text in ["Ekstremalpunkt(f, 0, 5)", "Toppunkt(f, 0, 5)", "Nullpunkt(f, -1, 1)"] {
        let InputResult::Error { error, .. } = s.eval_input(text) else {
            panic!("{text}: skulle gitt en feil")
        };
        assert_eq!(error.code, "cas.intervalRemoved", "{text}");
    }
    // Definisjonsmengden på funksjonen virker som før.
    input(&mut s, "g(x) := x^2, 0 <= x <= 5");
    input(&mut s, "Ekstremalpunkt(g)");
    // Intervaller i andre kommandoer er urørt.
    input(&mut s, "Integral(x^2; 0, 1)");
}

#[test]
fn extremal_points_list_maxima_and_minima_with_their_label_but_no_terrace_points() {
    assert_eq!(run(&["Ekstremalpunkt(x^3 - 3x)"]), "{Toppunkt = (-1, 2), Bunnpunkt = (1, -2)}");
    // Et terrassepunkt er ikke et ekstremalpunkt; det finnes bare via `Terrassepunkt`.
    assert_eq!(run(&["Ekstremalpunkt(x^3)"]), "{}");
    assert_eq!(run(&["Terrassepunkt(x^3)"]), "{(0, 0)}");
    assert_eq!(run(&["Ekstremalpunkt(x^4 - 4x^3)"]), "{Bunnpunkt = (3, -27)}");
    assert_eq!(run(&["Terrassepunkt(x^4 - 4x^3)"]), "{(0, 0)}");
    assert_eq!(run(&["Ekstremalpunkt(x^4 - 2x^3)"]), "{Bunnpunkt = (3/2, -27/16)}");
    // Engelske navn.
    assert_eq!(run(&["LocalMaximum(x^3 - 3x)"]), "{(-1, 2)}");
    assert_eq!(run(&["LocalMinimum(x^3 - 3x)"]), "{(1, -2)}");
    assert_eq!(run(&["StationaryInflection(x^3)"]), "{(0, 0)}");
    assert_eq!(run(&["Extremum(x^3 - 3x)"]), "{Toppunkt = (-1, 2), Bunnpunkt = (1, -2)}");
}

#[test]
fn wrong_use_is_an_error_code() {
    assert_eq!(run(&["Toppunkt(x^2, 3, 1)"]), "ERR cas.intervalRemoved");
    assert_eq!(run(&["Toppunkt()"]), "ERR cas.usage");
}

fn objects(s: &Session) -> Vec<String> {
    s.objects().into_iter().filter_map(|o| o.name).collect()
}

fn input(s: &mut Session, text: &str) {
    assert!(matches!(s.eval_input(text), InputResult::Ok { .. }), "{text}");
}

#[test]
fn the_conic_vertex_has_its_own_name_and_the_old_one_still_works() {
    let mut s = Session::new();
    for text in ["F = (-3, 0)", "G = (3, 0)", "P = (0, 4)", "k = Ellipse(F, G, P)"] {
        input(&mut s, text);
    }
    input(&mut s, "KjeglesnittToppunkt(k)");
    let named = objects(&s).len();
    // Den gamle skrivemåten gir det samme, også for en funksjon ved siden av.
    input(&mut s, "Toppunkt(k)");
    assert_eq!(objects(&s).len(), 2 * named - 4, "{:?}", objects(&s));
    input(&mut s, "f(x) = x^3 - 3x");
    input(&mut s, "t = Toppunkt(f)");
    input(&mut s, "Toppunkt(x^2/25 + y^2/9 = 1)");
}

/// Et dokument slik det ble lagret før navnet endret seg: kommandoen står som `Toppunkt` i
/// definisjonstekster og i uttrykk som bruker den, og verktøydefinisjonen har variantnavnet.
#[test]
fn a_document_saved_with_the_old_conic_command_opens() {
    let mut s = Session::new();
    for text in ["F = (-3, 0)", "G = (3, 0)", "P = (0, 4)", "k = Ellipse(F, G, P)"] {
        input(&mut s, text);
    }
    input(&mut s, "V = KjeglesnittToppunkt(k, 2)");
    input(&mut s, "d = Avstand(KjeglesnittToppunkt(k, 2), (0, 0))");
    let mut document: Document = s.to_document().unwrap();
    let mut changed = 0;
    for object in &mut document.plane.objects {
        let before = object.definition.clone();
        object.definition = before.replace("KjeglesnittToppunkt", "Toppunkt");
        if let Some(tool) = &mut object.tool_definition {
            let text = tool.to_string().replace("KjeglesnittToppunkt", "Toppunkt");
            *tool = serde_json::from_str(&text).unwrap();
        }
        changed += usize::from(before != object.definition);
    }
    assert!(changed >= 1, "fant ingen definisjon å gjøre om til gammel form");
    let mut old = Session::new();
    old.load_document(&document).expect("gamle filer kan åpnes");
    let vertex = old.objects().into_iter().find(|o| o.name.as_deref() == Some("V")).unwrap();
    assert_eq!(vertex.error, None, "{vertex:?}");
    let distance = old.objects().into_iter().find(|o| o.name.as_deref() == Some("d")).unwrap();
    assert_eq!(distance.error, None, "{distance:?}");
    assert!(distance.decimal_value.is_some(), "{distance:?}");
}

/// `Toppunkt`, `Bunnpunkt` og `Terrassepunkt` er nå kommandonavn. Et objekt med et av dem som
/// navn i en eldre fil får nytt navn ved lasting, og alt som viser til det følger med.
#[test]
fn an_old_object_named_like_a_new_command_is_renamed_on_load() {
    let mut s = Session::new();
    input(&mut s, "qa := 3");
    input(&mut s, "P = (qa, 1)");
    let mut document: Document = s.to_document().unwrap();
    let old = |text: &str| text.replace("qa", "Bunnpunkt");
    for object in &mut document.plane.objects {
        object.name = old(&object.name);
        object.definition = old(&object.definition);
        if let Some(args) = object.tool_definition.as_mut().and_then(|t| t.get_mut("args")) {
            *args = serde_json::from_str(&old(&args.to_string())).unwrap();
        }
    }
    let mut loaded = Session::new();
    loaded.load_document(&document).expect("gamle filer kan åpnes");
    let names = objects(&loaded);
    assert!(!names.iter().any(|n| n == "Bunnpunkt"), "{names:?}");
    let point = loaded.objects().into_iter().find(|o| o.name.as_deref() == Some("P")).unwrap();
    assert_eq!(point.error, None, "{point:?}");
    assert!(point.visible, "{point:?}");
}
