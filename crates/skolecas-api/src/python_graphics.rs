//! «Send til grafikk» fra Python: seriene i et matplotlib-plott blir punktlister i grafikken, og
//! `plot`-seriene får i tillegg `Polylinje(liste)`. Alt bygges som `Expr` (ingen tekst limes
//! sammen), og alt er ett angresteg.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use skolecas_doc::ViewportBounds;
use skolecas_expr::commands::{self, Op, Owner, PathOp};
use skolecas_expr::{BinaryOp, Expr, Message, Number, msg};
use skolecas_geo::{Construction, Definition, GeoValue, ObjectKind};

use crate::Session;

/// Flest punkter i én serie; resten tynnes ut.
pub const MAX_POINTS: usize = 5_000;
/// Flest sammenhengende deler i én linje; ved flere beholdes de lengste.
const MAX_PARTS: usize = 1_000;
/// Flest serier i én sending.
pub const MAX_SERIES: usize = 50;
/// Lengste navn laget av en `label=`, i tegn.
const MAX_NAME: usize = 30;
/// Begynnelsen på reservenavnet, som i `stats_to_graphics`.
const FALLBACK_NAME: &str = "data";
/// Endelsen på polylinjen som hører til en liste: `måling` gir `målingLinje`.
const LINE_SUFFIX: &str = "Linje";
/// Kommandoen som lager polylinjen.
const POLYLINE: Op = Op::Path(PathOp::Polyline);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SeriesKind {
    /// `plot`: punktene og en polylinje gjennom dem.
    Line,
    /// `scatter`: bare punktene.
    Points,
}

/// En serie fra plottet.
#[derive(Debug, Clone, Deserialize)]
pub struct PythonSeriesDto {
    /// `label=` fra matplotlib, eller tom.
    pub name: String,
    pub kind: SeriesKind,
    /// Punktene i rekkefølge. `null` er et brudd i linjen (NaN eller uendelig i matplotlib); en
    /// `line`-serie får da flere deler. Ved `points` hoppes brudd over.
    pub points: Vec<Option<[f64; 2]>>,
}

/// Det Python sender til grafikken.
#[derive(Debug, Clone, Deserialize)]
pub struct PythonSeries {
    pub series: Vec<PythonSeriesDto>,
    /// Plottets `xlim` og `ylim`; blir grafikkutsnittet.
    #[serde(default)]
    pub view: Option<ViewportBounds>,
}

/// En serie som hadde flere punkter enn taket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PythonThinned {
    /// Navnet på punktlisten.
    pub name: String,
    /// Antall punkter Python sendte (endelige).
    pub from: usize,
    /// Antall punkter som ble igjen.
    pub to: usize,
}

/// Svaret på `python_to_graphics`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PythonSent {
    /// Nye objekter: punktlistene og polylinjene, i rekkefølgen de ble laget.
    pub created: Vec<String>,
    /// Punktlister som fantes fra før og fikk nye punkter.
    pub updated: Vec<String>,
    pub thinned: Vec<PythonThinned>,
    /// Id-ene til objektene som ble laget eller endret.
    pub ids: Vec<u64>,
    /// Utsnittet som ble satt. `null` når Python ikke sendte ett, eller det ikke var gyldig
    /// (grensene må være endelige, med min under maks). Grensesnittet viser det det får her.
    pub view: Option<ViewportBounds>,
}

/// Hva som skjer med én serie.
struct Plan {
    name: String,
    exists: bool,
    /// Navnet på polylinjen som skal lages.
    polyline: Option<String>,
    /// Punktene; `None` er et udefinert punkt som deler polylinjen.
    points: Vec<Option<[f64; 2]>>,
}

/// Et udefinert punkt i en liste: `(0/0, 0/0)` regnes ikke ut til noe tall, og `Polylinje` deler
/// kurven der.
fn undefined_point() -> Expr {
    let nan = || Expr::binary(BinaryOp::Div, Expr::int(0), Expr::int(0));
    Expr::Tuple(vec![nan(), nan()])
}

/// Et tall som `Expr`; negative tall er et minustegn foran, som parseren lager dem. `None` for
/// NaN og uendelig.
fn number(value: f64) -> Option<Expr> {
    let magnitude = value.abs();
    let n = if magnitude.fract() == 0.0 && magnitude < 1e15 {
        Number::from(magnitude as i64)
    } else {
        Number::decimal(magnitude)?
    };
    let expr = Expr::Number(n);
    Some(if value < 0.0 && magnitude != 0.0 { Expr::negate(expr) } else { expr })
}

