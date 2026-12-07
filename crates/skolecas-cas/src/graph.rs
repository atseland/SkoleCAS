//! Nullpunkter og topp- og bunnpunkter som tall, for grafen, algebrafeltet og skjermleseren. Det er
//! det samme svaret som kommandoene `Nullpunkt` og `Ekstremalpunkt` gir; her står det bare som
//! `f64` sammen med det kallerne trenger å vite: er svaret tilnærmet, og kunne søket se alt?
//!
//! Analytisk der det går. Lar likningen seg ikke løse for hele tallinja (uendelig mange løsninger,
//! eller ingen eksakt form), søkes det numerisk i definisjonsmengden funksjonen har, og svaret sier
//! fra om området ([`GraphPoints::searched`]). Har funksjonen ingen (eller bare en ende av en),
//! sier svaret at det trengs et utsnitt ([`GraphPoints::needs_view`]); [`graph_points_in`] leter da
//! i utsnittet.

use skolecas_expr::{BindVar, EmptyEnv, Expr, eval_f64};

use crate::analysis::{PointKind, periodic};
use crate::budget;
use crate::error::{CasError, Result};
use crate::solve::Root;
use crate::{convert, numeric, stationary_points};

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
    /// Hele tallinja lot seg ikke løse, og funksjonen har ingen definisjonsmengde å lete i: svaret
    /// er tomt til [`graph_points_in`] får et utsnitt å lete i. Det samme gjelder når svaret har
    /// [`GraphPoints::families`]: [`GraphPoints::in_view`] setter inn de som er i utsnittet.
    pub needs_view: bool,
    /// Uendelig mange eksakte punkter, en familie per generell løsning med heltallsparameter.
    pub families: Vec<PointFamily>,
}

/// Punktene `x(k)` for alle heltall `k`: en generell løsning (`π/6 + k·2π`) som CAS har løst én
/// gang, og som kan settes inn i et utsnitt uten å løse likningen på nytt.
#[derive(Debug, Clone, PartialEq)]
pub struct PointFamily {
    /// Heltallsparameteren i `x` og `value`.
    pub param: String,
    /// `x` til punktet, uttrykt i parameteren.
    pub x: Expr,
    /// Funksjonen satt inn i `x`. Er den ikke et tall for en `k`, er ikke punktet definert der.
    pub value: Expr,
    /// Topp eller bunn; `None` for nullpunkter.
    pub kind: Option<PointKind>,
    /// `x(0)`.
    pub origin: f64,
    /// `x(k + 1) - x(k)`; `x` er lineær i `k`.
    pub step: f64,
    /// Familien gjelder bare for `k ≥ low`, `k ≤ high` og ikke for `except` (fra
    /// definisjonsmengden: `x ≥ 0` gir `low = 0`).
    pub low: Option<i64>,
    pub high: Option<i64>,
    pub except: Vec<i64>,
}

/// Høyst så mange punkter fra familiene settes inn for ett utsnitt. Et svært utzoomet utsnitt gir
/// bare de nærmest midten, og svaret sier fra om at søket ikke så alt.
pub const MAX_FAMILY_POINTS: usize = 100;

impl PointFamily {
    fn at(&self, k: i64, e: &Expr) -> Option<f64> {
        let env = BindVar { name: &self.param, value: k as f64, parent: &EmptyEnv };
        eval_f64(e, &env).ok()
    }

    /// Heltallene `k` som kan gi `x(k)` i `[a, b]`, tett nok til at avrunding ikke mister en ende.
    fn range(&self, (a, b): (f64, f64)) -> (f64, f64) {
        let (p, q) = ((a - self.origin) / self.step, (b - self.origin) / self.step);
        (p.min(q) - 1e-6, p.max(q) + 1e-6)
    }
}

impl GraphPoints {
    /// Punktene til familiene for de `k` som ligger i `view`, sammen med de endelig mange punktene.
    /// Eksakt: ingenting letes numerisk, og svaret er ikke merket tilnærmet. Svaret har høyst
    /// [`MAX_FAMILY_POINTS`] punkter fra familiene, de nærmest midten av utsnittet.
    pub fn in_view(&self, view: (f64, f64)) -> GraphPoints {
        let mid = 0.5 * (view.0 + view.1);
        let mut complete = self.complete;
        let mut found: Vec<GraphPoint> = Vec::new();
        for family in &self.families {
            let (from, to) = family.range(view);
            let centre = ((mid - family.origin) / family.step).round();
            // Et vindu rundt midten; resten av utsnittet ses ikke.
            let half = (MAX_FAMILY_POINTS / 2) as f64 + 1.0;
            let (lo, hi) = (from.max(centre - half).ceil(), to.min(centre + half).floor());
            if !(lo.is_finite() && hi.is_finite()) {
                complete = false;
                continue;
            }
            if from < lo - 1.0 || to > hi + 1.0 {
                complete = false;
            }
            for k in lo as i64..=hi as i64 {
                if family.low.is_some_and(|l| k < l)
                    || family.high.is_some_and(|h| k > h)
                    || family.except.contains(&k)
                {
                    continue;
                }
                let (Some(x), Some(value)) = (family.at(k, &family.x), family.at(k, &family.value))
                else {
                    continue;
                };
                if !(x.is_finite() && value.is_finite() && x >= view.0 && x <= view.1) {
                    continue;
                }
                let y = if family.kind.is_some() { value } else { 0.0 };
                found.push(GraphPoint { x, y, kind: family.kind });
            }
        }
        if found.len() > MAX_FAMILY_POINTS {
            found.sort_by(|a, b| (a.x - mid).abs().total_cmp(&(b.x - mid).abs()));
            found.truncate(MAX_FAMILY_POINTS);
            complete = false;
        }
        found.extend(self.points.iter().copied());
        found.sort_by(|a, b| a.x.total_cmp(&b.x));
        // To familier kan møtes i samme punkt.
        found.dedup_by(|a, b| (a.x - b.x).abs() <= 1e-9 * b.x.abs().max(1.0));
        GraphPoints {
            points: found,
            approximate: self.approximate,
            complete,
            searched: None,
            needs_view: false,
            families: Vec::new(),
        }
    }
}

