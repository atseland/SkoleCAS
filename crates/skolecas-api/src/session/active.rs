//! Klikkverktøyet som er i bruk. Verktøyene i planet, de egne og de i 3D utelukker hverandre.

use crate::toolbox::{self, ValueQuestion};
use skolecas_geo::{
    CustomTool, CustomToolSession, NextPick, SpaceTool, SpaceToolSession, Tool, ToolSession,
};

enum Running {
    Plane(ToolSession),
    Custom(Box<CustomToolSession>),
    Space(SpaceToolSession),
}

/// Høyst ett påbegynt verktøy. Å begynne på et annet forkaster det som pågikk.
#[derive(Default)]
pub(crate) struct ActiveTool(Option<Running>);

impl ActiveTool {
    /// Forkast det påbegynte verktøyet.
    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }

    /// Forkast det påbegynte verktøyet. `true` hvis noe var valgt.
    pub(crate) fn cancel(&mut self) -> bool {
        let picked = self.pick_count() > 0;
        self.clear();
        picked
    }

    /// Et eget verktøy forkastes, f.eks. når verktøyene endres.
    pub(crate) fn drop_custom(&mut self) {
        if matches!(self.0, Some(Running::Custom(_))) {
            self.clear();
        }
    }

    /// Eksisterende objekter som er valgt så langt.
    pub(crate) fn selected(&self) -> Vec<u64> {
        let ids = match &self.0 {
            Some(Running::Plane(s)) => s.selected(),
            Some(Running::Custom(s)) => s.selected(),
            Some(Running::Space(s)) => s.selected(),
            None => Vec::new(),
        };
        ids.iter().map(|id| id.0).collect()
    }

    /// Hva neste valg bør være. Bare de innebygde planverktøyene vet det.
    pub(crate) fn next_pick(&self) -> Option<NextPick> {
        self.plane().and_then(ToolSession::next_pick)
    }

    pub(crate) fn pick_count(&self) -> usize {
        match &self.0 {
            Some(Running::Plane(s)) => s.pick_count(),
            Some(Running::Custom(s)) => s.pick_count(),
            Some(Running::Space(s)) => s.pick_count(),
            None => 0,
        }
    }

    /// Det verktøyet i bruk spør om når det venter på en verdi. Egne verktøy gjør ikke det.
    pub(crate) fn question(&self) -> Option<ValueQuestion> {
        match &self.0 {
            Some(Running::Plane(s)) => Some(toolbox::plane_question(s.tool())),
            Some(Running::Space(s)) => Some(toolbox::space_question(s.tool())),
            _ => None,
        }
    }

    pub(crate) fn plane(&self) -> Option<&ToolSession> {
        match &self.0 {
            Some(Running::Plane(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn plane_mut(&mut self) -> Option<&mut ToolSession> {
        match &mut self.0 {
            Some(Running::Plane(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn space(&self) -> Option<&SpaceToolSession> {
        match &self.0 {
            Some(Running::Space(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn space_mut(&mut self) -> Option<&mut SpaceToolSession> {
        match &mut self.0 {
            Some(Running::Space(s)) => Some(s),
            _ => None,
        }
    }

    /// Fortsett med `tool` i planet, eller begynn på det.
    pub(crate) fn resume_plane(&mut self, tool: Tool) -> &mut ToolSession {
        let session = match self.0.take() {
            Some(Running::Plane(s)) if s.tool() == tool => s,
            _ => ToolSession::new(tool),
        };
        let Running::Plane(session) = self.0.insert(Running::Plane(session)) else {
            unreachable!("verktøyet ble nettopp satt")
        };
        session
    }

    /// Fortsett med det egne verktøyet, eller begynn på det.
    pub(crate) fn resume_custom(&mut self, tool: CustomTool) -> &mut CustomToolSession {
        let session = match self.0.take() {
            Some(Running::Custom(s)) if *s.tool() == tool => s,
            _ => Box::new(CustomToolSession::new(tool)),
        };
        let Running::Custom(session) = self.0.insert(Running::Custom(session)) else {
            unreachable!("verktøyet ble nettopp satt")
        };
        session
    }

    /// Fortsett med `tool` i 3D, eller begynn på det.
    pub(crate) fn resume_space(&mut self, tool: SpaceTool) -> &mut SpaceToolSession {
        let session = match self.0.take() {
            Some(Running::Space(s)) if s.tool() == tool => s,
            _ => SpaceToolSession::new(tool),
        };
        let Running::Space(session) = self.0.insert(Running::Space(session)) else {
            unreachable!("verktøyet ble nettopp satt")
        };
        session
    }
}
