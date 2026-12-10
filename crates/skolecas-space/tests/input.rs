mod common;

use common::*;
use skolecas_expr::{EmptyEnv, Env, EvalError, Expr, ParseContext, parse_with};
use skolecas_space::*;

struct Vars;
impl Env for Vars {
    fn var(&self, name: &str) -> Option<f64> {
        match name {
            "a" => Some(2.0),
            "t" => Some(0.5),
            _ => None,
        }
    }
    fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
        match (name, args) {
            ("x", [Expr::Symbol(p)]) if p == "A" => Some(Ok(1.0)),
            _ => None,
        }
    }
}

fn kind_in(src: &str, env: &dyn Env) -> Option<Kind3> {
    classify(&expr(src), env).map(|i| i.kind)
}

fn kind(src: &str) -> Kind3 {
    kind_in(src, &EmptyEnv).unwrap_or_else(|| panic!("ikke gjenkjent: {src}"))
}

fn plane_of(src: &str, env: &dyn Env) -> Plane {
    match kind_in(src, env) {
        Some(Kind3::Plane(p)) => p,
        other => panic!("{src}: {other:?}"),
    }
}

#[test]
fn planes() {
    let p = plane_of("2x - y + z = 3", &EmptyEnv);
    assert_eq!((p.normal, p.d), (v(2.0, -1.0, 1.0), 3.0));
    let p = plane_of("z = 3", &EmptyEnv);
    assert_eq!((p.normal, p.d), (v(0.0, 0.0, 1.0), 3.0));
    let p = plane_of("z = x + y", &EmptyEnv);
    assert_eq!((p.normal, p.d), (v(-1.0, -1.0, 1.0), 0.0));
    assert_eq!(plane_of("x = 0", &EmptyEnv).normal, Vec3::X);
    assert_eq!(plane_of("(x + 1)^2 - x^2 + y = 2", &EmptyEnv).normal, v(2.0, 1.0, 0.0));
    let p = plane_of("a x + z/a = a", &Vars);
    assert_eq!((p.normal, p.d), (v(2.0, 0.0, 0.5), 2.0));
    assert_eq!(kind_in("x - x = 1", &EmptyEnv), None);
    let p = plane_of("sqrt(4) x + y/sqrt(1) + abs(-1) z = 2^0.5 * 2^0.5", &EmptyEnv);
    assert_eq!(p.normal, v(2.0, 1.0, 1.0));
}

/// Likninger uten `z` er plan eller flater i rommet (to flater: 3D tolker alt som rom), så
/// `y = 2x` er et plan parallelt med z-aksen og `x^2 + y^2 = 4` en sylinder.
#[test]
fn equations_without_z_are_read_in_space() {
    let p = plane_of("y = 2x", &EmptyEnv);
    assert_eq!((p.normal, p.d), (v(-2.0, 1.0, 0.0), 0.0));
    let p = plane_of("x = 3", &EmptyEnv);
    assert_eq!((p.normal, p.d), (v(1.0, 0.0, 0.0), 3.0));
    let p = plane_of("x + y = 4", &EmptyEnv);
    assert_eq!((p.normal, p.d), (v(1.0, 1.0, 0.0), 4.0));
    for src in ["y = x^2", "x^2 + y^2 = 4"] {
        assert!(matches!(kind(src), Kind3::ImplicitSurface(_)), "{src}");
    }
    assert!(matches!(kind("z = x^2 + y^2"), Kind3::FunctionSurface { .. }));
}

// KJ-24: knekker og smale utslag som stikkprøvene går utenom.
#[test]
fn bent_surfaces_are_not_planes() {
    for src in [
        "z = max(x, -5000)",
        "x + y + z = 1 + exp(-100000(x - 0.5)^2)",
        "z = x + floor(y/5000)",
        "z = x + 1/(1 + 100000000000000000000 (y - 0.5)^2)",
        "z = x + 2^(1000(y - 5000))",
    ] {
        let got = kind(src);
        assert!(!matches!(got, Kind3::Plane(_)), "{src}: {got:?}");
    }
}

