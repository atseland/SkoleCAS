//! Klikkverktøyene: valg, verdier, avbryt og forhåndsvisning.

use super::*;
use crate::format::pixel_decimals;
use crate::toolbox;
use skolecas_geo::{Click, NextPick};

/// Delappen der verktøyene i grafikken lager CAS-rader.
const CAS_APP: &str = "cas";

/// Det et verktøyvalg i planet pekte på.
pub(crate) enum Pointed {
    /// Et sted i grafikkfeltet; `tolerance` er treffradien.
    At { position: Point2, tolerance: f64 },
    /// Et objekt valgt fra listen over objektene, med ankerpunktet.
    Object { id: ObjectId, at: Point2 },
}

impl Session {
    /// Svaret på et klikk: utfallet og det verktøyet har valgt så langt.
    pub(crate) fn tool_result(&self, outcome: Result<ToolOutcome, GeoError>) -> ToolResult {
        let mut result = ToolResult {
            status: ToolStatus::Ignored,
            selected: self.active.selected(),
            selected_names: Vec::new(),
            picks: self.active.pick_count(),
            next: None,
            created: Vec::new(),
            error: None,
            asks: None,
        };
        match outcome {
            Ok(ToolOutcome::Ignored) => {}
            Ok(ToolOutcome::Pending) => {
                result.status = ToolStatus::Pending;
                result.next = self.active.next_pick().map(|n| match n {
                    NextPick::Point => NextPickDto::Point,
                    NextPick::Object => NextPickDto::Object,
                    NextPick::Either => NextPickDto::Either,
                });
            }
            Ok(ToolOutcome::NeedsValue) => {
                result.status = ToolStatus::NeedsValue;
                result.asks = self.active.question();
            }
            Ok(ToolOutcome::Created(ids)) => {
                result.status = ToolStatus::Created;
                result.created = ids.iter().map(|id| id.0).collect();
            }
            Err(e) => {
                result.status = ToolStatus::Error;
                result.error = Some(geo_error(&e, None).into());
            }
        }
        result.selected_names = result
            .selected
            .iter()
            .filter_map(|id| self.construction.get(ObjectId(*id)))
            .map(|o| o.name.clone())
            .collect();
        result
    }

    /// Et klikk med et verktøy valgt.
    pub fn tool_click(&mut self, click: &ToolClick) -> ToolResult {
        let valid = click.x.is_finite() && click.y.is_finite() && click.units_per_px > 0.0;
        let pointed = valid.then(|| Pointed::At {
            position: Point2::new(click.x, click.y),
            tolerance: HIT_PX * click.units_per_px,
        });
        if click.app != CAS_APP {
            self.cas_tool = None;
            return self.plane_pick(&click.tool, pointed, click.x_range);
        }
        let decimals = pixel_decimals(click.units_per_px);
        self.cas_tool = Some(decimals);
        self.as_cas_row(decimals, |s| s.plane_pick(&click.tool, pointed, click.x_range))
    }

    /// I CAS blir det verktøyet lager, en rad, og handlingen og raden er ett angresteg.
    fn as_cas_row(
        &mut self,
        decimals: u8,
        act: impl FnOnce(&mut Self) -> ToolResult,
    ) -> ToolResult {
        self.end_gesture();
        self.construction.begin_group();
        // Nye objekter får ikke navn som en CAS-rad alt gir en verdi.
        let rows = crate::document::rows(&self.construction);
        self.construction.reserve_names(crate::cas_rows::defined_names(&rows));
        let mut result = act(self);
        self.construction.reserve_names(Default::default());
        if result.status == ToolStatus::Created {
            let created: Vec<ObjectId> = result.created.iter().map(|id| ObjectId(*id)).collect();
            match self.adopt(&created, decimals) {
                Ok(kept) => result.created = kept.iter().map(|id| id.0).collect(),
                Err(e) => {
                    self.construction.cancel_group();
                    return self.tool_result(Err(e));
                }
            }
        }
        self.construction.end_group();
        result
    }

