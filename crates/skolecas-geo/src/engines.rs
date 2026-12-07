//! Hvem som tar et helt uttrykk utenom det vanlige tallregnestykket, og i hvilken rekkefølge de
//! spørres. Rekkefølgen er eiernes i [`commands::PRECEDENCE`]; typesjekk, gjennomgang og
//! verdiberegning spør alle gjennom [`engines`].
//!
//! Den symbolske motoren står utenfor: [`crate::symbolic::contains`] spørres først, fordi en
//! symbolsk kommando hvor som helst i uttrykket gjør hele uttrykket symbolsk. Hvilke delte navn
//! den tar, avgjøres også etter `PRECEDENCE`.

use std::collections::BTreeSet;

use skolecas_expr::commands::{self, Owner};
use skolecas_expr::{EvalError, Expr, eval_f64};

use crate::construction::State;
use crate::expression::{self, Checked, GeoEnv};
use crate::{GeoError, GeoValue, ObjectId, ObjectKind, lists, vectors};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Engine {
    Space,
    Vector,
    List,
    /// Steder fra uttrykk (`Polylinje`) og kommandoene som leser dem (`Verdi`).
    Path,
}

/// Motorene, i den rekkefølgen de spørres.
pub(crate) fn engines() -> impl Iterator<Item = Engine> {
    commands::PRECEDENCE.into_iter().filter_map(Engine::of)
}

impl Engine {
    fn of(owner: Owner) -> Option<Engine> {
        match owner {
            Owner::Space => Some(Engine::Space),
            Owner::Vector => Some(Engine::Vector),
            Owner::List => Some(Engine::List),
            Owner::Path => Some(Engine::Path),
            _ => None,
        }
    }

    /// Typesjekk av et helt uttrykk; `None` når det ikke hører til motoren.
    pub(crate) fn check(self, state: &State, expr: &Expr) -> Option<Result<Checked, GeoError>> {
        match self {
            Engine::Space => crate::space::check(state, expr),
            Engine::Vector => vectors::check(state, expr),
            Engine::List => lists::check(state, expr),
            Engine::Path => crate::paths::check(state, expr),
        }
    }

    /// Gjennomgangen av et uttrykk der det skal stå et tall. `true` når motoren har sjekket det
    /// og samlet foreldrene.
    pub(crate) fn walk(
        self,
        state: &State,
        expr: &Expr,
        bound: &[String],
        parents: &mut BTreeSet<ObjectId>,
    ) -> Result<bool, GeoError> {
        match (self, expr) {
            (Engine::Vector, _) if bound.is_empty() => {
                let Some(lowered) = vectors::as_number(state, expr) else { return Ok(false) };
                expression::walk(state, &lowered?, bound, parents).map(|()| true)
            }
            (Engine::List, Expr::Call { name, args }) => {
                lists::check_number_call(state, name, args, parents)
            }
            (Engine::Path, _) => crate::paths::walk(state, expr, bound, parents),
            // Romobjekter står bare som argumenter til målefunksjonene.
            _ => Ok(false),
        }
    }

    /// Verdien av et planobjekt av typen `kind`: `None` når uttrykket ikke hører til motoren, og
    /// `Some(None)` når det gjør det, men ikke har en verdi av den typen.
    pub(crate) fn value(
        self,
        kind: ObjectKind,
        state: &State,
        expr: &Expr,
    ) -> Option<Option<GeoValue>> {
        match self {
            // `Element(l, n)` i en blandet liste kan peke på et ledd av en annen type enn den
            // objektet fikk da det ble laget; da er det udefinert.
            Engine::List => lists::value(state, expr).map(|v| fits(kind, &v).then_some(v)),
            Engine::Vector if matches!(kind, ObjectKind::Point | ObjectKind::Vector) => {
                vectors::value(state, expr).map(Some)
            }
            // Romobjektene har typer for seg og regnes ut av [`crate::space`].
            Engine::Path if kind == ObjectKind::Locus => crate::paths::value(state, expr).map(Some),
            Engine::Path | Engine::Vector | Engine::Space => None,
        }
    }

    /// Verdien av et kall i et tallregnestykke.
    pub(crate) fn call_value(
        self,
        env: &GeoEnv<'_>,
        name: &str,
        args: &[Expr],
    ) -> Option<Result<f64, EvalError>> {
        match self {
            Engine::List => lists::number_call(env.state(), name, args).map(Ok),
            Engine::Vector if name == "abs" || vectors::gives_vector(name) => {
                let call = Expr::call(name, args.to_vec());
                vectors::is_operation(env.state(), &call)
                    .then(|| eval_f64(&vectors::scalar(env.state(), &call), env))
            }
            Engine::Path => crate::paths::call_value(env, name, args),
            Engine::Vector | Engine::Space => None,
        }
    }
}

/// Kan et objekt av typen `kind` ha verdien? Tall og punkter er de leddene typen ikke kan sees av
/// uten verdien.
fn fits(kind: ObjectKind, value: &GeoValue) -> bool {
    match value {
        GeoValue::Number(_) => kind.is_numeric(),
        GeoValue::Point(_) => kind == ObjectKind::Point,
        GeoValue::Undefined => true,
        _ => !kind.is_numeric() && kind != ObjectKind::Point,
    }
}
