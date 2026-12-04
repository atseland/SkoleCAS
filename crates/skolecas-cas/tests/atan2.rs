//! `atan2(y, x)` regnes eksakt når fortegnene er kjent.

use skolecas_cas::simplify;
use skolecas_expr::{EmptyEnv, eval_f64, parse, to_text};

fn exact(text: &str) -> String {
    to_text(&simplify(&parse(text).unwrap()).unwrap())
}

#[test]
fn all_quadrants_and_axes() {
    for (call, expected) in [
        ("atan2(1, 1)", "π/4"),
        ("atan2(1, -1)", "3*π/4"),
        ("atan2(-1, -1)", "-3*π/4"),
        ("atan2(-1, 1)", "-π/4"),
        ("atan2(0, 2)", "0"),
        ("atan2(0, -2)", "π"),
        ("atan2(3, 0)", "π/2"),
        ("atan2(-3, 0)", "-π/2"),
        ("atan2(sqrt(3), 1)", "π/3"),
        ("atan2(1, -sqrt(3))", "5*π/6"),
        ("atan2(sqrt(2) - 2, 2 - sqrt(2))", "-π/4"),
    ] {
        assert_eq!(exact(call), exact(expected), "{call}");
    }
}

#[test]
fn the_exact_value_agrees_with_the_evaluator() {
    let points = ["-3", "-sqrt(2)", "-1/7", "0", "1/9", "2", "pi"];
    for y in points {
        for x in points {
            let call = parse(&format!("atan2({y}, {x})")).unwrap();
            let simple = simplify(&call).unwrap();
            let (a, b) =
                (eval_f64(&call, &EmptyEnv).unwrap(), eval_f64(&simple, &EmptyEnv).unwrap());
            assert!((a - b).abs() < 1e-12, "atan2({y}, {x}) = {}: {a} {b}", to_text(&simple));
        }
    }
}

/// Ukjente fortegn, origo og uendelige argumenter står som de er skrevet.
#[test]
fn what_has_no_known_direction_is_kept() {
    for call in ["atan2(y, 1)", "atan2(1, x)", "atan2(0, 0)", "atan2(inf, inf)"] {
        assert!(exact(call).starts_with("atan2("), "{call}: {}", exact(call));
    }
}
