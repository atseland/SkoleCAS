//! Rutenett, akser og tallmerking.

use skolecas_doc::{GraphicsView, GridType};

use crate::{DrawItem, DrawList, Style, Viewport};

/// Delinger av hovedruten når finrutenettet vises.
const MINOR_PER_MAJOR: i64 = 5;
/// Flest sirkler i et polarnett.
const MAX_RINGS: i64 = 200;

/// Ønsket avstand mellom rutelinjene i piksler.
const TARGET_SPACING_PX: f64 = 80.0;
/// Større flater enn dette får ikke flere linjer.
const MAX_SIZE_PX: f64 = 16_384.0;
/// Utover dette har ikke `f64` presisjon nok til å skille merkene.
const MAX_INDEX: f64 = 1e12;

const FONT_PX: f32 = 12.0;

/// Minste tall på formen 1, 2 eller 5 ganger en tierpotens som er minst `raw`.
fn nice_step(raw: f64) -> f64 {
    let base = 10f64.powi(raw.log10().floor() as i32);
    let mantissa = raw / base;
    let nice = [1.0, 2.0, 5.0].into_iter().find(|n| mantissa <= n * (1.0 + 1e-9));
    nice.unwrap_or(10.0) * base
}

struct Ticks {
    step: f64,
    first: i64,
    last: i64,
}

impl Ticks {
    /// `None` når utsnittet er tomt, ugyldig eller for ekstremt til å merkes.
    fn new(min: f64, max: f64, size_px: f64) -> Option<Ticks> {
        let span = max - min;
        if !(span.is_finite() && span > 0.0 && size_px.is_finite() && size_px >= 1.0) {
            return None;
        }
        let step = nice_step(span * (TARGET_SPACING_PX / size_px.min(MAX_SIZE_PX)));
        if !step.is_normal() || min.abs().max(max.abs()) / step > MAX_INDEX {
            return None;
        }
        Some(Ticks { step, first: (min / step).ceil() as i64, last: (max / step).floor() as i64 })
    }

    /// Indeks og verdi. Verdien regnes ut fra indeksen, så avrundingsfeil hoper seg ikke opp.
    fn values(&self) -> impl Iterator<Item = (i64, f64)> + '_ {
        (self.first..=self.last).map(|i| (i, i as f64 * self.step))
    }
}

// --- a11y ---
/// Avstanden mellom hovedrutelinjene, vannrett og loddrett.
pub(crate) fn spacing(vp: &Viewport) -> [f64; 2] {
    [(vp.xmin, vp.xmax, vp.width_px), (vp.ymin, vp.ymax, vp.height_px)]
        .map(|(min, max, px)| Ticks::new(min, max, px).map_or(1.0, |t| t.step))
}
// --- /a11y ---

/// Tallmerke med så mange desimaler som steget krever.
fn label(value: f64, step: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let step_exp = (step.log10() + 1e-9).floor() as i32;
    if value.abs() >= 1e6 || step_exp < -6 {
        let digits = (value.abs().log10().floor() as i32 - step_exp).max(0) as usize;
        let text = format!("{value:.digits$e}");
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let mantissa = if mantissa.contains('.') {
            mantissa.trim_end_matches('0').trim_end_matches('.')
        } else {
            mantissa
        };
        format!("{mantissa}e{exponent}")
    } else {
        let decimals = (-step_exp).max(0) as usize;
        format!("{value:.decimals$}")
    }
}

fn style(color: &str, width: f32) -> Style {
    Style { color: color.to_owned(), width, dash: None, fill_opacity: 0.0, point_size: FONT_PX }
}

fn line(from: [f64; 2], to: [f64; 2], style: Style) -> DrawItem {
    DrawItem::Polyline { points: vec![from, to], style, object: None }
}

/// Plassering som holder seg innenfor `[min + low, max - high]` når det er plass.
fn keep_inside(value: f64, min: f64, max: f64, low: f64, high: f64) -> f64 {
    value.min(max - high).max(min + low)
}

/// Kan utsnittet tegnes?
pub(crate) fn drawable(vp: &Viewport) -> bool {
    Ticks::new(vp.xmin, vp.xmax, vp.width_px).is_some()
        && Ticks::new(vp.ymin, vp.ymax, vp.height_px).is_some()
}

/// Rutenett, akser og tallmerker med standardvalgene.
#[cfg(test)]
pub(crate) fn grid(vp: &Viewport) -> DrawList {
    grid_with(vp, &GraphicsView::default())
}

