mod common;

use common::*;
use skolecas_expr::Expr;
use skolecas_geo::{
    Click, Construction, CustomToolSession, Definition as D, GeoError, ObjectId, ObjectKind, Shape,
    SpaceClick, SpaceTool, SpaceToolSession, Tool, ToolOutcome, ToolSession,
};

const TOL: f64 = 0.1;

#[track_caller]
fn created(outcome: Result<ToolOutcome, GeoError>) -> Vec<ObjectId> {
    match outcome {
        Ok(ToolOutcome::Created(ids)) => ids,
        other => panic!("ikke fullført: {other:?}"),
    }
}

fn click(s: &mut ToolSession, c: &mut Construction, x: f64, y: f64) -> ToolOutcome {
    s.click_world(c, pt(x, y), TOL).expect("klikket lykkes")
}

fn run(c: &mut Construction, tool: Tool, clicks: &[(f64, f64)]) -> Vec<ObjectId> {
    let mut s = ToolSession::new(tool);
    let (last, first) = clicks.split_last().expect("minst ett klikk");
    for (x, y) in first {
        assert_eq!(click(&mut s, c, *x, *y), ToolOutcome::Pending);
    }
    created(s.click_world(c, pt(last.0, last.1), TOL))
}

fn kinds(c: &Construction, ids: &[ObjectId]) -> Vec<ObjectKind> {
    ids.iter().map(|id| c.get(*id).unwrap().kind).collect()
}

#[test]
fn segment_creates_points_in_one_undo_step() {
    let mut c = Construction::new();
    let ids = run(&mut c, Tool::Segment, &[(0.0, 0.0), (3.0, 4.0)]);
    assert_eq!(kinds(&c, &ids), [ObjectKind::Point, ObjectKind::Point, ObjectKind::Segment]);
    assert_near(number(&c, ids[2]), 5.0);
    // Klikk nær et eksisterende punkt gjenbruker det.
    let more = run(&mut c, Tool::Line, &[(0.05, 0.0), (5.0, 0.0)]);
    assert_eq!(more.len(), 2);
    assert!(c.get(more[1]).unwrap().parents().contains(&ids[0]));
    assert!(c.undo());
    assert_eq!(c.len(), 3);
    assert!(c.undo());
    assert!(c.is_empty());
}

#[test]
fn unfinished_tools_leave_nothing() {
    let mut c = Construction::new();
    let mut s = ToolSession::new(Tool::Circle3Points);
    click(&mut s, &mut c, 0.0, 0.0);
    click(&mut s, &mut c, 1.0, 0.0);
    // Samme sted to ganger teller ikke.
    assert_eq!(click(&mut s, &mut c, 1.0, 0.0), ToolOutcome::Ignored);
    assert_eq!(s.pick_count(), 2);
    s.reset();
    assert!(c.is_empty() && !c.can_undo());
}

#[test]
fn point_tool_places_free_on_object_and_intersection() {
    let mut c = Construction::new();
    let h = run(&mut c, Tool::Line, &[(0.0, 0.0), (4.0, 0.0)])[2];
    let v = run(&mut c, Tool::Line, &[(2.0, -1.0), (2.0, 1.0)])[2];
    let free = run(&mut c, Tool::Point, &[(7.0, 7.0)]);
    assert!(matches!(c.get(free[0]).unwrap().definition, D::FreePoint { .. }));
    let on = run(&mut c, Tool::Point, &[(1.0, 0.05)])[0];
    assert!(
        matches!(c.get(on).unwrap().definition, D::PointOnObject { object, .. } if object == h)
    );
    assert_point(&c, on, 1.0, 0.0);
    let cross = run(&mut c, Tool::Point, &[(2.03, 0.03)])[0];
    assert!(matches!(c.get(cross).unwrap().definition, D::Intersection { .. }));
    assert_point(&c, cross, 2.0, 0.0);
    let mut s = ToolSession::new(Tool::Point);
    assert_eq!(click(&mut s, &mut c, 7.0, 7.0), ToolOutcome::Ignored);

    let only_curves = &mut ToolSession::new(Tool::PointOnObject);
    assert_eq!(click(only_curves, &mut c, -5.0, 5.0), ToolOutcome::Ignored);
    let p = created(only_curves.click_world(&mut c, pt(1.96, 3.0), TOL))[0];
    assert!(matches!(c.get(p).unwrap().definition, D::PointOnObject { object, .. } if object == v));
    assert_point(&c, p, 2.0, 3.0);
}

