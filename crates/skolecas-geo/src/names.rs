//! Navnene konstruksjonen kjenner igjen: for kommandohjelpen, leksikalanalysen og navnereglene.

use std::sync::{Arc, LazyLock};

use skolecas_expr::ParseContext;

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

// --- kommandonavn ---
/// Kommandonavnene i planet, rommet, den symbolske motoren og fordelingene, hver skrivemåte slik
/// motoren har registrert den. Dette er den ene kilden både leksikalanalysen og navnereglene
/// leser. Koordinatene (`x`) og `R2`, som også er en celle, er ikke med.
fn command_words() -> impl Iterator<Item = &'static str> {
    engine_command_names()
        .chain(skolecas_cas::command_names())
        .chain(skolecas_num::distribution_command_names())
        .filter(|n| n.chars().count() > 1 && n.chars().all(char::is_alphabetic))
}

static COMMANDS: LazyLock<Arc<ParseContext>> = LazyLock::new(|| {
    let mut ctx = ParseContext::new();
    command_words().for_each(|name| ctx.define_command(name));
    Arc::new(ctx)
});

/// En parserkontekst som kjenner kommandoene, til å legge objektnavnene oppå.
pub(crate) fn command_context() -> ParseContext {
    ParseContext::over(Arc::clone(&COMMANDS))
}

/// Er `written` en kommando, uansett store og små bokstaver?
pub(crate) fn is_command_in_any_case(written: &str) -> bool {
    COMMANDS.command_spelling(written).is_some()
}

/// Er `name` den registrerte skrivemåten av en kommando? Slike navn kan ikke objekter ha: lagrede
/// definisjoner skrives med dem, og må leses tilbake som kommandoer.
pub fn is_reserved_command_name(name: &str) -> bool {
    COMMANDS.command_spelling(name) == Some(name)
}
// --- /kommandonavn ---
