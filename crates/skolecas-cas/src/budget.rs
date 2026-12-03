//! Arbeids- og størrelsesbudsjett for ett kall inn i motoren.
//!
//! De dyre løkkene melder forbruk med [`charge`]. Når budsjettet er brukt opp, svarer de
//! tidlig, og [`run`] erstatter hele resultatet med [`CasError::TooLarge`]. Et halvferdig svar
//! slipper dermed aldri ut, selv om en indre feil blir svelget underveis.

use std::cell::Cell;
use std::time::{Duration, Instant};

use skolecas_expr::Expr;

use crate::error::{CasError, Result};

/// Arbeidsenheter (omtrent én koeffisientoperasjon på små tall).
const UNITS: u64 = 20_000_000;
/// Sikkerhetsnett i tid, for arbeid som koster mer enn enhetene tilsier.
const TIME: Duration = Duration::from_secs(4);
/// Dypeste uttrykkstre som godtas. Motoren er rekursiv og må ikke sprenge stakken.
const MAX_DEPTH: usize = 600;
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

/// Er treet lite og grunt nok? Går gjennom det uten rekursjon.
fn check(expr: &Expr) -> Result<()> {
    let mut stack = vec![(expr, 1usize)];
    let mut nodes = 0;
    while let Some((e, depth)) = stack.pop() {
        nodes += 1;
        if depth > MAX_DEPTH || nodes > MAX_NODES {
            return Err(CasError::TooLarge);
        }
        stack.extend(e.children().into_iter().map(|c| (c, depth + 1)));
    }
    Ok(())
}

struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        STATE.with(|cell| cell.set(None));
    }
}

/// Kjør ett offentlig kall med vakt for størrelsen på `inputs` og et felles budsjett.
pub(crate) fn run<T>(inputs: &[&Expr], job: impl FnOnce() -> Result<T>) -> Result<T> {
    // Nøstede kall deler budsjettet til det ytterste.
    if STATE.with(|cell| cell.get().is_some()) {
        return job();
    }
    for e in inputs {
        check(e)?;
    }
    let state = State { used: 0, checked: 0, start: Instant::now(), exhausted: false };
    STATE.with(|cell| cell.set(Some(state)));
    let _reset = Reset;
    let result = job();
    if exhausted() { Err(CasError::TooLarge) } else { result }
}