    /// Det eneste stedet et valg går til et verktøy i planet. `view` er `x`-intervallet grafer
    /// søkes i. Uten noe å peke på, eller med et ukjent verktøy, forkastes det påbegynte.
    pub(crate) fn plane_pick(
        &mut self,
        tool: &str,
        pointed: Option<Pointed>,
        view: Option<[f64; 2]>,
    ) -> ToolResult {
        self.end_gesture();
        // Verktøy virker på hele konstruksjonen.
        self.protocol_step = None;
        let outcome = match (tool.strip_prefix(crate::custom_tools::PREFIX), pointed) {
            (Some(name), Some(pointed)) => self.tools.find(name).cloned().map(|found| {
                let session = self.active.resume_custom(found);
                if let Some([from, to]) = view {
                    session.set_view(from, to);
                }
                match pointed {
                    Pointed::At { position, tolerance } => {
                        session.click_world(&mut self.construction, position, tolerance)
                    }
                    Pointed::Object { id, at } => {
                        session.click(&mut self.construction, Click::on(id, at.x, at.y))
                    }
                }
            }),
            (None, Some(pointed)) => toolbox::plane_tool(tool).map(|tool| {
                let session = self.active.resume_plane(tool);
                if let Some([from, to]) = view {
                    session.set_view(from, to);
                }
                match pointed {
                    Pointed::At { position, tolerance } => {
                        session.click_world(&mut self.construction, position, tolerance)
                    }
                    Pointed::Object { id, at } => {
                        session.click(&mut self.construction, Click::on(id, at.x, at.y))
                    }
                }
            }),
            (_, None) => None,
        };
        let outcome = outcome.unwrap_or_else(|| {
            self.active.clear();
            Ok(ToolOutcome::Ignored)
        });
        self.tool_result(outcome)
    }

    /// Oppgi tallet et verktøy venter på.
    pub fn tool_value(&mut self, text: &str) -> ToolResult {
        if let Some(result) = self.space_tool_value(text) {
            return result;
        }
        match self.cas_tool {
            Some(decimals) => self.as_cas_row(decimals, |s| s.plane_value(text)),
            None => self.plane_value(text),
        }
    }

    fn plane_value(&mut self, text: &str) -> ToolResult {
        self.end_gesture();
        // Tekstverktøyet tar teksten slik den er skrevet.
        let parsed = match self.active.plane() {
            Some(tool) if tool.tool() == Tool::Text => Ok(Expr::Text(text.to_owned())),
            _ => self.construction.parse(text),
        };
        let outcome = match (self.active.plane_mut(), parsed) {
            (Some(tool), Ok(expr)) => tool.provide_value(&mut self.construction, expr),
            (None, _) => Err(GeoError::NoPendingValue),
            (_, Err(e)) => Err(GeoError::InvalidExpression(e.message)),
        };
        self.tool_result(outcome)
    }

    /// Avbryt verktøyet. `true` hvis det var noe å avbryte.
    pub fn tool_cancel(&mut self) -> bool {
        self.active.cancel()
    }

    /// Gummistrikken: det verktøyet ville laget hvis det ble klikket i `(x, y)`.
    pub fn tool_preview(&self, tool: &str, vp: &Viewport, x: f64, y: f64) -> DrawList {
        let Some(tool) = toolbox::plane_tool(tool).filter(|t| *t != Tool::Move) else {
            return DrawList::default();
        };
        if !(x.is_finite() && y.is_finite() && vp.width_px >= 1.0 && vp.height_px >= 1.0) {
            return DrawList::default();
        }
        let fresh;
        let session = match self.active.plane() {
            Some(session) if session.tool() == tool => session,
            _ => {
                fresh = ToolSession::new(tool);
                &fresh
            }
        };
        let tolerance = HIT_PX * (vp.xmax - vp.xmin) / vp.width_px;
        let primitives = session.preview(&self.construction, Point2::new(x, y), tolerance);
        DrawList { items: draw::preview(&primitives, vp) }
    }
}