/// Jevn uttynning som beholder første og siste punkt.
fn thin_evenly(points: &[[f64; 2]], to: usize) -> Vec<[f64; 2]> {
    let last = points.len() - 1;
    (0..to).map(|k| points[(k * last + (to - 1) / 2) / (to - 1)]).collect()
}

/// Største-trekant-i-bøtte: velger i hver bøtte punktet som spenner ut størst trekant med forrige
/// valgte og gjennomsnittet av neste bøtte, så formen på kurven bevares. Første og siste beholdes.
fn thin_shape(points: &[[f64; 2]], to: usize) -> Vec<[f64; 2]> {
    let inner = &points[1..points.len() - 1];
    let buckets = to - 2;
    let size = inner.len() as f64 / buckets as f64;
    let range = |b: usize| {
        ((b as f64 * size) as usize, (((b + 1) as f64 * size) as usize).min(inner.len()))
    };
    let mut out = Vec::with_capacity(to);
    out.push(points[0]);
    let mut previous = points[0];
    for b in 0..buckets {
        let (from, until) = range(b);
        let next = if b + 1 < buckets {
            let (a, z) = range(b + 1);
            let slice = &inner[a..z.max(a + 1).min(inner.len())];
            let n = slice.len() as f64;
            [
                slice.iter().map(|p| p[0]).sum::<f64>() / n,
                slice.iter().map(|p| p[1]).sum::<f64>() / n,
            ]
        } else {
            points[points.len() - 1]
        };
        let area = |p: &[f64; 2]| {
            ((previous[0] - next[0]) * (p[1] - previous[1])
                - (previous[0] - p[0]) * (next[1] - previous[1]))
                .abs()
        };
        let chosen = inner[from..until.max(from + 1)]
            .iter()
            .max_by(|a, b| area(a).total_cmp(&area(b)))
            .copied()
            .unwrap_or(inner[from]);
        out.push(chosen);
        previous = chosen;
    }
    out.push(points[points.len() - 1]);
    out
}

/// Punktene tynnet til `to`. `line` bevarer formen; `points` tynnes jevnt.
fn thin_to(points: Vec<[f64; 2]>, kind: SeriesKind, to: usize) -> Vec<[f64; 2]> {
    if points.len() <= to {
        return points;
    }
    match kind {
        SeriesKind::Line => thin_shape(&points, to),
        SeriesKind::Points => thin_evenly(&points, to),
    }
}

/// Punktene som skal sendes, tynnet til taket.
fn thinned(points: Vec<[f64; 2]>, kind: SeriesKind) -> Vec<[f64; 2]> {
    thin_to(points, kind, MAX_POINTS)
}

/// Delene av en linje, tynnet slik at punktene og bruddene mellom dem til sammen holder taket.
/// Hver del beholder endepunktene; resten av plassen fordeles etter lengde.
fn thin_parts(mut parts: Vec<Vec<[f64; 2]>>) -> Vec<Vec<[f64; 2]>> {
    if parts.len() > MAX_PARTS {
        let mut longest: Vec<usize> = (0..parts.len()).collect();
        longest.sort_by_key(|&i| std::cmp::Reverse(parts[i].len()));
        let keep: HashSet<usize> = longest.into_iter().take(MAX_PARTS).collect();
        let mut index = 0;
        parts.retain(|_| {
            index += 1;
            keep.contains(&(index - 1))
        });
    }
    let budget = MAX_POINTS.saturating_sub(parts.len() - 1);
    if parts.iter().map(Vec::len).sum::<usize>() <= budget {
        return parts;
    }
    let base: Vec<usize> = parts.iter().map(|p| p.len().min(2)).collect();
    let spare = budget.saturating_sub(base.iter().sum::<usize>());
    let extra_total: usize = parts.iter().zip(&base).map(|(p, b)| p.len() - b).sum();
    parts
        .into_iter()
        .zip(base)
        .map(|(part, base)| {
            let extra = (part.len() - base) as u128 * spare as u128 / extra_total.max(1) as u128;
            let to = base + extra as usize;
            thin_to(part, SeriesKind::Line, to)
        })
        .collect()
}

/// Teksten i `label=` som navn: matte mellom `$` og alt som ikke er bokstav eller siffer fjernes.
fn label_name(label: &str) -> Option<String> {
    let mut name = String::new();
    let mut math = false;
    for c in label.chars() {
        match c {
            '$' => math = !math,
            _ if math => {}
            c if c.is_alphabetic() || c.is_ascii_digit() => name.push(c),
            _ => {}
        }
    }
    let name: String = name.chars().take(MAX_NAME).collect();
    name.chars().next().is_some_and(char::is_alphabetic).then_some(name)
}