#[test]
fn surfaces() {
    for src in ["z = x^2 + y^2", "x^2 + y^2 = z", "f(x, y) = x y", "x^2 - y^2", "z = sin(x)"] {
        assert!(matches!(kind(src), Kind3::FunctionSurface { .. }), "{src}: {:?}", kind(src));
    }
    let input = classify(&expr("f(p, q) = p q"), &EmptyEnv).unwrap();
    assert_eq!(input.name.as_deref(), Some("f"));
    let Kind3::FunctionSurface { vars, .. } = input.kind else { panic!() };
    assert_eq!(vars, ["p".to_string(), "q".to_string()]);
    for src in [
        "x^2 + y^2 + z^2 = 9",
        "x^2 + y^2 = 4",
        "y = x^2",
        "z = z^2 + x",
        "abs(x) + z = 1",
        "x y z = 1",
        "1/x + z = 1",
        "max(x, -50) + z = 0",
    ] {
        assert!(matches!(kind(src), Kind3::ImplicitSurface(_)), "{src}: {:?}", kind(src));
    }
}

#[test]
fn points_curves_and_parametric_surfaces() {
    let input = classify(&expr("A = (1, 2, 3)"), &EmptyEnv).unwrap();
    assert_eq!(input.name.as_deref(), Some("A"));
    let Kind3::Point(c) = input.kind else { panic!() };
    assert_eq!(eval_point(&c, &EmptyEnv).unwrap(), v(1.0, 2.0, 3.0));
    assert!(matches!(kind("(1, -2, sqrt(2))"), Kind3::Point(_)));

    for src in ["(cos t, sin t, t)", "(t, 2t, 3t)", "r(s) = (s, s^2, 0)"] {
        assert!(matches!(kind(src), Kind3::ParametricCurve { .. }), "{src}");
    }
    let Kind3::ParametricSurface { params, .. } = kind("(u, v, u^2 + v^2)") else { panic!() };
    assert_eq!(params, ["u".to_string(), "v".to_string()]);
    assert!(matches!(kind("g(u, v) = (u cos v, u sin v, v)"), Kind3::ParametricSurface { .. }));

    // Glidere regnes som tall.
    assert!(matches!(kind_in("(a, 0, 1)", &Vars), Some(Kind3::Point(_))));
    let Some(Kind3::ParametricCurve { param, .. }) = kind_in("(a cos s, a sin s, s)", &Vars) else {
        panic!()
    };
    assert_eq!(param, "s");
    // Med eksplisitt parameter skygger den for en glider med samme navn.
    assert!(matches!(
        kind_in("Curve((cos t, sin t, t), t, 0, 10)", &Vars),
        Some(Kind3::ParametricCurve { range: Some(_), .. })
    ));
    assert!(matches!(
        kind("Surface((u, v, 0), u, 0, 1, v, 0, 2)"),
        Kind3::ParametricSurface { ranges: Some(_), .. }
    ));

    // Koordinater til definerte punkter er ikke parametre.
    let mut ctx = ParseContext::new();
    ctx.define_point("A");
    let e = parse_with("(x(A), 0, 1)", &ctx).unwrap();
    assert!(matches!(classify(&e, &Vars).unwrap().kind, Kind3::Point(_)));
}

#[test]
fn non_3d_input_is_rejected() {
    for src in [
        "(1, 2)",
        "1 + 2",
        "x^2",
        "f(x) = x^2",
        "a = 3",
        "(u, v, w)",
        "y = a x",
        "1 = 2",
        "{1, 2, 3}",
        "x + y < 1",
        "Curve((t, q, 0), t, 0, 1)",
        "f(x, y) = x + k",
        "(1, (2, 3), 4)",
    ] {
        assert_eq!(kind_in(src, &EmptyEnv), None, "{src}");
    }
}

