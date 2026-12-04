//! `Vinkel` av tallpar skrevet rett ut, regnet av den symbolske motoren.

use skolecas_expr::{EmptyEnv, Expr, eval_f64, parse, to_text};
use skolecas_geo::angles;
use skolecas_geo::symbolic::{Binding, Lookup, evaluate};
use skolecas_geo::{Construction, ObjectKind};

struct Nothing;

impl Lookup for Nothing {
    fn binding(&self, _: &str) -> Option<Binding> {
        None
    }
}

fn answer(expr: &Expr) -> Expr {
    evaluate(expr, &Nothing).unwrap_or_else(|e| panic!("{}: {e}", to_text(expr)))
}

/// Svaret i radianer, og slik det leses i gradmodus.
fn both(text: &str) -> (String, String) {
    let expr = parse(text).unwrap();
    let radians = to_text(&answer(&expr));
    let asked = angles::radian_form(&expr);
    let degrees = angles::read_back(true, &asked, &answer(&asked));
    (radians, to_text(&degrees))
}

#[test]
fn the_angle_of_written_pairs_is_exact() {
    for (text, radians, degrees) in [
        ("Vinkel((1, 0), (0, 1))", "π/2", "90"),
        ("Angle((0, 1), (1, 0))", "π/2", "90"),
        ("Vinkel((1, 0), (1, 1))", "π/4", "45"),
        ("Vinkel((1, 0), (-1, 0))", "π", "180"),
        ("2 Vinkel((1, 0), (0, 1))", "π", "180"),
        // Tre punkter: mot urviseren fra det første til det siste, som i geometrien.
        ("Vinkel((1, 0), (0, 0), (0, 1))", "π/2", "90"),
        ("Vinkel((0, 1), (0, 0), (1, 0))", "3*π/2", "270"),
        ("Vinkel((2, 1), (1, 1), (3, 1))", "0", "0"),
    ] {
        let expected = |t: &str| to_text(&answer(&parse(t).unwrap()));
        assert_eq!(both(text), (expected(radians), degrees.to_owned()), "{text}");
    }
}

#[test]
fn the_question_is_shown_as_it_was_written() {
    let written = parse("Vinkel((1, 0), (0, 1))").unwrap();
    assert_eq!(angles::degree_form(&angles::radian_form(&written)), written);
}

#[test]
fn a_zero_vector_has_no_angle() {
    let found = evaluate(&parse("Vinkel((0, 0), (0, 1))").unwrap(), &Nothing);
    assert!(
        found.as_ref().map_or(true, |e| eval_f64(e, &EmptyEnv).map_or(true, |v| !v.is_finite())),
        "{found:?}"
    );
}

/// Inne i et symbolsk uttrykk i algebrafeltet gir vinkelen det samme i begge vinkelenheter.
#[test]
fn symbolic_objects_use_the_same_angle() {
    for (degrees, expected) in [(false, std::f64::consts::PI), (true, 180.0)] {
        let mut c = Construction::new();
        c.set_degrees(degrees);
        for line in ["f(x) = x^2", "a = f'(1) + 0 + Vinkel((1, 0), (-1, 0)) - 2"] {
            let expr = c.parse(line).unwrap();
            c.input(expr).unwrap();
        }
        let a = c.get(c.find("a").unwrap()).unwrap();
        assert_eq!(a.kind, ObjectKind::Number);
        let found = a.value.as_number().unwrap();
        assert!((found - expected).abs() < 1e-9, "{degrees}: {found}");
    }
}