#[test]
fn intersect_tool() {
    let mut c = Construction::new();
    let k1 = run(&mut c, Tool::CircleCenterPoint, &[(0.0, 0.0), (5.0, 0.0)])[2];
    let k2 = run(&mut c, Tool::CircleCenterPoint, &[(8.0, 0.0), (13.0, 0.0)])[2];
    // Ett klikk i krysset gir ett punkt.
    let one = run(&mut c, Tool::Intersect, &[(4.0, 3.0)]);
    assert_eq!(one.len(), 1);
    assert_point(&c, one[0], 4.0, 3.0);
    // To klikk på kurvene gir begge.
    let mut s = ToolSession::new(Tool::Intersect);
    assert_eq!(s.click(&mut c, Click::on(k1, 0.0, 5.0)).unwrap(), ToolOutcome::Pending);
    assert_eq!(s.selected(), [k1]);
    assert_eq!(s.click(&mut c, Click::at(1.0, 1.0)).unwrap(), ToolOutcome::Ignored);
    let both = created(s.click(&mut c, Click::on(k2, 8.0, 5.0)));
    assert_eq!(both.len(), 2);
    assert_point(&c, both[1], 4.0, -3.0);
}

#[test]
fn polygon_closes_on_first_point() {
    let mut c = Construction::new();
    let existing = free(&mut c, 4.0, 0.0);
    let mut s = ToolSession::new(Tool::Polygon);
    for (x, y) in [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)] {
        assert_eq!(click(&mut s, &mut c, x, y), ToolOutcome::Pending);
    }
    assert_eq!(c.len(), 1);
    let ids = created(s.click_world(&mut c, pt(0.02, 0.02), TOL));
    // To nye punkter, mangekanten og de tre sidene.
    assert_eq!(ids.len(), 6);
    let poly = ids[2];
    assert_eq!(kinds(&c, &ids[3..]), [ObjectKind::Segment; 3]);
    assert!(c.get(poly).unwrap().parents().contains(&existing));
    let area = run(&mut c, Tool::Area, &[(3.0, 1.0)])[0];
    assert_near(number(&c, area), 6.0);

    // Eksisterende førstepunkt.
    let ids = run(&mut c, Tool::Polygon, &[(4.0, 0.0), (8.0, 0.0), (8.0, 8.0), (4.0, 0.0)]);
    assert_eq!(ids.len(), 6);
}

#[test]
fn construction_tools_accept_either_order() {
    let mut c = Construction::new();
    let base = run(&mut c, Tool::Line, &[(0.0, 0.0), (4.0, 0.0)])[2];
    let first = run(&mut c, Tool::Perpendicular, &[(2.0, 0.0), (1.0, 3.0)]);
    assert!(matches!(c.get(*first.last().unwrap()).unwrap().definition,
        D::Perpendicular { line, .. } if line == base));
    let second = run(&mut c, Tool::Parallel, &[(5.0, 5.0), (3.0, 0.0)]);
    assert!(
        matches!(c.get(second[1]).unwrap().definition, D::Parallel { line, .. } if line == base)
    );
}

#[test]
fn triangle_tools() {
    let mut c = Construction::new();
    let ids = run(&mut c, Tool::Polygon, &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (0.0, 0.0)]);
    let (a, b, p) = (ids[0], ids[1], ids[2]);
    let m = run(&mut c, Tool::Midpoint, &[(0.0, 0.0), (4.0, 0.0)])[0];
    assert_point(&c, m, 2.0, 0.0);
    let circle = run(&mut c, Tool::Circle3Points, &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0)])[0];
    let center = run(&mut c, Tool::Midpoint, &[(2.0, 1.0 + 5f64.sqrt())])[0];
    assert!(matches!(c.get(center).unwrap().definition, D::Center { object } if object == circle));
    assert_point(&c, center, 2.0, 1.0);
    let angle = run(&mut c, Tool::Angle, &[(4.0, 0.0), (0.0, 0.0), (1.0, 3.0)])[0];
    assert_near(number(&c, angle), 3f64.atan2(1.0));
    let d = run(&mut c, Tool::Distance, &[(0.0, 0.0), (1.0, 3.0)])[0];
    assert_near(number(&c, d), 10f64.sqrt());
    for tool in [Tool::PerpBisector, Tool::Ray, Tool::Vector] {
        run(&mut c, tool, &[(0.0, 0.0), (4.0, 0.0)]);
    }
    run(&mut c, Tool::AngleBisector, &[(4.0, 0.0), (0.0, 0.0), (1.0, 3.0)]);
    let _ = (a, b, p);
}

