//! Navnene konstruksjonen kjenner igjen: for kommandohjelpen, leksikalanalysen og navnereglene.

use std::sync::{Arc, LazyLock};

use skolecas_expr::ParseContext;
use skolecas_expr::commands::{self, Owner};

/// Delene av kommandoregisteret geometrien tolker: konstruksjonskommandoene (i planet og
/// rommet), kurver og tekster, målefunksjoner og summer/følger, lister, vektorer, regresjon og
/// handlinger.
const GEOMETRY: [Owner; 13] = [
    Owner::Construction,
    Owner::Space,
    Owner::Surface,
    Owner::Curve,
    Owner::NumericOde,
    Owner::Text,
    Owner::Measure,
    Owner::Path,
    Owner::Series,
    Owner::List,
    Owner::Vector,
    Owner::Regression,
    Owner::Action,
];

/// Alle kommando- og målefunksjonsnavn geometrien tolker. CAS-kommandoene og fordelingene
/// listes av henholdsvis `skolecas_cas` og `skolecas_num`.
pub fn engine_command_names() -> impl Iterator<Item = &'static str> {
    GEOMETRY.into_iter().flat_map(commands::names)
}

/// Navnene en parserkontekst skal kjenne som funksjoner. Liste-, vektor- og regresjonskommandoene
/// og summene kjennes som kommandoer.
pub(crate) fn function_names() -> impl Iterator<Item = &'static str> {
    [
        Owner::Construction,
        Owner::Space,
        Owner::Surface,
        Owner::Curve,
        Owner::NumericOde,
        Owner::Text,
        Owner::Measure,
        Owner::Action,
        Owner::Distribution,
    ]
    .into_iter()
    .flat_map(commands::names)
}

/// Kommandonavnene i planet, rommet, den symbolske motoren og fordelingene, hver skrivemåte slik
/// motoren har registrert den. Dette er den ene kilden både leksikalanalysen og navnereglene
/// leser. Koordinatene (`x`) er ikke med, og navnene med siffer står i
/// [`numbered_command_names`].
fn command_words() -> impl Iterator<Item = &'static str> {
    engine_command_names()
        .chain(skolecas_cas::command_names())
        .chain(skolecas_num::distribution_command_names())
        .filter(|n| is_word(n))
}

/// Et ord uten siffer, eller bokstaver med siffer etter som ikke kan være et cellenavn (en
/// kolonne har høyst to bokstaver): `Kvartil1`, men ikke `R2`.
fn is_word(name: &str) -> bool {
    let letters = name.chars().take_while(|c| c.is_alphabetic()).count();
    let all = name.chars().count();
    all > 1
        && (letters == all
            || (letters > 2 && name.chars().skip(letters).all(|c| c.is_ascii_digit())))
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

/// Kommandonavnene med siffer (`R2`). De er også cellenavn, så de er ikke blant ordene over: de
/// kjennes bare slik de er registrert, og `r2` er brukerens eget navn.
pub(crate) fn numbered_command_names() -> impl Iterator<Item = &'static str> {
    engine_command_names().filter(|n| n.chars().any(|c| c.is_ascii_digit()) && !is_word(n))
}

/// Er `name` den registrerte skrivemåten av en kommando? Slike navn kan ikke objekter ha: lagrede
/// definisjoner skrives med dem, og må leses tilbake som kommandoer.
pub fn is_reserved_command_name(name: &str) -> bool {
    COMMANDS.command_spelling(name) == Some(name) || numbered_command_names().any(|n| n == name)
}
