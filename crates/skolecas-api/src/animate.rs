//! Animasjonseksport: en glider eller et punkt går gjennom et intervall, og bildene skrives som
//! en animert GIF eller som PNG-filer i en zip.
//!
//! Motoren kjører én kommando om gangen, så jobben deles opp: `anim_start` tar et øyeblikksbilde
//! av konstruksjonen, `anim_step` tegner noen bilder om gangen (så grensesnittet kan vise
//! framdrift og avbryte), og `anim_save` skriver den ferdige filen dit brukeren velger. Bildene
//! tegnes i en kopi; dokumentet endres ikke. [`Exporter`] holder jobben mellom kommandoene.

use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skolecas_expr::{Message, msg};

use crate::rpc::{FileChooser, lock};
use crate::wire::{arguments, reply};
use crate::{Host, Session, Viewport};
use job::Animation;

mod job;

const COMMANDS: &str = "anim_";
const UNFINISHED: Message = msg!("anim.unfinished");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnimationFormat {
    Gif,
    /// PNG-filer i en zip.
    Frames,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationRequest {
    pub view: String,
    /// Utsnittet brukeren ser.
    pub viewport: Viewport,
    /// Glideren, punktet eller det geometriske stedet som animeres.
    pub object: u64,
    pub from: f64,
    pub to: f64,
    pub frames: u32,
    pub fps: f64,
    /// Størrelsen på bildene i piksler.
    pub width: u32,
    pub height: u32,
    pub format: AnimationFormat,
}

/// Et objekt som kan animeres.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Animatable {
    pub id: u64,
    pub name: String,
    pub kind: crate::ObjectKind,
    pub from: f64,
    pub to: f64,
    /// Verdien er en vinkel i radianer.
    pub angle: bool,
    /// Navnet på objektet som flyttes, når det er et annet (drivere til steder).
    pub driver: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

/// Plassen til eksporten som pågår: høyst én. En ny erstatter den forrige.
#[derive(Default)]
pub(crate) struct Exporter(Option<Animation>);

impl Exporter {
    /// Begynn en eksport av dokumentet slik det er nå.
    fn start(
        &mut self,
        session: &mut Session,
        request: AnimationRequest,
    ) -> Result<Progress, Message> {
        self.clear();
        let job = session.start_animation(request)?;
        let progress = job.progress();
        self.0 = Some(job);
        Ok(progress)
    }

    /// Tegn noen bilder. Går det galt, forkastes jobben.
    fn step(&mut self, session: &Session) -> Result<Progress, Message> {
        let job = self.0.as_mut().ok_or(msg!("anim.noExport"))?;
        let result = job.step(session);
        if result.is_err() {
            self.clear();
        }
        result
    }

    /// Forkast jobben. `true` hvis det var en.
    fn cancel(&mut self) -> bool {
        self.0.take().is_some()
    }

    /// Forkast jobben, f.eks. når dokumentet byttes ut.
    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }

    /// Filformatet til den ferdige animasjonen.
    fn finished(&self) -> Result<AnimationFormat, Message> {
        self.0.as_ref().filter(|job| job.file().is_some()).map(Animation::format).ok_or(UNFINISHED)
    }

    /// Skriv den ferdige animasjonen til `path` og avslutt jobben.
    fn write(&mut self, path: &Path) -> Result<(), Message> {
        let bytes = self.0.as_ref().and_then(Animation::file).ok_or(UNFINISHED)?;
        crate::appdata::write(path, bytes)?;
        self.clear();
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn is_none(&self) -> bool {
        self.0.is_none()
    }
}

#[derive(Deserialize)]
struct Look {
    viewport: Viewport,
}

#[derive(Deserialize)]
struct Start {
    request: AnimationRequest,
}

pub(crate) fn handles(command: &str) -> bool {
    command.starts_with(COMMANDS)
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "anim_objects" => {
            let a: Look = arguments(args)?;
            reply(host.session.animatable(&a.viewport))
        }
        "anim_start" => {
            let a: Start = arguments(args)?;
            reply(host.animation.start(&mut host.session, a.request)?)
        }
        "anim_step" => reply(host.animation.step(&host.session)?),
        "anim_cancel" => reply(host.animation.cancel()),
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

/// Skriv den ferdige animasjonen. Jobben beholdes når brukeren avbryter filvelgeren.
pub(crate) fn save(host: &Mutex<Host>, chooser: &dyn FileChooser) -> Result<Value, Message> {
    let (name, extension) = {
        let host = lock(host);
        let extension = match host.animation.finished()? {
            AnimationFormat::Gif => "gif",
            AnimationFormat::Frames => "zip",
        };
        let name = host.session.document_state().name.unwrap_or_else(|| host.untitled());
        (name, extension)
    };
    let Some(path) = chooser.save_path(&format!("{name}.{extension}")) else {
        return Ok(json!({ "done": false }));
    };
    lock(host).animation.write(&path)?;
    Ok(json!({ "done": true }))
}

#[cfg(test)]
mod tests;
