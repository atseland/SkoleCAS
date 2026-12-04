//! Klikkverktøyene: valg, verdier, avbryt og forhåndsvisning.

use super::*;

impl Session {
    pub(crate) fn tool_result(&self, outcome: Result<ToolOutcome, GeoError>) -> ToolResult {
        let mut result = ToolResult {
            status: ToolStatus::Ignored,
            selected: self
                .tool
                .as_ref()
                .map(|t| t.selected().iter().map(|id| id.0).collect())
                .unwrap_or_default(),
            picks: self.tool.as_ref().map_or(0, |t| t.pick_count()),
            created: Vec::new(),
            error: None,
        };
        match outcome {
            Ok(ToolOutcome::Ignored) => {}
            Ok(ToolOutcome::Pending) => result.status = ToolStatus::Pending,
            Ok(ToolOutcome::NeedsValue) => result.status = ToolStatus::NeedsValue,
            Ok(ToolOutcome::Created(ids)) => {
                result.status = ToolStatus::Created;
                result.created = ids.iter().map(|id| id.0).collect();
            }
            Err(e) => {
                result.status = ToolStatus::Error;
                result.error = Some(geo_error(&e, None).into());
            }
        }
        result
    }

    /// Et klikk med et verktøy valgt.
    pub fn tool_click(&mut self, click: &ToolClick) -> ToolResult {
        self.end_gesture();
        // Verktøy virker på hele konstruksjonen.
        self.protocol_step = None;
        self.space_tool = None;
        if click.tool.starts_with(crate::custom_tools::PREFIX) {
            return self.custom_click(click);
        }
        self.tools.session = None;
        let valid = click.x.is_finite() && click.y.is_finite() && click.units_per_px > 0.0;
        let Some(tool) = tool_named(&click.tool).filter(|_| valid) else {
            self.tool = None;
            return self.tool_result(Ok(ToolOutcome::Ignored));
        };
        let mut session = match self.tool.take() {
            Some(session) if session.tool() == tool => session,
            _ => ToolSession::new(tool),
        };
        if let Some([from, to]) = click.x_range {
            session.set_view(from, to);
        }
        let outcome = session.click_world(
            &mut self.construction,
            Point2::new(click.x, click.y),
            HIT_PX * click.units_per_px,
        );
        self.tool = Some(session);
        self.tool_result(outcome)
    }

    /// Oppgi tallet et verktøy venter på.
    pub fn tool_value(&mut self, text: &str) -> ToolResult {
        if let Some(result) = self.space_tool_value(text) {
            return result;
        }
        self.end_gesture();
        // Tekstverktøyet tar teksten slik den er skrevet.
        let parsed = match &self.tool {
            Some(tool) if tool.tool() == Tool::Text => Ok(Expr::Text(text.to_owned())),
            _ => self.construction.parse(text),
        };
        let outcome = match (&mut self.tool, parsed) {
            (Some(tool), Ok(expr)) => tool.provide_value(&mut self.construction, expr),
            (None, _) => Err(GeoError::NoPendingValue),
            (_, Err(e)) => Err(GeoError::InvalidExpression(e.message)),
        };
        self.tool_result(outcome)
    }

    /// Avbryt verktøyet. `true` hvis det var noe å avbryte.
    pub fn tool_cancel(&mut self) -> bool {
        let space = self.space_tool_cancel();
        let custom = self.custom_cancel();
        self.tool.take().is_some_and(|t| t.pick_count() > 0) || space || custom
    }

    /// Gummistrikken: det verktøyet ville laget hvis det ble klikket i `(x, y)`.
    pub fn tool_preview(&self, tool: &str, vp: &Viewport, x: f64, y: f64) -> DrawList {
        let Some(tool) = tool_named(tool).filter(|t| *t != Tool::Move) else {
            return DrawList::default();
        };
        if !(x.is_finite() && y.is_finite() && vp.width_px >= 1.0 && vp.height_px >= 1.0) {
            return DrawList::default();
        }
        let fresh;
        let session = match &self.tool {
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
