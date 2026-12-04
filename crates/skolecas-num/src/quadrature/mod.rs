//! Numerisk integrasjon. Dette er det eneste stedet det integreres numerisk: [`checked`] gir en
//! verdi bare når den kan stoles på, ellers en [`Refusal`].

mod checked;
mod rule;

pub use checked::{Known, Refusal, checked};
