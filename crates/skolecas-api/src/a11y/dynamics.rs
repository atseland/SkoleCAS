//! Beskrivelser av geometriske steder.

use skolecas_geo::{Construction, Definition, GeoObject, Point2};

use super::short;
use super::speech::Lang;

/// Det objektet gjør utover verdien.
pub(super) fn suffix(o: &GeoObject, lang: Lang) -> String {
    let t = |nb, nn, en| lang.pick(nb, nn, en);
    let mut out = String::new();
    if o.style.look.color_rule.is_some() {
        out.push_str(t("; med dynamisk farge", "; med dynamisk farge", "; with dynamic colour"));
    }
    if o.style.look.trace {
        out.push_str(t("; med spor", "; med spor", "; leaving a trace"));
    }
    out
}

/// «Det geometriske stedet sted1: banen til M når A flyttes, mellom x lik 1 og 3 …».
pub(super) fn locus(
    c: &Construction,
    o: &GeoObject,
    head: &str,
    lines: &[Vec<Point2>],
    lang: Lang,
) -> String {
    let t = |nb, nn, en| lang.pick(nb, nn, en);
    let mut out = head.to_owned();
    if let Definition::Locus { point, driver } = &o.definition
        && let (Some(p), Some(q)) = (c.get(*point), c.get(*driver))
    {
        out.push_str(&format!(
            ": {} {} {} {} {}",
            t("banen til", "bana til", "the path of"),
            p.name,
            t("når", "når", "as"),
            q.name,
            t("flyttes", "blir flytt", "moves")
        ));
    }
    let points = lines.iter().flatten();
    let (mut low, mut high) = (Point2::new(f64::MAX, f64::MAX), Point2::new(f64::MIN, f64::MIN));
    for p in points {
        (low.x, low.y) = (low.x.min(p.x), low.y.min(p.y));
        (high.x, high.y) = (high.x.max(p.x), high.y.max(p.y));
    }
    // Baner mot uendelig har ingen utstrekning å si fram.
    if low.x <= high.x && [low.x, low.y, high.x, high.y].iter().all(|v| v.abs() < 1e3) {
        out.push_str(&format!(
            "; x {} {} {} {}, y {} {} {} {}",
            t("fra", "frå", "from"),
            short(low.x, lang),
            t("til", "til", "to"),
            short(high.x, lang),
            t("fra", "frå", "from"),
            short(low.y, lang),
            t("til", "til", "to"),
            short(high.y, lang),
        ));
    }
    if lines.len() > 1 {
        out.push_str(&format!("; {} {}", lines.len(), t("deler", "delar", "parts")));
    }
    out
}
