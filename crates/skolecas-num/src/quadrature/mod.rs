//! Numerisk integrasjon. Dette er det eneste stedet det integreres numerisk.
//!
//! - [`integrate`] og [`area_between`]: for grafen. Gir alltid et tall, et feilanslag og
//!   `converged`.
//! - [`checked`]: for den symbolske motoren. Gir en verdi bare når den kan stoles på, ellers en
//!   [`Refusal`].

mod checked;
mod interval;
mod rule;

pub use checked::{Refusal, checked};
#[cfg(test)]
pub(crate) use interval::integrate_fn;
pub use interval::{Integral, area_between, integrate};
