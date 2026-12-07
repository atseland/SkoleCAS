//! Rotsøk og Newtons metode. Dette er det eneste stedet det søkes numerisk etter nullpunkter,
//! ekstremalpunkter og skjæringer.
//!
//! - `roots`: søket den symbolske motoren faller tilbake på når en løsning ikke finnes eksakt.
//!   Øker oppløsningen i et intervall til antallet står stille, og dekker også hele tallinja.
//!   Grafen og skjermleseren går via motoren, ikke hit.
//! - `polynomial`: alle røtter i et polynom.
//! - `system`: Newtons metode for et kvadratisk likningssystem.
//!
//! De dyre søkene tar en [`Charge`], så motoren kan holde dem innenfor budsjettet sitt.

mod bracket;
mod polynomial;
mod roots;
mod system;

pub use polynomial::{complex_roots, horner, polynomial_roots};
pub use roots::{
    MAX_ROOTS, Roots, all_roots_in, changes_far_out, newton, roots_global, roots_global_around,
    roots_global_counted, roots_in, roots_in_checked,
};
pub use system::newton_system;

/// Melder arbeid til den som kaller. `true` betyr at budsjettet er brukt opp, og søket slutter.
pub type Charge<'a> = &'a dyn Fn(u64) -> bool;
