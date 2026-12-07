//! Arbeids- og størrelsesbudsjett for ett kall inn i motoren.
//!
//! De dyre løkkene melder forbruk med [`charge`]. Når budsjettet er brukt opp, svarer de
//! tidlig, og [`run`] erstatter hele resultatet med [`CasError::TooLarge`]. Et halvferdig svar
//! slipper dermed aldri ut, selv om en indre feil blir svelget underveis.

use std::cell::Cell;
use std::time::{Duration, Instant};

use skolecas_expr::{BinaryOp, Expr};

use crate::error::{CasError, Result};

/// Arbeidsenheter (omtrent én koeffisientoperasjon på små tall).
const UNITS: u64 = 20_000_000;
/// Sikkerhetsnett i tid, for arbeid som koster mer enn enhetene tilsier.
const TIME: Duration = Duration::from_secs(4);
/// Dypeste uttrykkstre som godtas.
const MAX_DEPTH: usize = 600;
/// Tyngste gren (se [`weight`]) som regnes direkte på kallerens stakk. Motoren er rekursiv, så
/// dypere uttrykk får en egen tråd med stor stakk.
const INLINE_WEIGHT: usize = 100;
const LARGE_STACK: usize = 64 << 20;
/// Flest noder i et uttrykk.
const MAX_NODES: usize = 20_000;

#[derive(Clone, Copy)]
struct State {
    used: u64,
    checked: u64,
    start: Instant,
    exhausted: bool,
}

thread_local! {
    static STATE: Cell<Option<State>> = const { Cell::new(None) };
    /// Er en del av svaret regnet numerisk (flyttall) fordi motoren ikke fant eksakt form?
    static APPROXIMATED: Cell<bool> = const { Cell::new(false) };
}

/// Motoren falt tilbake til numerikk midt i regningen; svaret er derfor bare tilnærmet.
pub(crate) fn mark_approximated() {
    APPROXIMATED.with(|f| f.set(true));
}

/// Les merket.
pub(crate) fn peek_approximated() -> bool {
    APPROXIMATED.with(Cell::get)
}

/// Les merket og nullstill det.
pub(crate) fn take_approximated() -> bool {
    APPROXIMATED.with(|f| f.replace(false))
}

/// Sett merket, brukt av kallere som husker et svar.
pub(crate) fn set_approximated(value: bool) {
    APPROXIMATED.with(|f| f.set(value));
}

/// Meld forbruk. `true` betyr at budsjettet er brukt opp og løkken skal avslutte.
pub(crate) fn charge(units: u64) -> bool {
    STATE.with(|cell| {
        let Some(mut s) = cell.get() else { return false };
        s.used = s.used.saturating_add(units);
        if s.used - s.checked > 200 {
            s.checked = s.used;
            s.exhausted |= s.start.elapsed() > TIME;
        }
        s.exhausted |= s.used > UNITS;
        cell.set(Some(s));
        s.exhausted
    })
}

/// Avbryt hele kallet: resultatet ville blitt urimelig stort.
pub(crate) fn exhaust() {
    charge(UNITS + 1);
}

pub(crate) fn exhausted() -> bool {
    STATE.with(|cell| cell.get().is_some_and(|s| s.exhausted))
}

/// Omtrent hvor mye stakk ett nivå av denne noden bruker, målt i ledd av en sum.
fn weight(e: &Expr) -> usize {
    match e {
        Expr::Call { .. } | Expr::Binary { op: BinaryOp::Pow, .. } => 4,
        Expr::Binary { op: BinaryOp::Div, .. } => 2,
        _ => 1,
    }
}

/// Er treet lite og grunt nok? Går gjennom det uten rekursjon. Gir vekten til tyngste gren.
fn check(expr: &Expr) -> Result<usize> {
    let mut stack = vec![(expr, 1usize, weight(expr))];
    let mut nodes = 0;
    let mut heaviest = 0;
    while let Some((e, depth, total)) = stack.pop() {
        nodes += 1;
        if depth > MAX_DEPTH || nodes > MAX_NODES {
            return Err(CasError::TooLarge);
        }
        heaviest = heaviest.max(total);
        stack.extend(e.children().into_iter().map(|c| (c, depth + 1, total + weight(c))));
    }
    Ok(heaviest)
}

struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        STATE.with(|cell| cell.set(None));
    }
}

/// Kjør ett offentlig kall med vakt for størrelsen på `inputs` og et felles budsjett.
pub(crate) fn run<T: Send>(inputs: &[&Expr], job: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    // Nøstede kall deler budsjettet til det ytterste.
    if STATE.with(|cell| cell.get().is_some()) {
        return job();
    }
    let mut heaviest = 0;
    for e in inputs {
        heaviest = heaviest.max(check(e)?);
    }
    if heaviest <= INLINE_WEIGHT {
        return budgeted(job);
    }
    // Merket hører til tråden; bring det med tilbake fra stakktråden.
    let (result, approximated) = std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(LARGE_STACK)
            .spawn_scoped(scope, || {
                let result = budgeted(job);
                (result, take_approximated())
            })
            .map_err(|_| CasError::TooLarge)?;
        Ok::<_, CasError>(thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    })?;
    if approximated {
        mark_approximated();
    }
    result
}

fn budgeted<T>(job: impl FnOnce() -> Result<T>) -> Result<T> {
    let state = State { used: 0, checked: 0, start: Instant::now(), exhausted: false };
    STATE.with(|cell| cell.set(Some(state)));
    let _reset = Reset;
    let result = job();
    if exhausted() { Err(CasError::TooLarge) } else { result }
}
