//! Regnearkutklippet. Når det kopieres, tas det et øyeblikksbilde av cellene her, og innliming av
//! den samme teksten bruker bildet. Det som limes inn, er dermed det som ble kopiert, uansett hva
//! som har skjedd med kilden eller dokumentet siden.

use crate::wire::{arguments, reply};
use serde::Deserialize;
use serde_json::Value;
use skolecas_expr::Message;
use skolecas_geo::spreadsheet::{CellRange, Clip};

use super::{TOO_LARGE, block, parse_range};
use crate::{ErrorDto, Session, SheetReply};

/// Det som sist ble kopiert eller klippet ut i regnearket. Hører ikke til dokumentet, så det
/// overlever «Nytt».
#[derive(Debug, Default)]
pub(crate) struct Clipboard(Option<Copied>);

#[derive(Debug, Clone)]
struct Copied {
    /// Teksten som ble lagt på utklippstavlen.
    text: String,
    clip: Clip,
    /// Klippet ut: formlene flyttes uendret.
    cut: bool,
}

impl Clipboard {
    /// Glem det som er kopiert.
    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }

    /// Utklippet, når `text` er teksten det la på utklippstavlen.
    fn matching(&self, text: &str) -> Option<Copied> {
        self.0.clone().filter(|c| normalized(&c.text) == normalized(text))
    }
}

/// Utklippstavlen kan bytte linjeskift og legge til ett på slutten.
fn normalized(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    text.strip_suffix('\n').unwrap_or(&text).to_owned()
}

impl Session {
    /// Kopier (eller klipp ut, med `cut`) `range`. Svaret er teksten som hører på utklippstavlen:
    /// verdiene ved kopiering, råteksten ved utklipp. Cellene tømmes ikke her.
    pub fn sheet_clip(&mut self, range: &str, cut: bool) -> Result<String, ErrorDto> {
        let text = self.sheet_copy(range, cut)?;
        let source = block(parse_range(range)?)?;
        let clip = self.construction().sheet().clip(source);
        self.clipboard = Clipboard(Some(Copied { text: text.clone(), clip, cut }));
        Ok(text)
    }

    /// Lim inn utklippstavlens `text` i `destination`. Er det vårt eget utklipp, limes cellene
    /// inn slik de var: kopierte formler flytter referansene med, utklipte står uendret. Annen
    /// tekst limes inn som tabulatorskilte felt fra øverste venstre celle.
    pub fn sheet_paste_clip(&mut self, destination: &str, text: &str) -> Result<(), ErrorDto> {
        let destination: CellRange = block(parse_range(destination)?)?;
        let Some(own) = self.clipboard.matching(text) else {
            return self.sheet_paste(&destination.start().to_string(), text);
        };
        self.change_sheet(|sheet, env| {
            let written = if own.cut {
                sheet.paste_moved(&own.clip, destination.start(), env)
            } else {
                sheet.paste_clip(&own.clip, destination, env)
            };
            written.map(drop).map_err(|_| TOO_LARGE)
        })
    }
}

#[derive(Deserialize)]
struct Copy {
    range: String,
    cut: bool,
}

#[derive(Deserialize)]
struct Paste {
    destination: String,
    text: String,
}

pub(crate) fn handles(command: &str) -> bool {
    matches!(command, "sheet_clip" | "sheet_paste_clip")
}

pub(crate) fn rpc(s: &mut Session, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "sheet_clip" => {
            let a: Copy = arguments(args)?;
            reply(s.sheet_clip(&a.range, a.cut)?)
        }
        _ => {
            let a: Paste = arguments(args)?;
            reply(SheetReply { error: s.sheet_paste_clip(&a.destination, &a.text).err() })
        }
    }
}
