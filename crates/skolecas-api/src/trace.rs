//! Spor: objekter med sporet slått på etterlater det de har vært mens noe dras, en glider flyttes
//! eller animeres, eller en kommando setter en verdi.
//!
//! Bryteren er en egenskap ved objektet (den angres og lagres). Selve sporet hører til visningen:
//! det er ikke i angreloggen, og lagres bare i filen når brukeren har valgt «behold i fil».

use crate::errors::Reason;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::cell::Cell;
use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_geo::{Construction, GeoObject, GeoPrimitive, ObjectId, Shape};

use crate::{DrawItem, Session, Viewport, draw};

/// Flest steg i et spor etter et punkt.
const POINTS: usize = 2000;
/// Flest steg i et spor etter andre former.
const SHAPES: usize = 200;
/// Flest steg i et spor etter en graf eller et geometrisk sted.
const CURVES: usize = 80;
/// Navnet på kommandoene.
const PREFIX: &str = "trace_";

/// Det objektet var i ett steg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Mark {
    /// En form, slik den kunne tegnes.
    Shape(Shape),
    /// Polylinjene til en graf eller kurve, samplet i utsnittet den gang.
    Curves(Vec<Vec<[f64; 2]>>),
}

impl Mark {
    fn limit(&self) -> usize {
        match self {
            Mark::Shape(Shape::Point { .. }) => POINTS,
            Mark::Shape(Shape::Path { .. }) | Mark::Curves(_) => CURVES,
            Mark::Shape(_) => SHAPES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Step {
    mark: Mark,
    /// Fargen objektet hadde da, så sporet viser dynamiske farger.
    color: String,
}

/// Sporene i ett dokument.
#[derive(Debug, Default)]
pub(crate) struct Traces {
    logs: BTreeMap<ObjectId, VecDeque<Step>>,
    /// Sporene lagres med dokumentet.
    keep: bool,
    /// Utsnittet grafikkfeltet sist ble tegnet i; grafer spores der.
    viewport: Cell<Option<Viewport>>,
}

/// Spor på lagringsform, etter objektnavn.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Saved {
    keep: bool,
    traces: Vec<(String, Vec<Value>)>,
}

/// Svaret på `trace_info`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceInfo {
    pub keep: bool,
    /// Objektene som har et spor, og antall steg i det.
    pub objects: Vec<(u64, usize)>,
}

fn traced(object: &GeoObject) -> bool {
    object.style.look.trace
}

fn marks(c: &Construction, object: &GeoObject, viewport: Option<Viewport>) -> Vec<Mark> {
    if object.kind.is_sampled() {
        let Some(vp) = viewport else { return Vec::new() };
        let curves: Vec<Vec<[f64; 2]>> = c
            .curves(object.id, &draw::numeric(&vp))
            .into_iter()
            .map(|line| line.into_iter().map(|(x, y)| [x, y]).collect())
            .collect();
        return if curves.is_empty() { Vec::new() } else { vec![Mark::Curves(curves)] };
    }
    c.primitives_of(object.id).into_iter().map(|p| Mark::Shape(p.shape)).collect()
}

impl Traces {
    pub fn note_viewport(&self, vp: &Viewport) {
        self.viewport.set(Some(*vp));
    }

    /// Legg til det de sporede objektene er nå, der det er nytt.
    pub fn record(&mut self, c: &Construction) {
        for object in c.objects().filter(|o| traced(o) && c.is_shown(o.id)) {
            let color = c.color_of(object.id).unwrap_or_default();
            for mark in marks(c, object, self.viewport.get()) {
                let log = self.logs.entry(object.id).or_default();
                let step = Step { mark, color: color.clone() };
                // Lister gir flere former per steg; de sammenlignes med de siste.
                if log.iter().rev().take(1).any(|last| *last == step) {
                    continue;
                }
                let limit = step.mark.limit();
                while log.len() >= limit {
                    log.pop_front();
                }
                log.push_back(step);
            }
        }
    }

    /// Fjern spor etter objekter som er slettet eller har fått sporet slått av for godt.
    pub fn clear(&mut self, id: Option<ObjectId>) -> bool {
        match id {
            Some(id) => self.logs.remove(&id).is_some(),
            None => {
                let had = !self.logs.is_empty();
                self.logs.clear();
                had
            }
        }
    }

