//! Dokumentmodell, lagring (`.skcas`) og eksport.
//!
//! Foreløpig bare et skall: et dokument kan gjøres om til og fra JSON.

use serde::{Deserialize, Serialize};
use skolecas_expr::Expr;
use skolecas_geo::ObjectId;

/// Versjonen av dokumentformatet.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum DocError {
    #[error("Ugyldig dokument: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocObject {
    pub id: ObjectId,
    pub expr: Expr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub objects: Vec<DocObject>,
}

impl Default for Document {
    fn default() -> Self {
        Document { version: FORMAT_VERSION, objects: Vec::new() }
    }
}

impl Document {
    pub fn to_json(&self) -> Result<String, DocError> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(json: &str) -> Result<Self, DocError> {
        Ok(serde_json::from_str(json)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let mut doc = Document::default();
        let expr = skolecas_expr::parse("f(x) = x^2").unwrap();
        doc.objects.push(DocObject { id: ObjectId(1), expr });
        assert_eq!(Document::from_json(&doc.to_json().unwrap()).unwrap(), doc);
    }

    #[test]
    fn rejects_garbage() {
        assert!(Document::from_json("{").is_err());
    }
}
