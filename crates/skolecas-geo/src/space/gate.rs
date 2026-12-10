//! Grensen mellom planet og rommet (to flater, brukerens valg 2026-12-10; se `docs/to-flater.md`).
//!
//! En konstruksjon tolker uttrykk i det rommet den hører til ([`Dimension`]). Her avvises det som
//! hører til det andre rommet, med en feil grensesnittet kjenner igjen på koden:
//!
//! - I planet: romuttrykk gir `plane.spaceValue`, en vektor med tre koordinater
//!   `plane.spaceVector`. Begge kan flyttes til 3D.
//! - I rommet: et punkt med to koordinater gir `space.planePoint`, med omskrivingen til tre
//!   koordinater som parameteren `rewrite` (hele det skrevne uttrykket, så `A = (2, 1)` gir
//!   `A = (2, 1, 0)`), og en kommando som bare finnes i planet gir `space.planeOnly`.
//!
//! Det som bare regner (`Løs`, `Deriver`, tall) går likt gjennom i begge rom.

use skolecas_expr::commands::{self, MeasureOp, Op, Owner};
use skolecas_expr::{BinaryOp, Expr, UnaryOp, msg, to_text};

use super::{command, shaped_syntax};
use crate::construction::State;
use crate::symbolic::{self, StateLookup};
use crate::{Dimension, GeoError};

/// Kontrollen som kjøres før et uttrykk tolkes: `Ok` når det hører til rommet konstruksjonen
/// tolker i.
pub(crate) fn check(state: &State, expr: &Expr) -> Result<(), GeoError> {
    match state.dimension {
        Dimension::Plane => in_plane(state, expr),
        Dimension::Space => in_space(state, expr),
    }
}

fn rejected(code: skolecas_expr::Message) -> GeoError {
    GeoError::InvalidExpression(code)
}

/// Uttrykket uten et navn foran: `A = (1, 2, 3)` er `(1, 2, 3)`.
fn value(expr: &Expr) -> &Expr {
    match expr {
        Expr::Assign { params: None, pieces, .. } if pieces.len() == 1 => &pieces[0].value,
        other => other,
    }
}

/// Hva et romuttrykk i planet er.
enum Found {
    Value,
    Vector,
}

impl Found {
    fn error(&self) -> GeoError {
        rejected(match self {
            Found::Value => msg!("plane.spaceValue"),
            Found::Vector => msg!("plane.spaceVector"),
        })
    }
}

fn in_plane(state: &State, expr: &Expr) -> Result<(), GeoError> {
    // Formene som bare er rom, også som svar fra den symbolske motoren (`z = f'(y) + x`).
    let top = value(expr);
    if shaped_syntax(expr).is_some() || shaped_syntax(top).is_some() {
        return Err(Found::Value.error());
    }
    if let Expr::Call { name, args } = top
        && command::find(state, name, args).is_some()
    {
        return Err(call_found(state, name, args).error());
    }
    // Det som regnes av den symbolske motoren, er tall og likninger; to tall eller tre er ikke
    // noe punkt der. Resten leses gjennom etter romkommandoer og tre koordinater.
    if symbolic::contains(expr, &StateLookup(state)) {
        return Ok(());
    }
    match scan_plane(state, expr, false) {
        Some(found) => Err(found.error()),
        None => Ok(()),
    }
}

fn call_found(state: &State, name: &str, args: &[Expr]) -> Found {
    if command::is_vector(state, name, args) { Found::Vector } else { Found::Value }
}

/// Står uttrykket for en vektoroperasjon, så tre koordinater i det er en vektor og ikke et punkt?
fn is_operation(expr: &Expr) -> bool {
    match expr {
        Expr::Unary { op: UnaryOp::Neg, .. } => true,
        Expr::Binary { op, .. } => !matches!(op, BinaryOp::And | BinaryOp::Or),
        Expr::Call { name, .. } => {
            name == "abs"
                || commands::find(Owner::Vector, name).is_some()
                || matches!(
                    commands::find(Owner::Measure, name).map(|c| c.op),
                    Some(Op::Measure(MeasureOp::Dot | MeasureOp::Length))
                )
        }
        _ => false,
    }
}

