//! Animasjonseksport: en glider eller et punkt går gjennom et intervall, og bildene skrives som
//! en animert GIF eller som PNG-filer i en zip.
//!
//! Motoren kjører én kommando om gangen, så jobben deles opp: `anim_start` tar et øyeblikksbilde
//! av konstruksjonen, `anim_step` tegner noen bilder om gangen (så grensesnittet kan vise
//! framdrift og avbryte), og `anim_save` skriver den ferdige filen dit brukeren velger. Bildene
//! tegnes i en kopi; dokumentet endres ikke.

use crate::errors::Reason;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skolecas_doc::Archive;
use skolecas_geo::{Construction, Motion, ObjectId, Point2};

use crate::perf::DrawCache;
use crate::raster::Rasterizer;
use crate::rpc::{FileChooser, lock};
use crate::{DrawList, Host, Session, Viewport, draw, grid};

const COMMANDS: &str = "anim_";
const SIDE: std::ops::RangeInclusive<u32> = 16..=2000;
const FRAMES: std::ops::RangeInclusive<u32> = 2..=600;
const FPS: std::ops::RangeInclusive<f64> = 1.0..=50.0;
/// Flest piksler i alle bildene til sammen.
const MAX_PIXELS: u64 = 400_000_000;
/// Tiden ett steg får bruke før framdriften meldes; minst ett bilde lages.
const STEP: Duration = Duration::from_millis(150);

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

enum Output {
    Gif(Box<gif::Encoder<Vec<u8>>>),
    Frames(Box<Archive>),
    Finished(Vec<u8>),
    /// Skrivingen feilet; jobben kan bare avbrytes.
    Broken,
}

/// En eksport underveis.
pub(crate) struct Animation {
    request: AnimationRequest,
    construction: Construction,
    motion: Motion,
    /// Utsnittet bildene viser, med bildets piksler.
    viewport: Viewport,
    done: u32,
    cache: DrawCache,
    output: Output,
    raster: Rasterizer,
}

fn corners(vp: &Viewport) -> [Point2; 4] {
    [(vp.xmin, vp.ymin), (vp.xmax, vp.ymin), (vp.xmax, vp.ymax), (vp.xmin, vp.ymax)]
        .map(|(x, y)| Point2::new(x, y))
}

/// Utsnittet utvidet så det fyller bildet uten å endre forholdet mellom aksene.
fn fitted(vp: &Viewport, width: u32, height: u32) -> Viewport {
    let (w, h) = (f64::from(width), f64::from(height));
    let (ux, uy) = ((vp.xmax - vp.xmin) / vp.width_px, (vp.ymax - vp.ymin) / vp.height_px);
    // Piksler i bildet per piksel i visningen, så hele visningen får plass.
    let zoom = (w / vp.width_px).min(h / vp.height_px);
    let (cx, cy) = ((vp.xmin + vp.xmax) / 2.0, (vp.ymin + vp.ymax) / 2.0);
    let (half_x, half_y) = (ux / zoom * w / 2.0, uy / zoom * h / 2.0);
    Viewport {
        xmin: cx - half_x,
        xmax: cx + half_x,
        ymin: cy - half_y,
        ymax: cy + half_y,
        width_px: w,
        height_px: h,
    }
}

impl Animation {
    fn value(&self, frame: u32) -> f64 {
        let AnimationRequest { from, to, frames, .. } = self.request;
        // Går bevegelsen en hel runde, er siste bilde det før det første.
        let whole = self.motion.period.is_some_and(|p| ((to - from).abs() - p).abs() < 1e-9);
        let steps = if whole { frames } else { frames - 1 };
        if frame == steps { to } else { from + (to - from) * f64::from(frame) / f64::from(steps) }
    }

    fn progress(&self) -> Progress {
        Progress { done: self.done, total: self.request.frames }
    }