#[test]
fn tangent_and_slope_tools() {
    let mut c = Construction::new();
    run(&mut c, Tool::CircleCenterPoint, &[(0.0, 0.0), (1.0, 0.0)]);
    let ids = run(&mut c, Tool::Tangents, &[(0.0, 1.0), (2.0, 0.0)]);
    assert_eq!(ids.len(), 3);
    assert_eq!(kinds(&c, &ids[1..]), [ObjectKind::Line, ObjectKind::Line]);
    let mut s = ToolSession::new(Tool::Slope);
    let slope = created(s.click(&mut c, Click::on(ids[1], 2.0, 0.0)))[0];
    assert_near(number(&c, slope).abs(), 1.0 / 3f64.sqrt());
}

#[test]
fn tools_with_values() {
    let mut c = Construction::new();
    let mut s = ToolSession::new(Tool::CircleCenterRadius);
    assert_eq!(s.provide_value(&mut c, Expr::int(1)), Err(GeoError::NoPendingValue));
    assert_eq!(click(&mut s, &mut c, 0.0, 0.0), ToolOutcome::NeedsValue);
    assert!(s.awaiting_value() && c.is_empty());
    // Ugyldig verdi: ingenting opprettes, og klikkene beholdes.
    assert!(s.provide_value(&mut c, Expr::symbol("q")).is_err());
    assert!(c.is_empty() && s.awaiting_value());
    let ids = created(s.provide_value(&mut c, Expr::int(3)));
    assert_near(c.value(ids[1]).unwrap().as_circle().unwrap().1, 3.0);

    let mut s = ToolSession::new(Tool::SegmentFixedLength);
    s.set_value(Expr::int(5));
    let ids = created(s.click_world(&mut c, pt(10.0, 0.0), TOL));
    assert_eq!(ids.len(), 3);
    assert_near(number(&c, ids[2]), 5.0);

    let mut s = ToolSession::new(Tool::RegularPolygon);
    click(&mut s, &mut c, 20.0, 0.0);
    assert_eq!(click(&mut s, &mut c, 22.0, 0.0), ToolOutcome::NeedsValue);
    assert!(s.provide_value(&mut c, Expr::int(2)).is_err());
    let before = c.len();
    let ids = created(s.provide_value(&mut c, Expr::int(6)));
    assert_eq!(ids.len(), 7);
    assert_eq!(c.len(), before + 7);
    c.undo();
    assert_eq!(c.len(), before);

    let mut s = ToolSession::new(Tool::Rotate);
    s.set_value(skolecas_expr::parse("180°").unwrap());
    assert_eq!(click(&mut s, &mut c, 10.0, 0.0), ToolOutcome::Pending);
    let ids = created(s.click_world(&mut c, pt(11.0, 0.0), TOL));
    assert_point(&c, ids[1], 12.0, 0.0);
}

#[test]
fn transform_tools() {
    let mut c = Construction::new();
    let p = run(&mut c, Tool::Point, &[(1.0, 2.0)])[0];
    run(&mut c, Tool::Line, &[(0.0, 0.0), (4.0, 0.0)]);
    let image = run(&mut c, Tool::Reflect, &[(1.0, 2.0), (2.0, 0.0)])[0];
    assert_point(&c, image, 1.0, -2.0);
    let v = run(&mut c, Tool::Vector, &[(10.0, 10.0), (13.0, 10.0)])[2];
    let moved = run(&mut c, Tool::Translate, &[(1.0, 2.0), (11.0, 10.0)])[0];
    assert_point(&c, moved, 4.0, 2.0);
    let _ = (p, v);
}

#[test]
fn slider_and_move_tools() {
    let mut c = Construction::new();
    let s = run(&mut c, Tool::Slider, &[(1.0, 1.0)])[0];
    assert_eq!(c.get(s).unwrap().slider.unwrap().position, Some(pt(1.0, 1.0)));
    assert_near(number(&c, s), 1.0);
    let mut m = ToolSession::new(Tool::Move);
    assert_eq!(click(&mut m, &mut c, 0.0, 0.0), ToolOutcome::Ignored);
    assert_eq!(c.len(), 1);
}

#[test]
fn session_survives_deleted_picks() {
    let mut c = Construction::new();
    let a = free(&mut c, 0.0, 0.0);
    let mut s = ToolSession::new(Tool::Segment);
    click(&mut s, &mut c, 0.0, 0.0);
    c.delete(a).unwrap();
    assert_eq!(click(&mut s, &mut c, 1.0, 0.0), ToolOutcome::Pending);
    assert_eq!(s.pick_count(), 1);
}

