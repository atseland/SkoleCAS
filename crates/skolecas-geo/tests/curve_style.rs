//! Farge og strek etter tur for innskrevne kurver.

use skolecas_geo::{Construction, Dash, ObjectId};

fn input(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn look(c: &Construction, id: ObjectId) -> (String, Dash) {
    let s = &c.get(id).unwrap().style;
    (s.color.clone(), s.look.dash)
}

#[test]
fn a_new_curve_takes_the_first_free_style_after_a_deletion() {
    let mut c = Construction::new();
    let a = input(&mut c, "f(x) = x");
    let b = input(&mut c, "g(x) = 2x");
    let third = input(&mut c, "h(x) = 3x");
    let kept = [look(&c, b), look(&c, third)];
    let freed = look(&c, a);
    c.delete(a).unwrap();
    let n = input(&mut c, "k(x) = 4x");
    let new = look(&c, n);
    assert_eq!(new, freed);
    assert!(!kept.contains(&new));
}

#[test]
fn typed_conics_share_the_curve_rotation() {
    let mut c = Construction::new();
    let f = input(&mut c, "f(x) = x^2");
    let circle = input(&mut c, "x^2 + y^2 = 4");
    assert_ne!(look(&c, f), look(&c, circle));
}

#[test]
fn a_copy_and_the_next_curve_differ() {
    let mut c = Construction::new();
    let f = input(&mut c, "f(x) = x");
    let copy = c.duplicate(f).unwrap();
    let next = input(&mut c, "p(x) = 2x");
    let styles = [look(&c, f), look(&c, copy), look(&c, next)];
    assert_ne!(styles[0], styles[1]);
    assert_ne!(styles[0], styles[2]);
    assert_ne!(styles[1], styles[2]);
}

#[test]
fn redefining_to_an_inequality_drops_the_automatic_dash() {
    let mut c = Construction::new();
    let _first = input(&mut c, "f(x) = x");
    let g = input(&mut c, "g(x) = 2x");
    assert_eq!(look(&c, g).1, Dash::Dashed);
    let expr = c.parse("x + y <= 1").unwrap();
    c.edit_input(g, expr).unwrap();
    assert_eq!(look(&c, g).1, Dash::Auto);
}
