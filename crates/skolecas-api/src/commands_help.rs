//! Kommandohjelp og autoforslag: ett register over alt som kan skrives inn, forslag mens brukeren
//! skriver, parameterhint, og hjelpetekster med kjørbare eksempler.
//!
//! Alle posisjoner i grensesnittet er i UTF-16-enheter, slik nettleseren teller dem.

use crate::wire::{arguments, reply};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_doc::Language;
use skolecas_expr::Message;
use skolecas_expr::msg;

use crate::Session;

mod complete;
mod localize;
mod python;
mod registry;
#[cfg(test)]
mod tests;

pub(crate) use complete::rename as rename_words;
pub use complete::{
    CommandAt, Completion, CompletionContext, SignatureHint, Suggestion, SuggestionKind,
};

/// Algebrafeltet.
const ALGEBRA: u8 = 1;
/// CAS-radene.
const CAS: u8 = 2;
/// Kalkulatoren.
const CALCULATOR: u8 = 4;
/// Regnearket.
const SHEET: u8 = 8;

/// Feltet det skrives i.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    #[default]
    Algebra,
    Cas,
    Calculator,
    Sheet,
}

impl Field {
    const EVERY: [Field; 4] = [Field::Algebra, Field::Cas, Field::Calculator, Field::Sheet];

    fn bit(self) -> u8 {
        match self {
            Field::Algebra => ALGEBRA,
            Field::Cas => CAS,
            Field::Calculator => CALCULATOR,
            Field::Sheet => SHEET,
        }
    }

    fn in_mask(mask: u8) -> Vec<Field> {
        Self::EVERY.into_iter().filter(|f| mask & f.bit() != 0).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Algebra,
    Functions,
    Geometry,
    Space,
    Statistics,
    Probability,
    Sheet,
    Cas,
    Lists,
    Text,
    /// Python-delappen. Oppføringene ligger utenfor registeret (se `python.rs`).
    Python,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Kommando med norsk navn og engelsk alias.
    Command,
    /// Innebygd matematisk funksjon.
    Function,
    Constant,
}

/// Én måte å skrive en kommando på.
struct Form {
    contexts: u8,
    /// Parameternavnene; `"…"` sist betyr at den kan ta flere.
    params: &'static [&'static str],
}

const MORE: &str = "…";

impl Form {
    fn variadic(&self) -> bool {
        self.params.last() == Some(&MORE)
    }

    fn named(&self) -> &'static [&'static str] {
        &self.params[..self.params.len() - usize::from(self.variadic())]
    }
}

struct Example {
    contexts: u8,
    /// Linjer i algebrafeltet som lager objektene eksempelet bruker.
    setup: &'static [&'static str],
    line: &'static str,
}

struct Entry {
    /// Det norske navnet først, så engelske og andre navn som foreslås og kan søkes på.
    names: &'static [&'static str],
    /// Skrivemåter motorene godtar, men som ikke foreslås.
    hidden: &'static [&'static str],
    category: Category,
    kind: Kind,
    forms: &'static [Form],
    /// Bokmål, nynorsk og engelsk.
    text: [&'static str; 3],
    examples: &'static [Example],
}

impl Entry {
    const fn new(
        kind: Kind,
        category: Category,
        names: &'static [&'static str],
        forms: &'static [Form],
        text: [&'static str; 3],
        examples: &'static [Example],
    ) -> Self {
        Entry { names, hidden: &[], category, kind, forms, text, examples }
    }

    const fn command(
        category: Category,
        names: &'static [&'static str],
        forms: &'static [Form],
        text: [&'static str; 3],
        examples: &'static [Example],
    ) -> Self {
        Self::new(Kind::Command, category, names, forms, text, examples)
    }

    const fn function(
        category: Category,
        names: &'static [&'static str],
        forms: &'static [Form],
        text: [&'static str; 3],
        examples: &'static [Example],
    ) -> Self {
        Self::new(Kind::Function, category, names, forms, text, examples)
    }

