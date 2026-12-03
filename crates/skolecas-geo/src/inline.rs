//! Argumenter skrevet rett inn: `Linje((0, 2), (1, 2))`, `Parabel(F, y = 2)`,
//! `Skjæring(Linje(A, B), Sirkel(C, 2))`.
//!
//! Kommandoene viser til objekter med id. Et skrevet argument blir derfor et midlertidig objekt i en
//! **kladd** av tilstanden, og den vanlige typesjekken, utregningen og lagringsformen brukes der.
//! Definisjonen som beholdes ([`InlineDef`]) er kommandoen med argumentene slik de er skrevet; det
//! lages ingen skjulte objekter. Se docs/ARCHITECTURE.md.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use skolecas_expr::Expr;

use crate::command;
use crate::compute::{self, analyze};
use crate::construction::{GeoObject, State, literal};
use crate::expression::{self, Checked};
// --- lists ---
use crate::{fit, lists};
// --- /lists ---
use crate::{Definition, GeoError, GeoValue, ObjectId, ObjectKind, Point2, Style};

/// Id-er herfra og opp er midlertidige og finnes bare i kladder.
const TEMPORARY: u64 = 1 << 62;
/// Verktøydefinisjonen som kan dras langs bæreren sin.
const POINT_ON_OBJECT: &str = "PointOnObject";

/// En kommando der noen av objektargumentene er skrevet rett inn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InlineDef {
    /// Variantnavnet kommandoen lagres med, f.eks. `LineThrough`.
    pub(crate) tag: String,
    /// Argumentene i lagringsrekkefølge, som en liste. Objekter står med navn, skrevne argumenter
    /// som uttrykk.
    pub(crate) args: Expr,
}

impl InlineDef {
    pub(crate) fn new(tag: &str, args: Vec<Expr>) -> Self {
        InlineDef { tag: tag.to_owned(), args: Expr::List(args) }
    }

    /// Variantnavnet i verktøydefinisjonen.
    pub fn tool(&self) -> &str {
        &self.tag
    }

    /// Slutter argumentene med intervallet et grafpunkt søkes i?
    pub fn searches_interval(&self) -> bool {
        matches!(self.tag.as_str(), "Root" | "Extremum" | "GraphIntersection")
    }

    /// Se [`Definition::interval_arguments`].
    pub(crate) fn interval_arguments(&self) -> usize {
        let ranged = match self.tag.as_str() {
            "Root" | "Extremum" => 4,
            "GraphIntersection" => 5,
            _ => return 0,
        };
        if self.arguments().len() == ranged { 2 } else { 0 }
    }

    pub(crate) fn arguments(&self) -> &[Expr] {
        match &self.args {
            Expr::List(items) => items,
            _ => &[],
        }
    }

    /// Et punkt bundet til en skrevet kurve; det kan dras langs den.
    pub(crate) fn is_point_on_object(&self) -> bool {
        self.tag == POINT_ON_OBJECT
    }

    // --- locus ---
    /// Et punkt på en skrevet kurve uten parameteren, så to plasser på samme kurve er like.
    pub(crate) fn without_parameter(&self) -> InlineDef {
        self.with_parameter(Expr::int(0))
    }

    /// Punktet på samme skrevne kurve med parameteren `t`.
    pub(crate) fn with_parameter(&self, t: Expr) -> InlineDef {
        let mut args = self.arguments().to_vec();
        if let Some(slot) = args.get_mut(1) {
            *slot = t;
        }
        InlineDef::new(&self.tag, args)
    }
    // --- /locus ---
}

/// Er objektet en midlertidig del av et skrevet argument?
pub(crate) fn is_temporary(id: ObjectId) -> bool {
    id.0 >= TEMPORARY
}

/// Id-er gjenbrukes aldri, så søk som huskes på tvers av kladder ikke blandes.
fn next_id() -> ObjectId {
    thread_local! {
        static NEXT: Cell<u64> = const { Cell::new(TEMPORARY) };
    }
    NEXT.with(|next| {
        let id = next.get();
        next.set(id + 1);
        ObjectId(id)
    })
}