#[test]
fn scene_from_input_round_trips_as_json() {
    let view = ViewBox::default();
    let quality = Quality { surface: Grid::square(24), implicit_cells: 16, ..Quality::default() };
    let mut scene = Scene3::new(view);
    scene.items.extend(axes(&view, AxisOptions::default()));
    let before = scene.items.len();
    let inputs = [
        "z = sqrt(4 - x^2 - y^2)",
        "x^2 + y^2 + z^2 = 9",
        "2x - y + z = 3",
        "(1, 2, 3)",
        "(cos t, sin t, t/4)",
        "(u, v, u v)",
        "Curve((t, 0, 0), t, 0, 2)",
        "z = 1/x",
    ];
    for (i, src) in inputs.iter().enumerate() {
        let k = kind(src);
        let items =
            tessellate(&k, &EmptyEnv, &view, &quality, &Style3::default(), Some(i as u64)).unwrap();
        assert!(!items.is_empty(), "{src}");
        for item in &items {
            if let Item3::Mesh { mesh, .. } = item {
                check_valid(mesh);
            }
        }
        scene.items.extend(items);
    }
    scene.items.extend(Item3::line(
        &Line3::new(Vec3::ZERO, Vec3::X).unwrap(),
        &view,
        Style3::default(),
        None,
    ));
    assert!(scene.items.len() > before + inputs.len());
    assert!(Item3::point(v(f64::NAN, 0.0, 0.0), Style3::default(), None, None).is_none());
    // Utenfor boksen: ingen elementer.
    for src in ["z = 100", "x^2 + y^2 + z^2 = 900"] {
        let items =
            tessellate(&kind(src), &EmptyEnv, &view, &quality, &Style3::default(), None).unwrap();
        assert!(items.is_empty(), "{src}");
    }

    let json = serde_json::to_string(&scene).unwrap();
    assert!(!json.contains("null,null"));
    for needle in [
        r#""type":"mesh""#,
        r#""type":"polyline""#,
        r#""type":"point""#,
        r#""type":"label""#,
        r#""pointSize""#,
        r#""draggable""#,
        r#""min":[-5.0,-5.0,-5.0]"#,
    ] {
        assert!(json.contains(needle), "{needle}");
    }
    let back: Scene3 = serde_json::from_str(&json).unwrap();
    assert_eq!(back, scene);
}

// Plan leses av oppbygningen, ledd for ledd, ikke av verdier i enkeltpunkter.
#[test]
fn plane_coefficients_are_read_from_the_terms() {
    for (src, normal, d) in [
        ("x + y + z = 10^20", v(1.0, 1.0, 1.0), 1e20),
        ("x + y + z = 10^14", v(1.0, 1.0, 1.0), 1e14),
        ("0.1 x + z = 1", v(0.1, 0.0, 1.0), 1.0),
        ("x + z = 0.1", v(1.0, 0.0, 1.0), 0.1),
        ("10^(-14) x + y = 1", v(1e-14, 1.0, 0.0), 1.0),
        ("0.1 x + 0.2 x - 0.3 x + z = 1", v(0.0, 0.0, 1.0), 1.0),
        ("(x + y)^2 - x^2 - 2 x y - y^2 + z = 2", v(0.0, 0.0, 1.0), 2.0),
        ("(x - 1)/4 + 3 y = -z", v(0.25, 3.0, 1.0), 0.25),
        ("(50%) x + z = 1", v(0.5, 0.0, 1.0), 1.0),
    ] {
        let p = plane_of(src, &EmptyEnv);
        assert_eq!((p.normal, p.d), (normal, d), "{src}");
    }
}

#[test]
fn bends_too_small_for_samples_are_not_planes() {
    for src in
        ["z = x + 10^(-12) x^2", "z = x + y^3/10^20", "z = x + x y/10^15", "z = x + (y/10^4)^13"]
    {
        let got = kind(src);
        assert!(!matches!(got, Kind3::Plane(_)), "{src}: {got:?}");
    }
}

/// Et kall som ikke er skrevet ut, sier ingenting om oppbygningen, og er derfor ikke et plan.
#[test]
fn calls_that_are_not_written_out_are_not_planes() {
    struct Opaque;
    impl Env for Opaque {
        fn var(&self, _: &str) -> Option<f64> {
            None
        }
        fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
            (name == "f").then(|| args[0].max(-5000.0))
        }
    }
    let mut ctx = ParseContext::new();
    ctx.define_function("f");
    let e = parse_with("z = f(x)", &ctx).unwrap();
    let got = classify(&e, &Opaque).map(|i| i.kind);
    assert!(matches!(got, Some(Kind3::FunctionSurface { .. })), "{got:?}");
}