    const fn constant(
        category: Category,
        names: &'static [&'static str],
        forms: &'static [Form],
        text: [&'static str; 3],
        examples: &'static [Example],
    ) -> Self {
        Self::new(Kind::Constant, category, names, forms, text, examples)
    }

    const fn hidden(mut self, hidden: &'static [&'static str]) -> Self {
        self.hidden = hidden;
        self
    }

    fn name(&self) -> &'static str {
        self.names[0]
    }

    /// Navnet som settes inn for et grensesnitt på dette språket.
    fn preferred(&self, language: Language) -> &'static str {
        match (self.kind, language, self.names.get(1)) {
            // `Sum` heter det samme på engelsk; der er neste navn bare en annen skrivemåte.
            (Kind::Command, Language::En, Some(english))
                if !english.eq_ignore_ascii_case(self.name()) =>
            {
                english
            }
            _ => self.name(),
        }
    }

    fn description(&self, language: Language) -> &'static str {
        let text = self.text[language as usize];
        if text.is_empty() { self.text[0] } else { text }
    }

    #[cfg(test)]
    fn contexts(&self) -> u8 {
        self.forms.iter().fold(0, |mask, f| mask | f.contexts)
    }

    /// Skrivemåtene som foreslås og forklares i `field`. CAS-feltet er den eneste inntastingen i
    /// planet etter at Utforsk er fjernet (docs/en-flate.md), så en kommando uten egen CAS-form
    /// (`Sirkel`, `Midtpunkt`) foreslås der med formene fra algebrafeltet. Har kommandoen en
    /// CAS-form, gjelder bare den, som før.
    fn forms_in(&self, field: Field) -> Vec<&Form> {
        let own: Vec<&Form> = self.forms.iter().filter(|f| f.contexts & field.bit() != 0).collect();
        if !own.is_empty() || field != Field::Cas {
            return own;
        }
        self.forms.iter().filter(|f| f.contexts & ALGEBRA != 0).collect()
    }

    fn all_names(&self) -> impl Iterator<Item = &'static str> {
        self.names.iter().chain(self.hidden).copied()
    }
}

/// Er navnet (skrevet med små bokstaver) en innebygd kommando, funksjon eller konstant?
pub(crate) fn is_registered(folded: &str) -> bool {
    registry::ENTRIES.iter().any(|e| e.all_names().any(|n| n.to_lowercase() == folded))
}

/// Oppføringene som har dette navnet. Eksakt skrivemåte går foran; ellers ses det bort fra
/// store og små bokstaver.
fn find(name: &str) -> Vec<&'static Entry> {
    let mut exact: Vec<_> =
        registry::ENTRIES.iter().filter(|e| e.all_names().any(|n| n == name)).collect();
    if !exact.is_empty() {
        // Oppføringen som heter det, går foran dem der navnet er et alias.
        exact.sort_by_key(|e| e.name() != name);
        return exact;
    }
    let lower = name.to_lowercase();
    registry::ENTRIES.iter().filter(|e| e.all_names().any(|n| n.to_lowercase() == lower)).collect()
}

/// `Løs( <Likning>, <Variabel> )`, med plassen til hver parameter i UTF-16.
fn signature(name: &str, form: &Form, kind: Kind, language: Language) -> (String, Vec<[usize; 2]>) {
    if kind == Kind::Constant {
        return (name.to_owned(), Vec::new());
    }
    let mut label = format!("{name}( ");
    let mut places = Vec::new();
    let options = if form.variadic() {
        None
    } else {
        skolecas_expr::commands::options_after(name, form.params)
    };
    for (i, param) in form.params.iter().enumerate() {
        if options == Some(i) {
            label.push_str("; ");
        } else if i > 0 {
            label.push_str(", ");
        }
        let from = utf16(&label);
        if *param == MORE {
            label.push_str(MORE);
        } else {
            label.push('<');
            label.push_str(localize::param(param, language));
            label.push('>');
            places.push([from, utf16(&label)]);
        }
    }
    label.push_str(" )");
    (label, places)
}

