//! Eksport: grafikkvisningen som SVG og PNG, CAS-radene som Markdown og objektene som CSV.
//! Filer skrives bare dit brukeren velger i filvelgeren.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::sync::Mutex;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use skolecas_doc::{export_cas_rows_markdown, export_objects_csv};

use crate::deep;
use crate::rpc::{FileChooser, lock};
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

// --- dynamics ---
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

    /// CAS-radene som en Markdown-tabell.
    pub fn export_markdown(&self) -> Result<String, Message> {
        Ok(export_cas_rows_markdown(&self.to_document()?.cas_rows))
    }

    /// Objektene som CSV.
    pub fn export_csv(&self) -> Result<String, Message> {
        Ok(export_objects_csv(&self.to_document()?.objects))
    }
}

fn base64(text: &str) -> Result<Vec<u8>, Message> {
    let invalid = || msg!("export.badBase64");
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut buffer, mut bits) = (0u32, 0u8);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            c if c.is_ascii_whitespace() => continue,
            _ => return Err(invalid()),
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Ok(out)
}

fn arguments<T: DeserializeOwned>(args: Value) -> Result<T, Message> {
    serde_json::from_value(args).map_err(|e| msg!("rpc.arguments", reason = e.to_string()))
}

/// Filkommandoene for eksport. `None` for andre kommandoer.
pub(crate) fn call_file(
    host: &Mutex<Host>,
    command: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Option<Result<Value, Message>> {
    let extension = match command {
        "export_svg" => "svg",
        "export_png" => "png",
        "export_markdown" => "md",
        "export_csv" => "csv",
        "exam_save_log" => "txt",
        // --- dynamics ---
        "export_protocol" => match arguments::<Written>(args.clone()) {
            Ok(a) => a.format.extension(),
            Err(e) => return Some(Err(e)),
        },
        _ => return None,
    };
    Some(save(host, command, args, extension, chooser))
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
        let name = host.session.document_state().name.unwrap_or_else(|| host.untitled.clone());
        let content = match command {
            "export_svg" => {
                host.session.export_svg(&arguments::<ImageRequest>(args)?)?.into_bytes()
            }
            "export_png" => {
                let bytes = base64(&arguments::<Png>(args)?.data)?;
                if !bytes.starts_with(PNG_MAGIC) {
                    return Err(msg!("export.notPng"));
                }
                bytes
            }
            "export_markdown" => host.session.export_markdown()?.into_bytes(),
            "export_csv" => host.session.export_csv()?.into_bytes(),
            // --- dynamics ---
            "export_protocol" => {
                let a: Written = arguments(args)?;
                host.session.protocol_text(a.format, a.language).into_bytes()
            }
            _ => host.exam_log().ok_or_else(|| msg!("export.noExamLog"))?.into_bytes(),
        };
        let name =
            if command == "exam_save_log" { format!("{name} – eksamenslogg") } else { name };
        Ok::<_, Message>((content, name))
    })??;
    let Some(path) = chooser.save_path(&format!("{name}.{extension}")) else {
        return Ok(json!({ "done": false }));
    };
    crate::appdata::write(&path, &content)?;
    if command == "exam_save_log" {
        lock(host).exam_log_seen();
    }
    Ok(json!({ "done": true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding() {
        assert_eq!(base64("aGVp").unwrap(), b"hei");
        assert_eq!(base64("aGU=").unwrap(), b"he");
        assert_eq!(base64("iVBORw0KGgo=").unwrap(), PNG_MAGIC);
        assert!(base64("a!").is_err());
    }
}
