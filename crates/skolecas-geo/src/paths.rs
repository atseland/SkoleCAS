//! Uttrykk som gir et sted: en vanlig definisjon (`Definition::Expression`) med typen
//! `ObjectKind::Locus` og verdien `GeoValue::Locus`, regnet ut i beregningssteget.
//!
//! Et sted som kommer fra et uttrykk, trenger ingen egen `Definition`-variant: lagring (`to_text`),
//! angring og navnebytte følger uttrykket, og alt som bygger på verdien (`PunktPå`, dra langs,
//! `Skjæring`, `Verdi`, `Punkter`, tegning) får banen uten mer kode, se [`crate::polyline`]. Verdien
//! regnes ut av foreldrene slik de står, ikke av det synlige utsnittet.
//!
//! **Ny kilde** (`NLøsODE` med sluttverdi er den andre; den har ingen egen rad, fordi kommandoen
//! allerede står i registeret som `Op::NumericOde` og bare typen avhenger av sluttverdien):
//! 1. en rad i registeret med `Op::Path(PathOp::…)` (`skolecas_expr::commands::COMMANDS`), om
//!    kommandoen ikke allerede finnes der;
//! 2. en variant i [`Source`], gjenkjent i [`source`] (den eneste som leser kallet);
//! 3. en gren i [`Source::check`] (foreldre og feil) og i [`Source::lines`] (grenene av punkter).
//!
//! Motoren (`engines.rs`) spør [`check`] og [`value`] for alle uttrykk, så resten er koblet på.
//! Argumenter til andre kommandoer (`Verdi`, `Punkter`) kan være navnet på et sted eller en slik
//! kilde skrevet rett inn.

use std::borrow::Cow;
use std::collections::BTreeSet;

use skolecas_expr::commands::{self, Op as Command, Owner, PathOp};
use skolecas_expr::{EvalError, Expr, Message, eval_f64, msg};
use skolecas_num::Effort;

use crate::construction::State;
use crate::expression::{self, Checked, GeoEnv};
use crate::geom::Point2;
use crate::polyline::{self, ValueError};
use crate::symbolic::{Lookup, StateLookup};
use crate::{GeoError, GeoValue, ObjectId, ObjectKind, lists, vectors};

type Lines = Vec<Vec<Point2>>;

/// En kilde til et sted.
enum Source<'a> {
    /// `Polylinje(liste)`: punktene i listen, med grener der et punkt er udefinert.
    Polyline(&'a Expr),
    /// `NLøsODE(y' = f(x, y); x0, y0, x1)`: løsningen gjennom startpunktet, regnet ut numerisk.
    Ode(&'a Expr),
}

/// Stedskommandoen med dette navnet som tar så mange argumenter, om brukeren ikke har gitt navnet
/// til noe annet.
fn claimed(state: &State, name: &str, args: &[Expr]) -> Option<PathOp> {
    let row = commands::find(Owner::Path, name)?;
    let Command::Path(op) = row.op else { return None };
    (row.arity.accepts(args.len()) && !StateLookup(state).defines(name)).then_some(op)
}

/// Kilden uttrykket er, om det er et kall av en stedskommando som lager et sted.
fn source<'a>(state: &State, expr: &'a Expr) -> Option<Source<'a>> {
    let Expr::Call { name, args } = expr else { return None };
    if crate::ode::ends(state, expr) {
        return Some(Source::Ode(expr));
    }
    match (claimed(state, name, args)?, args.as_slice()) {
        (PathOp::Polyline, [list]) => Some(Source::Polyline(list)),
        _ => None,
    }
}

/// Er navnet kommandoen `Verdi`? Den regnes som en målefunksjon: også den symbolske motoren henter
/// verdien som et tall fra konstruksjonen.
pub(crate) fn is_value_command(name: &str) -> bool {
    commands::find(Owner::Path, name).is_some_and(|row| row.op == Command::Path(PathOp::ValueAt))
}

fn invalid(message: Message) -> GeoError {
    GeoError::InvalidExpression(message)
}

