use std::f64::consts::{FRAC_PI_4, SQRT_2, TAU};

use skolecas_num::Viewport;

use super::*;
use crate::geom::segment;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

#[track_caller]
fn near(a: Point2, b: Point2) {
    assert!(a.distance(b) < 1e-7, "{a:?} ≠ {b:?}");
}

#[track_caller]
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} ≠ {b}");
}

fn conic(q: [f64; 6]) -> Conic {
    Conic::from_coefficients(q).expect("kjeglesnitt")
}

/// `x²/9 + y²/4 = 1`.
fn ellipse() -> Conic {
    conic([1.0 / 9.0, 0.0, 0.25, 0.0, 0.0, -1.0])
}

/// `x·y = 1`.
fn rectangular() -> Conic {
    conic([0.0, 1.0, 0.0, 0.0, 0.0, -1.0])
}

/// `y² = 4x`.
fn parabola() -> Conic {
    conic([0.0, 0.0, 1.0, -4.0, 0.0, 0.0])
}

fn view() -> Viewport {
    Viewport { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0, px_width: 800.0, px_height: 800.0 }
}

/// Alle punktene på polylinjene ligger på kurven.
#[track_caller]
fn on_curve(c: &Conic, lines: &[Vec<(f64, f64)>]) {
    for &(x, y) in lines.iter().flatten() {
        let g = gradient(&c.q, p(x, y)).norm().max(1e-12);
        assert!((value_at(&c.q, p(x, y)) / g).abs() < 1e-7 * (1.0 + x.hypot(y)), "({x}, {y})");
    }
}

#[test]
fn classification_and_properties() {
    let e = ellipse();
    assert_eq!(e.kind(), ConicType::Ellipse);
    near(e.center().unwrap(), p(0.0, 0.0));
    let f = e.foci();
    near(f[0], p(-(5f64.sqrt()), 0.0));
    near(f[1], p(5f64.sqrt(), 0.0));
    close(e.eccentricity().unwrap(), 5f64.sqrt() / 3.0);
    near(e.vertices()[1], p(3.0, 0.0));
    near(e.vertices()[3], p(0.0, 2.0));
    assert_eq!((e.axes().len(), e.directrices().len(), e.asymptotes().len()), (2, 2, 0));
    close(e.area().unwrap(), 6.0 * std::f64::consts::PI);

    // Storaksen loddrett.
    let tall = conic([0.25, 0.0, 1.0 / 9.0, 0.0, 0.0, -1.0]);
    near(tall.vertices()[1], p(0.0, 3.0));

    let c = conic([1.0, 0.0, 1.0, -2.0, 4.0, -4.0]);
    assert_eq!(c.kind(), ConicType::Circle);
    near(c.center().unwrap(), p(1.0, -2.0));
    close(c.radius().unwrap(), 3.0);
    assert!(c.vertices().is_empty() && c.directrices().is_empty());

    let h = rectangular();
    assert_eq!(h.kind(), ConicType::Hyperbola);
    close(h.eccentricity().unwrap(), SQRT_2);
    near(h.foci()[1], p(SQRT_2, SQRT_2));
    near(h.vertices()[1], p(1.0, 1.0));
    let asymptotes = h.asymptotes();
    assert_eq!(asymptotes.len(), 2);
    assert!(asymptotes.iter().all(|l| l.a.abs() < 1e-12 || l.b.abs() < 1e-12), "{asymptotes:?}");

    let par = parabola();
    assert_eq!(par.kind(), ConicType::Parabola);
    near(par.foci()[0], p(1.0, 0.0));
    near(par.vertices()[0], p(0.0, 0.0));
    let d = par.directrices()[0];
    close(d.linear().distance(p(1.0, 0.0)), 2.0);
    assert_eq!(par.eccentricity(), Some(1.0));
    assert_eq!(par.center(), None);
}

