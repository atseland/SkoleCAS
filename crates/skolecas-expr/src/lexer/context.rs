//! Navnene som alt er definert, og som styrer hvordan en tekst deles i ord.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Navn som allerede er definert, og som derfor leses som hele ord.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParseContext {
    /// Delte navn under de egne; egne definisjoner går foran.
    base: Option<Arc<ParseContext>>,
    functions: BTreeSet<String>,
    variables: BTreeSet<String>,
    /// Variabler som er punkter/vektorer: `x(A)`, `y(A)`, `z(A)` blir koordinatkall.
    points: BTreeSet<String>,
    /// Navn som er kall foran en parentes, også når de ellers er variabler.
    calls: BTreeSet<String>,
    /// Navn av typen `K0` og `N_0` foran en parentes er produkter når de ikke er funksjoner.
    numbered_products: bool,
    /// Kommandoenes registrerte skrivemåter.
    commands: BTreeSet<String>,
    /// Skrivemåten et navn i annen skrivemåte får, etter navnet med små bokstaver.
    folded_commands: BTreeMap<String, String>,
}

impl ParseContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// En kontekst som ser alle navnene i `base` uten å kopiere dem, og kan få egne i tillegg.
    pub fn over(base: Arc<ParseContext>) -> Self {
        ParseContext { base: Some(base), ..Self::default() }
    }

    /// Registrer en funksjon: `navn(` blir et kall.
    pub fn define_function(&mut self, name: impl Into<String>) {
        let name = name.into();
        // Et tomt navn ville passet overalt uten å bruke opp noe av teksten.
        if name.is_empty() {
            return;
        }
        self.variables.remove(&name);
        self.functions.insert(name);
    }

    /// Registrer en kommando som også er et cellenavn (`R2`): `navn(` er alltid et kall, også
    /// når navnet etterpå defineres som variabel for cellen.
    pub fn define_cell_command(&mut self, name: impl Into<String>) {
        let name = name.into();
        self.define_function(name.clone());
        self.calls.insert(name);
    }

    pub(super) fn is_cell_command(&self, name: &str) -> bool {
        self.calls.contains(name) || self.base.as_ref().is_some_and(|b| b.is_cell_command(name))
    }

    /// Registrer et objekt eller en variabel: `navn(` blir multiplikasjon.
    pub fn define_variable(&mut self, name: impl Into<String>) {
        let name = name.into();
        if name.is_empty() {
            return;
        }
        self.functions.remove(&name);
        self.variables.insert(name);
    }

    /// Registrer et punkt eller en vektor (også en variabel): `x(A)` blir kallet `x(A)`,
    /// mens `x(x + 1)` og `x(a)` for et tall `a` fortsatt er multiplikasjon.
    pub fn define_point(&mut self, name: impl Into<String>) {
        let name = name.into();
        self.define_variable(name.clone());
        self.points.insert(name);
    }

    /// Registrer en kommando. Foran `(` leses navnet uten hensyn til store og små bokstaver, og
    /// kallet får den registrerte skrivemåten. Brukerens egne navn går foran.
    pub fn define_command(&mut self, name: impl Into<String>) {
        let name = name.into();
        let capital = |s: &str| s.starts_with(char::is_uppercase);
        let lower = name.to_lowercase();
        if self.folded_commands.get(&lower).is_none_or(|old| !capital(old) && capital(&name)) {
            self.folded_commands.insert(lower, name.clone());
        }
        self.commands.insert(name);
    }

    /// Den registrerte skrivemåten av kommandoen `written` står for: den skrevne når den er
    /// registrert, ellers den med de samme bokstavene.
    pub fn command_spelling(&self, written: &str) -> Option<&str> {
        self.exact_command(written).or_else(|| self.folded_command(&written.to_lowercase()))
    }

    /// Er noen kommandoer registrert? Uten dem leses navnene bare slik de står.
    pub(super) fn knows_commands(&self) -> bool {
        !self.commands.is_empty() || self.base.as_ref().is_some_and(|b| b.knows_commands())
    }

    fn exact_command(&self, written: &str) -> Option<&str> {
        self.commands
            .get(written)
            .map(String::as_str)
            .or_else(|| self.base.as_ref()?.exact_command(written))
    }

    fn folded_command(&self, lower: &str) -> Option<&str> {
        self.folded_commands
            .get(lower)
            .map(String::as_str)
            .or_else(|| self.base.as_ref()?.folded_command(lower))
    }

    /// Les en bokstav med tall foran en parentes, som `K0 (1 + r)`, som et produkt når navnet
    /// ikke er en definert funksjon.
    pub fn read_numbered_names_as_factors(&mut self) {
        self.numbered_products = true;
    }

    pub(super) fn numbered_products(&self) -> bool {
        self.numbered_products || self.base.as_ref().is_some_and(|b| b.numbered_products())
    }

    pub fn is_point(&self, name: &str) -> bool {
        self.points.contains(name) || self.base.as_ref().is_some_and(|b| b.is_point(name))
    }

    pub fn is_function(&self, name: &str) -> bool {
        self.functions.contains(name)
            || !self.variables.contains(name)
                && self.base.as_ref().is_some_and(|b| b.is_function(name))
    }

    pub fn is_variable(&self, name: &str) -> bool {
        self.variables.contains(name)
            || !self.functions.contains(name)
                && self.base.as_ref().is_some_and(|b| b.is_variable(name))
    }

    pub(super) fn names(&self) -> Box<dyn Iterator<Item = &String> + '_> {
        let own = self.functions.iter().chain(&self.variables);
        match &self.base {
            Some(base) => Box::new(own.chain(base.names())),
            None => Box::new(own),
        }
    }
}
