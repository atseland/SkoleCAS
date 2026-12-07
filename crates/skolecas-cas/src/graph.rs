//! Nullpunkter og topp- og bunnpunkter som tall, for grafen, algebrafeltet og skjermleseren. Det er
//! det samme svaret som kommandoene `Nullpunkt` og `Ekstremalpunkt` gir; her står det bare som
//! `f64` sammen med det kallerne trenger å vite: er svaret tilnærmet, og kunne søket se alt?
//!
//! Analytisk der det går. Lar likningen seg ikke løse for hele tallinja (uendelig mange løsninger,
//! eller ingen eksakt form), søkes det numerisk i [`GRAPH_RANGE`], eller i definisjonsmengden
//! funksjonen har, og svaret sier fra om området ([`GraphPoints::searched`]).

use skolecas_expr::{EmptyEnv, Expr, eval_f64};

use crate::analysis::PointKind;
use crate::budget;
use crate::error::{CasError, Result};
use crate::solve::Root;
use crate::{numeric, stationary_points};

/// Området et numerisk søk uten definisjonsmengde går over når hele tallinja ikke kan dekkes.
pub const GRAPH_RANGE: (f64, f64) = (-20.0, 20.0);

/// Hva som skal finnes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    Roots,
    /// Topp- og bunnpunkter, ikke terrassepunkter.
    Extrema,
}

/// Et punkt på grafen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphPoint {
    pub x: f64,
    pub y: f64,
    /// Topp eller bunn; `None` for nullpunkter.
    pub kind: Option<PointKind>,
}

/// Punktene et søk fant.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GraphPoints {
    /// Stigende etter `x`.
    pub points: Vec<GraphPoint>,
    /// Noen av punktene er funnet numerisk.
    pub approximate: bool,
    /// `false` når funksjonen svinger tettere enn det numeriske søket kan se, så det kan mangle punkter.
    pub complete: bool,
    /// Området det er søkt numerisk i fordi hele tallinja ikke lot seg løse.
    pub searched: Option<(f64, f64)>,
}

/// Punktene til `f` (en funksjon med eventuell definisjonsmengde, eller et uttrykk) i variabelen
/// `var`. Uten `range` gjelder hele definisjonsmengden. Med `range` er det punktene i det lukkede
/// intervallet; topp- og bunnpunktene er da bare de indre og endene av definisjonsmengden.
pub fn graph_points(wanted: Wanted, f: &Expr, var: &str, range: Option<(f64, f64)>) -> GraphPoints {
    // Merkene hører til kallet her, ikke til CAS-raden som kanskje er i gang.
    let outer = (budget::take_approximated(), budget::take_incomplete());
    let found = budget::best_effort(|| search(wanted, f, var, range));
    budget::set_approximated(outer.0);
    if outer.1 {
        budget::mark_incomplete();
    }
    found
}

/// Ett forsøk: punktene, om noen er tilnærmet, og om søket så alt.
struct Attempt {
    points: Vec<GraphPoint>,
    approximate: bool,
    complete: bool,
}

fn attempt(wanted: Wanted, f: &Expr, var: &str, range: Option<(f64, f64)>) -> Attempt {
    budget::take_approximated();
    budget::take_incomplete();
    let result = run(wanted, f, var, range);
    let (approximate, incomplete) = (budget::take_approximated(), budget::take_incomplete());
    match result {
        Ok((points, exact)) => {
            Attempt { points, approximate: approximate || !exact, complete: !incomplete }
        }
        // Et intervallsøk uten treff (`nothing_found`) eller en strekning av nuller er ikke et søk
        // som mistet noe. `noSolutionTryInterval` (hele tallinja, ingen treff) er ikke et bevis.
        Err(e) => Attempt {
            points: Vec::new(),
            approximate,
            complete: !incomplete && is_empty_answer(&e, range),
        },
    }
}

/// Er feilen et ferdig svar om at det ikke finnes noe? Et søk uten treff over hele tallinja er ikke
/// et bevis (det søker bare i et stort område), men i et valgt intervall er det svaret.
fn is_empty_answer(e: &CasError, range: Option<(f64, f64)>) -> bool {
    matches!(e, CasError::Unsupported(m) if match &*m.code {
        "cas.zeroOnInterval" => true,
        "cas.noSolutionInInterval" => range.is_some(),
        _ => false,
    })
}

fn run(
    wanted: Wanted,
    f: &Expr,
    var: &str,
    range: Option<(f64, f64)>,
) -> Result<(Vec<GraphPoint>, bool)> {
    match wanted {
        Wanted::Roots => {
            let roots = crate::roots_found(f, var, range)?;
            let exact = roots.iter().all(|r| r.exact);
            let points = roots.iter().filter_map(zero).collect();
            Ok((points, exact))
        }
        Wanted::Extrema => {
            let kinds = [PointKind::Maximum, PointKind::Minimum];
            let found = stationary_points(f, var, range, None, &kinds)?;
            let points = found
                .iter()
                .filter_map(|(kind, point)| {
                    let Expr::Tuple(xy) = point else { return None };
                    let [x, y] = xy.as_slice() else { return None };
                    Some(GraphPoint { x: value(x)?, y: value(y)?, kind: Some(*kind) })
                })
                .collect();
            // Det er punktene som merkes tilnærmet, ikke arbeidet underveis.
            Ok((points, true))
        }
    }
}

fn value(e: &Expr) -> Option<f64> {
    eval_f64(e, &EmptyEnv).ok().filter(|v| v.is_finite())
}

fn zero(root: &Root) -> Option<GraphPoint> {
    let x = numeric::value(&root.value)?;
    Some(GraphPoint { x, y: 0.0, kind: None })
}

fn search(wanted: Wanted, f: &Expr, var: &str, range: Option<(f64, f64)>) -> GraphPoints {
    let sorted = |mut points: Vec<GraphPoint>| {
        points.sort_by(|a, b| a.x.total_cmp(&b.x));
        points
    };
    let in_range = |x: f64| range.is_none_or(|(a, b)| x >= a && x <= b);
    let done = |a: Attempt, searched| GraphPoints {
        points: sorted(a.points).into_iter().filter(|p| in_range(p.x)).collect(),
        approximate: a.approximate,
        complete: a.complete,
        searched,
    };
    if range.is_some() {
        // Nullpunkter løses først eksakt for hele tallinja og siles etterpå; går ikke det, letes det
        // numerisk i intervallet.
        if wanted == Wanted::Roots {
            let all = attempt(wanted, f, var, None);
            if !all.points.is_empty() || all.complete {
                return done(all, None);
            }
        }
        return done(attempt(wanted, f, var, range), None);
    }
    let whole = attempt(wanted, f, var, None);
    if !whole.points.is_empty() || whole.complete {
        return done(whole, None);
    }
    let area = crate::given_range(f, var).unwrap_or(GRAPH_RANGE);
    done(attempt(wanted, f, var, Some(area)), Some(area))
}