#[test]
fn degenerate_cases() {
    let crossing = conic([1.0, 0.0, -1.0, 0.0, 0.0, 0.0]);
    let ConicShape::Lines(l) = &crossing.shape else { panic!("{crossing:?}") };
    assert_eq!(l.len(), 2);
    near(crossing.center().unwrap(), p(0.0, 0.0));
    let parallel = conic([1.0, 0.0, 0.0, 0.0, 0.0, -4.0]);
    assert!(matches!(&parallel.shape, ConicShape::Lines(l) if l.len() == 2));
    on_curve(&parallel, &parallel.polylines(&view()));
    let double = conic([1.0, -2.0, 1.0, 0.0, 0.0, 0.0]);
    assert!(matches!(&double.shape, ConicShape::Lines(l) if l.len() == 1), "{double:?}");
    assert!(matches!(conic([1.0, 0.0, 1.0, -2.0, -4.0, 5.0]).shape, ConicShape::Point(_)));
    assert_eq!(conic([1.0, 0.0, 1.0, 0.0, 0.0, 1.0]).shape, ConicShape::Empty);
    assert_eq!(conic([1.0, 0.0, 0.0, 0.0, 0.0, 1.0]).shape, ConicShape::Empty);
    assert!(Conic::from_coefficients([0.0; 6]).is_none());
    for c in [&crossing, &parallel] {
        assert_eq!(c.kind(), ConicType::Degenerate);
    }
}

#[test]
fn classification_does_not_depend_on_scale() {
    for k in [1e-8, 1.0, 1e8] {
        let e = ellipse();
        assert_eq!(conic(e.q.map(|v| v * k)).kind(), ConicType::Ellipse);
        assert_eq!(conic(parabola().q.map(|v| v * k)).kind(), ConicType::Parabola);
    }
    // Store koordinater.
    let far = Conic::ellipse(p(1000.0, 2000.0), p(1004.0, 2003.0), 6.0).unwrap();
    let back = conic(far.q);
    assert_eq!(back.kind(), ConicType::Ellipse);
    assert!(back.center().unwrap().distance(p(1002.0, 2001.5)) < 1e-5);
}

#[test]
fn shapes_and_coefficients_agree() {
    let built = [
        Conic::ellipse(p(-1.0, 2.0), p(3.0, 5.0), 4.0).unwrap(),
        Conic::hyperbola(p(-1.0, 2.0), p(3.0, 5.0), 1.5).unwrap(),
        Conic::parabola(p(1.0, 2.0), &line_from(1.0, 1.0, 1.0).unwrap()).unwrap(),
    ];
    for c in built {
        let again = conic(c.q);
        assert_eq!(again.kind(), c.kind());
        let sorted = |c: &Conic| {
            let mut f = c.foci();
            f.sort_by(|a, b| a.x.total_cmp(&b.x));
            f
        };
        assert_eq!(sorted(&c).len(), sorted(&again).len());
        for (a, b) in sorted(&c).into_iter().zip(sorted(&again)) {
            near(a, b);
        }
        for t in [0.1, 1.0, 2.5, 4.0] {
            let q = c.point_at(t).unwrap();
            assert!(again.distance(q).unwrap() < 1e-7, "{t}");
        }
        on_curve(&c, &c.polylines(&view()));
    }
    assert!(Conic::ellipse(p(0.0, 0.0), p(10.0, 0.0), 4.0).is_none());
    assert!(Conic::hyperbola(p(0.0, 0.0), p(2.0, 0.0), 4.0).is_none());
}

#[test]
fn projection_finds_the_nearest_point() {
    let curves = [ellipse(), rectangular(), parabola(), conic([1.0, 0.0, -1.0, 0.0, 0.0, 0.0])];
    for c in curves {
        for t in [0.2, 1.3, 2.9, 3.6, 5.1] {
            let on = c.point_at(t).unwrap();
            assert!(c.distance(on).unwrap() < 1e-6, "{c:?} {t}");
        }
    }
    close(ellipse().distance(p(5.0, 0.0)).unwrap(), 2.0);
    near(parabola().point_at(parabola().project(p(-3.0, 0.0)).unwrap()).unwrap(), p(0.0, 0.0));
    // Venstre gren.
    let t = rectangular().project(p(-1.1, -1.1)).unwrap();
    near(rectangular().point_at(t).unwrap(), p(-1.0, -1.0));
}

