//! Konstruksjonen på lagringsform: hvert objekt som tekst og verktøydefinisjon, gjenskapt ved å
//! spille av objektene i avhengighetsrekkefølge.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::collections::BTreeSet;

use skolecas_expr::{Expr, ParseContext, parse_stored, to_text};

use crate::command::{self, EXPRESSION};
use crate::construction::{TextRow, define_cell_commands, parse_context};
use crate::{
    Construction, Dimension, GeoError, NameRepairs, ObjectId, ObjectKind, SliderSpec, Style,
};

/// Ett objekt slik det lagres.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Plassen i opprettelsesrekkefølgen, fra 1; blir id-en ved lasting.
    pub order: u64,
    pub name: String,
    pub kind: ObjectKind,
    /// Definisjonen som tekst. For uttrykk er den hele definisjonen.
    pub definition: String,
    /// Variantnavnet i verktøydefinisjonen, f.eks. `Midpoint`.
    pub tool: String,
    /// Argumentene til verktøyet som tekst; tomt for uttrykk.
    pub args: Vec<String>,
    pub style: Style,
    pub auxiliary: bool,
    pub slider: Option<SliderSpec>,
}

fn broken(name: &str, reason: Message) -> LoadError {
    LoadError { name: name.to_owned(), reason }
}

/// Alle navnene må være kjent før noe tolkes, så de leses som hele ord.
fn reading_context(records: &[Record]) -> Result<ParseContext, LoadError> {
    if let Some(at) = records.iter().position(|r| r.name.trim().is_empty()) {
        return Err(broken(&format!("#{}", at + 1), msg!("geo.recordUnnamed")));
    }
    let mut ctx = parse_context(records.iter().map(|r| (r.name.as_str(), r.kind)));
    // Lagret tekst har alltid `*` i produkter, så `R2(` er kommandoen selv om en celle heter R2.
    define_cell_commands(&mut ctx);
    Ok(ctx)
}

/// En lagret tekst fra objektet `name`.
fn read_text(ctx: &ParseContext, name: &str, text: &str) -> Result<Expr, LoadError> {
    // Konteksten har alle navnene i filen; den kopieres bare når teksten kan inneholde en
    // cellereferanse.
    let own;
    let ctx = match crate::sheet::may_use_cells(text) {
        true => {
            let mut copy = ctx.clone();
            crate::sheet::define_cells(&mut copy, text);
            own = copy;
            &own
        }
        false => ctx,
    };
    parse_stored(text, ctx).map_err(|e| broken(name, e.message))
}

/// Er posten et uttrykk, og ikke et verktøy med argumenter?
fn is_expression(record: &Record) -> bool {
    record.tool.is_empty() || record.tool == EXPRESSION
}

/// Et lagret objekt som ikke lot seg gjenskape.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadError {
    pub name: String,
    pub reason: Message,
}

