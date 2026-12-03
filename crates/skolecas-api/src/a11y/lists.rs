//! Beskrivelser av lister fra listekommandoer, regresjoner og ja/nei-svar.

use skolecas_expr::Expr;
use skolecas_geo::{Construction, GeoObject, GeoValue};

use super::speech::{Spoken, speak};
use super::{LISTED, body, definition, features, noun, number, point};
use crate::format;
use skolecas_doc::Language;

/// Verdien til et ledd, når det kan sies kort.
fn item(value: &GeoValue, lang: Language) -> Option<String> {
    Some(match value {
        GeoValue::Number(v) => number(*v, lang),
        GeoValue::Point(p) => point(*p, lang),
        GeoValue::Vector { start, end } => point(*end - *start, lang),
        GeoValue::Undefined => lang.pick("ikke definert", "ikkje definert", "undefined").to_owned(),
        _ => return None,
    })
}

/// `None` for objekter som beskrives på vanlig måte.
pub(super) fn describe(
    c: &Construction,
    o: &GeoObject,
    range: Option<(f64, f64)>,
    lang: Language,
) -> Option<String> {
    let t = |nb, nn, en| lang.pick(nb, nn, en);
    let head = format!("{} {}", noun(o.kind, false, lang), o.name);
    match &o.value {
        GeoValue::Number(v) if o.is_predicate() => {
            let answer =
                if *v == 0.0 { t("usann", "usann", "false") } else { t("sann", "sann", "true") };
            Some(format!(
                "{} {}: {} {} {answer}",
                t("Påstanden", "Påstanden", "Statement"),
                o.name,
                definition(c, o, lang),
                t("er", "er", "is")
            ))
        }
        GeoValue::Function if o.is_regression() => {
            let model = o.effective_expr()?;
            let mut out = format!(
                "{} {}, {}, {} {}",
                noun(o.kind, false, lang),
                o.name,
                t("regresjon", "regresjon", "regression"),
                lang.equals(),
                speak(&format::short_expr(body(model)), lang)
            );
            if let Some(r2) = c.regression_r_squared(o.id) {
                out.push_str(&format!(
                    "; {} {}",
                    t("forklaringsgrad", "forklaringsgrad", "coefficient of determination"),
                    number((r2 * 1e4).round() / 1e4, lang)
                ));
            }
            if let Some(range) = range {
                out.push_str(&features(c, o, range, lang));
            }
            Some(out)
        }
        GeoValue::List(values) => {
            // En liste skrevet rett ut leses slik den står.
            if matches!(c.definition_expr(o.id).ok().as_ref().map(body), Some(Expr::List(_))) {
                return None;
            }
            let mut said: Vec<String> =
                values.iter().take(LISTED).map(|v| item(v, lang)).collect::<Option<_>>()?;
            if values.len() > LISTED {
                said.push(format!(
                    "{} {} {}",
                    t("og", "og", "and"),
                    values.len() - LISTED,
                    t("til", "til", "more")
                ));
            }
            let count = format!("{} {}", values.len(), t("ledd", "ledd", "items"));
            let values = match said.is_empty() {
                true => String::new(),
                false => format!(": {}", said.join("; ")),
            };
            Some(format!(
                "{head}, {count}{values}; {} {}",
                t("fra", "frå", "from"),
                definition(c, o, lang)
            ))
        }
        _ => None,
    }
}
