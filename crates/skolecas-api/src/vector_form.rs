//! Valget mellom `(1, 2, 3)` som punkt og som vektoren `Vektor(1, 2, 3)`.

use serde::Deserialize;
use serde_json::Value;
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_geo::ObjectId;

use crate::errors::geo_error;
use crate::sheet::{arguments, encode};
use crate::{InputResult, Session};

#[derive(Deserialize)]
struct Form {
    id: u64,
    vector: bool,
}

impl Session {
    /// Gjør et punkt i rommet til en vektor (`true`) eller omvendt, som ett angresteg.
    pub fn set_vector_form(&mut self, id: u64, vector: bool) -> InputResult {
        self.end_gesture();
        match self.construction.set_vector_form(ObjectId(id), vector) {
            Ok(()) => match self.object(id) {
                Some(object) => InputResult::Ok { object: Box::new(object) },
                None => self.failed(&skolecas_geo::GeoError::UnknownObject(ObjectId(id))),
            },
            Err(e) => self.failed(&e),
        }
    }

    fn failed(&self, e: &skolecas_geo::GeoError) -> InputResult {
        InputResult::Error { error: geo_error(e, None).into(), start: 0, end: 0 }
    }
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command == "vector_form"
}

pub(crate) fn rpc(session: &mut Session, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "vector_form" => {
            let a: Form = arguments(args)?;
            encode(session.set_vector_form(a.id, a.vector))
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
