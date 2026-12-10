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
            selected: self.surface.active.selected(),
            selected_names: Vec::new(),
            picks: self.surface.active.pick_count(),
            next: None,
            created: Vec::new(),
            error: None,
            asks: None,
        };
        match outcome {
            Ok(ToolOutcome::Ignored) => {}
            Ok(ToolOutcome::Pending) => {
                result.status = ToolStatus::Pending;
                result.next = self.surface.active.next_pick().map(|n| match n {
                    NextPick::Point => NextPickDto::Point,
                    NextPick::Object => NextPickDto::Object,
                    NextPick::Either => NextPickDto::Either,
                });
            }
            Ok(ToolOutcome::NeedsValue) => {
                result.status = ToolStatus::NeedsValue;
                result.asks = self.surface.active.question();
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
            .filter_map(|id| self.surface.construction.get(ObjectId(*id)))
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
        self.pick_in(&click.app, &click.tool, pointed, click.x_range, click.units_per_px)
    }

    /// Et valg i delappen `app`, med pekeren eller fra tastaturet. I CAS blir det verktøyet lager,
    /// en rad; `units_per_px` gir desimalene nye punkter rundes til.
    pub(crate) fn pick_in(
        &mut self,
        app: &str,
        tool: &str,
        pointed: Option<Pointed>,
        view: Option<[f64; 2]>,
        units_per_px: f64,
    ) -> ToolResult {
        if app != CAS_APP {
            self.surface.cas_tool = None;
            return self.plane_pick(tool, pointed, view);
        }
        let decimals = pixel_decimals(units_per_px);
        self.surface.cas_tool = Some(decimals);
        // Hvert utdata fra et eget verktøy er noe eleven har valgt; ingenting av det slettes.
        let keep_all = tool.starts_with(crate::custom_tools::PREFIX);
        self.as_cas_row(decimals, keep_all, |s| s.plane_pick(tool, pointed, view))
    }

    /// I CAS blir det verktøyet lager, en rad, og handlingen og raden er ett angresteg. Med
    /// `keep_all` står det raden ikke lager, igjen med egne rader.
    pub(crate) fn as_cas_row(
        &mut self,
        decimals: u8,
        keep_all: bool,
        act: impl FnOnce(&mut Self) -> ToolResult,
    ) -> ToolResult {
        let before = self.begin_rows();
        let mut result = act(self);
        if result.status == ToolStatus::Created {
            let created: Vec<ObjectId> = result.created.iter().map(|id| ObjectId(*id)).collect();
            match self.adopt(&created, decimals, keep_all) {
                Ok(kept) => result.created = kept.iter().map(|id| id.0).collect(),
                Err(e) => {
                    self.surface.construction.reserve_names(Default::default());
                    self.surface.construction.cancel_group();
                    return self.tool_result(Err(e));
                }
            }
        }
        // Det verktøyet laget som raden ikke eier, får egne rader.
        self.end_rows(before);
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
        self.surface.protocol_step = None;
        let outcome = match (tool.strip_prefix(crate::custom_tools::PREFIX), pointed) {
            (Some(name), Some(pointed)) => self.tools.find(name).cloned().map(|found| {
                let session = self.surface.active.resume_custom(found);
                if let Some([from, to]) = view {
                    session.set_view(from, to);
                }
                match pointed {
                    Pointed::At { position, tolerance } => {
                        session.click_world(&mut self.surface.construction, position, tolerance)
                    }
                    Pointed::Object { id, at } => {
                        session.click(&mut self.surface.construction, Click::on(id, at.x, at.y))
                    }
                }
            }),
            (None, Some(pointed)) => toolbox::plane_tool(tool).map(|tool| {
                let session = self.surface.active.resume_plane(tool);
                if let Some([from, to]) = view {
                    session.set_view(from, to);
                }
                match pointed {
                    Pointed::At { position, tolerance } => {
                        session.click_world(&mut self.surface.construction, position, tolerance)
                    }
                    Pointed::Object { id, at } => {
                        session.click(&mut self.surface.construction, Click::on(id, at.x, at.y))
                    }
                }
            }),
            (_, None) => None,
        };
        let outcome = outcome.unwrap_or_else(|| {
            self.surface.active.clear();
            Ok(ToolOutcome::Ignored)
        });
        self.tool_result(outcome)
    }

    /// Oppgi tallet et verktøy venter på.
    pub fn tool_value(&mut self, text: &str) -> ToolResult {
        if let Some(result) = self.space_tool_value(text) {
            return result;
        }
        match self.surface.cas_tool {
            Some(decimals) => self.as_cas_row(decimals, false, |s| s.plane_value(text)),
            None => self.plane_value(text),
        }
    }

    fn plane_value(&mut self, text: &str) -> ToolResult {
        self.end_gesture();
        // Tekstverktøyet tar teksten slik den er skrevet.
        let parsed = match self.surface.active.plane() {
            Some(tool) if tool.tool() == Tool::Text => Ok(Expr::Text(text.to_owned())),
            _ => self.surface.construction.parse(text),
        };
        let outcome = match (self.surface.active.plane_mut(), parsed) {
            (Some(tool), Ok(expr)) => tool.provide_value(&mut self.surface.construction, expr),
            (None, _) => Err(GeoError::NoPendingValue),
            (_, Err(e)) => Err(GeoError::InvalidExpression(e.message)),
        };
        self.tool_result(outcome)
    }

    /// Avbryt verktøyet. `true` hvis det var noe å avbryte.
    pub fn tool_cancel(&mut self) -> bool {
        self.surface.active.cancel()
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
        let session = match self.surface.active.plane() {
            Some(session) if session.tool() == tool => session,
            _ => {
                fresh = ToolSession::new(tool);
                &fresh
            }
        };
        let tolerance = HIT_PX * (vp.xmax - vp.xmin) / vp.width_px;
        let primitives = session.preview(&self.surface.construction, Point2::new(x, y), tolerance);
        DrawList { items: draw::preview(&primitives, vp) }
    }
}
