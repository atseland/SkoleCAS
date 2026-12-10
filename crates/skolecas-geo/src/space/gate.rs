//! Grensen mellom planet og rommet (to flater, brukerens valg 2026-12-10; se `docs/to-flater.md`).
//!
//! En konstruksjon tolker uttrykk i det rommet den hører til ([`Dimension`]). Her avvises det som
//! hører til det andre rommet, med en feil grensesnittet kjenner igjen på koden:
//!
//! - I planet: romuttrykk gir `plane.spaceValue`, en vektor med tre koordinater
//!   `plane.spaceVector`. Begge kan flyttes til 3D.
//! - I rommet: et punkt med to koordinater gir `space.planePoint`, og en kommando som bare finnes i
//!   planet gir `space.planeOnly`. Kan raden skrives om til tre koordinater så den virker i rommet,
//!   står hele den omskrevne raden som parameteren `rewrite` (`A = (2, 1)` gir `A = (2, 1, 0)`);
//!   ellers gis ikke noe forslag.
//!
//! Grensen står to steder: på uttrykket slik det er skrevet ([`check`], [`check_row`]), og på typen
//! definisjonen ender med ([`room`]), så verktøy, omdefinering og innlesing ikke går utenom.
//!
//! Det som bare regner (`Løs`, `Deriver`, tall) går likt gjennom i begge rom.

use skolecas_expr::commands::{self, MeasureOp, Op, Owner};
use skolecas_expr::{BinaryOp, Expr, UnaryOp, msg, to_text};

use super::{command, shaped_syntax};
use crate::construction::State;
use crate::symbolic::{self, StateLookup};
use crate::{Construction, Dimension, GeoError, ObjectKind};

/// Kontrollen som kjøres før et uttrykk tolkes: `Ok` når det hører til rommet konstruksjonen
/// tolker i. Uttrykket kan være en del av en rad, så en feil gis uten forslag om omskriving.
pub(crate) fn check(state: &State, expr: &Expr) -> Result<(), GeoError> {
    match state.dimension {
        Dimension::Plane => in_plane(state, expr),
        Dimension::Space => in_space(state, expr, false),
    }
}

/// Som [`check`] for hele raden som skrives inn, så en omskriving av den kan foreslås.
pub(crate) fn check_row(state: &State, expr: &Expr) -> Result<(), GeoError> {
    match state.dimension {
        Dimension::Plane => in_plane(state, expr),
        Dimension::Space => in_space(state, expr, true),
    }
}

/// Kontrollen på typen en definisjon ender med: planet har ingen romobjekter, og rommet ingen
/// planobjekter. Punkter og vektorer får samme feil som uttrykkene deres, uten forslag.
pub(crate) fn room(state: &State, kind: ObjectKind) -> Result<(), GeoError> {
    match state.dimension {
        Dimension::Plane if kind == ObjectKind::Vector3 => Err(Found::Vector.error()),
        Dimension::Plane if kind.is_space() => Err(Found::Value.error()),
        Dimension::Space if kind == ObjectKind::Point => Err(plane_point()),
        Dimension::Space if is_plane_kind(kind) => Err(rejected(msg!("space.planeObject"))),
        _ => Ok(()),
    }
}

