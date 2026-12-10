//! Eksport: grafikkvisningen som SVG og PNG, CAS-radene som Markdown og objektene som CSV.
//! Filer skrives bare dit brukeren velger i filvelgeren.

use crate::base64;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::sync::Mutex;

use serde::Deserialize;
use serde_json::Value;
use skolecas_doc::{export_cas_rows_markdown, export_objects_csv};

use crate::deep;
use crate::files::done;
use crate::rpc::{FileChooser, lock};
use crate::wire::arguments;
use crate::{Host, Session, Viewport, svg};

/// Største bilde som lages, i piksler per side.
const MAX_PIXELS: f64 = 16_384.0;
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageRequest {
    pub view: String,
    pub viewport: Viewport,
    #[serde(default = "one")]
    pub scale: f64,
    #[serde(default)]
    pub transparent: bool,
}

fn one() -> f64 {
    1.0
}

#[derive(Deserialize)]
struct Written {
    format: crate::ProtocolFormat,
    #[serde(default)]
    language: crate::Language,
}

#[derive(Deserialize)]
struct Png {
    /// Bildet som base64.
    data: String,
}

impl Session {
    /// Grafikkvisningen som SVG.
    pub fn export_svg(&self, request: &ImageRequest) -> Result<String, Message> {
        let vp = &request.viewport;
        let scale = request.scale;
        let size = |px: f64| px.is_finite() && px >= 1.0 && px * scale <= MAX_PIXELS;
        if !(scale.is_finite() && scale > 0.0 && size(vp.width_px) && size(vp.height_px)) {
            return Err(msg!("export.badSize"));
        }
        let list = self.draw_list(&request.view, vp);
        if list.items.is_empty() && !crate::grid::drawable(vp) {
            return Err(msg!("anim.badViewport"));
        }
        Ok(svg::render(&list, vp, scale, request.transparent))
    }

    /// CAS-radene på den valgte flaten som Markdown-tabeller, med deloppgavemerkene som
    /// overskrifter.
    pub fn export_markdown(&self) -> Result<String, Message> {
        let (marks, subtasks): (Vec<Option<Message>>, Vec<Option<String>>) = self
            .cas_rows()
            .into_iter()
            .map(|r| (r.from_figure.map(Message::from), r.subtask))
            .unzip();
        let document = self.to_task()?;
        let rows = &crate::document::content(&document, self.selected_surface()).cas_rows;
        Ok(export_cas_rows_markdown(rows, &marks, &subtasks, self.language))
    }

    /// Objektene på den valgte flaten som CSV.
    pub fn export_csv(&self) -> Result<String, Message> {
        let document = self.to_task()?;
        Ok(export_objects_csv(
            &crate::document::content(&document, self.selected_surface()).objects,
        ))
    }
}

fn image_bytes(data: &str) -> Result<Vec<u8>, Message> {
    base64::decode(data).ok_or_else(|| msg!("export.badBase64"))
}

/// Eksporten til `command`. Innholdet lages før filvelgeren vises.
pub(crate) fn call_file(
    host: &Mutex<Host>,
    command: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let extension = match command {
        "export_svg" => "svg",
        "export_png" => "png",
        "export_markdown" => "md",
        "export_csv" => "csv",
        "exam_save_log" => "txt",
        "export_protocol" => arguments::<Written>(args.clone())?.format.extension(),
        other => return Err(msg!("rpc.unknownFileCommand", name = other)),
    };
    save(host, command, args, extension, chooser)
}

fn save(
    host: &Mutex<Host>,
    command: &str,
    args: Value,
    extension: &str,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    // Innholdet lages før filvelgeren vises, og låsen holdes ikke mens den er framme.
    let (content, name) = deep::run(&mut *lock(host), |host| {
        let name = host.document_state().name.unwrap_or_else(|| host.untitled());
        let content = match command {
            "export_svg" => {
                host.session.export_svg(&arguments::<ImageRequest>(args)?)?.into_bytes()
            }
            "export_png" => {
                let bytes = image_bytes(&arguments::<Png>(args)?.data)?;
                if !bytes.starts_with(PNG_MAGIC) {
                    return Err(msg!("export.notPng"));
                }
                bytes
            }
            "export_markdown" => host.session.export_markdown()?.into_bytes(),
            "export_csv" => host.session.export_csv()?.into_bytes(),
            "export_protocol" => {
                let a: Written = arguments(args)?;
                host.session.protocol_text(a.format, a.language).into_bytes()
            }
            _ => host.exam_log().ok_or_else(|| msg!("export.noExamLog"))?.into_bytes(),
        };
        let name = match command {
            "exam_save_log" => {
                msg!("exam.log.fileName", name = name).in_language(host.language().code())
            }
            _ => name,
        };
        Ok::<_, Message>((content, name))
    })??;
    let Some(path) = chooser.save_path(&format!("{name}.{extension}")) else {
        return done(false);
    };
    crate::appdata::write(&path, &content)?;
    if command == "exam_save_log" {
        lock(host).exam_log_seen();
    }
    done(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding() {
        assert_eq!(image_bytes("iVBORw0KGgo=").unwrap(), PNG_MAGIC);
        assert!(image_bytes("a!").is_err());
    }
}
