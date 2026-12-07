//! «Send til grafikk» fra Python: seriene i et matplotlib-plott blir punktlister i grafikken, og
//! `plot`-seriene får i tillegg `Polylinje(liste)`. Alt bygges som `Expr` (ingen tekst limes
//! sammen), og alt er ett angresteg.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use skolecas_doc::ViewportBounds;
use skolecas_expr::commands::{self, Op, Owner, PathOp};
use skolecas_expr::{Expr, Message, Number, msg};
use skolecas_geo::{Construction, Definition, GeoValue, ObjectKind};

use crate::Session;

/// Flest punkter i én serie; resten tynnes ut.
pub const MAX_POINTS: usize = 5_000;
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
    pub points: Vec<[f64; 2]>,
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
    points: Vec<[f64; 2]>,
}

/// Et tall som `Expr`; negative tall er et minustegn foran, som parseren lager dem.
fn number(value: f64) -> Expr {
    let magnitude = value.abs();
    let n = if magnitude.fract() == 0.0 && magnitude < 1e15 {
        Number::from(magnitude as i64)
    } else {
        Number::decimal(magnitude).expect("endelig tall")
    };
    let expr = Expr::Number(n);
    if value < 0.0 && magnitude != 0.0 { Expr::negate(expr) } else { expr }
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

/// Punktene som skal sendes, tynnet til taket. `line` bevarer formen; `points` tynnes jevnt.
fn thinned(points: Vec<[f64; 2]>, kind: SeriesKind) -> Vec<[f64; 2]> {
    if points.len() <= MAX_POINTS {
        return points;
    }
    match kind {
        SeriesKind::Line => thin_shape(&points, MAX_POINTS),
        SeriesKind::Points => thin_evenly(&points, MAX_POINTS),
    }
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
            if !items.is_empty() && items.iter().all(|p| matches!(p, GeoValue::Point(_))))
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
    fn series_name(&self, label: &str, used: &HashSet<String>) -> (String, bool) {
        let c = self.construction();
        if let Some(base) = label_name(label).filter(|n| usable(n)) {
            for name in variants(&base).filter(|n| !used.contains(n)) {
                if c.find(&name).is_none() {
                    return (name, false);
                }
                if is_point_list(c, &name) && name == base {
                    return (name, true);
                }
            }
        }
        let name = (1..)
            .map(|n| format!("{FALLBACK_NAME}{n}"))
            .find(|n| c.find(n).is_none() && !used.contains(n))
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
            if c.find(&name).is_none() && usable(&name) {
                return Some(name);
            }
        }
        None
    }

    /// Legg seriene inn i grafikken som ett angresteg, og sett utsnittet. Ved feil er ingenting
    /// endret.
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
            let finite: Vec<[f64; 2]> = series
                .points
                .into_iter()
                .filter(|p| p[0].is_finite() && p[1].is_finite())
                .collect();
            if finite.is_empty() {
                return Err(msg!("python.emptySeries", number = index + 1));
            }
            let from = finite.len();
            let points = thinned(finite, series.kind);
            let (name, exists) = self.series_name(&series.name, &used);
            used.insert(name.clone());
            if points.len() < from {
                thinned_series.push(PythonThinned { name: name.clone(), from, to: points.len() });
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
                        .map(|p| Expr::Tuple(vec![number(p[0]), number(p[1])]))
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
