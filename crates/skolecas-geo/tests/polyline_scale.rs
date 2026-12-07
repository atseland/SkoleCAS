//! Skjæring mellom store polylinjer: tiden skal følge antall linjestykker, ikke produktet, og
//! hvert nummererte punkt skal ikke regne ut hele lista på nytt.

use std::time::Instant;

use skolecas_geo::{Construction, GeoValue, ObjectId, Point2};

fn input(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn point(c: &Construction, id: ObjectId) -> Option<Point2> {
    c.value(id).and_then(GeoValue::as_point)
}

#[test]
fn two_dense_polylines_with_many_crossings_stay_fast() {
    let mut c = Construction::new();
    // 500 punkter hver (uttrykk tåler ikke mange flere); sin og cos krysser hverandre hver π.
    input(&mut c, "ls = Følge((k / 20, sin(k / 20)), k, 0, 499)");
    input(&mut c, "s = Polylinje(ls)");
    input(&mut c, "lk = Følge((k / 20, cos(k / 20)), k, 0, 499)");
    input(&mut c, "q = Polylinje(lk)");
    let start = Instant::now();
    let ids: Vec<ObjectId> =
        (1..=8).map(|n| input(&mut c, &format!("P{n} = Skjæring(s, q, {n})"))[0]).collect();
    let build = start.elapsed();
    let xs: Vec<f64> = ids.iter().map(|id| point(&c, *id).expect("punkt").x).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "stigende: {xs:?}");
    // sin t = cos t ved t = π/4 + nπ.
    for (n, x) in xs.iter().enumerate() {
        let want = std::f64::consts::FRAC_PI_4 + n as f64 * std::f64::consts::PI;
        assert!((x - want).abs() < 0.01, "{n}: {x} mot {want}");
    }
    let beyond = c.parse("X = Skjæring(s, q, 9)").unwrap();
    if let Ok(ids) = c.input(beyond) {
        assert_eq!(c.value(ids[0]), Some(&GeoValue::Undefined));
    }
    // Én oppdatering: å flytte på noe som begge kurvene er uavhengige av regner ikke om kurvene,
    // men en ny verdi i en av dem gjør det.
    let start = Instant::now();
    input(&mut c, "a = 1");
    let update = start.elapsed();
    eprintln!("bygge 8 nummererte punkter: {build:?}, ett nytt objekt etterpå: {update:?}");
    assert!(build.as_millis() < 2000, "{build:?}");
    assert!(update.as_millis() < 200, "{update:?}");
}