    pub fn reset(&mut self, saved: Saved, c: &Construction) {
        self.keep = saved.keep;
        self.logs = saved
            .traces
            .into_iter()
            .filter_map(|(name, steps)| {
                let id = c.find(&name)?;
                let steps: VecDeque<Step> = steps
                    .into_iter()
                    .filter_map(|v| serde_json::from_value(v).ok())
                    .take(POINTS)
                    .collect();
                Some((id, steps))
            })
            .collect();
    }

    pub fn saved(&self, c: &Construction) -> Option<Saved> {
        if !self.keep {
            return None;
        }
        let traces = self
            .logs
            .iter()
            .filter_map(|(id, log)| {
                let object = c.get(*id).filter(|o| traced(o))?;
                let steps = log.iter().filter_map(|s| serde_json::to_value(s).ok()).collect();
                Some((object.name.clone(), steps))
            })
            .collect();
        Some(Saved { keep: true, traces })
    }

    /// Sporene i utsnittet, svakere enn objektene. `visible` avgjør hvilke objekter som vises nå.
    pub fn items(
        &self,
        c: &Construction,
        vp: &Viewport,
        visible: impl Fn(ObjectId) -> bool,
    ) -> Vec<DrawItem> {
        let mut out = Vec::new();
        for (id, log) in &self.logs {
            let Some(object) = c.get(*id).filter(|o| traced(o) && c.is_shown(o.id)) else {
                continue;
            };
            if !visible(*id) {
                continue;
            }
            // Punktene samles i grupper med samme farge; resten tegnes som former.
            let mut dots: Vec<(String, Vec<[f64; 2]>)> = Vec::new();
            let mut ghosts = Vec::new();
            for step in log {
                match &step.mark {
                    Mark::Shape(Shape::Point { position }) => {
                        let at = [position.x, position.y];
                        match dots.last_mut().filter(|(color, _)| *color == step.color) {
                            Some((_, points)) => points.push(at),
                            None => dots.push((step.color.clone(), vec![at])),
                        }
                    }
                    Mark::Shape(shape) => {
                        let mut style = object.style.clone();
                        style.color.clone_from(&step.color);
                        style.line_thickness = 1.0;
                        style.fill_opacity = 0.0;
                        let primitive = GeoPrimitive {
                            id: Some(*id),
                            shape: shape.clone(),
                            label: None,
                            style,
                        };
                        ghosts.extend(draw::ghost(&primitive, vp));
                    }
                    Mark::Curves(curves) => {
                        ghosts.extend(curves.iter().map(|points| DrawItem::Polyline {
                            points: points.clone(),
                            style: draw::thin(&object.style, &step.color),
                            object: Some(id.0),
                        }));
                    }
                }
            }
            if !ghosts.is_empty() {
                out.push(DrawItem::Ghost { items: ghosts, object: id.0 });
            }
            out.extend(dots.into_iter().map(|(color, points)| {
                let mut style = draw::thin(&object.style, &color);
                style.point_size = object.style.point_size;
                DrawItem::Dots { points, style, object: id.0 }
            }));
        }
        out
    }
}

impl Session {
    /// Husk hvor de sporede objektene er nå.
    pub(crate) fn record_traces(&mut self) {
        self.traces.record(&self.construction);
    }

    pub fn trace_info(&self) -> TraceInfo {
        TraceInfo {
            keep: self.traces.keep,
            objects: self
                .traces
                .logs
                .iter()
                .filter(|(id, log)| !log.is_empty() && self.construction.get(**id).is_some())
                .map(|(id, log)| (id.0, log.len()))
                .collect(),
        }
    }

    /// Tøm sporet til ett objekt, eller alle. `true` hvis noe ble borte.
    pub fn trace_clear(&mut self, id: Option<u64>) -> bool {
        let cleared = self.traces.clear(id.map(ObjectId));
        if cleared && self.traces.keep {
            self.frame_revision += 1;
        }
        cleared
    }

