//! Glidere lages bare når det er bedt om: uten valget avvises en inntasting med navn som ikke er
//! definert, og feilen navngir nøyaktig dem valget ville laget glidere av.

use skolecas_geo::{Construction, GeoError, Sliders};

fn parse(c: &Construction, text: &str) -> skolecas_expr::Expr {
    c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn names(c: &Construction) -> Vec<String> {
    c.objects().map(|o| o.name.clone()).collect()
}

fn undefined(names: &[&str]) -> GeoError {
    GeoError::UndefinedNames(names.iter().map(|n| (*n).to_owned()).collect())
}

#[test]
fn undefined_names_are_refused_and_named() {
    let mut c = Construction::new();
    let expr = parse(&c, "f(x) = a x^2 + b");
    assert_eq!(c.input(expr), Err(undefined(&["a", "b"])));
    // Ingenting er endret, heller ikke angrehistorikken.
    assert!(names(&c).is_empty());
    assert!(!c.can_undo());
}

#[test]
fn the_same_input_with_the_choice_makes_everything_in_one_undo_step() {
    let mut c = Construction::new();
    let expr = parse(&c, "f(x) = a x^2 + b");
    let ids = c.input_with(expr, Sliders::Create).unwrap();
    assert_eq!(ids.len(), 3);
    assert_eq!(names(&c), ["f", "a", "b"]);
    assert!(c.undo());
    assert!(names(&c).is_empty());
    assert!(c.redo());
    assert_eq!(names(&c).len(), 3);
}

#[test]
fn only_the_names_that_would_become_sliders_are_offered() {
    let mut c = Construction::new();
    let run = |c: &mut Construction, text: &str| {
        let expr = parse(c, text);
        c.input(expr)
    };
    // Koordinatnavn er ikke glidere.
    assert!(run(&mut c, "y = 2x + 1").is_ok());
    // Navn som finnes, regnes ikke med.
    assert!(run(&mut c, "k = 2").is_ok());
    assert_eq!(run(&mut c, "g(x) = k x + m"), Err(undefined(&["m"])));
    // `a = 3` er en glider som brukeren ber om selv.
    assert!(run(&mut c, "a = 3").is_ok());
    assert!(c.get(c.find("a").unwrap()).unwrap().slider.is_some());
    // Ukjente i `Løs` blir parametre i svaret, ikke glidere.
    assert!(run(&mut c, "Løs(p x^2 + q = 0, x)").is_ok());
    assert!(c.find("p").is_none() && c.find("q").is_none());
}

#[test]
fn the_usual_error_comes_before_the_offer() {
    let mut c = Construction::new();
    // `h` er en funksjon som ikke finnes; en glider `a` hjelper ikke.
    let expr = parse(&c, "g(x) = h(x) + a");
    let error = c.input(expr).unwrap_err();
    assert!(!matches!(error, GeoError::UndefinedNames(_)), "{error:?}");
    let expr = parse(&c, "g(x) = h(x) + a");
    assert_eq!(c.input_with(expr, Sliders::Create), Err(error));
    assert!(names(&c).is_empty());
}

#[test]
fn a_redefinition_that_needs_sliders_is_refused_and_leaves_the_row_alone() {
    let mut c = Construction::new();
    let expr = parse(&c, "f(x) = x^2");
    let f = c.input(expr).unwrap()[0];
    // Skrevet på nytt som en inntasting.
    let expr = parse(&c, "f(x) = a x^2");
    assert_eq!(c.input(expr), Err(undefined(&["a"])));
    // Redigert på raden.
    let expr = parse(&c, "f(x) = a x^2");
    assert_eq!(c.edit_input(f, expr), Err(undefined(&["a"])));
    assert_eq!(names(&c), ["f"]);
    assert_eq!(skolecas_expr::to_text(&c.definition_expr(f).unwrap()), "f(x) = x^2");
    // Med valget lages glideren og endringen i ett steg.
    let expr = parse(&c, "f(x) = a x^2");
    c.edit_input_with(f, expr, Sliders::Create).unwrap();
    assert_eq!(names(&c), ["f", "a"]);
    assert!(c.undo());
    assert_eq!(names(&c), ["f"]);
    assert_eq!(skolecas_expr::to_text(&c.definition_expr(f).unwrap()), "f(x) = x^2");
}
