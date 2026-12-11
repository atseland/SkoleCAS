//! De to flatene i et dokument, 2D og 3D (se `docs/to-flater.md`). Hver flate har sin egen
//! [`Construction`] med sin egen angrelogg og sine egne CAS-rader, og det som hører til den:
//! utregningsminnet, tegnebufferet, påbegynt klikkverktøy, spor og dra-bevegelse.
//!
//! Økten holder den valgte flaten i `Session::surface` og den andre parkert; `set_surface` bytter
//! dem. Alle kommandoer virker på den valgte. Slik er feltene til den valgte flaten alltid på
//! samme sted, og de kan lånes ved siden av dokumentets egne felt (`frame`, `cas`).

use std::cell::RefCell;

use skolecas_geo::{Construction, Dimension};

use super::active::ActiveTool;
use crate::cas_rows;
use crate::perf::DrawCache;
use crate::settings;

/// Hvilken flate: planet (2D) eller rommet (3D). I kommandoen `set_surface` og i
/// `DocumentState`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SurfaceKind {
    #[default]
    Plane,
    Space,
}

impl SurfaceKind {
    pub const ALL: [SurfaceKind; 2] = [SurfaceKind::Plane, SurfaceKind::Space];

    /// Rommet konstruksjonen til flaten tolker i.
    pub fn dimension(self) -> Dimension {
        match self {
            SurfaceKind::Plane => Dimension::Plane,
            SurfaceKind::Space => Dimension::Space,
        }
    }
}

/// En pågående drabevegelse. Alle stegene i den angres samlet.
pub(crate) struct Gesture {
    /// Objektet og bevegelsens nummer.
    pub(crate) key: (u64, u64),
    /// Forskyvningen som er utført så langt, for objekter som dras.
    pub(crate) applied: (f64, f64),
}

/// Det som hører til én flate.
pub(crate) struct Surface {
    pub(crate) construction: Construction,
    /// Klikkverktøyet som er i bruk.
    pub(crate) active: ActiveTool,
    /// Det siste verktøyklikket kom fra CAS, med desimalene en piksel gir der. Tallet verktøyet
    /// så venter på (radius, vinkel, tekst), gir da også en rad.
    pub(crate) cas_tool: Option<u8>,
    pub(crate) gesture: Option<Gesture>,
    pub(crate) row_memo: RefCell<cas_rows::Memo>,
    pub(crate) draw_cache: RefCell<DrawCache>,
    pub(crate) traces: crate::trace::Traces,
    /// Steget i konstruksjonsforklaringen grafikkfeltet viser fram til.
    pub(crate) protocol_step: Option<usize>,
    /// Skiller innholdet fra det forrige, se [`crate::ViewState::generation`]. Hver flate har sin
    /// egen, så grensesnittet ser at innholdet er et annet når fanen byttes.
    pub(crate) generation: u64,
    /// Antall angre og gjøre om på flaten. `ui_snapshot` sender hele lister etter et slikt steg.
    pub(crate) history_moves: u64,
}

impl Surface {
    /// En tom flate.
    pub(crate) fn new(kind: SurfaceKind) -> Surface {
        Surface::with(Construction::new_in(kind.dimension()))
    }

    /// En flate med innholdet `construction`.
    pub(crate) fn with(construction: Construction) -> Surface {
        Surface {
            construction,
            active: ActiveTool::default(),
            cas_tool: None,
            gesture: None,
            row_memo: RefCell::default(),
            draw_cache: RefCell::default(),
            traces: Default::default(),
            protocol_step: None,
            generation: settings::next_generation(),
            history_moves: 0,
        }
    }
}
