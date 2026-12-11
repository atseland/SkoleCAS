#![allow(
    dead_code,
    reason = "delt mellom flere testfiler, og hver bruker bare en del av hjelperne"
)]

use skolecas_geo::{Construction, Definition, GeoValue, ObjectId, Point2};

pub fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

#[track_caller]
pub fn assert_near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[track_caller]
pub fn assert_point(c: &Construction, id: ObjectId, x: f64, y: f64) {
    let p = point(c, id);
    assert!(p.distance(pt(x, y)) < 1e-9, "{p:?} != ({x}, {y})");
}

#[track_caller]
pub fn point(c: &Construction, id: ObjectId) -> Point2 {
    match c.value(id) {
        Some(GeoValue::Point(p)) => *p,
        other => panic!("ikke et punkt: {other:?}"),
    }
}

#[track_caller]
pub fn number(c: &Construction, id: ObjectId) -> f64 {
    c.value(id).and_then(GeoValue::as_number).expect("ikke et tall")
}

pub fn undefined(c: &Construction, id: ObjectId) -> bool {
    c.value(id) == Some(&GeoValue::Undefined)
}

pub fn name(c: &Construction, id: ObjectId) -> &str {
    &c.get(id).expect("objektet finnes").name
}

pub fn add(c: &mut Construction, d: Definition) -> ObjectId {
    c.add(d).expect("gyldig definisjon")
}

pub fn free(c: &mut Construction, x: f64, y: f64) -> ObjectId {
    c.add_point(x, y).expect("gyldig punkt")
}

/// Uttrykk skrevet som tekst, tolket med konstruksjonens navn.
pub fn expression(c: &mut Construction, text: &str) -> ObjectId {
    let e = c.parse(text).expect("gyldig syntaks");
    c.add(Definition::Expression(e)).expect("gyldig uttrykk")
}