fn utf16(text: &str) -> usize {
    text.encode_utf16().count()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureDto {
    pub label: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExampleDto {
    /// Nummeret til eksempelet i oppføringen.
    pub index: usize,
    pub line: String,
    /// Linjene i algebrafeltet som lager objektene eksempelet bruker.
    pub setup: Vec<String>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelpDto {
    /// Det norske navnet; nøkkelen til oppføringen.
    pub id: String,
    /// Navnet på grensesnittets språk.
    pub name: String,
    pub aliases: Vec<String>,
    pub category: Category,
    pub description: String,
    pub signatures: Vec<SignatureDto>,
    pub examples: Vec<ExampleDto>,
}

/// En del av listen i hjelpen som står for seg, utenom kategoriene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HelpGroup {
    /// «Mye brukt», øverst i den fulle listen.
    Common,
    /// Konstantene, til slutt.
    Constants,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelpItem {
    pub id: String,
    pub name: String,
    pub category: Category,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<HelpGroup>,
}

/// Et eksempel gjort klart til å settes inn.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedExample {
    pub line: String,
    pub field: Field,
    /// Linjene som ble lagt til i dokumentet.
    pub added: Vec<String>,
}

fn help_of(entry: &'static Entry, language: Language) -> HelpDto {
    let name = entry.preferred(language);
    HelpDto {
        id: entry.name().to_owned(),
        name: name.to_owned(),
        aliases: entry.names.iter().filter(|n| **n != name).map(|n| (*n).to_owned()).collect(),
        category: entry.category,
        description: entry.description(language).to_owned(),
        signatures: entry
            .forms
            .iter()
            .map(|form| SignatureDto {
                label: signature(name, form, entry.kind, language).0,
                fields: Field::in_mask(form.contexts),
            })
            .collect(),
        examples: entry
            .examples
            .iter()
            .enumerate()
            .map(|(index, e)| ExampleDto {
                index,
                line: localize::example(e.line, language).into_owned(),
                setup: e
                    .setup
                    .iter()
                    .map(|s| localize::example(s, language).into_owned())
                    .collect(),
                fields: Field::in_mask(e.contexts),
            })
            .collect(),
    }
}

/// Full hjelp for et navn (norsk, engelsk eller en annen godtatt skrivemåte). Noen navn har flere
/// betydninger, f.eks. `Normal`.
pub fn command_help(name: &str, language: Language) -> Vec<HelpDto> {
    if python::is_id(name) {
        return python::help(name, language);
    }
    find(name).into_iter().map(|e| help_of(e, language)).collect()
}

/// Gruppen en oppføring står i, og plassen i «Mye brukt».
type Place = (Option<HelpGroup>, usize);

/// Hvor oppføringen står uten søketekst; «Mye brukt» finnes bare i den fulle listen.
fn grouped(entry: &Entry, everything: bool) -> Place {
    let common = registry::COMMON.iter().position(|name| *name == entry.name());
    match common {
        Some(place) if everything => (Some(HelpGroup::Common), place),
        _ if entry.kind == Kind::Constant => (Some(HelpGroup::Constants), 0),
        _ => (None, 0),
    }
}

/// Søk i hjelpen, med de beste treffene først. Uten søketekst listes alt: i den fulle listen
/// «Mye brukt», så resten etter kategori og navn, og konstantene til slutt.
pub fn command_list(query: &str, category: Option<Category>, language: Language) -> Vec<HelpItem> {
    // Python-oppføringene vises bare når kategorien velges, aldri i den fulle listen.
    if category == Some(Category::Python) {
        return python::list(query, language);
    }
    let query = complete::fold(query.trim());
    let mut found: Vec<(u32, Place, &'static Entry)> = registry::ENTRIES
        .iter()
        .filter(|e| category.is_none_or(|c| e.category == c))
        .filter_map(|e| {
            let score = complete::search_score(e, &query, language)?;
            let place = match query.is_empty() {
                true => grouped(e, category.is_none()),
                false => (None, 0),
            };
            Some((score, place, e))
        })
        .collect();
    let order = |group: Option<HelpGroup>| match group {
        Some(HelpGroup::Common) => 0,
        None => 1,
        Some(HelpGroup::Constants) => 2,
    };
    found.sort_by(|(a, (g, i), x), (b, (h, j), y)| {
        b.cmp(a)
            .then_with(|| (order(*g), i).cmp(&(order(*h), j)))
            .then_with(|| x.category.cmp(&y.category))
            .then_with(|| complete::fold(x.name()).cmp(&complete::fold(y.name())))
    });
    found
        .into_iter()
        .map(|(_, (group, _), e)| HelpItem {
            id: e.name().to_owned(),
            name: e.preferred(language).to_owned(),
            category: e.category,
            description: e.description(language).to_owned(),
            group,
        })
        .collect()
}

impl Session {
    /// Forslag og parameterhint for teksten i et felt, med markøren etter `caret` UTF-16-enheter.
    pub fn complete(&self, text: &str, caret: usize, context: &CompletionContext) -> Completion {
        complete::complete(self, text, caret, context)
    }

    /// Gjør et eksempel klart: objektene det bruker lages (uten å røre dem brukeren har), og linjen
    /// som skal settes inn returneres.
    pub fn prepare_example(
        &mut self,
        id: &str,
        index: usize,
        field: Field,
        language: Language,
    ) -> Result<PreparedExample, Message> {
        let example = registry::ENTRIES
            .iter()
            .find(|e| e.name() == id)
            .and_then(|e| e.examples.get(index))
            .ok_or_else(|| msg!("help.unknownExample", name = id))?;
        // Eksempelet settes inn i feltet det ble hentet fra når det virker der.
        let field = if example.contexts & field.bit() != 0 {
            field
        } else {
            *Field::in_mask(example.contexts).first().ok_or_else(|| msg!("help.exampleUnusable"))?
        };
        let setup: Vec<_> = example.setup.iter().map(|s| localize::example(s, language)).collect();
        let setup: Vec<&str> = setup.iter().map(AsRef::as_ref).collect();
        let line = localize::example(example.line, language);
        let (setup, line) = complete::rename_taken(self, &setup, &line);
        let mut added = Vec::new();
        for input in setup {
            if let crate::InputResult::Error { error, .. } = self.eval_input(&input) {
                return Err(error.into());
            }
            added.push(input);
        }
        Ok(PreparedExample { line, field, added })
    }
}

#[derive(Deserialize)]
struct CompleteArgs {
    text: String,
    caret: usize,
    #[serde(default)]
    context: CompletionContext,
}

#[derive(Deserialize)]
struct Named {
    name: String,
    #[serde(default)]
    language: Language,
}

#[derive(Deserialize)]
struct ListArgs {
    #[serde(default)]
    query: String,
    category: Option<Category>,
    #[serde(default)]
    language: Language,
}

#[derive(Deserialize)]
struct AtArgs {
    text: String,
    caret: usize,
}

#[derive(Deserialize)]
struct ExampleArgs {
    id: String,
    index: usize,
    #[serde(default)]
    field: Field,
    #[serde(default)]
    language: Language,
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("help_")
}

/// `help_*`-kommandoene fra grensesnittet.
pub(crate) fn rpc(session: &mut Session, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "help_complete" => {
            let a: CompleteArgs = arguments(args)?;
            reply(session.complete(&a.text, a.caret, &a.context))
        }
        "help_command" => {
            let a: Named = arguments(args)?;
            reply(command_help(&a.name, a.language))
        }
        "help_list" => {
            let a: ListArgs = arguments(args)?;
            reply(command_list(&a.query, a.category, a.language))
        }
        "help_command_at" => {
            let a: AtArgs = arguments(args)?;
            reply(complete::command_at(&a.text, a.caret))
        }
        "help_example" => {
            let a: ExampleArgs = arguments(args)?;
            reply(session.prepare_example(&a.id, a.index, a.field, a.language)?)
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
