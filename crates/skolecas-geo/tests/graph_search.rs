//! Nullpunkter, ekstremalpunkter og skjæringer uten valgt intervall: polynomer og det den
//! symbolske motoren kan løse, gir alle løsningene; ellers søkes det numerisk i et avgrenset
//! område, og det sies fra.

mod common;

use skolecas_expr::to_text;
use skolecas_geo::{Construction, ObjectId, SliderSpec, Suggestion, WHOLE_LINE};

fn add(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn xs(c: &Construction, ids: &[ObjectId]) -> Vec<f64> {
    ids.iter().map(|id| common::point(c, *id).x).collect()
}

#[track_caller]
fn assert_all(found: &[f64], expected: &[f64]) {
    assert_eq!(found.len(), expected.len(), "{found:?} != {expected:?}");
    for (f, e) in found.iter().zip(expected) {
        assert!((f - e).abs() < 1e-7 * e.abs().max(1.0), "{found:?} != {expected:?}");
    }
}

fn function(body: &str) -> (Construction, ObjectId) {
    let mut c = Construction::new();
    let f = add(&mut c, &format!("f(x) = {body}"))[0];
    (c, f)
}

fn roots_of(body: &str) -> Vec<f64> {
    let (mut c, _) = function(body);
    let made = add(&mut c, "Nullpunkt(f)");
    xs(&c, &made)
}

#[test]
fn polynomials_give_every_root() {
    assert_all(&roots_of("(x - 20)(x - 30)"), &[20.0, 30.0]);
    assert_all(&roots_of("x^2 - 100000000"), &[-10000.0, 10000.0]);
    assert_all(&roots_of("(x - 1000)^3"), &[1000.0]);
    assert_all(&roots_of("(x - 0.3)^2 * (x + 50)"), &[-50.0, 0.3]);
    // Femtegrad og høyere, også uten faktorer.
    assert_all(
        &roots_of("x^5 - 55x^4 + 1023x^3 - 7645x^2 + 21076x - 14400"),
        &[1.0, 4.0, 9.0, 16.0, 25.0],
    );
}

#[test]
fn a_near_miss_is_not_a_root() {
    let (mut c, _) = function("(x - 10000)^2 + 0.01");
    assert!(c.parse("Nullpunkt(f)").is_ok_and(|e| c.input(e).is_err()));
}

#[test]
fn what_the_engine_solves_gives_every_root() {
    assert_all(&roots_of("ln(x) - 5"), &[5f64.exp()]);
    assert_all(&roots_of("e^x - 100"), &[100f64.ln()]);
    assert_all(&roots_of("sqrt(x) - 6"), &[36.0]);
}

#[test]
fn a_numeric_search_is_limited_to_the_view_and_says_so() {
    // En generell løsning er eksakt; utsnittet velger bare hvilke punkter som vises.
    let (mut c, _) = function("sin(x)");
    c.set_search_view(Some((-20.0, 20.0)));
    let made = add(&mut c, "Nullpunkt(f)");
    assert_eq!(made.len(), 13);
    assert!(made.iter().all(|id| c.search_limit(*id).is_none()));
    // Uten domene og uten eksakt svar er det utsnittet som avgrenser søket.
    let (mut c, _) = function("sin(x) + x/1000");
    c.set_search_view(Some((-20.0, 20.0)));
    let made = add(&mut c, "Nullpunkt(f)");
    assert_eq!(made.len(), 13);
    assert!(made.iter().all(|id| c.search_limit(*id) == Some((-20.0, 20.0))));
    let (mut c, _) = function("(x - 20)(x - 30)");
    c.set_search_view(Some((-20.0, 20.0)));
    let made = add(&mut c, "Nullpunkt(f)");
    assert!(made.iter().all(|id| c.search_limit(*id).is_none()));
    // Kan motoren vise at det ikke finnes nullpunkter, er det ikke noe avgrenset søk.
    let (mut c, _) = function("sin(x) + 2");
    c.set_search_view(Some((-20.0, 20.0)));
    let ask = c.parse("Nullpunkt(f)").unwrap();
    assert!(!c.input(ask).unwrap_err().to_string().contains("-20"));
    // Uten treff ellers står avgrensningen i feilmeldingen.
    let (mut c, _) = function("floor(x) + 0.5");
    c.set_search_view(Some((-20.0, 20.0)));
    let ask = c.parse("Nullpunkt(f)").unwrap();
    let message = c.input(ask).unwrap_err().to_string();
    assert!(message.contains("utsnitt"), "{message}");
}

#[test]
fn the_domain_on_the_function_limits_the_search() {
    let (mut c, _) = function("sin(x)");
    add(&mut c, "g(x) := sin(x), 100 <= x <= 110");
    let made = add(&mut c, "Nullpunkt(g)");
    assert_eq!(made.len(), 4);
    assert!(xs(&c, &made).iter().all(|x| (100.0..=110.0).contains(x)));
    let made = add(&mut c, "Ekstremalpunkt(g)");
    assert!(!made.is_empty());
    assert!(xs(&c, &made).iter().all(|x| (100.0..=110.0).contains(x)));
}

#[test]
fn the_removed_interval_form_gives_the_domain_hint() {
    let (mut c, _) = function("sin(x)");
    for text in ["Nullpunkt(f, 100, 110)", "Ekstremalpunkt(f, 100, 110)", "Toppunkt(f, 0, 5)"] {
        let ask = c.parse(text).unwrap();
        let message = c.input(ask).unwrap_err().to_string();
        assert!(message.contains("f(x) :="), "{text}: {message}");
    }
}

#[test]
fn the_suggestion_and_the_command_agree() {
    for body in ["(x - 20)(x - 30)", "x^3 - 1200x", "sin(x)", "ln(x) - 5"] {
        for (suggestion, command) in
            [(Suggestion::Roots, "Nullpunkt(f)"), (Suggestion::Extrema, "Ekstremalpunkt(f)")]
        {
            let (mut typed, _) = function(body);
            let ask = typed.parse(command).unwrap();
            let by_command = typed.input(ask).unwrap_or_default();
            let (mut clicked, f) = function(body);
            let (from, to) = WHOLE_LINE;
            let by_button = clicked.apply_suggestion(f, suggestion, from, to).unwrap();
            let definitions = |c: &Construction, ids: &[ObjectId]| -> Vec<String> {
                ids.iter().map(|id| to_text(&c.definition_expr(*id).unwrap())).collect()
            };
            assert_eq!(
                definitions(&typed, &by_command),
                definitions(&clicked, &by_button),
                "{body} {command}"
            );
        }
    }
}

#[test]
fn extrema_and_intersections_are_found_far_out() {
    let (mut c, _) = function("(x - 100)^2");
    let made = add(&mut c, "Ekstremalpunkt(f)");
    assert_all(&xs(&c, &made), &[100.0]);
    add(&mut c, "g(x) = 10000");
    let made = add(&mut c, "Skjæring(f, g)");
    assert_all(&xs(&c, &made), &[0.0, 200.0]);
}

/// Motoren merker punktene med type, og et terrassepunkt er ikke et topp- eller bunnpunkt.
/// `x^3 e^x` har et terrassepunkt i 0 og et bunnpunkt i -3, og er ikke et polynom.
#[test]
fn a_stationary_inflection_is_not_an_extremum_on_the_graph() {
    let (mut c, _) = function("x^3 e^x");
    let made = add(&mut c, "Ekstremalpunkt(f)");
    assert_all(&xs(&c, &made), &[-3.0]);
}

#[test]
fn points_follow_the_graph_beyond_the_old_interval_and_survive_saving() {
    let mut c = Construction::new();
    let a = add(&mut c, "a = 2")[0];
    add(&mut c, "f(x) = (x - a)(x - 30)");
    let made = add(&mut c, "Nullpunkt(f)");
    assert_all(&xs(&c, &made), &[2.0, 30.0]);
    let range = SliderSpec { min: -100.0, max: 100.0, ..SliderSpec::default() };
    c.set_slider_range(a, range).unwrap();
    c.set_number(a, -45.0).unwrap();
    assert_all(&xs(&c, &made), &[-45.0, 30.0]);
    assert_eq!(to_text(&c.definition_expr(made[1]).unwrap()), "B = Nullpunkt(f, 2)");
    let loaded = Construction::import(&c.export().unwrap(), Vec::new()).unwrap();
    let again: Vec<ObjectId> = ["A", "B"].iter().map(|n| loaded.find(n).unwrap()).collect();
    assert_all(&xs(&loaded, &again), &[-45.0, 30.0]);
}

#[test]
fn a_numbered_solution_counts_all_roots() {
    let (mut c, _) = function("(x - 20)(x - 30)");
    let made = add(&mut c, "P = Nullpunkt(f, 2)");
    assert_all(&xs(&c, &made), &[30.0]);
    // Redigering med samme tekst gir det samme.
    let ask = c.parse("P = Nullpunkt(f, 1)").unwrap();
    c.edit_input(made[0], ask).unwrap();
    assert_all(&xs(&c, &made), &[20.0]);
    // Nøstet i en annen kommando, og gjennom lagring.
    add(&mut c, "g = Linje(Nullpunkt(f, 2), (0, 1))");
    let loaded = Construction::import(&c.export().unwrap(), Vec::new()).unwrap();
    assert!(loaded.value(loaded.find("g").unwrap()).unwrap().is_defined());
}

#[test]
fn a_saved_interval_opens_and_has_no_value() {
    // Filer fra før lagrer intervallet. De åpnes, men objektet har ingen verdi før brukeren
    // legger definisjonsmengden på funksjonen.
    let (mut c, f) = function("(x + 30)(x - 5)");
    let made = c.apply_suggestion(f, Suggestion::Roots, -20.0, 20.0).unwrap();
    assert!(!c.value(made[0]).is_some_and(skolecas_geo::GeoValue::is_defined));
    let loaded = Construction::import(&c.export().unwrap(), Vec::new()).unwrap();
    let id = loaded.find("A").unwrap();
    assert!(!loaded.value(id).is_some_and(skolecas_geo::GeoValue::is_defined));
}
