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

/// CAS-kommandoer skrevet med små bokstaver. Foran `(` leses de som kall, ikke som et produkt av
/// bokstaver. (Med stor forbokstav er alle ord hele navn fra før.)
pub(crate) const COMMAND_WORDS: &[&str] = &[
    "forenkle",
    "simplify",
    // --- ode ---
    "løsode",
    "losode",
    "solveode",
    // --- /ode ---
    "utvid",
    "expand",
    "faktoriser",
    "factor",
    "løs",
    "los",
    "solve",
    "kløs",
    "klos",
    "csolve",
    "nløs",
    "nlos",
    "nsolve",
    "deriver",
    "derivert",
    "derivative",
    "integral",
    "integrer",
    "integrate",
    "substituer",
    "substitute",
    "nullpunkt",
    "ekstremalpunkt",
    "extremum",
    "vendepunkt",
    "inflectionpoint",
    "tangent",
    "grense",
    "grenseverdi",
    "limit",
    "numerisk",
    "numeric",
    "tilnærm",
    "delbrøk",
    "partialfractions",
    "summer",
    "produkt",
    "rekke",
    "determinant",
    "invers",
    "transponer",
    "rang",
    "trappeform",
    "identitet",
    "taylor",
    "taylorpolynom",
    "prosent",
    "vekstfaktor",
    "prosentendring",
    // --- kommandonavn ---
    "series",
    "inverse",
    "transpose",
    "rank",
    "rref",
    "reducedrowechelon",
    "reducedrowechelonform",
    "identity",
    "taylorpolynomial",
    "percent",
    "percentchange",
    "percentfromfactor",
    "prosentfravekstfaktor",
    "growthfactor",
    "arithmeticsum",
    "arithmeticterm",
    "aritmetiskledd",
    "aritmetisksum",
    "geometricsum",
    "geometricterm",
    "geometriskledd",
    "geometrisksum",
    // --- /kommandonavn ---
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

// --- kommandonavn ---
/// Kanonisk navn på den innebygde funksjonen med disse bokstavene, uansett store og små.
pub(crate) fn canonical_in_any_case(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    if let Some((_, to)) = ALIASES.iter().find(|(from, _)| from.to_lowercase() == lower) {
        return Some(to);
    }
    ELEMENTARY.iter().chain(OTHER).find(|n| n.to_lowercase() == lower).copied()
}
// --- /kommandonavn ---

/// Er navnet en innebygd funksjon (eller et alias for en)?
pub fn is_builtin_function(name: &str) -> bool {
    canonical(name).is_some()
}

pub(crate) fn is_elementary(name: &str) -> bool {
    ELEMENTARY.contains(&name)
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

pub(crate) fn is_greek(c: char) -> bool {
    ('\u{0370}'..='\u{03FF}').contains(&c) && c.is_alphabetic()
}

/// Navn som har en fast betydning og derfor ikke kan defineres av brukeren.
pub(crate) fn is_reserved(name: &str) -> bool {
    canonical(name).is_some()
        || constant(name).is_some()
        || keyword(name).is_some()
        || greek_by_name(name).is_some()
}
