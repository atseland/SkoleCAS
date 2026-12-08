//! Store punktlister: en liste med 5 000 punkter og `Polylinje` av den skal kunne lages, regnes om,
//! lagres og åpnes igjen innenfor grensene i dokumentlaget.

use std::time::Instant;

use skolecas_api::{Host, InputResult};
use skolecas_geo::{Construction, GeoValue};

const POINTS: usize = 5_000;

fn list_text(n: usize) -> String {
    let points: Vec<String> = (0..n)
        .map(|i| {
            let x = i as f64 * 0.01;
            format!("({x:.2}, {:.4})", (x * 0.7).sin() * 3.0)
        })
        .collect();
    format!("l = {{{}}}", points.join(", "))
}

#[test]
fn five_thousand_points_make_save_and_open() {
    let dir = std::env::temp_dir().join(format!("skolecas-polyline-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("stor.skcas");

    let mut host = Host::new(None);
    let timed = |label: &str, started: Instant| eprintln!("{label}: {:?}", started.elapsed());
    let t = Instant::now();
    assert!(matches!(host.session.eval_input("A = (0, 0)"), InputResult::Ok { .. }));
    assert!(matches!(host.session.eval_input(&list_text(POINTS)), InputResult::Ok { .. }));
    timed("liste med 5000 punkter", t);
    let t = Instant::now();
    let made = host.session.eval_input("s = Polylinje(l)");
    assert!(matches!(made, InputResult::Ok { .. }), "{made:?}");
    timed("Polylinje(l)", t);
    let t = Instant::now();
    assert!(matches!(host.session.eval_input("Q = PunktPå(s, 0.5)"), InputResult::Ok { .. }));
    timed("PunktPå(s, 0.5)", t);
    let t = Instant::now();
    assert!(matches!(host.session.eval_input("A = (3, 3)"), InputResult::Ok { .. }));
    timed("endre et punkt listen ikke avhenger av", t);

    let t = Instant::now();
    host.session.save_to(path.clone()).unwrap();
    timed("lagre (check_saveable + skriving)", t);
    eprintln!("filstørrelse: {} byte", std::fs::metadata(&path).unwrap().len());
    let t = Instant::now();
    let mut other = Host::new(None);
    other.session.open(path.clone()).unwrap();
    timed("åpne", t);
    let again = other.session.eval_input("Verdi(s, 25)");
    assert!(matches!(again, InputResult::Ok { .. }), "{again:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_long_polyline_is_built_and_dragging_points_keeps_it_intact() {
    let mut c = Construction::new();
    let parse = |c: &mut Construction, text: &str| c.parse(text).unwrap();
    let e = parse(&mut c, "A = (0, 0)");
    let a = c.input(e).unwrap()[0];
    let e = parse(&mut c, &list_text(POINTS));
    c.input(e).unwrap();
    let t = Instant::now();
    let e = parse(&mut c, "s = Polylinje(l)");
    let s = c.input(e).unwrap()[0];
    eprintln!("Polylinje(l): {:?}", t.elapsed());
    let t = Instant::now();
    for i in 0..20 {
        c.drag_point(a, i as f64, 1.0).unwrap();
    }
    eprintln!("20 drag av et uavhengig punkt: {:?}", t.elapsed());
    assert!(matches!(c.value(s), Some(GeoValue::Locus(l)) if l[0].len() == POINTS));
    // Dras et punkt i listen, bygges kurven på nytt. Tidene skrives bare ut; det er ingen tidsgrense.
    let e = parse(&mut c, "B = (1, 1)");
    let b = c.input(e).unwrap()[0];
    let e = parse(&mut c, "m = Polylinje(Kombiner(l, {B}))");
    c.input(e).unwrap();
    let t = Instant::now();
    for i in 0..5 {
        c.drag_point(b, i as f64, 1.0).unwrap();
    }
    eprintln!("5 drag av et punkt i listen (5001 punkter): {:?}", t.elapsed());
}
