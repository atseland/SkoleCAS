//! Navnene konstruksjonen kjenner igjen, for kommandohjelpen.

/// Alle kommando- og målefunksjonsnavn geometrien tolker: konstruksjonskommandoene (i planet og
/// rommet), kurver og tekster, målefunksjoner og summer/følger. CAS-kommandoene og fordelingene
/// listes av henholdsvis `skolecas_cas` og `skolecas_num`.
pub fn engine_command_names() -> impl Iterator<Item = &'static str> {
    crate::command::command_names()
        .chain(crate::expression::CURVE)
        .chain(crate::expression::TEXT)
        .chain(crate::expression::hook_names())
        .chain(crate::symbolic::series_names())
        // --- lists ---
        .chain(list_names())
}

// --- lists ---
/// Liste-, vektor- og regresjonskommandoene. De innebygde funksjonene (`sum`, `max`) kjenner
/// parseren fra før.
pub(crate) fn list_names() -> impl Iterator<Item = &'static str> {
    crate::lists::names()
        .chain(crate::vectors::names())
        .chain(crate::fit::names())
        .filter(|name| !skolecas_expr::is_builtin_function(name))
}