#[test]
fn polylines_follow_the_curve() {
    let closed = ellipse().polylines(&view());
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].first(), closed[0].last());
    assert!(closed[0].len() > 90);
    let branches = rectangular().polylines(&view());
    assert_eq!(branches.len(), 2);
    let signs: Vec<f64> = branches.iter().map(|b| b[b.len() / 2].0.signum()).collect();
    assert_ne!(signs[0], signs[1]);
    for c in [ellipse(), rectangular(), parabola()] {
        let lines = c.polylines(&view());
        on_curve(&c, &lines);
    }
    // Parabelen når ut av utsnittet i begge ender.
    let line = &parabola().polylines(&view())[0];
    assert!(line[0].1.abs() > 6.0 && line[line.len() - 1].1.abs() > 6.0);
    // En kjempestor ellipse tegnes nøyaktig der den synes, med et begrenset antall punkter.
    let huge = Conic::circle(p(0.0, -1e6), 1e6).unwrap();
    let drawn = &huge.polylines(&view())[0];
    assert!(drawn.len() < 20_000);
    for x in [-9.0, -3.0, 0.5, 8.0] {
        let true_point = p(x, -1e6 + (1e12 - x * x).sqrt());
        let off = drawn
            .windows(2)
            .map(|w| segment(p(w[0].0, w[0].1), p(w[1].0, w[1].1)).distance(true_point))
            .fold(f64::INFINITY, f64::min);
        assert!(off < 0.02, "{x}: {off}");
    }
}

#[test]
fn quartic_roots() {
    let r = real_roots(&[24.0, -50.0, 35.0, -10.0, 1.0]);
    assert_eq!(r.len(), 4);
    for (found, want) in r.iter().zip([1.0, 2.0, 3.0, 4.0]) {
        close(*found, want);
    }
    // (t − 1)²(t + 2)²
    let r = real_roots(&[4.0, -4.0, -3.0, 2.0, 1.0]);
    assert_eq!(r.len(), 2, "{r:?}");
    assert!((r[0] + 2.0).abs() < 1e-6 && (r[1] - 1.0).abs() < 1e-6);
    assert!(real_roots(&[1.0, 0.0, 1.0]).is_empty());
}

#[test]
fn lines_meet_conics_in_order_along_the_line() {
    let line = line_from(0.0, 1.0, -1.0).unwrap();
    let [a, b] = linear_conic(line.linear(), &ellipse());
    let x = 3.0 * (0.75f64).sqrt();
    near(a.unwrap(), p(-x, 1.0));
    near(b.unwrap(), p(x, 1.0));
    let [a, b] = linear_conic(line_from(0.0, 1.0, -2.0).unwrap().linear(), &ellipse());
    near(a.unwrap(), p(0.0, 2.0));
    assert!(b.is_none());
    assert_eq!(linear_conic(line_from(0.0, 1.0, -3.0).unwrap().linear(), &ellipse()), [None, None]);
    // Linjestykket når bare den ene.
    let [a, b] = linear_conic(segment(p(0.0, 0.0), p(10.0, 0.0)), &ellipse());
    assert!(a.is_none());
    near(b.unwrap(), p(3.0, 0.0));
    // Parallell med asymptoten: ett punkt.
    let [a, b] = linear_conic(line_from(0.0, 1.0, -2.0).unwrap().linear(), &rectangular());
    near(a.unwrap(), p(0.5, 2.0));
    assert!(b.is_none());
}

#[test]
fn conics_meet_in_up_to_four_points() {
    let wide = ellipse();
    let tall = conic([0.25, 0.0, 1.0 / 9.0, 0.0, 0.0, -1.0]);
    let found = intersect_all(&wide, &tall);
    assert_eq!(found.len(), 4);
    let s = (36.0f64 / 13.0).sqrt();
    near(found[0], p(-s, -s));
    near(found[3], p(s, s));
    // Berøring i to punkter.
    let circle = Conic::circle(p(0.0, 0.0), 2.0).unwrap();
    let touch = intersect_all(&wide, &circle);
    assert_eq!(touch.len(), 2, "{touch:?}");
    near(touch[0], p(0.0, -2.0));
    near(touch[1], p(0.0, 2.0));
    // Hyperbel og sirkel, parabel og ellipse, to parabler, hyperbel og hyperbel.
    let big = Conic::circle(p(0.0, 0.0), 2.0).unwrap();
    assert_eq!(intersect_all(&rectangular(), &big).len(), 4);
    assert_eq!(intersect_all(&parabola(), &wide).len(), 2);
    let up = conic([1.0, 0.0, 0.0, 0.0, -4.0, 0.0]);
    let found = intersect_all(&parabola(), &up);
    assert_eq!(found.len(), 2, "{found:?}");
    near(found[0], p(0.0, 0.0));
    near(found[1], p(4.0, 4.0));
    let other = conic([1.0, 0.0, -1.0, 0.0, 0.0, -1.0]);
    assert_eq!(intersect_all(&rectangular(), &other).len(), 2);
    // To linjer mot ellipsen.
    let cross = conic([1.0, 0.0, -1.0, 0.0, 0.0, 0.0]);
    assert_eq!(intersect_all(&wide, &cross).len(), 4);
    assert!(intersect_all(&wide, &ellipse()).is_empty());
    assert!(intersect_all(&wide, &Conic::circle(p(10.0, 0.0), 1.0).unwrap()).is_empty());
    for a in [&wide, &tall, &rectangular(), &parabola()] {
        for b in [&wide, &tall, &rectangular(), &parabola()] {
            for q in intersect_all(a, b) {
                assert!(a.distance(q).unwrap() < 1e-6 && b.distance(q).unwrap() < 1e-6);
            }
        }
    }
}

