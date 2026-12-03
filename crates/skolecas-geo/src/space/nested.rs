//! Romkommandoer brukt som argumenter, `Skjæring(Plan(A, B, C), Linje(D, E))`, sett fra
//! målefunksjonene i uttrykk. Mellom romkommandoene selv ordnes det i [`super::command`].

use skolecas_expr::Expr;

use super::command;
use crate::construction::State;
use crate::expression::Checked;
use crate::{GeoError, GeoValue, ObjectKind};

pub(crate) fn check(state: &State, arg: &Expr) -> Option<Result<Checked, GeoError>> {
    command::check_nested(state, arg)
}

pub(crate) fn value(state: &State, arg: &Expr) -> Option<(ObjectKind, GeoValue)> {
    command::evaluate_nested(state, arg)
}