/// Godtar objektmodellen navnet? Samme regel som ved inntasting, uten å røre dokumentet.
fn usable(name: &str) -> bool {
    Construction::new().input(Expr::assign(name, None, Expr::int(1))).is_ok()
}

/// En punktliste skrevet som uttrykk: den kan defineres på nytt uten å miste det som bygger på den.
fn is_point_list(c: &Construction, name: &str) -> bool {
    let Some(object) = c.find(name).and_then(|id| c.get(id)) else { return false };
    object.kind == ObjectKind::List
        && matches!(object.definition, Definition::Expression(_))
        && matches!(&object.value, GeoValue::List(items)
            if items.iter().any(|p| matches!(p, GeoValue::Point(_)))
                && items.iter().all(|p| matches!(p, GeoValue::Point(_) | GeoValue::Undefined)))
}

/// Er `name` en `Polylinje` av listen `list`?
fn is_polyline_of(c: &Construction, name: &str, list: &str) -> bool {
    let Some(object) = c.find(name).and_then(|id| c.get(id)) else { return false };
    let Definition::Expression(expr) = &object.definition else { return false };
    let call = match expr {
        Expr::Assign { .. } => expr.assigned_value(),
        other => Some(other),
    };
    matches!(call, Some(Expr::Call { name: command, args })
        if commands::find_any_case(Owner::Path, command).is_some_and(|c| c.op == POLYLINE)
            && matches!(args.as_slice(), [Expr::Symbol(s)] if s == list))
}

/// Navnet og variantene `navn2`, `navn3` … i rekkefølge.
fn variants(base: &str) -> impl Iterator<Item = String> + '_ {
    std::iter::once(base.to_owned()).chain((2..).map(move |n| format!("{base}{n}")))
}

