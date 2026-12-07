//! Søket etter nullpunkter, ekstremalpunkter og skjæringer. Det er `skolecas-cas` som eier
//! matematikken: geometrien stiller samme spørsmål som CAS-visningen (`Nullpunkt(f)`,
//! `Ekstremalpunkt(f)`), og får svaret som tall, sammen med om det er tilnærmet og om søket så alt.

use skolecas_cas::{GraphPoints, Wanted};
use skolecas_expr::commands::{self, CasOp, Op};
use skolecas_expr::{Expr, Message, msg};

use crate::angles;
use crate::construction::{State, literal};
use crate::memo;
use crate::symbolic::{self, StateLookup};

/// Intervallet til et søk uten valgte grenser.
pub const WHOLE_LINE: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);

pub(crate) fn is_whole(from: f64, to: f64) -> bool {
    (from, to) == WHOLE_LINE
}

/// Punktene motoren finner for `target` (navnet på en funksjon, så definisjonsmengden følger med,
/// eller et uttrykk i `x`), husket til noe svaret bygger på endres. `None` når motoren ikke kan
/// svare i det hele tatt.
pub(crate) fn points(
    state: &State,
    wanted: Wanted,
    target: Expr,
    range: Option<(f64, f64)>,
) -> Option<GraphPoints> {
    let command = match wanted {
        Wanted::Roots => CasOp::Roots,
        Wanted::Extrema => CasOp::Extremum,
    };
    let mut args = vec![target];
    if let Some((a, b)) = range {
        args.push(literal(a).ok()?);
        args.push(literal(b).ok()?);
    }
    let ask = Expr::call(commands::norwegian(Op::Cas(command)), args);
    let lookup = StateLookup(state);
    let key = memo::key(&ask, &lookup, state.degrees);
    let answer = memo::get_points(&key).unwrap_or_else(|| {
        let start = std::time::Instant::now();
        let ready = if state.degrees { angles::radian_form(&ask) } else { ask };
        let answer = symbolic::graph_points(&ready, &lookup);
        memo::put_points(key, &answer, start.elapsed());
        answer
    });
    match answer {
        Ok(found) => Some(found),
        // For stort er et uferdig svar; andre feil betyr at det ikke finnes noe å søke etter.
        Err(m) if is_too_large(&m) => None,
        Err(_) => Some(GraphPoints { complete: true, ..GraphPoints::default() }),
    }
}

fn is_too_large(m: &Message) -> bool {
    m.code == msg!("cas.tooLarge").code
}
