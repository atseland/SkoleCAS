//! Objektmodellen: dynamiske konstruksjoner som en rettet asyklisk graf av objekter – tall,
//! funksjoner, likninger, lister, tekst og geometri.
//!
//! * [`Construction`] eier objektene, regner dem ut på nytt ved endringer og holder angreloggen.
//! * [`Definition`] sier hvordan et objekt er laget, [`GeoValue`] er det utregnede resultatet.
//! * [`ToolSession`] er tilstandsmaskinen bak klikkbaserte verktøy.
//! * [`Construction::input`] tar imot tolket inntasting og tolker kommandoer; glidere lages bare
//!   med [`Sliders::Create`] (`input_with`), ellers avvises navn som ikke er definert.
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
// unwrap/expect bare i src, ikke i hjelpekode under tests/ og examples/ (S13, orkestratorens forslag).
#![warn(clippy::unwrap_used, clippy::expect_used)]

mod actions;
pub mod angles;
mod color;
mod command;
mod compute;
mod conic;
mod construction;
mod defer;
mod definition;
mod dependencies;
mod error;
mod expression;
pub mod geom;
mod graph;
mod paths;
mod picks;
mod polyline;
mod polynomial;
mod search;
pub use search::WHOLE_LINE;
mod distributions;
mod engines;
mod fit;
mod history;
mod hit;
mod inline;
mod input;
mod inputs;
mod lists;
mod locus;
mod look;
mod macros;
mod matrices;
mod memo;
mod modes;
mod motion;
mod names;
mod naming;
mod object_table;
mod ode;
mod panel;
mod primitives;
mod record;
mod shapes;
mod sheet;
mod space;
mod style;
pub mod symbolic;
mod text;
mod tools;
mod value;
mod vectors;

use serde::{Deserialize, Serialize};

pub use actions::ColorRule;
pub use color::{hex_digits, long_hex};
pub(crate) use conic::tangent;
pub use conic::{Conic, ConicDef, ConicShape, ConicType, polar};
pub use construction::{Construction, Dimension, GeoObject, SPACE_FIRST_ID, TextRow};
pub use defer::DeferPolicy;
pub use definition::{Definition, ObjectKind};
pub use error::GeoError;
pub use expression::LimitReached;
pub use geom::Point2;
pub(crate) use geom::Vec2;
pub use graph::{GraphEnd, GraphFeatures, Turning};
pub(crate) use inline::InlineDef;
pub use input::{Sliders, Suggestion};
pub use inputs::SampleKey;
pub use look::{Dash, LabelContent, Labeling, Look, PointStyle};
pub use modes::TextPlacement;
pub use names::{engine_command_names, is_reserved_command_name};
pub use shapes::{ArcValue, ShapeDef};
pub use text::TextPiece;
mod legacy;
pub use legacy::NameRepairs;
pub use macros::{CustomTool, CustomToolSession, ToolInput, ToolStep, ToolStyle};
pub use motion::Motion;
pub use primitives::{GeoPrimitive, Label, Shape};
pub use record::{LoadError, Record};
pub use sheet::SheetCell;
pub use skolecas_num::Viewport;
pub use skolecas_sheet as spreadsheet;
pub use space::{Solid, SpaceClick, SpaceTool, SpaceToolSession, SpaceValue};
pub use style::{DEPENDENT, INK, PALETTE, SliderSpec, Style};
pub use tools::{Click, NextPick, Tool, ToolOutcome, ToolSession};
pub use value::{AngleArc, AngleValue, GeoValue, Line};

/// Identifikator for et objekt i konstruksjonen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjectId(pub u64);
