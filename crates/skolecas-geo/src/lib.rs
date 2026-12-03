//! Objektmodellen: dynamiske konstruksjoner som en rettet asyklisk graf av objekter – tall,
//! funksjoner, likninger, lister, tekst og geometri.
//!
//! * [`Construction`] eier objektene, regner dem ut på nytt ved endringer og holder angreloggen.
//! * [`Definition`] sier hvordan et objekt er laget, [`GeoValue`] er det utregnede resultatet.
//! * [`ToolSession`] er tilstandsmaskinen bak klikkbaserte verktøy.
//! * [`Construction::input`] tar imot tolket inntasting, lager glidere og tolker kommandoer.
//! * [`Construction::primitives`] og [`Construction::curves`] gir det som skal tegnes.
//! * [`Construction::export`] og [`Construction::import`] er lagringsformen.
//!
//! ```
//! use skolecas_geo::{Construction, Definition, Point2};
//!
//! let mut c = Construction::new();
//! let a = c.add_point(0.0, 0.0).unwrap();
//! let b = c.add_point(4.0, 0.0).unwrap();
//! let m = c.add(Definition::Midpoint { a, b }).unwrap();
//! c.drag_point(b, 6.0, 2.0).unwrap();
//! assert_eq!(c.value(m).unwrap().as_point(), Some(Point2::new(3.0, 1.0)));
//! ```

// --- dynamics ---
mod actions;
// --- /dynamics ---
pub mod angles;
mod command;
mod compute;
// --- conic ---
mod conic;
// --- /conic ---
mod construction;
mod defer;
mod definition;
mod dependencies;
mod error;
mod expression;
pub mod geom;
mod graph;
mod picks;
mod polynomial;
mod search;
pub use search::WHOLE_LINE;
mod history;
mod hit;
// --- inline ---
mod inline;
// --- /inline ---
// --- lists ---
mod fit;
mod lists;
mod vectors;
// --- /lists ---
// --- custom tools ---
mod macros;
// --- /custom tools ---
// --- animation export ---
mod motion;
// --- /animation export ---
mod input;
mod inputs;
// --- locus ---
mod locus;
// --- /locus ---
mod look;
// --- matrix ---
mod matrices;
// --- /matrix ---
mod memo;
mod modes;
mod names;
mod naming;
// --- ode ---
mod ode;
// --- /ode ---
mod primitives;
mod record;
// --- dynamics ---
mod shapes;
mod text;
// --- /dynamics ---
// --- sheet ---
mod sheet;
// --- 3d ---
mod space;
mod style;
pub mod symbolic;
mod tools;
mod value;
// --- probability ---
mod distributions;
mod panel;
// --- /probability ---

use serde::{Deserialize, Serialize};

// --- dynamics ---
pub use actions::{ColorRule, parse_color};
pub use shapes::{ArcValue, ShapeDef};
pub use text::TextPiece;
// --- conic ---
pub use conic::{Conic, ConicDef, ConicShape, ConicType, polar, tangent};
// --- /conic ---
pub use construction::{Construction, GeoObject, TextRow};
pub use defer::DeferPolicy;
pub use definition::{Definition, ObjectKind};
pub use error::GeoError;
pub use expression::GeoEnv;
pub use geom::{Point2, Vec2};
// --- inline ---
pub use inline::InlineDef;
// --- /inline ---
pub use input::Suggestion;
pub use inputs::SampleKey;
pub use look::{Dash, LabelContent, Labeling, Look, PointStyle};
pub use modes::TextPlacement;
// --- help ---
pub use names::{engine_command_names, is_reserved_command_name};
// --- kommandonavn ---
mod legacy;
pub use legacy::NameRepairs;
// --- /kommandonavn ---
// --- /help ---
pub use primitives::{GeoPrimitive, Label, Shape};
pub use record::{LoadError, Record};
// --- sheet ---
pub use sheet::SheetCell;
pub use skolecas_num::Viewport;
pub use skolecas_sheet as spreadsheet;
// --- 3d ---
pub use space::{Solid, SpaceClick, SpaceTool, SpaceToolSession, SpaceValue};
pub use style::{DEPENDENT, INK, PALETTE, SliderSpec, Style};
pub use tools::{Click, Tool, ToolOutcome, ToolSession};
// --- custom tools ---
pub use macros::{CustomTool, CustomToolSession, ToolInput, ToolStep, ToolStyle};
// --- /custom tools ---
// --- animation export ---
pub use motion::Motion;
// --- /animation export ---
pub use value::{AngleArc, AngleValue, GeoValue, Line};

/// Identifikator for et objekt i konstruksjonen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjectId(pub u64);
