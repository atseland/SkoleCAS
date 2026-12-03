//! Valget mellom et punkt `(1, 2, 3)` og vektoren `Vektor(1, 2, 3)` med de samme koordinatene.

use skolecas_expr::Expr;
use skolecas_expr::commands::{self, Op, SpaceOp};
use skolecas_expr::msg;

use crate::{Construction, Definition, GeoError, ObjectId, ObjectKind};

/// Vektorkommandoen i rommet.
const VECTOR: Op = Op::Space(SpaceOp::Vector);

/// Koordinatene i et punkt eller en vektor fra origo skrevet med tre uttrykk, og om det er
/// vektoren.
fn coordinates(c: &Construction, id: ObjectId) -> Option<(Vec<Expr>, bool)> {
    let object = c.get(id)?;
    let Definition::Expression(expr) = &object.definition else { return None };
    match (object.kind, expr) {
        (ObjectKind::Point3, Expr::Tuple(items)) if items.len() == 3 => {
            Some((items.clone(), false))
        }
        (ObjectKind::Vector3, Expr::Call { name, args })
            if commands::named(name).any(|c| c.op == VECTOR) =>
        {
            match args.as_slice() {
                [Expr::Tuple(items)] if items.len() == 3 => Some((items.clone(), true)),
                [_, _, _] => Some((args.clone(), true)),
                _ => None,
            }
        }
        _ => None,
    }
}

impl Construction {
    /// Kan objektet byttes mellom punkt og vektor? `Some(true)` når det er vektoren nå.
    pub fn vector_form(&self, id: ObjectId) -> Option<bool> {
        coordinates(self, id).map(|(_, vector)| vector)
    }

    /// Gjør punktet `(a, b, c)` til vektoren `Vektor(a, b, c)`, eller omvendt. Feiler når noe
    /// bygger på objektet slik det er.
    pub fn set_vector_form(&mut self, id: ObjectId, vector: bool) -> Result<(), GeoError> {
        let (items, now) = coordinates(self, id)
            .ok_or(GeoError::InvalidDefinition(msg!("space.threeCoordinates")))?;
        if now == vector {
            return Ok(());
        }
        let expr =
            if vector { Expr::call(commands::name(VECTOR), items) } else { Expr::Tuple(items) };
        self.redefine(id, Definition::Expression(expr))
    }
}
