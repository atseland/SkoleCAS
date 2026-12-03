//! Navnene konstruksjonen kjenner igjen, for kommandohjelpen.

/// Alle kommando- og målefunksjonsnavn geometrien tolker: konstruksjonskommandoene (i planet og
/// rommet), kurver og tekster, målefunksjoner og summer/følger. CAS-kommandoene og fordelingene
/// listes av henholdsvis `skolecas_cas` og `skolecas_num`.
pub fn engine_command_names() -> impl Iterator<Item = &'static str> {
    crate::command::command_names()
        .chain(crate::expression::CURVE)
        // --- ode ---
        .chain(crate::ode::names())
        .chain(crate::expression::TEXT)
        .chain(crate::expression::hook_names())
        .chain(crate::symbolic::series_names())
        // --- lists ---
        .chain(list_names())
        // --- dynamics ---
        .chain(crate::actions::names())
}

// --- lists ---
/// Liste-, vektor- og regresjonskommandoene.
pub(crate) fn list_names() -> impl Iterator<Item = &'static str> {
    crate::lists::names().chain(crate::vectors::names()).chain(crate::fit::names())
}
