//! Tekster med verdier (`"Areal = %Areal(t)"`) slik de vises: tallene formateres som ellers.

use skolecas_expr::{Expr, to_text};
use skolecas_geo::{Construction, GeoObject, GeoValue, TextPiece};

use crate::format::decimal_text;
use crate::object;

/// Verdien av et objekt nevnt i en tekst.
fn of_object(c: &Construction, o: &GeoObject) -> String {
    match &o.value {
        GeoValue::Number(v) => decimal_text(*v),
        GeoValue::Segment { start, end } => decimal_text(start.distance(*end)),
        GeoValue::Point(p) => format!("({}, {})", decimal_text(p.x), decimal_text(p.y)),
        GeoValue::Undefined => "?".to_owned(),
        GeoValue::Text(text) => text.clone(),
        // Verdiene, ikke definisjonen (`A^-1`).
        GeoValue::Matrix(rows) => {
            let row = |r: &Vec<f64>| {
                let values: Vec<String> = r.iter().map(|v| decimal_text(*v)).collect();
                format!("[{}]", values.join(", "))
            };
            format!("[{}]", rows.iter().map(row).collect::<Vec<_>>().join(", "))
        }
        _ => object::decimal_value(o).map_or_else(
            || match c.definition_expr(o.id) {
                // Funksjoner og likninger vises med uttrykket.
                Ok(Expr::Assign { pieces, .. }) if pieces.len() == 1 => to_text(&pieces[0].value),
                Ok(other) => to_text(&other),
                Err(_) => o.name.clone(),
            },
            |v| v.text,
        ),
    }
}

/// Teksten med verdiene satt inn.
pub(crate) fn render(c: &Construction, template: &str) -> String {
    if !template.contains('%') {
        return template.to_owned();
    }
    c.text_pieces(template)
        .into_iter()
        .map(|piece| match piece {
            TextPiece::Literal(text) => text,
            TextPiece::Number(v) if v.is_finite() => decimal_text(v),
            TextPiece::Number(_) => "?".to_owned(),
            TextPiece::Object(id) => c.get(id).map_or_else(|| "?".to_owned(), |o| of_object(c, o)),
        })
        .collect()
}