impl Source<'_> {
    fn check(&self, state: &State, parents: &mut BTreeSet<ObjectId>) -> Result<(), GeoError> {
        match self {
            // Samme sjekk som for kurven; bare typen er en annen.
            Source::Ode(expr) => {
                parents.extend(crate::ode::check(state, expr)?.parents);
                Ok(())
            }
            Source::Polyline(list) => {
                lists::check_list(state, list, parents)?;
                // Bare punkter: tall og blandede lister kan ikke bli en kurve.
                match lists::item_kind(state, list, None, 0) {
                    ObjectKind::Point => Ok(()),
                    _ => Err(invalid(msg!("locus.needsPoints"))),
                }
            }
        }
    }

    /// Grenene av punkter; `None` når kilden ikke har noen verdi nå.
    fn lines(&self, state: &State, effort: Effort) -> Option<Lines> {
        match self {
            Source::Ode(expr) => crate::ode::path(state, expr, effort),
            Source::Polyline(list) => {
                let items = lists::items(&lists::Objects(state), list).ok()?;
                let mut branches = Vec::new();
                let mut current = Vec::new();
                for item in &items {
                    match lists::item_value(state, item) {
                        GeoValue::Point(p) => current.push(p),
                        // Et udefinert punkt deler kurven.
                        _ if !current.is_empty() => branches.push(std::mem::take(&mut current)),
                        _ => {}
                    }
                }
                if !current.is_empty() {
                    branches.push(current);
                }
                (!branches.is_empty()).then_some(branches)
            }
        }
    }
}

/// Typesjekk av et uttrykk som er en stedskilde; `None` for alt annet.
pub(crate) fn check(state: &State, expr: &Expr) -> Option<Result<Checked, GeoError>> {
    let source = source(state, expr)?;
    let mut parents = BTreeSet::new();
    Some(
        source
            .check(state, &mut parents)
            .map(|()| Checked { kind: ObjectKind::Locus, parents: parents.into_iter().collect() }),
    )
}

/// Verdien av et stedsuttrykk: `None` når uttrykket ikke er en kilde, `Some(Undefined)` når det er
/// det, men ikke har en verdi nå.
pub(crate) fn value(state: &State, expr: &Expr) -> Option<GeoValue> {
    let source = source(state, expr)?;
    Some(source.lines(state, effort(state)).map_or(GeoValue::Undefined, GeoValue::Locus))
}

/// Hvor nøye en kilde regnes ut for objektet selv: grovt under en bevegelse (objektet merkes da
/// ventende av [`refresh`]), ellers fint.
fn effort(state: &State) -> Effort {
    if state.deferred.active.is_some() { Effort::Coarse } else { Effort::Fine }
}

/// Merker et sted fra en numerisk differensiallikning ventende mens en bevegelse pågår, og gjør
/// det ikke ventende ellers. Kalles etter at verdien er regnet ut (`State::refresh`); den grove
/// kurven byttes mot den fine når bevegelsen slippes (`catch_up` regner ut de ventende).
pub(crate) fn mark_pending(state: &mut State, id: ObjectId) {
    let numeric = state.objects.get(&id).is_some_and(|o| {
        o.kind == ObjectKind::Locus
            && o.definition.expr().is_some_and(|e| crate::ode::ends(state, e))
    });
    if !numeric {
        return;
    }
    if state.deferred.active.is_some() {
        state.deferred.pending.insert(id);
    } else {
        state.deferred.pending.remove(&id);
    }
}

// Steder som argumenter.

/// Står uttrykket for et sted: navnet på et, eller en kilde skrevet rett inn?
pub(crate) fn is_locus(state: &State, expr: &Expr) -> bool {
    match expr {
        Expr::Symbol(name) => state.by_name(name).is_ok_and(|o| o.kind == ObjectKind::Locus),
        other => source(state, other).is_some(),
    }
}

/// Sjekk et argument som skal være et sted, og samle foreldrene.
pub(crate) fn check_locus(
    state: &State,
    arg: &Expr,
    parents: &mut BTreeSet<ObjectId>,
) -> Result<(), GeoError> {
    match arg {
        Expr::Symbol(name) => {
            let object = state.by_name(name)?;
            if object.kind != ObjectKind::Locus {
                return Err(GeoError::WrongType { name: name.clone(), found: object.kind });
            }
            parents.insert(object.id);
            Ok(())
        }
        other => match source(state, other) {
            Some(source) => source.check(state, parents),
            None => Err(invalid(msg!("locus.required"))),
        },
    }
}

/// Grenene av punkter i stedet uttrykket står for. Lånt fra objektet når det er et navn.
pub(crate) fn lines<'a>(state: &'a State, arg: &Expr) -> Option<Cow<'a, [Vec<Point2>]>> {
    match arg {
        Expr::Symbol(name) => match &state.by_name(name).ok()?.value {
            GeoValue::Locus(lines) => Some(Cow::Borrowed(lines)),
            _ => None,
        },
        // Skrevet rett inn som argument: alltid fint, så det som leser det ikke blir stående grovt.
        other => source(state, other)?.lines(state, Effort::Fine).map(Cow::Owned),
    }
}

