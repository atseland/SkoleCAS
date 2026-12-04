//! JSON inn og ut av kommandoene: argumentene leses og svaret pakkes på samme måte overalt.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use skolecas_expr::{Message, msg};

use crate::errors::Reason;

/// Argumentene til en kommando.
pub(crate) fn arguments<T: DeserializeOwned>(args: Value) -> Result<T, Message> {
    serde_json::from_value(args).map_err(|e| msg!("rpc.arguments", reason = e.to_string()))
}

/// Svaret på en kommando.
pub(crate) fn reply(value: impl Serialize) -> Result<Value, Message> {
    serde_json::to_value(value).map_err(Reason::reason)
}
