//! Konstruksjonen på lagringsform: hvert objekt som tekst og verktøydefinisjon, gjenskapt ved å
//! spille av objektene i avhengighetsrekkefølge.

use std::collections::BTreeSet;

use skolecas_expr::{Expr, parse_with, to_text};

use crate::command::{self, EXPRESSION};
use crate::construction::{TextRow, define_r_squared, parse_context};
use crate::{Construction, GeoError, NameRepairs, ObjectId, ObjectKind, SliderSpec, Style};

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

fn broken(name: &str, reason: impl std::fmt::Display) -> LoadError {
    LoadError { name: name.to_owned(), reason: reason.to_string() }
}

/// Et lagret objekt som ikke lot seg gjenskape.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("objektet «{name}» kunne ikke leses: {reason}")]
pub struct LoadError {
    pub name: String,
    pub reason: String,
}

impl Construction {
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
        // --- kommandonavn --- objekter med navnet til en kommando får nytt navn.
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
        // --- /kommandonavn ---
        // Alle navnene må være kjent før noe tolkes, så de leses som hele ord.
        let mut ctx = parse_context(records.iter().map(|r| (r.name.as_str(), r.kind)));
        // --- lists ---
        // Lagret tekst har alltid `*` i produkter, så `R2(` er kommandoen selv om et objekt eller
        // en celle heter R2.
        define_r_squared(&mut ctx, false);
        let mut c = Construction::new();
        c.set_degrees(degrees);
        // Uten angrelogg: ellers kopieres hele konstruksjonen for hvert objekt.
        c.loading = true;
        let mut used = BTreeSet::new();
        let mut next = records.len() as u64;
        for record in records {
            let mut id = record.order;
            if id == 0 || !used.insert(id) {
                next += 1;
                id = next;
                used.insert(id);
            }
            let parse = |text: &str| {
                // Konteksten har alle navnene i filen; den kopieres bare når teksten kan inneholde
                // en cellereferanse.
                let own;
                let ctx = match crate::sheet::may_use_cells(text) {
                    true => {
                        let mut copy = ctx.clone();
                        crate::sheet::define_cells(&mut copy, text);
                        own = copy;
                        &own
                    }
                    false => &ctx,
                };
                parse_with(text, ctx).map_err(|e| broken(&record.name, e.message))
            };
            // --- named --- `k: …` i definisjonen forteller at brukeren har valgt navnet.
            let mut named = false;
            let definition = if record.tool.is_empty() || record.tool == EXPRESSION {
                let expr = match parse(&record.definition)? {
                    // `navn = verdi`: navnet står for seg i posten.
                    Expr::Assign { params: None, value, .. } => {
                        named = true;
                        *value
                    }
                    other => other,
                };
                crate::Definition::Expression(expr)
            } else {
                let args =
                    record.args.iter().map(|a| parse(a)).collect::<Result<Vec<_>, LoadError>>()?;
                command::decode(&c.state, &record.tool, &args)
                    .map_err(|e| broken(&record.name, e))?
            };
            c.insert_at(ObjectId(id), Some(record.name.clone()), definition)
                .map_err(|e| broken(&record.name, e))?;
            c.edit(|state| {
                let object = state.get_mut(ObjectId(id))?;
                object.style = record.style.clone();
                object.auxiliary = record.auxiliary;
                object.named = named;
                object.slider = record.slider.filter(SliderSpec::is_valid);
                Ok(())
            })
            .map_err(|e| broken(&record.name, e))?;
        }
        c.set_rows(rows);
        c.loading = false;
        crate::sheet::check_names(&c.state).map_err(|e| broken("", e))?;
        c.clear_history();
        Ok(c)
    }
}