    /// Velg om sporene lagres med dokumentet.
    pub fn trace_keep(&mut self, keep: bool) {
        if self.traces.keep != keep {
            self.traces.keep = keep;
            self.frame_revision += 1;
        }
    }
}

#[derive(Deserialize)]
struct Clear {
    id: Option<u64>,
}

#[derive(Deserialize)]
struct Keep {
    keep: bool,
}

fn arguments<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, Message> {
    serde_json::from_value(args).map_err(|e| msg!("rpc.arguments", reason = e.to_string()))
}

fn reply(value: impl Serialize) -> Result<Value, Message> {
    serde_json::to_value(value).map_err(Reason::reason)
}

pub(crate) fn handles(command: &str) -> bool {
    command.starts_with(PREFIX)
}

pub(crate) fn rpc(session: &mut Session, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "trace_info" => reply(session.trace_info()),
        "trace_clear" => reply(session.trace_clear(arguments::<Clear>(args)?.id)),
        "trace_keep" => {
            session.trace_keep(arguments::<Keep>(args)?.keep);
            reply(session.trace_info())
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InputResult, PropsPatch};

    const VIEW: Viewport = Viewport {
        xmin: -6.0,
        xmax: 6.0,
        ymin: -4.0,
        ymax: 4.0,
        width_px: 600.0,
        height_px: 400.0,
    };

    fn input(s: &mut Session, text: &str) -> u64 {
        match s.eval_input(text) {
            InputResult::Ok { object } => object.id,
            other => panic!("{text}: {other:?}"),
        }
    }

    fn trace(s: &mut Session, id: u64, on: bool) {
        let patch = PropsPatch { trace: Some(on), ..PropsPatch::default() };
        assert_eq!(s.set_props(&[id], &patch), crate::PropsResult::Ok);
    }

    fn dots(s: &Session) -> usize {
        s.draw_list("graphics", &VIEW)
            .items
            .iter()
            .map(|i| match i {
                DrawItem::Dots { points, .. } => points.len(),
                _ => 0,
            })
            .sum()
    }

    #[test]
    fn dragging_leaves_a_trace_that_is_view_state() {
        let mut s = Session::new();
        let a = input(&mut s, "A = (0, 0)");
        let b = input(&mut s, "B = (2, 0)");
        let m = input(&mut s, "M = Midtpunkt(A, B)");
        assert_eq!(dots(&s), 0);
        // Sporet begynner der punktet står når det slås på.
        trace(&mut s, m, true);
        assert_eq!(dots(&s), 1);
        for i in 1..=5 {
            assert!(s.move_point(a, 0.0, f64::from(i) * 0.5, 0.01, Some(1)));
        }
        s.release_gesture(Some(1));
        // Utgangspunktet og de fem stegene.
        assert_eq!(dots(&s), 6);
        assert!(s.move_point(b, 2.0, 1.0, 0.01, None));
        assert_eq!(dots(&s), 7);
        // Angring rører ikke sporet.
        assert!(s.undo());
        assert_eq!(dots(&s), 7);
        let saved = s.dirty();
        assert!(s.trace_clear(None));
        assert_eq!((dots(&s), s.dirty()), (0, saved));
    }

    #[test]
    fn traces_are_saved_only_when_kept() {
        let mut s = Session::new();
        let a = input(&mut s, "a = 1");
        let p = input(&mut s, "P = (a, a^2)");
        let g = input(&mut s, "f(x) = a x");
        trace(&mut s, p, true);
        trace(&mut s, g, true);
        let _ = s.draw_list("graphics", &VIEW);
        assert!(s.set_slider(a, 2.0, None));
        assert!(s.set_slider(a, -1.0, None));
        assert_eq!(dots(&s), 3);
        let loaded = |s: &Session| {
            let mut other = Session::new();
            other.load_document(&s.to_document().expect("dokument")).expect("lasting");
            other
        };
        let other = loaded(&s);
        assert_eq!(dots(&other), 0);
        assert!(other.object(p).expect("punktet").trace);
        s.trace_keep(true);
        let other = loaded(&s);
        assert_eq!(dots(&other), 3);
        assert!(other.trace_info().keep && !other.dirty());
        let ghosts = other
            .draw_list("graphics", &VIEW)
            .items
            .iter()
            .any(|i| matches!(i, DrawItem::Ghost { items, .. } if items.len() == 3));
        assert!(ghosts, "grafen har ikke noe spor");
        // Slås sporet av, tegnes det ikke.
        trace(&mut s, p, false);
        assert_eq!(dots(&s), 0);
    }
}