    fn draw(&mut self, session: &Session, value: f64) -> Result<tiny_skia::Pixmap, Message> {
        let _format = session.format_scope();
        let options = match self.request.view.as_str() {
            "graphics2" => &session.frame.views.graphics2,
            _ => &session.frame.views.graphics,
        };
        self.construction.begin_group();
        let moved = self.construction.set_motion(self.motion.driver, value);
        let list = moved.map(|()| {
            let mut list: DrawList = grid::grid_with(&self.viewport, options);
            let mut cache = self.cache.view(&self.construction, &self.request.view);
            list.items.extend(draw::objects(
                &self.construction,
                &self.viewport,
                &mut cache,
                |_| true,
            ));
            list
        });
        self.construction.cancel_group();
        let list = list.map_err(Reason::reason)?;
        self.raster.render(&list, &self.viewport, 1.0).ok_or_else(|| msg!("anim.cannotDraw"))
    }

    fn add(&mut self, image: tiny_skia::Pixmap) -> Result<(), Message> {
        let number = self.done + 1;
        match &mut self.output {
            Output::Gif(encoder) => {
                // Bakgrunnen er ugjennomsiktig, så pikslene er de samme med og uten forhåndsganget
                // gjennomsiktighet.
                let mut pixels = image.take();
                let (w, h) = (self.request.width as u16, self.request.height as u16);
                let mut frame = gif::Frame::from_rgba_speed(w, h, &mut pixels, 10);
                // Forsinkelsen er i hundredels sekunder; under to tolkes ofte som ti.
                frame.delay = (100.0 / self.request.fps).round().max(2.0) as u16;
                encoder.write_frame(&frame).map_err(Reason::reason)
            }
            Output::Frames(archive) => {
                let png = image.encode_png().map_err(|e| msg!("raw", text = e.to_string()))?;
                archive.add(&format!("bilde_{number:04}.png"), &png, false).map_err(Reason::reason)
            }
            Output::Finished(_) | Output::Broken => Err(msg!("anim.notRunning")),
        }
    }

    fn finish(&mut self) -> Result<(), Message> {
        let bytes = match std::mem::replace(&mut self.output, Output::Broken) {
            Output::Gif(encoder) => encoder.into_inner().map_err(Reason::reason)?,
            Output::Frames(archive) => archive.finish().map_err(Reason::reason)?,
            other => {
                self.output = other;
                return Ok(());
            }
        };
        self.output = Output::Finished(bytes);
        Ok(())
    }

    /// Tegn bilder til tiden for ett steg er brukt.
    fn step(&mut self, session: &Session) -> Result<Progress, Message> {
        let started = Instant::now();
        while self.done < self.request.frames {
            let image = self.draw(session, self.value(self.done))?;
            if let Err(e) = self.add(image) {
                self.output = Output::Broken;
                return Err(e);
            }
            self.done += 1;
            if self.done == self.request.frames {
                self.finish()?;
            }
            if started.elapsed() >= STEP {
                break;
            }
        }
        Ok(self.progress())
    }
}

impl Session {
    /// Objektene som kan animeres i utsnittet.
    pub fn animatable(&self, vp: &Viewport) -> Vec<Animatable> {
        let c = self.construction();
        let corners = corners(vp);
        c.objects()
            .filter_map(|o| {
                let motion = c.motion(o.id, &corners)?;
                Some(Animatable {
                    id: o.id.0,
                    name: o.name.clone(),
                    kind: crate::object::kind(o),
                    from: motion.from,
                    to: motion.to,
                    angle: motion.angle,
                    driver: c.get(motion.driver)?.name.clone(),
                })
            })
            .collect()
    }

