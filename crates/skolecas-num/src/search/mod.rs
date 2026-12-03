//! Rotsøk, ekstremalpunkter og Newtons metode. Dette er det eneste stedet det søkes numerisk.
//!
//! - [`interval`](self): søket grafen og tekstbeskrivelsen bruker ([`roots_checked`],
//!   [`extrema`], [`intersections`]). Gir alltid et svar og sier om det er fullstendig.
//! - `line`: søket den symbolske motoren bruker. Øker oppløsningen til antallet står stille, og
//!   dekker også hele tallinja.
//! - `polynomial`: alle røtter i et polynom.
//! - `system`: Newtons metode for et kvadratisk likningssystem.
//!
//! De dyre søkene tar en [`Charge`], så motoren kan holde dem innenfor budsjettet sitt.

mod bracket;
mod interval;
mod line;
mod polynomial;
mod system;

pub(crate) use interval::roots_of;
pub use interval::{
    Extrema, Kind, Roots, derivative, extrema, extrema_checked, intersections, roots, roots_checked,
};
pub use line::{
    MAX_ROOTS, all_roots_in, changes_far_out, newton, roots_global, roots_global_around,
    roots_global_counted, roots_in,
};
pub use polynomial::{complex_roots, horner, polynomial_roots};
pub use system::newton_system;

/// Melder arbeid til den som kaller. `true` betyr at budsjettet er brukt opp, og søket slutter.
pub type Charge<'a> = &'a dyn Fn(u64) -> bool;
