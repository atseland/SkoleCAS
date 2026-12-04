//! Innebygde funksjoner, konstanter og nøkkelord.

use crate::Constant;

/// Funksjoner som kan brukes uten parentes (`sin x`) og med potens på navnet (`sin^2(x)`).
const ELEMENTARY: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "asin", "acos", "atan", "acot", "sinh", "cosh",
    "tanh", "asinh", "acosh", "atanh", "sqrt", "cbrt", "exp", "ln", "lg", "log", "log10", "log2",
    "abs",
];

/// Funksjoner som krever parentes.
const OTHER: &[&str] = &[
    "atan2",
    "root",
    "floor",
    "ceil",
    "round",
    "sign",
    "min",
    "max",
    "gcd",
    "lcm",
    "nCr",
    "nPr",
    "binom",
    "factorial",
    "mod",
    "sum",
    "product",
    "If",
];

const ALIASES: &[(&str, &str)] = &[
    ("arcsin", "asin"),
    ("arccos", "acos"),
    ("arctan", "atan"),
    ("fakultet", "factorial"),
    ("if", "If"),
    ("Hvis", "If"),
];

/// Navn som gjenkjennes også inne i et ord (`xsin(x)`, `pix`).
pub(crate) const EMBEDDED: &[&str] = &[
    "arcsin", "arccos", "arctan", "asinh", "acosh", "atanh", "log10", "asin", "acos", "atan",
    "sinh", "cosh", "tanh", "sqrt", "log2", "sin", "cos", "tan", "cot", "sec", "csc", "exp", "log",
    "ln", "lg", "pi",
];

/// Bokstaver som gir multiplikasjon, ikke funksjonskall, foran `(`.
pub(crate) const FACTOR_LETTERS: &str = "abcdkmntxyz";

/// Variabler som aldri blir tilordnet med `=`.
pub(crate) const COORDINATES: &[&str] = &["x", "y", "z"];

const GREEK_NAMES: &[(&str, char)] = &[
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("theta", 'θ'),
    ("lambda", 'λ'),
    ("mu", 'μ'),
    ("rho", 'ρ'),
    ("sigma", 'σ'),
    ("tau", 'τ'),
    ("phi", 'φ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    ("Gamma", 'Γ'),
    ("Delta", 'Δ'),
    ("Theta", 'Θ'),
    ("Lambda", 'Λ'),
    ("Sigma", 'Σ'),
    ("Phi", 'Φ'),
    ("Psi", 'Ψ'),
    ("Omega", 'Ω'),
];

/// Kanonisk navn på en innebygd funksjon.
pub(crate) fn canonical(name: &str) -> Option<&'static str> {
    if let Some((_, to)) = ALIASES.iter().find(|(from, _)| *from == name) {
        return Some(to);
    }
    ELEMENTARY.iter().chain(OTHER).find(|n| **n == name).copied()
}

/// Kanonisk navn på den innebygde funksjonen med disse bokstavene, uansett store og små.
pub(crate) fn canonical_in_any_case(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    if let Some((_, to)) = ALIASES.iter().find(|(from, _)| from.to_lowercase() == lower) {
        return Some(to);
    }
    ELEMENTARY.iter().chain(OTHER).find(|n| n.to_lowercase() == lower).copied()
}

/// Er navnet en innebygd funksjon (eller et alias for en)?
pub fn is_builtin_function(name: &str) -> bool {
    canonical(name).is_some()
}

pub(crate) fn is_elementary(name: &str) -> bool {
    ELEMENTARY.contains(&name)
}

/// Funksjonene som tar en vinkel.
const OF_ANGLE: &[&str] = &["sin", "cos", "tan", "cot", "sec", "csc"];

/// Funksjonene som gir en vinkel.
const TO_ANGLE: &[&str] = &["asin", "acos", "atan", "acot", "atan2"];

/// Tar den innebygde funksjonen (med kanonisk navn) en vinkel som argument? Da avgjør
/// vinkelenheten hva argumentet betyr.
pub fn takes_angle(name: &str) -> bool {
    OF_ANGLE.contains(&name)
}

/// Gir den innebygde funksjonen (med kanonisk navn) en vinkel? Da avgjør vinkelenheten hvordan
/// svaret måles.
pub fn gives_angle(name: &str) -> bool {
    TO_ANGLE.contains(&name)
}

pub(crate) fn inverse_trig(name: &str) -> Option<&'static str> {
    Some(match name {
        "sin" => "asin",
        "cos" => "acos",
        "tan" => "atan",
        "cot" => "acot",
        "sinh" => "asinh",
        "cosh" => "acosh",
        "tanh" => "atanh",
        _ => return None,
    })
}

const CONSTANTS: &[(&str, Constant)] = &[
    ("pi", Constant::Pi),
    ("e", Constant::E),
    ("i", Constant::I),
    ("inf", Constant::Infinity),
    ("infinity", Constant::Infinity),
    ("uendelig", Constant::Infinity),
];

pub(crate) fn constant(name: &str) -> Option<Constant> {
    CONSTANTS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// Navnene på de innebygde funksjonene og aliasene deres, for kommandohjelpen.
pub fn builtin_function_names() -> impl Iterator<Item = &'static str> {
    ELEMENTARY.iter().chain(OTHER).copied().chain(ALIASES.iter().map(|(from, _)| *from))
}

/// Navnene på konstantene, for kommandohjelpen.
pub fn constant_names() -> impl Iterator<Item = &'static str> {
    CONSTANTS.iter().map(|(n, _)| *n)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keyword {
    And,
    Or,
    Not,
}

pub(crate) fn keyword(name: &str) -> Option<Keyword> {
    Some(match name {
        "and" | "og" => Keyword::And,
        "or" | "eller" => Keyword::Or,
        "not" | "ikke" => Keyword::Not,
        _ => return None,
    })
}

pub(crate) fn greek_by_name(name: &str) -> Option<char> {
    GREEK_NAMES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

pub(crate) fn greek_latex(c: char) -> Option<&'static str> {
    GREEK_NAMES.iter().find(|(_, g)| *g == c).map(|(n, _)| *n)
}

/// Navn som har en fast betydning og derfor ikke kan defineres av brukeren.
pub(crate) fn is_reserved(name: &str) -> bool {
    canonical(name).is_some()
        || constant(name).is_some()
        || keyword(name).is_some()
        || greek_by_name(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angle_functions_are_builtins_with_one_role() {
        for name in OF_ANGLE.iter().chain(TO_ANGLE) {
            assert_eq!(canonical(name), Some(*name));
            assert!(takes_angle(name) != gives_angle(name), "{name}");
        }
        // Hyperbolske funksjoner har ingen vinkel.
        assert!(!takes_angle("sinh") && !gives_angle("asinh"));
        // De omvendte funksjonene parseren lager (`sin^-1`) har den motsatte rollen.
        for name in OF_ANGLE {
            assert!(inverse_trig(name).is_none_or(gives_angle), "{name}");
        }
    }
}