impl Session {
    /// Navn på en serie: fra `label=` når det går, ellers første ledige `data1`, `data2` …. Et navn
    /// som er en punktliste fra før, brukes på nytt (listen defineres om); er det tatt av noe
    /// annet, tas neste ledige variant.
    #[expect(
        clippy::expect_used,
        reason = "søket går gjennom uendelig mange navn, og bare endelig mange er tatt"
    )]
    fn series_name(&self, label: &str, used: &HashSet<String>) -> (String, bool) {
        let c = self.construction();
        if let Some(base) = label_name(label).filter(|n| usable(n)) {
            for name in variants(&base).filter(|n| !used.contains(n)) {
                if !c.name_taken(&name) {
                    return (name, false);
                }
                if is_point_list(c, &name) && name == base {
                    return (name, true);
                }
            }
        }
        let name = (1..)
            .map(|n| format!("{FALLBACK_NAME}{n}"))
            .find(|n| !c.name_taken(n) && !used.contains(n))
            .expect("uendelig mange navn");
        (name, false)
    }

    /// Navnet på polylinjen til `list`, eller `None` når den fins fra før.
    fn polyline_name(&self, list: &str, used: &HashSet<String>) -> Option<String> {
        let c = self.construction();
        let base = format!("{list}{LINE_SUFFIX}");
        for name in variants(&base).filter(|n| !used.contains(n)) {
            if is_polyline_of(c, &name, list) {
                return None;
            }
            if !c.name_taken(&name) && usable(&name) {
                return Some(name);
            }
        }
        None
    }

    /// Legg seriene inn i grafikken som ett angresteg, og sett utsnittet. Ved feil er ingenting
    /// endret.
    #[expect(clippy::expect_used, reason = "parts starter med én del og blir aldri tom")]
    pub fn python_to_graphics(&mut self, request: PythonSeries) -> Result<PythonSent, Message> {
        if request.series.is_empty() {
            return Err(msg!("python.noSeries"));
        }
        if request.series.len() > MAX_SERIES {
            return Err(msg!("python.tooManySeries", max = MAX_SERIES));
        }
        let mut used = HashSet::new();
        let mut plans = Vec::new();
        let mut thinned_series = Vec::new();
        for (index, series) in request.series.into_iter().enumerate() {
            // Et ikke-endelig punkt er et brudd; i en linje deler det, ellers hoppes det over.
            let mut parts: Vec<Vec<[f64; 2]>> = vec![Vec::new()];
            for p in series.points {
                match p.filter(|p| p[0].is_finite() && p[1].is_finite()) {
                    Some(p) => parts.last_mut().expect("minst én del").push(p),
                    None if series.kind == SeriesKind::Line => parts.push(Vec::new()),
                    None => {}
                }
            }
            parts.retain(|p| !p.is_empty());
            let from: usize = parts.iter().map(Vec::len).sum();
            if from == 0 {
                return Err(msg!("python.emptySeries", number = index + 1));
            }
            let parts = match series.kind {
                SeriesKind::Line => thin_parts(parts),
                SeriesKind::Points => vec![thinned(parts.concat(), SeriesKind::Points)],
            };
            let to: usize = parts.iter().map(Vec::len).sum();
            let points: Vec<Option<[f64; 2]>> = parts
                .into_iter()
                .enumerate()
                .flat_map(|(i, part)| {
                    (i > 0).then_some(None).into_iter().chain(part.into_iter().map(Some))
                })
                .collect();
            let (name, exists) = self.series_name(&series.name, &used);
            used.insert(name.clone());
            if to < from {
                thinned_series.push(PythonThinned { name: name.clone(), from, to });
            }
            let polyline = (series.kind == SeriesKind::Line)
                .then(|| self.polyline_name(&name, &used))
                .flatten();
            used.extend(polyline.clone());
            plans.push(Plan { name, exists, polyline, points });
        }

        let mut created = Vec::new();
        let mut updated = Vec::new();
        let ids = self
            .construction_mut()
            .transaction(|c| {
                let mut ids = Vec::new();
                for plan in &plans {
                    let items = plan
                        .points
                        .iter()
                        .map(|p| match p {
                            // Punktene er filtrert til endelige tall over; et som likevel
                            // ikke er det, blir et brudd.
                            Some(p) => match (number(p[0]), number(p[1])) {
                                (Some(x), Some(y)) => Expr::Tuple(vec![x, y]),
                                _ => undefined_point(),
                            },
                            None => undefined_point(),
                        })
                        .collect();
                    let list = Expr::assign(plan.name.clone(), None, Expr::List(items));
                    ids.extend(c.input(list)?);
                    if plan.exists {
                        updated.push(plan.name.clone());
                    } else {
                        created.push(plan.name.clone());
                    }
                    if let Some(line) = &plan.polyline {
                        // Linjen viser dataene; punktene under den ville bare gjort den tykk.
                        // Listen er der fortsatt for regresjon og PunktPå.
                        if !plan.exists
                            && let Some(&list) = ids.last()
                        {
                            c.set_visible(list, false)?;
                        }
                        let call = Expr::call(
                            commands::norwegian(POLYLINE),
                            vec![Expr::symbol(plan.name.clone())],
                        );
                        ids.extend(c.input(Expr::assign(line.clone(), None, call))?);
                        created.push(line.clone());
                    }
                }
                Ok(ids.into_iter().map(|id| id.0).collect::<Vec<u64>>())
            })
            .map_err(|e| crate::errors::geo_error(&e, None))?;

        let view = request.view.filter(|v| {
            [v.xmin, v.xmax, v.ymin, v.ymax].iter().all(|n| n.is_finite())
                && v.xmin < v.xmax
                && v.ymin < v.ymax
        });
        if let Some(bounds) = view {
            let target = &mut self.frame.views.graphics;
            target.viewport = bounds;
            target.viewport_saved = true;
            self.sync_search_view();
        }
        Ok(PythonSent { created, updated, thinned: thinned_series, ids, view })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(n: usize) -> Vec<[f64; 2]> {
        (0..n).map(|i| [i as f64, (i as f64 * 0.01).sin()]).collect()
    }

    #[test]
    fn number_refuses_nan_and_infinity() {
        assert_eq!(number(f64::NAN), None);
        assert_eq!(number(f64::INFINITY), None);
        assert_eq!(number(f64::NEG_INFINITY), None);
        assert!(number(-2.5).is_some());
    }

    #[test]
    fn thinning_keeps_the_ends_and_the_cap() {
        let points = wave(20_000);
        for kind in [SeriesKind::Line, SeriesKind::Points] {
            let out = thinned(points.clone(), kind);
            assert_eq!(out.len(), MAX_POINTS);
            assert_eq!(out[0], points[0]);
            assert_eq!(out[MAX_POINTS - 1], points[19_999]);
            assert!(out.windows(2).all(|w| w[0][0] < w[1][0]), "uendret rekkefølge");
        }
    }

    #[expect(clippy::float_cmp, reason = "testen ser etter en verdi som står urørt i dataene")]
    #[test]
    fn shape_thinning_keeps_a_lone_spike() {
        let mut points = wave(10_000);
        points[4_321][1] = 50.0;
        assert!(thinned(points, SeriesKind::Line).iter().any(|p| p[1] == 50.0));
    }

    #[test]
    fn labels_become_names() {
        assert_eq!(label_name("måling 1").as_deref(), Some("måling1"));
        assert_eq!(label_name("$y = x^2$ kurve").as_deref(), Some("kurve"));
        assert_eq!(label_name("$y$"), None);
        assert_eq!(label_name("1. forsøk"), None);
        assert_eq!(label_name(""), None);
    }
}
