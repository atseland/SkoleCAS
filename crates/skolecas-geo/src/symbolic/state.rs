//! Konstruksjonens objekter sett fra den symbolske motoren.

use super::*;

/// Konstruksjonens objekter sett fra den symbolske motoren.
pub(crate) struct StateLookup<'a>(pub &'a State);

impl Lookup for StateLookup<'_> {
    fn binding(&self, name: &str) -> Option<Binding> {
        let Ok(object) = self.0.by_name(name) else {
            // En celle i regnearket står for tallet i den.
            if !crate::sheet::refers_to_cell(self.0, name) {
                return None;
            }
            let value = crate::sheet::cell_value(self.0, name).and_then(|v| number(v).ok());
            return Some(value.map_or(Binding::Unusable, Binding::Value));
        };
        let derived = object.derived.is_some();
        let binding = match (object.kind, object.effective_expr()) {
            (ObjectKind::Function, Some(Expr::Assign { params: Some(p), pieces, .. }))
                if object.value.is_defined() =>
            {
                Binding::Function { params: p.clone(), pieces: pieces.clone() }
            }
            (ObjectKind::Function, _) => Binding::Unusable,
            (ObjectKind::Matrix, Some(e @ Expr::Matrix(_))) => Binding::Value(e.clone()),
            (ObjectKind::Matrix, _) => Binding::Unusable,
            // `Punkter(sted)`: punktene som liste.
            (ObjectKind::Locus, _) => {
                crate::paths::point_list(&object.value).map_or(Binding::Unusable, Binding::Value)
            }
            // Uttrykk settes inn slik de er skrevet, så `1/3` og `√2` forblir eksakte.
            (ObjectKind::Number | ObjectKind::Angle | ObjectKind::List, Some(e))
                if !derived || object.value.is_defined() =>
            {
                // Vektorregningen skrevet ut, så motoren ikke møter vektorene.
                Binding::Value(vectors::scalar(self.0, e).into_owned())
            }
            (
                ObjectKind::Line | ObjectKind::Equation | ObjectKind::Conic,
                Some(e @ Expr::Equation { .. }),
            ) => Binding::Value(e.clone()),
            _ => match value_expr(&object.value) {
                // Målte vinkler står for det tallet brukeren ser.
                Some(_) if self.0.degrees && object.kind == ObjectKind::Angle => object
                    .value
                    .as_number()
                    .and_then(|v| number(v.to_degrees()).ok())
                    .map_or(Binding::Unusable, Binding::Value),
                Some(e) => Binding::Value(e),
                None => Binding::Unusable,
            },
        };
        // Motoren regner i radianer, også når definisjonene er skrevet i grader.
        Some(match binding {
            Binding::Function { params, pieces } if self.0.degrees => Binding::Function {
                params,
                pieces: pieces
                    .iter()
                    .map(|p| {
                        Piece::new(
                            angles::radian_form(&p.value),
                            p.condition.as_ref().map(angles::radian_form),
                        )
                    })
                    .collect(),
            },
            Binding::Value(e) if self.0.degrees => Binding::Value(angles::radian_form(&e)),
            other => other,
        })
    }

    fn hook(&self, name: &str, args: &[Expr]) -> Option<Expr> {
        // `|u|` og vinkelen mellom skrevne tallpar regnes eksakt av motoren, ikke hentet som
        // flyttall.
        if !expression::is_hook(name) || vectors::is_literal_angle(name, args) {
            return None;
        }
        let value = GeoEnv::new(self.0).call_expr(name, args)?;
        number(value.ok()?).ok()
    }

    fn defines(&self, name: &str) -> bool {
        self.0.by_name(name).is_ok()
    }

    fn is_list(&self, name: &str) -> bool {
        self.0.by_name(name).is_ok_and(|o| o.kind == ObjectKind::List)
    }

    fn is_matrix(&self, name: &str) -> bool {
        self.0.by_name(name).is_ok_and(|o| o.kind == ObjectKind::Matrix)
    }

    fn definition(&self, name: &str) -> Option<Expr> {
        self.0.by_name(name).ok()?.definition.expr().cloned()
    }
}

/// Definisjonene i konstruksjonen, slik den symbolske motoren ser dem.
pub fn lookup(construction: &Construction) -> impl Lookup + '_ {
    StateLookup(&construction.state)
}

/// Verdien av et konstruert objekt som uttrykk.
pub(crate) fn value_expr(value: &crate::GeoValue) -> Option<Expr> {
    use crate::GeoValue as V;
    let pair = |x: f64, y: f64| Some(Expr::Tuple(vec![number(x).ok()?, number(y).ok()?]));
    match value {
        V::Point(p) => pair(p.x, p.y),
        V::Vector { start, end } => pair(end.x - start.x, end.y - start.y),
        V::List(items) => items.iter().map(value_expr).collect::<Option<_>>().map(Expr::List),
        other => number(other.as_number()?).ok(),
    }
}