/// Punktene til `f` (en funksjon med eventuell definisjonsmengde, eller et uttrykk) i variabelen
/// `var`. Uten `range` gjelder hele definisjonsmengden. Med `range` er det punktene i det lukkede
/// intervallet; topp- og bunnpunktene er da bare de indre og endene av definisjonsmengden.
pub fn graph_points(wanted: Wanted, f: &Expr, var: &str, range: Option<(f64, f64)>) -> GraphPoints {
    marked(|| search(wanted, f, var, range))
}

/// Som [`graph_points`] over hele tallinja, men leter numerisk i `view` der funksjonen mangler
/// definisjonsmengde (eller en ende av den) og svaret ikke kan gis analytisk. Svaret merkes
/// tilnærmet og har området i [`GraphPoints::searched`]. Forsøket på å løse for hele tallinja
/// gjøres ikke her; det er [`graph_points`] sitt svar, som kalleren kan huske.
pub fn graph_points_in(wanted: Wanted, f: &Expr, var: &str, view: (f64, f64)) -> GraphPoints {
    marked(|| match crate::search_area(f, var, Some(view)) {
        Some(area) => done(attempt(wanted, f, var, Some(area)), None, Some(area)),
        None => GraphPoints { complete: true, ..GraphPoints::default() },
    })
}

fn marked(run: impl FnOnce() -> GraphPoints) -> GraphPoints {
    // Merkene hører til kallet her, ikke til CAS-raden som kanskje er i gang.
    let outer = (budget::take_approximated(), budget::take_incomplete());
    let found = budget::best_effort(run);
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

/// Punktene fra et forsøk, stigende og innenfor `range`.
fn done(a: Attempt, range: Option<(f64, f64)>, searched: Option<(f64, f64)>) -> GraphPoints {
    let mut points = a.points;
    points.sort_by(|a, b| a.x.total_cmp(&b.x));
    points.retain(|p| range.is_none_or(|(a, b)| p.x >= a && p.x <= b));
    GraphPoints {
        points,
        approximate: a.approximate,
        complete: a.complete,
        searched,
        needs_view: false,
        families: Vec::new(),
    }
}

/// Den generelle løsningen for hele tallinja, når funksjonen har en: punktene som familier. En
/// funksjon med oppgitt definisjonsmengde får ikke det; den har sitt eget (endelige) søk.
fn periodic_answer(wanted: Wanted, f: &Expr, var: &str) -> Option<GraphPoints> {
    // En definisjonsmengde med to ender har sitt eget (endelige) søk.
    let given = matches!(f, Expr::Assign { domain: Some(_), .. });
    if given && crate::search_area(f, var, None).is_some() {
        return None;
    }
    let found = budget::run(&[f], || {
        let node = crate::function_node(f)?;
        let (fixed, families) = match wanted {
            Wanted::Roots => {
                let domain = crate::domain_of(f, var)?;
                let Some(found) = periodic::zeros(&node, var, &domain, given)? else {
                    return Ok(None);
                };
                (found.fixed, found.families)
            }
            Wanted::Extrema => {
                match periodic::extrema(&node, var, (&crate::domain_of(f, var)?, given))? {
                    Some(families) => (Vec::new(), families),
                    None => return Ok(None),
                }
            }
        };
        let mut out = Vec::new();
        for family in &families {
            out.push(PointFamily {
                param: family.param.clone(),
                x: convert::to_expr(&family.x)?,
                value: convert::to_expr(&family.value)?,
                kind: family.kind,
                origin: family.origin,
                step: family.step,
                low: family.limits.low,
                high: family.limits.high,
                except: family.limits.except.clone(),
            });
        }
        let points = fixed.iter().filter_map(zero).collect();
        Ok(Some((points, out)))
    });
    let (points, families) = found.ok().flatten()?;
    let needs_view = !families.is_empty();
    Some(GraphPoints { points, complete: true, needs_view, families, ..GraphPoints::default() })
}

fn search(wanted: Wanted, f: &Expr, var: &str, range: Option<(f64, f64)>) -> GraphPoints {
    if range.is_some() {
        // Nullpunkter løses først eksakt for hele tallinja og siles etterpå; går ikke det, letes det
        // numerisk i intervallet.
        if wanted == Wanted::Roots {
            let all = attempt(wanted, f, var, None);
            if !all.points.is_empty() || all.complete {
                return done(all, range, None);
            }
        }
        return done(attempt(wanted, f, var, range), range, None);
    }
    let whole = attempt(wanted, f, var, None);
    if !whole.points.is_empty() || whole.complete {
        return done(whole, None, None);
    }
    // Har likningen en generell løsning, gir den eksakte punkter i hvert utsnitt.
    if let Some(general) = periodic_answer(wanted, f, var) {
        return general;
    }
    // Bare en definisjonsmengde med begge ender gir et sted å lete uten utsnitt.
    match crate::search_area(f, var, None) {
        Some(area) => done(attempt(wanted, f, var, Some(area)), None, Some(area)),
        None => GraphPoints { needs_view: true, ..done(whole, None, None) },
    }
}