#[test]
fn preview_is_rubber_band_without_side_effects() {
    let mut c = Construction::new();
    free(&mut c, 0.0, 0.0);
    let mut s = ToolSession::new(Tool::Segment);
    // Før første klikk: bare punktet under pekeren.
    let hover = s.preview(&c, pt(5.0, 5.0), TOL);
    assert!(matches!(hover[..], [ref p] if matches!(p.shape, Shape::Point { .. })));
    click(&mut s, &mut c, 0.0, 0.0);
    let preview = s.preview(&c, pt(3.0, 4.0), TOL);
    assert!(preview.iter().all(|p| p.id.is_none()));
    assert!(preview.iter().any(|p| matches!(p.shape,
        Shape::Segment { from, to } if from == pt(0.0, 0.0) && to == pt(3.0, 4.0))));
    assert_eq!((c.len(), s.pick_count()), (1, 1));

    let mut s = ToolSession::new(Tool::Circle3Points);
    click(&mut s, &mut c, 0.0, 0.0);
    let two = s.preview(&c, pt(2.0, 0.0), TOL);
    assert!(two.iter().any(|p| matches!(p.shape, Shape::Segment { .. })));
    click(&mut s, &mut c, 2.0, 0.0);
    let three = s.preview(&c, pt(1.0, 1.0), TOL);
    assert!(
        three.iter().any(
            |p| matches!(p.shape, Shape::Circle { radius, .. } if (radius - 1.0).abs() < 1e-9)
        )
    );

    let mut s = ToolSession::new(Tool::Polygon);
    for (x, y) in [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)] {
        click(&mut s, &mut c, x, y);
    }
    let closing = s.preview(&c, pt(0.0, 0.0), TOL);
    assert!(
        closing.iter().any(|p| matches!(&p.shape, Shape::Polygon { points } if points.len() == 3))
    );
    assert_eq!(c.len(), 1);
}

/// Verktøylinja, egne verktøy og 3D er samme slags økt: valg som slettes, glemmes, og et verktøy
/// som ikke venter på en verdi, tar ikke imot en.
#[test]
fn the_three_click_tools_share_one_session() {
    let mut c = Construction::new();
    for line in ["A = (0, 0)", "B = (4, 0)", "M = Midtpunkt(A, B)"] {
        let expr = c.parse(line).unwrap();
        c.input(expr).unwrap();
    }
    // 3D-verktøyet virker på 3D-flaten, som har sin egen konstruksjon.
    let mut room = Construction::new_space();
    let expr = room.parse("S = (1, 1, 1)").unwrap();
    room.input(expr).unwrap();
    let id = |c: &Construction, name: &str| c.find(name).unwrap();
    let inputs = [id(&c, "A"), id(&c, "B")];
    let custom = c.capture_tool(&inputs, &[id(&c, "M")]).unwrap();
    let mut plane = ToolSession::new(Tool::Segment);
    let mut own = CustomToolSession::new(custom);
    let mut space = SpaceToolSession::new(SpaceTool::Line);
    let point = c.add_point(7.0, 7.0).unwrap();
    let in_space = id(&room, "S");
    plane.click(&mut c, Click::on(point, 7.0, 7.0)).unwrap();
    own.click(&mut c, Click::on(point, 7.0, 7.0)).unwrap();
    let click = SpaceClick { target: Some(in_space), ground: None, tolerance: TOL };
    space.click(&mut room, click).unwrap();
    assert_eq!((plane.selected(), own.selected()), (vec![point], vec![point]));
    assert_eq!(space.selected(), [in_space]);
    for refused in [
        plane.provide_value(&mut c, Expr::int(1)),
        own.provide_value(&mut c, Expr::int(1)),
        space.provide_value(&mut room, Expr::int(1)),
    ] {
        assert!(matches!(refused, Err(GeoError::NoPendingValue)), "{refused:?}");
    }
    c.delete(point).unwrap();
    room.delete(in_space).unwrap();
    // Neste klikk begynner på nytt.
    assert_eq!(plane.click(&mut c, Click::at(2.0, 2.0)).unwrap(), ToolOutcome::Pending);
    assert_eq!(own.click(&mut c, Click::at(2.0, 2.0)).unwrap(), ToolOutcome::Pending);
    let click = SpaceClick { target: None, ground: Some([2.0, 2.0]), tolerance: TOL };
    assert_eq!(space.click(&mut room, click).unwrap(), ToolOutcome::Pending);
    assert_eq!((plane.pick_count(), own.pick_count(), space.pick_count()), (1, 1, 1));
    plane.reset();
    own.reset();
    space.reset();
    assert_eq!((plane.pick_count(), own.pick_count(), space.pick_count()), (0, 0, 0));
}