/// Legg et midlertidig objekt i kladden og regn det ut. Gir navnet.
pub(crate) fn add_temporary(
    scratch: &mut State,
    mut definition: Definition,
) -> Result<String, GeoError> {
    let analysis = analyze(scratch, &definition)?;
    let id = next_id();
    // Navnet kan ikke skrives inn, så det kolliderer aldri med brukerens navn.
    let name = format!("\u{2}{}", id.0 - TEMPORARY);
    if let Some(Expr::Assign { name: own, .. }) = definition.expr_mut() {
        own.clone_from(&name);
    }
    let object = GeoObject {
        id,
        name: name.clone(),
        style: Style::for_kind(analysis.kind, false),
        definition,
        kind: analysis.kind,
        value: GeoValue::Undefined,
        auxiliary: true,
        slider: None,
        parents: analysis.parents,
        derived: None,
        named: false,
        incomplete: false,
    };
    scratch.temporary_names.insert(name.clone(), id);
    scratch.objects.insert(id, Arc::new(object));
    scratch.refresh(id);
    Ok(name)
}

/// Et skrevet uttrykk som definisjon: et punkt, en likning, et tall – eller en funksjon av `x`.
fn expression_definition(state: &State, arg: &Expr) -> Definition {
    let structural = crate::space::is_space_value(state, arg)
        || expression::is_region(arg)
        || expression::curve_parts(arg).is_some()
        || matches!(arg, Expr::List(_) | Expr::Text(_) | Expr::Tuple(_));
    // --- lists --- en regresjon er en funksjon av x.
    if structural || !lists::uses_x(arg) && fit::model_of(arg).is_none() {
        return Definition::Expression(arg.clone());
    }
    Definition::Expression(Expr::Assign {
        name: String::new(),
        params: Some(vec!["x".to_owned()]),
        value: Box::new(arg.clone()),
    })
}

/// Gjør et skrevet argument til et midlertidig objekt. Gir navnet i kladden og den entydige
/// skrivemåten: en nøstet kommando får med løsningsnummeret, så den tolkes likt senere.
pub(crate) fn materialize(scratch: &mut State, arg: &Expr) -> Result<(String, Expr), GeoError> {
    if let Expr::Call { name, args } = arg
        && command::takes(scratch, name, args)
    {
        match command::nested(scratch, name, args) {
            Ok((definition, canonical)) => {
                return Ok((add_temporary(scratch, definition)?, canonical));
            }
            // `Avstand(A, B)` og lignende er også funksjoner i uttrykk.
            Err(e) => {
                if !command::also_expression(scratch, name, args) {
                    return Err(e);
                }
                let definition = expression_definition(scratch, arg);
                return match add_temporary(scratch, definition) {
                    Ok(temporary) => Ok((temporary, arg.clone())),
                    Err(_) => Err(e),
                };
            }
        }
    }
    let definition = expression_definition(scratch, arg);
    Ok((add_temporary(scratch, definition)?, arg.clone()))
}

/// Kladden med de skrevne argumentene som objekter, og kommandoen uttrykt med id-er der.
fn build(state: &State, def: &InlineDef) -> Result<(State, Definition), GeoError> {
    let mut scratch = state.clone();
    let args = def
        .arguments()
        .iter()
        .enumerate()
        .map(|(i, arg)| {
            if matches!(arg, Expr::Symbol(_)) || !command::object_slot(&def.tag, i) {
                return Ok(arg.clone());
            }
            Ok(Expr::Symbol(materialize(&mut scratch, arg)?.0))
        })
        .collect::<Result<Vec<_>, GeoError>>()?;
    let plain = command::decode(&scratch, &def.tag, &args)?;
    Ok((scratch, plain))
}

/// Objektene i `state` (ikke de midlertidige) som de nye objektene i kladden bygger på.
fn real_parents(state: &State, scratch: &State, direct: &[ObjectId]) -> Vec<ObjectId> {
    let temporaries: Vec<&GeoObject> = scratch
        .objects
        .range(ObjectId(TEMPORARY)..)
        .filter(|(id, _)| !state.objects.contains_key(id))
        .map(|(_, o)| &**o)
        .collect();
    let found: BTreeSet<ObjectId> = temporaries
        .iter()
        .flat_map(|o| o.parents.iter())
        .chain(direct)
        .copied()
        .filter(|id| state.objects.contains_key(id))
        .collect();
    found.into_iter().collect()
}

