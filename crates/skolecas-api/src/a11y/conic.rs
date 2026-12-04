//! Kjeglesnitt beskrevet i vanlig språk: undertypen, hvor den ligger og likningen.

use skolecas_geo::{Conic, ConicShape, ConicType, Construction, GeoObject, Point2};

use super::speech::{Spoken, speak};
use super::{number, point, short};
use crate::conic::equation_text;
use skolecas_doc::Language;

fn noun(kind: ConicType, lang: Language) -> &'static str {
    let t = |nb, nn, en| lang.pick(nb, nn, en);
    match kind {
        ConicType::Circle => t("Sirkel", "Sirkel", "Circle"),
        ConicType::Ellipse => t("Ellipsen", "Ellipsen", "Ellipse"),
        ConicType::Hyperbola => t("Hyperbelen", "Hyperbelen", "Hyperbola"),
        ConicType::Parabola => t("Parabelen", "Parabelen", "Parabola"),
        ConicType::Degenerate => t("Kjeglesnittet", "Kjeglesnittet", "Conic"),
    }
}

/// Et tall som kan være regnet ut: to desimaler holder.
fn length(v: f64, lang: Language) -> String {
    if (v - v.round()).abs() < 1e-9 { number(v.round(), lang) } else { short(v, lang) }
}

fn place(p: Point2, lang: Language) -> String {
    let clean = |v: f64| if v.abs() < 1e-9 { 0.0 } else { v };
    point(Point2::new(clean(p.x), clean(p.y)), lang)
}

pub(super) fn describe(c: &Construction, o: &GeoObject, conic: &Conic, lang: Language) -> String {
    let t = |nb, nn, en| lang.pick(nb, nn, en);
    let head = format!("{} {}", noun(conic.kind(), lang), o.name);
    let and = t("og", "og", "and");
    let with_centre = t("med sentrum", "med sentrum", "with centre");
    let shape = match &conic.shape {
        ConicShape::Ellipse { center, a, .. } if conic.kind() == ConicType::Circle => format!(
            "{head} {with_centre} {} {and} radius {}",
            place(*center, lang),
            length(*a, lang)
        ),
        ConicShape::Ellipse { center, a, b, .. } => format!(
            "{head} {with_centre} {} {and} {} {} {and} {}",
            place(*center, lang),
            t("halvakser", "halvaksar", "semi-axes"),
            length(a.max(*b), lang),
            length(a.min(*b), lang)
        ),
        ConicShape::Hyperbola { center, .. } => format!(
            "{head} {with_centre} {} {and} {} {}",
            place(*center, lang),
            t("to grener, brennpunkter i", "to greiner, brennpunkt i", "two branches, foci at"),
            lang.series(&conic.foci().iter().map(|p| place(*p, lang)).collect::<Vec<_>>())
        ),
        ConicShape::Parabola { vertex, .. } => format!(
            "{head} {} {} {and} {} {}",
            t("med toppunkt", "med toppunkt", "with vertex"),
            place(*vertex, lang),
            t("brennpunkt", "brennpunkt", "focus"),
            conic.foci().first().map_or_else(String::new, |p| place(*p, lang))
        ),
        ConicShape::Lines(lines) if lines.len() == 2 => {
            format!("{head}, {}", t("utartet: to linjer", "utarta: to linjer", "two lines"))
        }
        ConicShape::Lines(_) => {
            format!("{head}, {}", t("utartet: én linje", "utarta: éi linje", "a single line"))
        }
        ConicShape::Point(p) => format!(
            "{head}, {} {}",
            t("utartet: punktet", "utarta: punktet", "a single point"),
            place(*p, lang)
        ),
        ConicShape::Empty => {
            return format!("{head}, {}", t("ingen punkter", "ingen punkt", "no points"));
        }
    };
    let equation = equation_text(conic).and_then(|text| c.parse(&text).ok());
    match equation {
        Some(e) => format!("{shape}; {} {}", t("likning", "likning", "equation"), speak(&e, lang)),
        None => shape,
    }
}
