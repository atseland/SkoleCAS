//! Automatiske navn og navneregler.

use skolecas_expr::{Expr, ParseContext, parse_with};

use crate::command::is_command;
use crate::expression::{CURVE, is_hook};
use crate::{GeoError, ObjectKind};

const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// Små bokstaver uten dem som har fast betydning (`e`, `i`, `x`, `y`, `z`).
const LOWER: &str = "abcdfghjklmnopqrstuvw";
const GREEK: &str = "αβγδεζηθικλμνξρστφχψω";
const VECTORS: &str = "uvw";

/// Det første ledige navnet for en objekttype.
pub(crate) fn auto_name(kind: ObjectKind, taken: impl Fn(&str) -> bool) -> String {
    let (letters, from) = match kind {
        ObjectKind::Point => (UPPER, 'A'),
        ObjectKind::Line | ObjectKind::Ray | ObjectKind::Function => (LOWER, 'f'),
        ObjectKind::Segment => (LOWER, 'a'),
        ObjectKind::Circle => (LOWER, 'c'),
        // --- conic ---
        ObjectKind::Conic => (LOWER, 'c'),
        ObjectKind::Vector => (VECTORS, 'u'),
        ObjectKind::Number | ObjectKind::Angle => (GREEK, 'α'),
        ObjectKind::Polygon => return numbered("poly", taken),
        ObjectKind::Equation => return numbered("eq", taken),
        ObjectKind::Inequality => return numbered("ul", taken),
        ObjectKind::Curve => return numbered("kurve", taken),
        ObjectKind::List => return numbered("liste", taken),
        // --- matrix ---
        ObjectKind::Matrix => return numbered("matrise", taken),
        ObjectKind::Text => return numbered("tekst", taken),
        // --- 3d ---
        ObjectKind::Point3 => (UPPER, 'A'),
        ObjectKind::Line3 => (LOWER, 'g'),
        ObjectKind::Segment3 => (LOWER, 'a'),
        ObjectKind::Circle3 => (LOWER, 'c'),
        ObjectKind::Vector3 => (VECTORS, 'u'),
        ObjectKind::Plane => return numbered("plan", taken),
        ObjectKind::Sphere => return numbered("kule", taken),
        ObjectKind::Polygon3 => return numbered("poly", taken),
        ObjectKind::Solid => return numbered("figur", taken),
        ObjectKind::Surface => return numbered("flate", taken),
        ObjectKind::Curve3 => return numbered("romkurve", taken),
        // --- locus ---
        ObjectKind::Locus => return numbered("sted", taken),
        // --- dynamics ---
        ObjectKind::Arc => (LOWER, 'c'),
        ObjectKind::Sector => return numbered("sektor", taken),
    };
    let pool: Vec<char> = letters.chars().skip_while(|c| *c != from).collect();
    (0usize..)
        .flat_map(|round| {
            pool.iter().map(move |c| match round {
                0 => c.to_string(),
                n => format!("{c}_{n}"),
            })
        })
        .find(|s| !taken(s))
        .expect("uendelig mange navn")
}

/// Navnet et inntastet tall uten navn får: en latinsk bokstav.
pub(crate) fn typed_number_name(taken: impl Fn(&str) -> bool) -> String {
    auto_name(ObjectKind::Segment, taken)
}

fn numbered(prefix: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..).map(|n| format!("{prefix}{n}")).find(|s| !taken(s)).expect("uendelig mange navn")
}

// --- kommandonavn ---
/// Hvorfor [`is_valid_name`] avviste navnet.
pub(crate) fn name_error(name: &str) -> GeoError {
    let owned = name.to_owned();
    if crate::names::is_reserved_command_name(name) {
        GeoError::ReservedName(owned)
    } else {
        GeoError::InvalidName(owned)
    }
}
// --- /kommandonavn ---

/// Kan brukeren gi et objekt dette navnet?
pub(crate) fn is_valid_name(name: &str) -> bool {
    const RESERVED: &[&str] = &[
        "x", "y", "z", "e", "i", "pi", "π", "inf", "infinity", "uendelig", "and", "og", "or",
        "eller", "not", "ikke",
    ];
    let starts_with_letter = name.chars().next().is_some_and(char::is_alphabetic);
    if !starts_with_letter
        || RESERVED.contains(&name)
        || is_hook(name)
        || is_command(name)
        // --- dynamics ---
        || crate::actions::is_action(name)
        // --- 3d ---
        || crate::space::is_command_name(name)
        || CURVE.contains(&name)
        // --- ode ---
        || crate::ode::names().any(|n| n == name)
        || skolecas_expr::is_builtin_function(name)
        // --- kommandonavn --- liste-, regresjons-, fordelings- og CAS-kommandoene.
        || crate::names::is_reserved_command_name(name)
    {
        return false;
    }
    // Navnet må leses tilbake som nøyaktig ett symbol.
    let mut ctx = ParseContext::new();
    ctx.define_variable(name);
    matches!(parse_with(name, &ctx), Ok(Expr::Symbol(s)) if s == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pools_wrap_with_subscripts() {
        let mut used: Vec<String> = Vec::new();
        for _ in 0..28 {
            let n = auto_name(ObjectKind::Point, |s| used.iter().any(|u| u == s));
            used.push(n);
        }
        assert_eq!(used[0], "A");
        assert_eq!(used[25], "Z");
        assert_eq!(used[26], "A_1");
        assert_eq!(used[27], "B_1");
    }

    #[test]
    fn every_auto_name_is_valid() {
        for kind in [
            ObjectKind::Point,
            ObjectKind::Line,
            ObjectKind::Segment,
            ObjectKind::Circle,
            ObjectKind::Vector,
            ObjectKind::Number,
            ObjectKind::Angle,
            ObjectKind::Polygon,
            ObjectKind::Equation,
            ObjectKind::Inequality,
            ObjectKind::Curve,
            ObjectKind::List,
            ObjectKind::Text,
            // --- 3d ---
            ObjectKind::Point3,
            ObjectKind::Vector3,
            ObjectKind::Line3,
            ObjectKind::Segment3,
            ObjectKind::Plane,
            ObjectKind::Sphere,
            ObjectKind::Circle3,
            ObjectKind::Polygon3,
            ObjectKind::Solid,
            ObjectKind::Surface,
            ObjectKind::Curve3,
            // --- conic ---
            ObjectKind::Conic,
            // --- matrix ---
            ObjectKind::Matrix,
            // --- locus ---
            ObjectKind::Locus,
            // --- dynamics ---
            ObjectKind::Arc,
            ObjectKind::Sector,
        ] {
            let mut used: Vec<String> = Vec::new();
            for _ in 0..60 {
                let n = auto_name(kind, |s| used.iter().any(|u| u == s));
                assert!(is_valid_name(&n), "{n}");
                used.push(n);
            }
        }
    }

    #[test]
    fn reserved_names() {
        for bad in ["", "x", "e", "pi", "sin", "Distance", "2a", "a b", "a+b"] {
            assert!(!is_valid_name(bad), "{bad}");
        }
        for good in ["A", "r", "A'", "A_1", "radius", "α", "poly1"] {
            assert!(is_valid_name(good), "{good}");
        }
    }
}