    fn start_animation(&mut self, request: AnimationRequest) -> Result<Animation, Message> {
        self.end_gesture();
        let vp = &request.viewport;
        if !grid::drawable(vp) || !matches!(request.view.as_str(), "graphics" | "graphics2") {
            return Err(msg!("anim.badViewport"));
        }
        if !(SIDE.contains(&request.width) && SIDE.contains(&request.height)) {
            return Err(msg!("anim.side", min = *SIDE.start(), max = *SIDE.end()));
        }
        if !FRAMES.contains(&request.frames) {
            return Err(msg!("anim.frames", min = *FRAMES.start(), max = *FRAMES.end()));
        }
        let total =
            u64::from(request.width) * u64::from(request.height) * u64::from(request.frames);
        if total > MAX_PIXELS {
            return Err(msg!("anim.tooLarge"));
        }
        if !FPS.contains(&request.fps) {
            return Err(msg!("anim.frameRate"));
        }
        if !(request.from.is_finite() && request.to.is_finite() && request.from != request.to) {
            return Err(msg!("anim.interval"));
        }
        let viewport = fitted(vp, request.width, request.height);
        if !grid::drawable(&viewport) {
            return Err(msg!("anim.badViewport"));
        }
        let motion = self
            .construction()
            .motion(ObjectId(request.object), &corners(&viewport))
            .ok_or(msg!("anim.notAnimatable"))?;
        let output = match request.format {
            AnimationFormat::Gif => {
                let (w, h) = (request.width as u16, request.height as u16);
                let mut encoder =
                    gif::Encoder::new(Vec::new(), w, h, &[]).map_err(Reason::reason)?;
                encoder.set_repeat(gif::Repeat::Infinite).map_err(Reason::reason)?;
                Output::Gif(Box::new(encoder))
            }
            AnimationFormat::Frames => Output::Frames(Box::default()),
        };
        let mut construction = self.construction().clone();
        construction.clear_history();
        Ok(Animation {
            request,
            construction,
            motion,
            viewport,
            done: 0,
            cache: DrawCache::default(),
            output,
            raster: Rasterizer::new(),
        })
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

fn arguments<T: DeserializeOwned>(args: Value) -> Result<T, Message> {
    serde_json::from_value(args).map_err(|e| msg!("rpc.arguments", reason = e.to_string()))
}

fn reply(value: impl Serialize) -> Result<Value, Message> {
    serde_json::to_value(value).map_err(Reason::reason)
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
            host.animation = None;
            let job = host.session.start_animation(a.request)?;
            let progress = job.progress();
            host.animation = Some(job);
            reply(progress)
        }
        "anim_step" => {
            let Host { session, animation, .. } = host;
            let job = animation.as_mut().ok_or(msg!("anim.noExport"))?;
            match job.step(session) {
                Ok(progress) => reply(progress),
                Err(e) => {
                    *animation = None;
                    Err(e)
                }
            }
        }
        "anim_cancel" => reply(host.animation.take().is_some()),
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

/// Skriv den ferdige animasjonen. Jobben beholdes når brukeren avbryter filvelgeren.
pub(crate) fn save(host: &Mutex<Host>, chooser: &dyn FileChooser) -> Result<Value, Message> {
    const UNFINISHED: Message = msg!("anim.unfinished");
    let (name, extension) = {
        let host = lock(host);
        let job = host.animation.as_ref().ok_or(UNFINISHED)?;
        if !matches!(job.output, Output::Finished(_)) {
            return Err(UNFINISHED);
        }
        let name = host.session.document_state().name.unwrap_or_else(|| host.untitled.clone());
        let extension = match job.request.format {
            AnimationFormat::Gif => "gif",
            AnimationFormat::Frames => "zip",
        };
        (name, extension)
    };
    let Some(path) = chooser.save_path(&format!("{name}.{extension}")) else {
        return Ok(json!({ "done": false }));
    };
    let mut host = lock(host);
    let Some(Animation { output: Output::Finished(bytes), .. }) = &host.animation else {
        return Err(UNFINISHED);
    };
    crate::appdata::write(&path, bytes)?;
    host.animation = None;
    Ok(json!({ "done": true }))
}

#[cfg(test)]
mod tests;
