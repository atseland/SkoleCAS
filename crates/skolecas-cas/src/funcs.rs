//! Egenskaper ved innebygde funksjoner som flere deler av motoren spør om. Definisjonsmengden
//! står i [`crate::constraint::function_conditions`].

/// De trigonometriske funksjonene (periodiske, med vinkel som argument).
pub(crate) const TRIG: [&str; 6] = ["sin", "cos", "tan", "cot", "sec", "csc"];

pub(crate) fn is_trig(name: &str) -> bool {
    TRIG.contains(&name)
}

/// Funksjoner med sprang.
pub(crate) fn has_jumps(name: &str) -> bool {
    matches!(name, "floor" | "ceil" | "round" | "sign" | "mod" | "If")
}