/// Typen og foreldrene til en kommando med skrevne argumenter.
pub(crate) fn check(state: &State, def: &InlineDef) -> Result<Checked, GeoError> {
    let (scratch, plain) = build(state, def)?;
    let analysis = analyze(&scratch, &plain)?;
    Ok(Checked { kind: analysis.kind, parents: real_parents(state, &scratch, &analysis.parents) })
}

/// [`crate::graph::limited_search`] for en kommando med skrevne argumenter.
pub(crate) fn limited_search(state: &State, def: &InlineDef) -> Option<(f64, f64)> {
    // Bare søk på grafer; kladden koster en kopi av tilstanden.
    if !matches!(def.tag.as_str(), "Root" | "Extremum" | "GraphIntersection") {
        return None;
    }
    let (scratch, plain) = build(state, def).ok()?;
    crate::graph::limited_search(&scratch, &plain)
}

pub(crate) fn evaluate(state: &State, def: &InlineDef) -> Option<GeoValue> {
    let (mut scratch, plain) = build(state, def).ok()?;
    let name = add_temporary(&mut scratch, plain).ok()?;
    scratch.by_name(&name).ok().map(|o| o.value.clone())
}

/// Et skrevet argument til en målefunksjon, `Avstand((0, 0), A)`: typen og foreldrene.
pub(crate) fn check_argument(state: &State, arg: &Expr) -> Result<Checked, GeoError> {
    let mut scratch = state.clone();
    let (name, _) = materialize(&mut scratch, arg)?;
    let kind = scratch.by_name(&name)?.kind;
    Ok(Checked { kind, parents: real_parents(state, &scratch, &[]) })
}

/// Verdien av et skrevet argument til en målefunksjon.
pub(crate) fn argument_value(state: &State, arg: &Expr) -> Option<(ObjectKind, GeoValue)> {
    let mut scratch = state.clone();
    let (name, _) = materialize(&mut scratch, arg).ok()?;
    let object = scratch.by_name(&name).ok()?;
    Some((object.kind, object.value.clone()))
}

// --- locus ---
/// Verdien av den skrevne kurven et punkt ligger på.
pub(crate) fn carrier(state: &State, def: &InlineDef) -> Option<GeoValue> {
    let (scratch, plain) = build(state, def).ok()?;
    let Definition::PointOnObject { object, .. } = plain else { return None };
    scratch.get(object).ok().map(|o| o.value.clone())
}
// --- /locus ---

/// Nytt argumentsett etter at et punkt på en skrevet kurve er dratt mot `target`.
pub(crate) fn dragged(state: &State, def: &InlineDef, target: Point2) -> Option<InlineDef> {
    if !def.is_point_on_object() {
        return None;
    }
    let (scratch, plain) = build(state, def).ok()?;
    let Definition::PointOnObject { object, .. } = plain else { return None };
    let param = compute::project(&scratch.get(object).ok()?.value, target)?;
    let mut args = def.arguments().to_vec();
    *args.get_mut(1)? = literal(param).ok()?;
    Some(InlineDef::new(&def.tag, args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Construction;

    /// En kladd for skrevne argumenter kopierer ikke navnetabellen (den vokser med konstruksjonen,
    /// og hvert skrevet argument lager en kladd ved hver omregning).
    #[test]
    fn a_scratch_shares_the_name_table() {
        let mut c = Construction::new();
        let a = c.parse("A = (0, 0)").unwrap();
        c.input(a).unwrap();
        let mut scratch = c.state.clone();
        let written = c.parse("(A + (1, 2))").unwrap();
        let (name, _) = materialize(&mut scratch, &written).unwrap();
        assert!(Arc::ptr_eq(&scratch.names, &c.state.names));
        assert!(scratch.by_name(&name).unwrap().value.as_point().is_some());
    }
}