// `Verdi(sted, x)`.

/// Gjennomgang av `Verdi(sted, x)` i et tallutrykk. `true` når uttrykket er kallet.
pub(crate) fn walk(
    state: &State,
    expr: &Expr,
    bound: &[String],
    parents: &mut BTreeSet<ObjectId>,
) -> Result<bool, GeoError> {
    let Expr::Call { name, args } = expr else { return Ok(false) };
    if claimed(state, name, args) != Some(PathOp::ValueAt) {
        return Ok(false);
    }
    if let Expr::Symbol(s) = &args[0]
        && bound.contains(s)
    {
        return Err(invalid(msg!("geo.boundVariable", name = name, variable = s)));
    }
    check_locus(state, &args[0], parents)?;
    expression::walk(state, &args[1], bound, parents)?;
    Ok(true)
}

/// Verdien av `Verdi(sted, x)`; udefinert (NaN) når stedet ikke er en graf eller ikke har noen
/// punkter ved `x`.
pub(crate) fn call_value(
    env: &GeoEnv<'_>,
    name: &str,
    args: &[Expr],
) -> Option<Result<f64, EvalError>> {
    let state = env.state();
    if claimed(state, name, args) != Some(PathOp::ValueAt) {
        return None;
    }
    let x = match eval_f64(&vectors::scalar(state, &args[1]), env) {
        Ok(x) => x,
        Err(e) => return Some(Err(e)),
    };
    let found = lines(state, &args[0]).and_then(|lines| polyline::value_at(&lines, x).ok());
    Some(Ok(found.unwrap_or(f64::NAN)))
}

/// Hvorfor en `Verdi(…)` i uttrykket er udefinert nå: stedet er ikke en graf, eller har ingen
/// punkter ved `x`. Brukes bare når noe skrives inn eller endres; en fil som åpnes får udefinert
/// verdi i stedet, siden et sted kan ha blitt dratt til en kurve som ikke er en graf.
pub(crate) fn undefined_reason(state: &State, expr: &Expr) -> Option<Message> {
    if let Expr::Call { name, args } = expr
        && claimed(state, name, args) == Some(PathOp::ValueAt)
    {
        let x = eval_f64(&vectors::scalar(state, &args[1]), &GeoEnv::new(state)).ok()?;
        let lines = lines(state, &args[0])?;
        return match polyline::value_at(&lines, x) {
            Ok(_) => None,
            Err(ValueError::NotGraph) => Some(msg!("locus.notGraph")),
            Err(ValueError::NoValue) => Some(msg!("locus.noValue", x = x.to_string())),
        };
    }
    expr.children().into_iter().find_map(|child| undefined_reason(state, child))
}

// `Punkter(sted)`.

/// Punktene til et sted, alle grener etter hverandre, som uttrykk. `None` når argumentet ikke er
/// et sted (da er det en liste).
pub(crate) fn point_items(state: &State, arg: &Expr) -> Option<Result<Vec<Expr>, Message>> {
    if !is_locus(state, arg) {
        return None;
    }
    Some(match lines(state, arg) {
        None => Err(msg!("locus.undefined")),
        Some(lines) => tuples(&lines),
    })
}

/// Punktene alle grenene som tallpar, etter hverandre.
fn tuples(lines: &[Vec<Point2>]) -> Result<Vec<Expr>, Message> {
    let number = crate::symbolic::number;
    lines
        .iter()
        .flatten()
        .filter(|p| p.is_finite())
        .map(|p| Ok(Expr::Tuple(vec![number(p.x)?, number(p.y)?])))
        .collect()
}

/// Et sted slik den symbolske motoren ser det: listen av punktene (`RegLin(Punkter(sted))`).
pub(crate) fn point_list(value: &GeoValue) -> Option<Expr> {
    match value {
        GeoValue::Locus(lines) => tuples(lines).ok().map(Expr::List),
        _ => None,
    }
}

/// Navn i et kall som står der et sted skal stå: de blir aldri glidere.
pub(crate) fn never_sliders(expr: &Expr, out: &mut BTreeSet<String>) {
    if let Expr::Call { name, args } = expr
        && let Some(row) = commands::find(Owner::Path, name)
        && row.arity.accepts(args.len())
        && let Some(Expr::Symbol(s)) = args.first()
    {
        out.insert(s.clone());
    }
    for child in expr.children() {
        never_sliders(child, out);
    }
}