/// Typene som bare er planobjekter: de rommet har en egen tre-dimensjonal type for.
fn is_plane_kind(kind: ObjectKind) -> bool {
    use ObjectKind as K;
    matches!(
        kind,
        K::Line
            | K::Segment
            | K::Ray
            | K::Circle
            | K::Polygon
            | K::Vector
            | K::Conic
            | K::Arc
            | K::Sector
    )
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
    let here = Here { operation: false, condition: false, bound: &[] };
    match scan_plane(state, expr, here) {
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

/// Hva skanningen i planet vet om stedet et deluttrykk står på.
#[derive(Clone, Copy)]
struct Here<'a> {
    /// Står det som ledd i en vektoroperasjon, så tre koordinater er en vektor og ikke et punkt?
    operation: bool,
    /// Er en likning her et vilkår eller en likning den symbolske motoren løser (`If(z == 0, ..)`,
    /// `Løs(x^2 = z; z)`), og ikke en geometrisk likning i rommet?
    condition: bool,
    /// Navnene en funksjonsdefinisjon binder (`z` i `f(z) = ..`); de er ikke koordinater.
    bound: &'a [String],
}

/// Første romuttrykk i uttrykket.
fn scan_plane(state: &State, expr: &Expr, here: Here<'_>) -> Option<Found> {
    let scan = |child: &Expr, here: Here<'_>| scan_plane(state, child, here);
    match expr {
        Expr::Text(_) => None,
        Expr::Tuple(items) if items.len() == 3 => {
            Some(if here.operation { Found::Vector } else { Found::Value })
        }
        Expr::Call { name, args } if command::find(state, name, args).is_some() => {
            Some(call_found(state, name, args))
        }
        // Likningen er et romuttrykk når den bruker `z` som koordinat.
        Expr::Equation { .. }
            if !here.condition
                && !here.bound.iter().any(|b| b == "z")
                && expr.free_symbols().contains("z") =>
        {
            Some(Found::Value)
        }
        Expr::Equation { lhs, rhs } => {
            [lhs, rhs].into_iter().find_map(|c| scan(c, Here { operation: false, ..here }))
        }
        Expr::Assign { params, pieces, .. } => {
            if shaped_syntax(expr).is_some() {
                return Some(Found::Value);
            }
            let bound: Vec<String> =
                here.bound.iter().chain(params.iter().flatten()).cloned().collect();
            let here = Here { operation: false, condition: false, bound: &bound };
            pieces.iter().find_map(|piece| {
                scan(&piece.value, here).or_else(|| {
                    let guard = Here { condition: true, ..here };
                    piece.condition.as_ref().and_then(|c| scan(c, guard))
                })
            })
        }
        _ if shaped_syntax(expr).is_some() => Some(Found::Value),
        other => {
            // Operandene i en logisk sammensetning, vilkåret i `If` og det motoren regner ut, er
            // vilkår og likninger der, ikke geometri.
            let logical = matches!(
                other,
                Expr::Relation { .. }
                    | Expr::Binary { op: BinaryOp::And | BinaryOp::Or, .. }
                    | Expr::Unary { op: UnaryOp::Not, .. }
            );
            let child = Here {
                operation: is_operation(other),
                condition: here.condition
                    || logical
                    || symbolic::calls_engine(other, &StateLookup(state)),
                bound: here.bound,
            };
            match other {
                Expr::Call { name, args } if name == "If" => {
                    args.iter().enumerate().find_map(|(i, a)| {
                        scan(a, Here { condition: child.condition || i == 0, ..child })
                    })
                }
                _ => other.children().into_iter().find_map(|c| scan(c, child)),
            }
        }
    }
}

/// Feilen for et punkt med to koordinater i rommet, uten forslag.
pub(crate) fn plane_point() -> GeoError {
    rejected(msg!("space.planePoint"))
}

/// Som [`plane_point`], med `fixed` som raden skrevet om med tre koordinater: den står som
/// parameteren `rewrite` (utenfor `msg!`, siden teksten ikke viser den: grensesnittet lager
/// forslaget «Mente du» av den).
fn plane_point_rewritten(fixed: &Expr) -> GeoError {
    rejected(msg!("space.planePoint").with("rewrite", to_text(fixed)))
}

fn in_space(state: &State, expr: &Expr, whole_row: bool) -> Result<(), GeoError> {
    if lifted(state, expr, false).is_some() {
        // Et forslag gis bare for hele raden, og bare når det er en rad som virker. Er
        // koordinatene vektorer i planet (`Vinkel((1, 0), (0, 1))`), skrives de som vektorer.
        let fixed = whole_row
            .then(|| {
                [false, true]
                    .into_iter()
                    .filter_map(|vectors| lifted(state, expr, vectors))
                    .find(|fixed| works(state, fixed))
            })
            .flatten();
        return Err(fixed.map_or_else(plane_point, |fixed| plane_point_rewritten(&fixed)));
    }
    match plane_only(expr) {
        Some(name) => Err(rejected(msg!("space.planeOnly", command = name))),
        None => Ok(()),
    }
}

/// Uttrykket med punktene som har to koordinater skrevet om til tre (`(2, 1)` til `(2, 1, 0)`),
/// når et av dem står der rommet vil ha tre. Punktene som leses er det uttrykket står for selv, og
/// de i regning, i argumentene til romkommandoer og i målefunksjoner. Med `vectors` skrives de som
/// `Vektor((2, 1, 0))`.
fn lifted(state: &State, expr: &Expr, vectors: bool) -> Option<Expr> {
    let through_children = |expr: &Expr| {
        let mut changed = false;
        let fixed = expr.map_children(|child| match lifted(state, child, vectors) {
            Some(fixed) => {
                changed = true;
                fixed
            }
            None => child.clone(),
        });
        changed.then_some(fixed)
    };
    match expr {
        Expr::Tuple(items) if items.len() == 2 => {
            let mut items = items.clone();
            items.push(Expr::int(0));
            let point = Expr::Tuple(items);
            let vector = commands::norwegian(Op::Space(commands::SpaceOp::Vector));
            Some(if vectors { Expr::call(vector, vec![point]) } else { point })
        }
        Expr::Assign { params: None, pieces, .. } if pieces.len() == 1 => through_children(expr),
        Expr::Binary { .. } | Expr::Unary { .. } | Expr::List(_) => through_children(expr),
        Expr::Call { name, args }
            if command::find(state, name, args).is_some() || crate::expression::is_hook(name) =>
        {
            through_children(expr)
        }
        _ => None,
    }
}

/// Virker raden i rommet? Den prøves i en kopi av konstruksjonen, så ingenting endres.
fn works(state: &State, fixed: &Expr) -> bool {
    if lifted(state, fixed, false).is_some() {
        return false;
    }
    Construction::trial(state).input(fixed.clone()).is_ok()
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