/// Første romuttrykk i uttrykket. `in_operation` er om det står som ledd i en vektoroperasjon.
fn scan_plane(state: &State, expr: &Expr, in_operation: bool) -> Option<Found> {
    match expr {
        Expr::Text(_) => None,
        Expr::Tuple(items) if items.len() == 3 => {
            Some(if in_operation { Found::Vector } else { Found::Value })
        }
        Expr::Call { name, args } if command::find(state, name, args).is_some() => {
            Some(call_found(state, name, args))
        }
        _ if shaped_syntax(expr).is_some() => Some(Found::Value),
        other => {
            let operation = is_operation(other);
            other.children().into_iter().find_map(|child| scan_plane(state, child, operation))
        }
    }
}

/// Feilen for et punkt med to koordinater i rommet. `fixed` er uttrykket skrevet om med tre; det
/// står som parameteren `rewrite` (utenfor `msg!`, siden teksten ikke viser den: grensesnittet
/// lager forslaget «Mente du» av den).
pub(crate) fn plane_point(fixed: &Expr) -> GeoError {
    rejected(msg!("space.planePoint").with("rewrite", to_text(fixed)))
}

fn in_space(state: &State, expr: &Expr) -> Result<(), GeoError> {
    if let Some(fixed) = lifted(state, expr) {
        return Err(plane_point(&fixed));
    }
    match plane_only(expr) {
        Some(name) => Err(rejected(msg!("space.planeOnly", command = name))),
        None => Ok(()),
    }
}

/// Uttrykket med punktene som har to koordinater skrevet om til tre (`(2, 1)` til `(2, 1, 0)`),
/// når et av dem står der rommet vil ha tre. Punktene som leses er det uttrykket står for selv, og
/// argumentene til romkommandoer og målefunksjoner.
fn lifted(state: &State, expr: &Expr) -> Option<Expr> {
    match expr {
        Expr::Tuple(items) if items.len() == 2 => {
            let mut items = items.clone();
            items.push(Expr::int(0));
            Some(Expr::Tuple(items))
        }
        Expr::Assign { params: None, pieces, .. } if pieces.len() == 1 => {
            let mut fixed = expr.clone();
            let Expr::Assign { pieces: out, .. } = &mut fixed else { return None };
            out[0].value = lifted(state, &pieces[0].value)?;
            Some(fixed)
        }
        Expr::Call { name, args }
            if command::find(state, name, args).is_some() || crate::expression::is_hook(name) =>
        {
            let fixed: Vec<Option<Expr>> = args.iter().map(|a| lifted(state, a)).collect();
            fixed.iter().any(Option::is_some).then(|| {
                let args = args
                    .iter()
                    .zip(fixed)
                    .map(|(old, new)| new.unwrap_or_else(|| old.clone()))
                    .collect();
                Expr::call(name.clone(), args)
            })
        }
        _ => None,
    }
}

/// Navnet på den første kommandoen i uttrykket som bare finnes i planet.
fn plane_only(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Text(_) => None,
        Expr::Call { name, .. } if is_plane_only(name) => Some(name),
        other => other.children().into_iter().find_map(plane_only),
    }
}

/// Kommandoer konstruksjonen eier alene: ingen romkommando, ingen CAS-kommando og ingen målefunksjon
/// har navnet. `Sirkel`, `Parallell`, `Speil` og kjeglesnittene er slike; `Avstand`, `Nullpunkt`
/// og `Midtpunkt` er ikke.
fn is_plane_only(name: &str) -> bool {
    commands::find(Owner::Construction, name).is_some()
        && !commands::PRECEDENCE
            .into_iter()
            .any(|owner| owner != Owner::Construction && commands::find(owner, name).is_some())
}