impl LoadError {
    pub fn message(&self) -> Message {
        msg!("geo.load", name = &self.name, reason = self.reason.clone())
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for LoadError {}

impl Construction {
    /// Kan tekstene i postene leses igjen? Sjekkes før et dokument skrives, så det aldri lagres
    /// noe som ikke kan åpnes.
    pub fn check_records(records: &[Record]) -> Result<(), LoadError> {
        let ctx = reading_context(records)?;
        for record in records {
            if is_expression(record) {
                read_text(&ctx, &record.name, &record.definition)?;
            } else {
                for arg in &record.args {
                    read_text(&ctx, &record.name, arg)?;
                }
            }
        }
        Ok(())
    }

    /// Objektene i avhengighetsrekkefølge: hvert objekt står etter dem det bygger på.
    pub fn export(&self) -> Result<Vec<Record>, GeoError> {
        let ranks: Vec<ObjectId> = self.objects().map(|o| o.id).collect();
        self.topological_order()
            .into_iter()
            .map(|id| {
                let object = self.state.get(id)?;
                let (tool, args) = command::encode(&self.state, &object.definition)?;
                let args = match tool {
                    EXPRESSION => Vec::new(),
                    _ => args.iter().map(to_text).collect(),
                };
                Ok(Record {
                    order: ranks.binary_search(&id).map_or(0, |i| i as u64 + 1),
                    name: object.name.clone(),
                    kind: object.kind,
                    definition: to_text(&self.state.definition_expr(id)?),
                    tool: tool.to_owned(),
                    args,
                    style: object.style.clone(),
                    auxiliary: object.auxiliary,
                    slider: object.slider,
                })
            })
            .collect()
    }

    /// Gjenskap en konstruksjon. Objektene må stå i avhengighetsrekkefølge; id-ene tildeles på
    /// nytt etter `order`, og angreloggen er tom.
    pub fn import(records: &[Record], rows: Vec<TextRow>) -> Result<Construction, LoadError> {
        Construction::import_with(records, rows, false)
    }

    /// Som [`Construction::import`], men med vinkelenheten satt før noe regnes ut.
    pub fn import_with(
        records: &[Record],
        rows: Vec<TextRow>,
        degrees: bool,
    ) -> Result<Construction, LoadError> {
        Construction::import_in(Dimension::Plane, records, rows, degrees)
    }

    /// Som [`Construction::import_with`], for flaten `dimension`: objektene leses i det rommet
    /// (to flater, se `docs/to-flater.md`), og id-ene nummereres fra flatens første id.
    pub fn import_in(
        dimension: Dimension,
        records: &[Record],
        rows: Vec<TextRow>,
        degrees: bool,
    ) -> Result<Construction, LoadError> {
        // Objekter med navnet til en kommando får nytt navn.
        let repairs = NameRepairs::plan(
            records.iter().map(|r| (r.name.as_str(), r.kind, r.definition.as_str())),
        );
        let repaired;
        let (records, rows) = match repairs.is_empty() {
            true => (records, rows),
            false => {
                repaired = repairs.records(records);
                (repaired.as_slice(), repairs.rows(rows))
            }
        };
        let ctx = reading_context(records)?;
        let mut c = Construction::new_in(dimension);
        c.set_degrees(degrees);
        // Uten angrelogg: ellers kopieres hele konstruksjonen for hvert objekt.
        c.loading = true;
        let mut used = BTreeSet::new();
        // Id-ene nummereres etter `order`, fra flatens første id.
        let base = c.next_id;
        // Id-ene holder seg i flatens eget intervall: planets under 2^40, rommets under 2^53 (det
        // JavaScript regner eksakt). En `order` som ville gitt en id utenfor, får en ny id.
        let limit = match dimension {
            Dimension::Plane => crate::SPACE_FIRST_ID,
            Dimension::Space => 1 << 53,
        };
        let mut next = base.saturating_add(records.len() as u64);
        for record in records {
            let mut id = if record.order == 0 { 0 } else { base.saturating_add(record.order) };
            if id >= limit {
                id = 0;
            }
            if id == 0 || !used.insert(id) {
                next += 1;
                id = next;
                used.insert(id);
            }
            let parse = |text: &str| read_text(&ctx, &record.name, text);
            // `k: …` i definisjonen forteller at brukeren har valgt navnet.
            let mut named = false;
            let definition = if is_expression(record) {
                let expr = match parse(&record.definition)? {
                    // `navn = verdi`: navnet står for seg i posten.
                    Expr::Assign { params: None, mut pieces, .. } => {
                        named = true;
                        pieces.remove(0).value
                    }
                    other => other,
                };
                crate::Definition::Expression(expr)
            } else {
                let args =
                    record.args.iter().map(|a| parse(a)).collect::<Result<Vec<_>, LoadError>>()?;
                command::decode(&c.state, &record.tool, &args)
                    .map_err(|e| broken(&record.name, e.message()))?
            };
            c.insert_at(ObjectId(id), Some(record.name.clone()), definition)
                .map_err(|e| broken(&record.name, e.message()))?;
            c.edit(|state| {
                let object = state.get_mut(ObjectId(id))?;
                object.style = record.style.clone();
                object.auxiliary = record.auxiliary;
                object.named = named;
                object.slider = record.slider.filter(SliderSpec::is_valid);
                Ok(())
            })
            .map_err(|e| broken(&record.name, e.message()))?;
        }
        c.set_rows(rows);
        c.loading = false;
        crate::sheet::check_names(&c.state).map_err(|e| broken("", e.message()))?;
        c.clear_history();
        Ok(c)
    }
}
