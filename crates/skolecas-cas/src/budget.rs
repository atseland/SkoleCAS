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
    limit: Duration,
    exhausted: bool,
}

thread_local! {
    static STATE: Cell<Option<State>> = const { Cell::new(None) };
    /// Kortere tidsgrense enn [`TIME`] for kallene som kjører nå, satt av [`with_time_limit`].
    static LIMIT: Cell<Option<Duration>> = const { Cell::new(None) };
    /// Er en del av svaret regnet numerisk (flyttall) fordi motoren ikke fant eksakt form?
    static APPROXIMATED: Cell<bool> = const { Cell::new(false) };
    /// Kunne det numeriske søket ikke se alle løsningene?
    static INCOMPLETE: Cell<bool> = const { Cell::new(false) };
    /// Gir et søk som ikke ser alt, det det fant (merket [`mark_incomplete`]) i stedet for en feil?
    static BEST_EFFORT: Cell<bool> = const { Cell::new(false) };
}

/// Det numeriske søket så ikke alle løsningene (svingninger tettere enn oppløsningen).
pub(crate) fn mark_incomplete() {
    INCOMPLETE.with(|f| f.set(true));
}

/// Les merket og nullstill det.
pub(crate) fn take_incomplete() -> bool {
    INCOMPLETE.with(|f| f.replace(false))
}

/// Gir søkene det de fant selv om de ikke ser alt, mens `job` kjører. For grafen, som viser punktene
/// og sier fra, i stedet for å gi en feil. Kommandoene gir fortsatt feilen.
pub(crate) fn best_effort<T>(job: impl FnOnce() -> T) -> T {
    let before = BEST_EFFORT.with(|f| f.replace(true));
    let out = job();
    BEST_EFFORT.with(|f| f.set(before));
    out
}

pub(crate) fn is_best_effort() -> bool {
    BEST_EFFORT.with(Cell::get)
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

/// Kjør `job` med en kortere tidsgrense enn vanlig for hvert kall inn i motoren. Brukes til oppslag
/// som bare pynter på visningen: tar de lang tid, kastes svaret og kallet gir [`CasError::TooLarge`].
pub fn with_time_limit<T>(limit: Duration, job: impl FnOnce() -> T) -> T {
    /// Setter grensen tilbake, også når `job` går i panic.
    struct Restore(Option<Duration>);
    impl Drop for Restore {
        fn drop(&mut self) {
            LIMIT.with(|l| l.set(self.0));
        }
    }
    let before = LIMIT.with(Cell::get);
    // Nøstede grenser: den korteste gjelder.
    let _restore = Restore(before);
    LIMIT.with(|l| l.set(Some(before.map_or(limit, |b| b.min(limit)))));
    job()
}

/// Meld forbruk. `true` betyr at budsjettet er brukt opp og løkken skal avslutte.
pub(crate) fn charge(units: u64) -> bool {
    STATE.with(|cell| {
        let Some(mut s) = cell.get() else { return false };
        s.used = s.used.saturating_add(units);
        if s.used - s.checked > 200 {
            s.checked = s.used;
            s.exhausted |= s.start.elapsed() > s.limit;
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
    let effort = is_best_effort();
    let limit = LIMIT.with(Cell::get);
    let (result, approximated, incomplete) = std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(LARGE_STACK)
            .spawn_scoped(scope, || {
                LIMIT.with(|l| l.set(limit));
                let result = best_effort_if(effort, || budgeted(job));
                (result, take_approximated(), take_incomplete())
            })
            .map_err(|_| CasError::TooLarge)?;
        Ok::<_, CasError>(thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    })?;
    if approximated {
        mark_approximated();
    }
    if incomplete {
        mark_incomplete();
    }
    result
}

fn best_effort_if<T>(on: bool, job: impl FnOnce() -> T) -> T {
    if on { best_effort(job) } else { job() }
}

fn budgeted<T>(job: impl FnOnce() -> Result<T>) -> Result<T> {
    let limit = LIMIT.with(Cell::get).map_or(TIME, |l| l.min(TIME));
    let state = State { used: 0, checked: 0, start: Instant::now(), limit, exhausted: false };
    STATE.with(|cell| cell.set(Some(state)));
    let _reset = Reset;
    let result = job();
    if exhausted() { Err(CasError::TooLarge) } else { result }
}