#[test]
fn tangents_and_polars() {
    let c = Conic::circle(p(0.0, 0.0), 1.0).unwrap();
    for index in 0..2 {
        let t = tangent(&c, p(2.0, 0.0), index).unwrap();
        close(t.linear().distance(p(0.0, 0.0)), 1.0);
        close(t.linear().distance(p(2.0, 0.0)), 0.0);
    }
    let at = p(3.0 * FRAC_PI_4.cos(), 2.0 * FRAC_PI_4.sin());
    let t = tangent(&ellipse(), at, 0).unwrap();
    assert!(tangent(&ellipse(), at, 1).is_none());
    let [a, b] = linear_conic(t.linear(), &ellipse());
    near(a.unwrap(), at);
    assert!(b.is_none_or(|b| b.distance(at) < 1e-5));
    assert!(tangent(&ellipse(), p(0.0, 0.0), 0).is_none());
    assert!(tangent(&ellipse(), p(0.5, 0.0), 0).is_none());
    let l = polar(&ellipse(), p(9.0, 0.0)).unwrap();
    close(l.linear().distance(p(1.0, 7.0)), 0.0);
    assert!(polar(&ellipse(), p(0.0, 0.0)).is_none());
}

#[test]
fn five_points_determine_a_conic() {
    for source in [ellipse(), rectangular(), parabola()] {
        let points = [0.3, 1.0, 2.0, 3.9, 5.4].map(|t| source.point_at(t).unwrap());
        let found = five_points(points).unwrap();
        assert_eq!(found.kind(), source.kind(), "{found:?}");
        for t in 0..12 {
            let q = source.point_at(f64::from(t) * TAU / 12.0 + 0.05).unwrap();
            assert!(found.distance(q).unwrap() < 1e-6 * (1.0 + q.norm()), "{q:?}");
        }
    }
    // Fire punkter på linje bestemmer ikke noe.
    let line = [p(0.0, 0.0), p(1.0, 0.0), p(2.0, 0.0), p(3.0, 0.0), p(0.0, 1.0)];
    assert!(five_points(line).is_none());
    // Tre på linje gir to linjer.
    let two = [p(0.0, 0.0), p(1.0, 0.0), p(2.0, 0.0), p(0.0, 1.0), p(1.0, 2.0)];
    assert_eq!(five_points(two).unwrap().kind(), ConicType::Degenerate);
}

#[test]
fn equations_are_recognised_by_their_shape() {
    let parse = |t: &str| {
        let mut ctx = skolecas_expr::ParseContext::new();
        ctx.define_variable("a");
        skolecas_expr::parse_with(t, &ctx).unwrap()
    };
    for text in ["x^2/9 + y^2/4 = 1", "y^2 = 4x", "x y = 1", "x = y^2", "a x^2 + y^2 = 1"] {
        assert!(is_conic_equation(&parse(text)), "{text}");
    }
    for text in ["y = x^2", "2x + y = 1", "x^3 = y", "x^2 y = 1", "sin(x) + y^2 = 1"] {
        assert!(!is_conic_equation(&parse(text)), "{text}");
    }
    let q = coefficients(&parse("(x - 1)^2 + 2 x y = 3 - y/2"), &skolecas_expr::EmptyEnv);
    assert_eq!(q, Some([1.0, 2.0, 0.0, -2.0, 0.5, -2.0]));
}
