//! Begge tegnerne på en liste med alle slags elementer.

use crate::raster::Rasterizer;
use crate::{DrawItem, DrawList, Style, Viewport, svg};
use skolecas_geo::PointStyle;

fn viewport() -> Viewport {
    Viewport { xmin: -5.0, xmax: 5.0, ymin: -4.0, ymax: 4.0, width_px: 200.0, height_px: 160.0 }
}

fn style(color: &str) -> Style {
    Style {
        color: color.to_owned(),
        width: 2.0,
        dash: Some(vec![4.0, 2.0, 1.0]),
        fill_opacity: 0.25,
        point_size: 9.0,
    }
}

/// Ett element av hver slag, og hver av punktmerkene.
fn everything() -> DrawList {
    let s = || style("--obj-2");
    let plain = Style { width: 0.0, dash: None, fill_opacity: 0.0, ..style("#123456") };
    let square = |x: f64, y: f64| vec![[x, y], [x + 1.0, y], [x + 1.0, y + 1.0], [x, y + 1.0]];
    let mut items = vec![
        DrawItem::Background { color: "#fafafa".to_owned() },
        DrawItem::Polyline { points: vec![[-4.0, -3.0], [4.0, 3.0]], style: s(), object: Some(1) },
        DrawItem::Polyline { points: vec![[-4.0, 3.0], [4.0, -3.0]], style: plain, object: None },
        DrawItem::Polygon { points: square(-4.0, 1.0), style: s(), object: Some(2) },
        DrawItem::Region {
            rings: vec![square(-2.0, 1.0), square(0.0, 1.0)],
            style: s(),
            object: Some(3),
        },
        DrawItem::Circle { center: [2.5, 1.5], radius: 0.8, style: s(), object: Some(4) },
        DrawItem::Point {
            pos: [-3.0, 0.0],
            style: s(),
            label: Some("A".to_owned()),
            object: Some(5),
            draggable: true,
        },
        DrawItem::Text { pos: [-4.5, -1.0], text: "a<b & π".to_owned(), style: s(), axis: None },
        DrawItem::TextBox {
            pos: [0.0, -1.0],
            text: r"\frac{1}{2}".to_owned(),
            latex: true,
            plain: "1/2".to_owned(),
            style: s(),
            object: 6,
            draggable: false,
        },
        DrawItem::Slider {
            pos: [-4.0, -2.0],
            value: 2.0,
            min: 0.0,
            max: 8.0,
            step: 1.0,
            text: "a = 2".to_owned(),
            style: s(),
            object: 7,
            fixed: false,
        },
        DrawItem::Dots { points: vec![[1.0, -2.0], [1.5, -2.5]], style: s(), object: 8 },
        DrawItem::Ghost {
            items: vec![
                DrawItem::Polygon { points: square(2.0, -3.0), style: s(), object: None },
                DrawItem::Polygon { points: square(2.5, -3.0), style: s(), object: None },
            ],
            object: 9,
        },
    ];
    let shapes = [
        PointStyle::Dot,
        PointStyle::Ring,
        PointStyle::Cross,
        PointStyle::Square,
        PointStyle::Diamond,
    ];
    for (i, shape) in shapes.into_iter().enumerate() {
        items.push(DrawItem::Marker {
            pos: [-2.0 + i as f64, -3.5],
            shape,
            style: s(),
            label: (i == 0).then(|| "M".to_owned()),
            object: Some(10),
            draggable: false,
        });
    }
    DrawList { items }
}

/// Filen i `testdata/` er skrevet av tegneren; endres den med vilje, skrives den på nytt.
#[test]
fn every_item_is_written_to_svg() {
    let (list, vp) = (everything(), viewport());
    let expected = include_str!("testdata/drawing.svg");
    assert_eq!(svg::render(&list, &vp, 2.0, false), expected);
    // Uten bakgrunn males verken den valgte fargen eller papiret.
    let transparent = svg::render(&list, &vp, 2.0, true);
    assert!(!transparent.contains("#fafafa"), "{transparent}");
}

#[test]
fn every_item_is_painted() {
    let (list, vp) = (everything(), viewport());
    let rasterizer = Rasterizer::new();
    let paint = |items: &[DrawItem]| {
        rasterizer.render(&DrawList { items: items.to_vec() }, &vp, 1.0).expect("bilde")
    };
    let blank = paint(&[]);
    // Linjen uten bredde og fyll er usynlig med vilje.
    let invisible =
        |i: &DrawItem| matches!(i, DrawItem::Polyline { style, .. } if style.width <= 0.0);
    for item in list.items.iter().filter(|i| !invisible(i)) {
        assert_ne!(paint(std::slice::from_ref(item)).data(), blank.data(), "{item:?}");
    }
}