/// Sirkler og stråler rundt origo.
fn polar(vp: &Viewport, step: f64, style: &Style, items: &mut Vec<DrawItem>) {
    let nearest =
        f64::hypot(vp.xmin.max(0.0) + (-vp.xmax).max(0.0), vp.ymin.max(0.0) + (-vp.ymax).max(0.0));
    let farthest = f64::hypot(vp.xmin.abs().max(vp.xmax.abs()), vp.ymin.abs().max(vp.ymax.abs()));
    let first = ((nearest / step).floor() as i64).max(1);
    let last = ((farthest / step).ceil() as i64).min(first.saturating_add(MAX_RINGS));
    for k in first..=last {
        let radius = k as f64 * step;
        items.push(DrawItem::Circle {
            center: [0.0, 0.0],
            radius,
            style: style.clone(),
            object: None,
        });
    }
    let reach = farthest + step;
    for k in 0..12 {
        let angle = f64::from(k) * std::f64::consts::PI / 6.0;
        items.push(line([0.0, 0.0], [reach * angle.cos(), reach * angle.sin()], style.clone()));
    }
}

/// Rutenett, akser og tallmerker for et utsnitt, etter visningens valg.
pub(crate) fn grid_with(vp: &Viewport, view: &GraphicsView) -> DrawList {
    let Viewport { xmin, xmax, ymin, ymax, width_px, height_px } = *vp;
    let (Some(xs), Some(ys)) =
        (Ticks::new(xmin, xmax, width_px), Ticks::new(ymin, ymax, height_px))
    else {
        return DrawList::default();
    };
    let mut items = Vec::new();
    if !view.background.is_empty() {
        items.push(DrawItem::Background { color: view.background.clone() });
    }

    let faint = style("--grid", 1.0);
    if view.grid_visible {
        if view.grid_type == GridType::Polar {
            polar(vp, xs.step.max(ys.step), &faint, &mut items);
        } else {
            if view.grid_type == GridType::MajorAndMinor {
                let fine = style("--grid-minor", 0.5);
                let between = |t: &Ticks| {
                    let step = t.step / MINOR_PER_MAJOR as f64;
                    let range = (t.first - 1) * MINOR_PER_MAJOR..=(t.last + 1) * MINOR_PER_MAJOR;
                    range.filter(|i| i % MINOR_PER_MAJOR != 0).map(move |i| i as f64 * step)
                };
                for x in between(&xs).filter(|x| (xmin..=xmax).contains(x)) {
                    items.push(line([x, ymin], [x, ymax], fine.clone()));
                }
                for y in between(&ys).filter(|y| (ymin..=ymax).contains(y)) {
                    items.push(line([xmin, y], [xmax, y], fine.clone()));
                }
            }
            for (_, x) in xs.values() {
                items.push(line([x, ymin], [x, ymax], faint.clone()));
            }
            for (_, y) in ys.values() {
                items.push(line([xmin, y], [xmax, y], faint.clone()));
            }
        }
    }
    if !view.axes_visible {
        return DrawList { items };
    }

    let axis = style("--axis", 1.5);
    let x_axis_visible = ymin <= 0.0 && 0.0 <= ymax;
    let y_axis_visible = xmin <= 0.0 && 0.0 <= xmax;
    if x_axis_visible {
        items.push(line([xmin, 0.0], [xmax, 0.0], axis.clone()));
    }
    if y_axis_visible {
        items.push(line([0.0, ymin], [0.0, ymax], axis));
    }

    // Verdensenheter per piksel.
    let ux = (xmax - xmin) / width_px;
    let uy = (ymax - ymin) / height_px;
    let ink = style("--axis-label", 1.0);
    let origin_visible = x_axis_visible && y_axis_visible;
    let mut text = |pos: [f64; 2], text: String| {
        items.push(DrawItem::Text { pos, text, style: ink.clone() });
    };

    // Merkene følger aksen, men blir stående ved kanten når aksen er utenfor utsnittet.
    let row = keep_inside(-15.0 * uy, ymin, ymax, 4.0 * uy, 28.0 * uy);
    if view.numbers_visible {
        for (i, x) in xs.values() {
            if i != 0 || !origin_visible {
                text([x + 3.0 * ux, row], label(x, xs.step));
            }
        }
        for (i, y) in ys.values() {
            if i != 0 || !origin_visible {
                let content = label(y, ys.step);
                // Omtrentlig tekstbredde, så merket ikke havner utenfor høyre kant.
                let width = 8.0 * content.len() as f64 * ux;
                let column = keep_inside(5.0 * ux, xmin, xmax, 4.0 * ux, width);
                text([column, y + 3.0 * uy], content);
            }
        }
        if origin_visible {
            text([5.0 * ux, -15.0 * uy], "0".to_owned());
        }
    }
    // Aksenavnene står ytterst på aksene.
    let width = |t: &str| 8.0 * t.chars().count() as f64 * ux;
    if !view.x_label.is_empty() {
        let y = keep_inside(8.0 * uy, ymin, ymax, 4.0 * uy, 28.0 * uy);
        text([xmax - width(&view.x_label) - 8.0 * ux, y], view.x_label.clone());
    }
    if !view.y_label.is_empty() {
        let x = keep_inside(8.0 * ux, xmin, xmax, 4.0 * ux, width(&view.y_label));
        text([x, ymax - 18.0 * uy], view.y_label.clone());
    }

    DrawList { items }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport(xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> Viewport {
        Viewport { xmin, xmax, ymin, ymax, width_px: 800.0, height_px: 600.0 }
    }

    fn texts(list: &DrawList) -> Vec<&str> {
        list.items
            .iter()
            .filter_map(|i| match i {
                DrawItem::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn steps_are_one_two_five() {
        let cases = [
            (1.0, 1.0),
            (1.1, 2.0),
            (2.0, 2.0),
            (3.0, 5.0),
            (7.0, 10.0),
            (0.03, 0.05),
            (0.1, 0.1),
            (1234.0, 2000.0),
        ];
        for (raw, expected) in cases {
            assert!((nice_step(raw) / expected - 1.0).abs() < 1e-12, "{raw}");
        }
    }

    #[test]
    fn labels_have_no_rounding_noise() {
        assert_eq!(label(3.0 * 0.1, 0.1), "0.3");
        assert_eq!(label(-1.5, 0.5), "-1.5");
        assert_eq!(label(20.0, 10.0), "20");
        assert_eq!(label(3.0 * 1e-7, 1e-7), "3e-7");
        assert_eq!(label(2_500_000.0, 500_000.0), "2.5e6");
        assert_eq!(label(1_000_000.0, 1.0), "1e6");
        assert_eq!(label(1_000_001.0, 1.0), "1.000001e6");
    }

    #[test]
    fn standard_view() {
        let list = grid(&viewport(-4.0, 4.0, -3.0, 3.0));
        // 9 loddrette og 7 vannrette rutelinjer pluss to akser.
        let lines = list.items.iter().filter(|i| matches!(i, DrawItem::Polyline { .. })).count();
        assert_eq!(lines, 18);
        let texts = texts(&list);
        assert_eq!(texts.len(), 8 + 6 + 1);
        assert_eq!(texts.iter().filter(|t| **t == "0").count(), 1);
        assert!(texts.contains(&"-4") && texts.contains(&"3"));
    }

    #[test]
    fn labels_stay_visible_without_axes() {
        let vp = viewport(10.0, 18.0, 20.0, 26.0);
        let list = grid(&vp);
        for item in &list.items {
            if let DrawItem::Text { pos, .. } = item {
                assert!(pos[1] >= vp.ymin && pos[0] >= vp.xmin && pos[0] <= vp.xmax + 0.1);
            }
        }
        assert!(texts(&list).contains(&"12"));
    }

    #[test]
    fn bad_viewports_give_empty_lists() {
        let bad = [
            viewport(1.0, 1.0, 0.0, 1.0),
            viewport(2.0, 1.0, 0.0, 1.0),
            viewport(f64::NAN, 1.0, 0.0, 1.0),
            viewport(0.0, f64::INFINITY, 0.0, 1.0),
            viewport(-1e308, 1e308, 0.0, 1.0),
            viewport(1e15, 1e15 + 1.0, 0.0, 1.0),
            Viewport { width_px: 0.0, ..viewport(0.0, 1.0, 0.0, 1.0) },
        ];
        for vp in bad {
            assert!(grid(&vp).items.is_empty(), "{vp:?}");
        }
    }

    #[test]
    fn line_count_is_bounded() {
        let vp = Viewport { width_px: 1e12, height_px: 1e12, ..viewport(0.0, 1.0, 0.0, 1.0) };
        assert!(grid(&vp).items.len() < 2000);
    }

    #[test]
    fn extreme_zoom_is_fine() {
        assert!(!grid(&viewport(-1e-9, 1e-9, -1e-9, 1e-9)).items.is_empty());
        assert!(!grid(&viewport(-1e12, 1e12, -1e12, 1e12)).items.is_empty());
    }
}
