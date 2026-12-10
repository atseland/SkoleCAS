//! Lagring og lasting: hver definisjonsvariant og hvert verktøy, med verdiene sammenlignet før og
//! etter.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::mem::discriminant;
use std::sync::Mutex;

use skolecas_api::rpc::{FileChooser, call, call_file};
use skolecas_api::{CasMode, Host, InputResult, Session, SurfaceKind, ToolClick, ToolStatus};
use skolecas_geo::{Definition as D, GeoValue, Tool};

/// Antall varianter av [`D`]; [`variant`] må utvides sammen med den.
const VARIANTS: usize = 40;

/// Uttømmende uten jokertegn, så en ny variant ikke kan glemmes her.
fn variant(d: &D) -> &'static str {
    match d {
        D::FreePoint { .. } => "FreePoint",
        D::PointOnObject { .. } => "PointOnObject",
        D::Intersection { .. } => "Intersection",
        D::Midpoint { .. } => "Midpoint",
        D::Center { .. } => "Center",
        D::PointAtDistance { .. } => "PointAtDistance",
        D::LineThrough { .. } => "LineThrough",
        D::Segment { .. } => "Segment",
        D::Ray { .. } => "Ray",
        D::Vector { .. } => "Vector",
        D::Parallel { .. } => "Parallel",
        D::Perpendicular { .. } => "Perpendicular",
        D::PerpendicularBisector { .. } => "PerpendicularBisector",
        D::SegmentBisector { .. } => "SegmentBisector",
        D::AngleBisector { .. } => "AngleBisector",
        D::LineBisector { .. } => "LineBisector",
        D::CircleCenterPoint { .. } => "CircleCenterPoint",
        D::CircleCenterRadius { .. } => "CircleCenterRadius",
        D::CircleThreePoints { .. } => "CircleThreePoints",
        D::Polygon { .. } => "Polygon",
        D::RegularPolygon { .. } => "RegularPolygon",
        D::PolygonVertex { .. } => "PolygonVertex",
        D::Tangent { .. } => "Tangent",
        D::Reflect { .. } => "Reflect",
        D::Rotate { .. } => "Rotate",
        D::Translate { .. } => "Translate",
        D::Dilate { .. } => "Dilate",
        D::Distance { .. } => "Distance",
        D::Angle { .. } => "Angle",
        D::Area { .. } => "Area",
        D::Slope { .. } => "Slope",
        D::Root { .. } => "Root",
        D::Extremum { .. } => "Extremum",
        D::YIntercept { .. } => "YIntercept",
        D::GraphIntersection { .. } => "GraphIntersection",
        D::Expression(_) => "Expression",
        // Alle konstruksjonene prøves i [`conics`].
        D::Conic(_) => "Conic",
        // Se [`written`].
        D::Inline(_) => "Inline",
        // Se [`dynamics`].
        D::Locus { .. } => "Locus",
        D::Shape(_) => "Shape",
    }
}

#[track_caller]
fn input(s: &mut Session, text: &str) {
    if let InputResult::Error { error, .. } = s.eval_input_with(text, skolecas_geo::Sliders::Create)
    {
        panic!("{text}: {error}");
    }
}

fn click(s: &mut Session, tool: &str, x: f64, y: f64) -> ToolStatus {
    let result = s.tool_click(&ToolClick {
        app: "geometry".to_owned(),
        tool: tool.to_owned(),
        view: "graphics".to_owned(),
        x,
        y,
        units_per_px: 0.01,
        object: None,
        x_range: Some([-40.0, 40.0]),
    });
    assert!(result.error.is_none(), "{tool} ({x}, {y}): {:?}", result.error);
    result.status
}

/// Verktøynavnet i økten. Uttømmende uten jokertegn, så et nytt verktøy må få et navn her.
fn tool_id(tool: Tool) -> Option<&'static str> {
    Some(match tool {
        // Flytting går utenom verktøyklikkene.
        Tool::Move => return None,
        Tool::Point => "point",
        Tool::PointOnObject => "pointOnObject",
        Tool::Intersect => "intersect",
        Tool::Midpoint => "midpoint",
        Tool::Line => "line",
        Tool::Segment => "segment",
        Tool::SegmentFixedLength => "segmentFixed",
        Tool::Ray => "ray",
        Tool::Vector => "vector",
        Tool::Parallel => "parallel",
        Tool::Perpendicular => "perpendicular",
        Tool::PerpBisector => "perpBisector",
        Tool::AngleBisector => "angleBisector",
        Tool::Tangents => "tangents",
        Tool::Polygon => "polygon",
        Tool::RegularPolygon => "regularPolygon",
        Tool::CircleCenterPoint => "circle",
        Tool::CircleCenterRadius => "circleRadius",
        Tool::Circle3Points => "circle3",
        Tool::Angle => "angle",
        Tool::Distance => "distance",
        Tool::Area => "area",
        Tool::Slope => "slope",
        Tool::Reflect => "reflect",
        Tool::Rotate => "rotate",
        Tool::Translate => "translate",
        Tool::Dilate => "dilate",
        Tool::Slider => "slider",
        Tool::Ellipse => "ellipse",
        Tool::Hyperbola => "hyperbola",
        Tool::Parabola => "parabola",
        Tool::ConicFivePoints => "conic5",
        Tool::Locus => "locus",
        Tool::Median => "median",
        Tool::Centroid => "centroid",
        Tool::Circumcenter => "circumcenter",
        Tool::Incenter => "incenter",
        Tool::Incircle => "incircle",
        Tool::Arc => "arc",
        Tool::ArcThrough => "arc3",
        Tool::Sector => "sector",
        Tool::SectorThrough => "sector3",
        Tool::Semicircle => "semicircle",
        Tool::Compass => "compass",
        Tool::Text => "text",
    })
}

/// Alle verktøyene; listen følger [`tool_id`].
const TOOLS: [Tool; 46] = [
    Tool::Move,
    Tool::Point,
    Tool::PointOnObject,
    Tool::Intersect,
    Tool::Midpoint,
    Tool::Line,
    Tool::Segment,
    Tool::SegmentFixedLength,
    Tool::Ray,
    Tool::Vector,
    Tool::Parallel,
    Tool::Perpendicular,
    Tool::PerpBisector,
    Tool::AngleBisector,
    Tool::Tangents,
    Tool::Polygon,
    Tool::RegularPolygon,
    Tool::CircleCenterPoint,
    Tool::CircleCenterRadius,
    Tool::Circle3Points,
    Tool::Angle,
    Tool::Distance,
    Tool::Area,
    Tool::Slope,
    Tool::Reflect,
    Tool::Rotate,
    Tool::Translate,
    Tool::Dilate,
    Tool::Slider,
    Tool::Ellipse,
    Tool::Hyperbola,
    Tool::Parabola,
    Tool::ConicFivePoints,
    Tool::Locus,
    Tool::Median,
    Tool::Centroid,
    Tool::Circumcenter,
    Tool::Incenter,
    Tool::Incircle,
    Tool::Arc,
    Tool::ArcThrough,
    Tool::Sector,
    Tool::SectorThrough,
    Tool::Semicircle,
    Tool::Compass,
    Tool::Text,
];

thread_local! {
    /// Verktøyene testen har brukt.
    static USED: RefCell<BTreeSet<String>> = RefCell::default();
}

#[track_caller]
fn tool(s: &mut Session, name: &str, clicks: &[(f64, f64)], value: Option<&str>) {
    USED.with(|u| u.borrow_mut().insert(name.to_owned()));
    let mut status = ToolStatus::Ignored;
    for (x, y) in clicks {
        status = click(s, name, *x, *y);
        assert_ne!(status, ToolStatus::Ignored, "{name} ({x}, {y})");
    }
    if let Some(value) = value {
        assert_eq!(status, ToolStatus::NeedsValue, "{name}");
        status = s.tool_value(value).status;
    }
    assert_eq!(status, ToolStatus::Created, "{name}");
}

/// Et dokument der hvert verktøy er brukt og hver inntastingstype finnes. Figurene ligger langt
/// fra hverandre, så klikkene treffer det de skal.
fn everything() -> Session {
    let mut s = Session::new();
    let s_ = &mut s;
    tool(s_, "point", &[(100.0, 100.0)], None);
    tool(s_, "segment", &[(0.0, 10.0), (4.0, 10.0)], None);
    tool(s_, "pointOnObject", &[(1.0, 10.0)], None);
    tool(s_, "line", &[(0.0, 20.0), (4.0, 21.3)], None);
    tool(s_, "line", &[(1.0, 18.0), (2.0, 23.0)], None);
    tool(s_, "intersect", &[(1.4973, 20.4866)], None);
    tool(s_, "midpoint", &[(0.0, 30.0), (3.0, 31.0)], None);
    tool(s_, "midpoint", &[(2.0, 10.0)], None);
    tool(s_, "segmentFixed", &[(0.0, 40.0)], Some("sqrt(2) + 1"));
    tool(s_, "ray", &[(0.0, 50.0), (1.0, 50.5)], None);
    tool(s_, "vector", &[(10.0, 50.0), (11.0, 52.0)], None);
    tool(s_, "parallel", &[(0.0, 60.0), (2.0, 20.65)], None);
    tool(s_, "perpendicular", &[(0.0, 70.0), (2.0, 20.65)], None);
    tool(s_, "perpBisector", &[(0.0, 80.0), (3.0, 81.0)], None);
    tool(s_, "perpBisector", &[(3.0, 10.0)], None);
    tool(s_, "angleBisector", &[(1.0, 90.0), (0.0, 90.0), (0.0, 91.7)], None);
    tool(s_, "angleBisector", &[(3.0, 20.975), (1.8, 22.0)], None);
    tool(s_, "circle", &[(20.0, 0.0), (22.0, 0.0)], None);
    tool(s_, "circleRadius", &[(30.0, 0.0)], Some("1.7"));
    tool(s_, "circle3", &[(40.0, 0.0), (41.0, 1.0), (42.0, -0.3)], None);
    tool(s_, "tangents", &[(25.0, 0.7), (20.0, 2.0)], None);
    tool(s_, "polygon", &[(50.0, 0.0), (53.0, 0.0), (51.0, 2.0), (50.0, 0.0)], None);
    tool(s_, "regularPolygon", &[(60.0, 0.0), (61.0, 0.2)], Some("5"));
    tool(s_, "angle", &[(51.0, 10.0), (50.0, 10.0), (50.5, 11.0)], None);
    tool(s_, "distance", &[(50.0, 0.0), (51.0, 2.0)], None);
    tool(s_, "area", &[(51.0, 0.5)], None);
    tool(s_, "slope", &[(2.0, 20.65)], None);
    tool(s_, "reflect", &[(51.3, 0.5), (2.0, 20.65)], None);
    tool(s_, "rotate", &[(100.0, 100.0), (101.0, 101.0)], Some("37°"));
    tool(s_, "translate", &[(51.3, 0.5), (10.5, 51.0)], None);
    tool(s_, "dilate", &[(22.0, 0.0), (0.0, 10.0)], Some("1/3"));
    tool(s_, "slider", &[(5.0, 5.0)], None);

    input(s_, "fn1(x) = w_1 x^2 - 3");
    input(s_, "fn2(x) = x/7 + 0.1");
    input(s_, "w_1 = 0.30000000000000004");
    input(s_, "y = 2x - 200");
    input(s_, "x = -30");
    input(s_, "(x - 3)^2 + y^2 = 4");
    input(s_, "y = sin(x) - 300");
    input(s_, "x^2 + y^2 < 1");
    input(s_, "Kurve(cos(t), sin(t) - 400, t, 0, 2π)");
    input(s_, "L_9 = {(1, 1), (w_1, 2)}");
    input(s_, "M_9 = {w_1, 2 w_1}");
    input(s_, "\"en tekst\"");
    input(s_, "Q_9 = (x(A) + w_1, 2)");
    input(s_, "fn3(x) = x(Q_9)*x + Distance(A, Q_9)");
    input(s_, "fn4(s, t) = s t + fn3(s)");
    input(s_, "θ = 30°");
    input(s_, "total := fn3(2) + Area(trekant1)");
    let f = s_.objects().into_iter().find(|o| o.name.as_deref() == Some("fn1")).unwrap().id;
    for key in ["roots", "extrema", "yIntercept", "intersections"] {
        assert!(s_.apply_suggestion(f, key).unwrap().created > 0, "{key}");
    }
    // Skjæring mellom en graf og en sirkel med verktøyet.
    input(s_, "O_9 = (0, -3)");
    input(s_, "c_9 = Sirkel(O_9, 1)");
    input(s_, "Skjæring(fn1, c_9)");
    // Egne valg på et objekt.
    let patch = skolecas_api::ObjectPatch {
        visible: Some(false),
        exact: Some(true),
        color: Some("--obj-4".to_owned()),
        line_width: Some(4.5),
        slider_min: Some(-0.7),
        slider_max: Some(0.9),
        slider_step: Some(0.05),
        ..Default::default()
    };
    let a = s_.objects().into_iter().find(|o| o.name.as_deref() == Some("w_1")).unwrap().id;
    assert!(matches!(s_.update_objects(&[a], &patch), InputResult::Ok { .. }));
    s.cas_eval(1, "0.3 + 1", CasMode::Numeric);
    s.cas_eval(2, "x^2 = $1", CasMode::Solve);
    conics(&mut s);
    space_everything(&mut s);
    written(&mut s);
    lists(&mut s);
    dynamics(&mut s);
    s
}

/// Geometriske steder, langt unna de andre figurene.
fn dynamics(s: &mut Session) {
    for text in [
        "O_{44} = (0, 900)",
        "c_{44} = Sirkel(O_{44}, 2)",
        "A_{44} = PunktPå(c_{44}, 1)",
        "B_{44} = (4, 900)",
        "M_{44} = Midtpunkt(A_{44}, B_{44})",
        "s_{44} = GeometriskSted(M_{44}, A_{44})",
        "P_{44} = (w_1, w_1^2 + 900)",
        "t_{44} = GeometriskSted(P_{44}, w_1)",
    ] {
        input(s, text);
    }
    // Trekanter, buer, sektorer, passer og tekster med verdier.
    let corners = [(0.0, 950.0), (4.0, 950.0), (1.0, 953.0)];
    for name in [
        "median",
        "centroid",
        "circumcenter",
        "incenter",
        "incircle",
        "arc",
        "arc3",
        "sector",
        "sector3",
    ] {
        let base = 20.0 * f64::from(USED.with(|u| u.borrow().len()) as u32);
        let at: Vec<(f64, f64)> = corners.iter().map(|(x, y)| (x + base, *y)).collect();
        tool(s, name, &at, None);
    }
    tool(s, "semicircle", &[(-40.0, 960.0), (-36.0, 960.0)], None);
    tool(s, "compass", &[(-60.0, 960.0), (-58.0, 960.0), (-55.0, 962.0)], None);
    tool(s, "segment", &[(-80.0, 960.0), (-78.0, 960.0)], None);
    tool(s, "compass", &[(-79.0, 960.0), (-75.0, 962.0)], None);
    tool(s, "text", &[(-90.0, 960.0)], Some("w = %w_1, 50 %"));
    for text in [
        "T_{44} = Mangekant(O_{44}, B_{44}, A_{44})",
        "G_{44} = Tyngdepunkt(T_{44})",
        "S_{44} = Sektor(O_{44}, B_{44}, A_{44})",
        "H_{44} = Halvsirkel(O_{44}, B_{44})",
        "R_{44} = PunktPå(S_{44}, 0.25)",
        "n_{44} = Areal(S_{44}) + Lengde(H_{44}) + Radius(H_{44})",
        "Tekst(\"Areal = %Areal(T_{44}), %G_{44} og %n_{44}\", (1, 905))",
        "Skjæring(H_{44}, Linje(O_{44}, A_{44}), 1)",
        "I_{44} = Roter(S_{44}, B_{44}, 1)",
        "J_{44} = Speil(H_{44}, Linje(O_{44}, (1, 901)))",
    ] {
        input(s, text);
    }
    // Dynamiske farger og handlingskommandoer.
    for text in [
        "Farge(O_{44}, \"grønn\")",
        "Farge(B_{44}, w_1/2, 0.2, 1 - w_1/2)",
        "Farge(M_{44}, x(A_{44})/8)",
        "Skjul(c_{44})",
        "Vis(c_{44})",
        "SettVerdi(w_1, 0.30000000000000004)",
    ] {
        input(s, text);
    }
    tool(
        s,
        "locus",
        &[
            (2.0 + 1.0f64.cos(), 900.0 + 1.0f64.sin()),
            (2.0 * 1.0f64.cos(), 900.0 + 2.0 * 1.0f64.sin()),
        ],
        None,
    );
}

/// Listekommandoer, regresjoner, vektorregning og ja/nei-svar. De lagres som uttrykk.
fn lists(s: &mut Session) {
    for text in [
        "A_5 = (0, 700)",
        "B_5 = (1, 702)",
        "C_5 = (2, 705)",
        "l_5 = {A_5, B_5, C_5, (3, 709)}",
        "n_5 = {3, 1/3, w_1, 3}",
        "s_5 = Sorter(n_5)",
        "r_5 = Snu(Unik(n_5))",
        "d_5 = Del(s_5, 2, 3)",
        "k_5 = Kombiner(d_5, {7})",
        "q_5 = Filtrer(l_5, y > 701)",
        "t_5 = Filtrer(l_5, x(Z) > 0, Z)",
        "p_5 = Punkter({1, 2}, n_5)",
        "F_5 = Følge((k, 710 + k); 1 <= k <= 3)",
        "E_5 = Element(l_5, 2)",
        "m_5 = Snitt(n_5) + Median(n_5) + Stdav(n_5) + Antall(l_5)",
        "f_5 = RegLin(l_5)",
        "g_5 = RegPoly(l_5; 2)",
        "h_5 = RegEksp({1, 2, 3}; {2, 4, 9})",
        "i_5 = RegPot({(1, 2), (2, 5), (3, 11)})",
        "j_5 = RegLog({(1, 2), (2, 5), (3, 6)})",
        "o_5 = RegLogistisk({(0, 1), (1, 2.3), (2, 4.5), (3, 7), (4, 8.6), (5, 9.5)})",
        "R_5 = Forklaringsgrad(f_5)",
        "u_5 = Vektor((1, 2))",
        "v_5 = Vektor(A_5, C_5)",
        "w_5 = u_5 + 2 v_5",
        "P_5 = A_5 + u_5",
        "e_5 = Enhetsvektor(v_5)",
        "z_5 = Projeksjon(u_5, v_5)",
        "a_5 = Skalarprodukt(u_5, v_5) + |w_5|",
        "b_5 = ErParallell(u_5, v_5)",
        "c_5 = ErVinkelrett(u_5, Vektor((-2, 1)))",
        "β_5 = Vinkel(u_5, v_5)",
        "L_5 = Vinkelrett(Linje(A_5, C_5), B_5)",
    ] {
        input(s, text);
    }
}

/// Navngitte likninger og argumenter skrevet rett inn i kommandoer.
fn written(s: &mut Session) {
    for text in [
        "k_6: x^2/16 + (y + 500)^2/4 = 1",
        "g_6: y = x/2 - 500",
        "Skjæring(k_6, y = x/2 - 499)",
        "l_6 = Linje((0, -520), (1, w_1 - 520))",
        "Parabel((1, -536), y = -538)",
        "Skjæring(Linje((0, -540), (1, -540)), Sirkel((0, -540), 2))",
        "PunktPå(Sirkel((0, -550), 2), 1)",
        "u_6: x^2 + (y + 560)^2 < 4",
        "Skjæring(fn1, y = 1)",
        "d_6 = 2*Avstand((0, 0), Midtpunkt((2, 0), (2, 4)))",
    ] {
        input(s, text);
    }
}

/// Verktøyene og kommandoene for kjeglesnitt, langt unna de andre figurene.
fn conics(s: &mut Session) {
    tool(s, "ellipse", &[(-103.0, 200.0), (-97.0, 200.0), (-100.0, 204.0)], None);
    tool(s, "hyperbola", &[(-103.0, 230.0), (-97.0, 230.0), (-98.0, 231.0)], None);
    tool(s, "line", &[(-101.0, 260.0), (-99.0, 260.0)], None);
    tool(s, "parabola", &[(-100.5, 260.0), (-99.0, 263.0)], None);
    tool(
        s,
        "conic5",
        &[(-60.0, 0.0), (-59.0, 2.0), (-57.0, 2.5), (-55.0, 0.5), (-58.0, -2.0)],
        None,
    );
    for text in [
        "F_8 = (-3, -200)",
        "G_8 = (3, -200)",
        "P_8 = (0, -196)",
        "T_8 = (9, -203)",
        "k_8 = Ellipse(F_8, G_8, P_8)",
        "h_8 = Hyperbel(F_8, G_8, w_1 + 1)",
        "Brennpunkt(k_8)",
        "Toppunkt(k_8)",
        "Asymptote(h_8)",
        "Styrelinje(h_8)",
        "Akse(k_8)",
        "n_8 = Eksentrisitet(h_8)",
        "Polarlinje(T_8, k_8)",
        "Tangent(T_8, k_8)",
        "Sentrum(h_8)",
        "x^2/9 + (y + 300)^2/4 = w_1",
    ] {
        input(s, text);
    }
    let k = id(s, "k_8");
    assert!(s.conic_form(k, true));
}

/// Ett klikk i 3D-visningen.
#[track_caller]
fn space_click(
    s: &mut Session,
    tool: &str,
    object: Option<&str>,
    ground: Option<[f64; 2]>,
) -> skolecas_api::ToolResult {
    let object = object.map(|name| id(s, name));
    let result = s.space_tool_click(&skolecas_api::SpaceToolClick {
        tool: tool.to_owned(),
        object,
        ground,
        units_per_px: 0.01,
    });
    assert!(result.error.is_none(), "{tool}: {:?}", result.error);
    assert_ne!(result.status, ToolStatus::Ignored, "{tool}");
    result
}

#[track_caller]
fn id(s: &Session, name: &str) -> u64 {
    s.objects()
        .into_iter()
        .find(|o| o.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("mangler {name}"))
        .id
}

/// Alle slags objekter i rommet, skrevet inn og laget med verktøyene.
fn space_everything(s: &mut Session) {
    s.set_surface(SurfaceKind::Space);
    for text in [
        "A_7 = (0, 0, 0)",
        "B_7 = (2, 0, 0)",
        "C_7 = (0, 2, 0)",
        "D_7 = (0, 0, 0.30000000000000004)",
        "E_7 = (x(A_7) + 1, z(D_7), 2)",
        "k_7 = 1.5",
        "u_7 = Vektor(A_7, B_7)",
        "g_7 = Linje(A_7, (1, 1, 1))",
        "s_7 = Linjestykke(C_7, D_7)",
        "p_7 = Plan(B_7, C_7, D_7)",
        "x + y + k_7 z = 4",
        "K_7 = Kule(A_7, k_7)",
        "S_7 = Kule(A_7, B_7)",
        "c_7 = Skjæring(p_7, K_7)",
        "Skjæring(g_7, K_7)",
        "l_7 = Skjæring(p_7, Plan((0, 0, 1), (1, 0, 1), (0, 1, 1)))",
        "P_7 = Mangekant(A_7, B_7, C_7)",
        "R_7 = Prisme(P_7, k_7)",
        "Q_7 = Pyramide(A_7, B_7, C_7, D_7)",
        "W_7 = Kube(A_7, B_7)",
        "T_7 = Tetraeder(A_7, B_7)",
        "Y_7 = Sylinder(A_7, D_7, k_7)",
        "J_7 = Kjegle(A_7, D_7, 1)",
        "z = x^2 - k_7 y",
        "x^2 + y^2 + z^2 = 7",
        "f_7(x, y) = sin(x) y",
        "r_7(t) = (cos(t), k_7 sin(t), t)",
        "h_7 = Kurve(t, t^2, k_7 t, t, 0, 1)",
        "m_7 = Flate((u cos(v), u sin(v), k_7 u), u, 0, 1, v, 0, 6)",
        "V_7 = Volum(W_7) + Overflate(K_7)",
        "a_7 = Avstand(A_7, p_7)",
        "w_7 = Vinkel(g_7, p_7)",
    ] {
        input(s, text);
    }
    space_click(s, "point", None, Some([7.0, 7.0]));
    space_click(s, "line", Some("A_7"), None);
    space_click(s, "line", None, Some([3.0, 4.0]));
    space_click(s, "plane", Some("A_7"), None);
    space_click(s, "plane", Some("B_7"), None);
    space_click(s, "plane", None, Some([-3.0, 4.0]));
    space_click(s, "sphere", Some("D_7"), None);
    space_click(s, "sphere", None, Some([1.0, -4.0]));
    space_click(s, "prism", Some("P_7"), None);
    assert_eq!(s.tool_value("2.5").status, ToolStatus::Created);
    for ground in [[5.0, 5.0], [6.0, 5.0], [5.0, 6.0], [5.0, 5.0]] {
        space_click(s, "pyramid", None, Some(ground));
    }
    assert_eq!(s.tool_value("2").status, ToolStatus::Created);
    space_click(s, "intersect", Some("g_7"), None);
    space_click(s, "intersect", Some("p_7"), None);
    space_click(s, "distance", Some("B_7"), None);
    space_click(s, "distance", Some("g_7"), None);
    space_click(s, "volume", Some("R_7"), None);
    let kinds: BTreeSet<String> = s
        .construction()
        .objects()
        .filter(|o| o.kind.is_space())
        .map(|o| format!("{:?}", o.kind))
        .collect();
    assert_eq!(kinds.len(), 11, "{kinds:?}");
    s.set_surface(SurfaceKind::Plane);
}

fn near(a: &GeoValue, b: &GeoValue) -> bool {
    let (a, b) = (serde_json::to_value(a).unwrap(), serde_json::to_value(b).unwrap());
    fn same(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        use serde_json::Value as V;
        match (a, b) {
            (V::Number(a), V::Number(b)) => {
                let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
                (a - b).abs() <= 1e-9 * (1.0 + a.abs())
            }
            (V::Array(a), V::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
            }
            (V::Object(a), V::Object(b)) => {
                a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
            }
            (a, b) => a == b,
        }
    }
    same(&a, &b)
}

/// Begge flatene er like før og etter. Flaten som er valgt, er planet når den er ferdig.
#[track_caller]
fn assert_same(before: &mut Session, after: &mut Session) {
    for surface in [SurfaceKind::Space, SurfaceKind::Plane] {
        before.set_surface(surface);
        after.set_surface(surface);
        assert_same_surface(before, after);
    }
}

#[track_caller]
fn assert_same_surface(before: &Session, after: &Session) {
    let (a, b) = (before.construction(), after.construction());
    assert_eq!(a.len(), b.len());
    for (x, y) in a.objects().zip(b.objects()) {
        assert_eq!(x.name, y.name);
        assert_eq!(x.kind, y.kind, "{}", x.name);
        assert_eq!(discriminant(&x.definition), discriminant(&y.definition), "{}", x.name);
        assert!(near(&x.value, &y.value), "{}: {:?} != {:?}", x.name, x.value, y.value);
        assert_eq!(x.style, y.style, "{}", x.name);
        assert_eq!(x.slider, y.slider, "{}", x.name);
        assert_eq!(x.auxiliary, y.auxiliary);
    }
    let strip = |s: &Session| {
        s.objects().into_iter().map(|o| (o.name, o.text, o.decimal_value)).collect::<Vec<_>>()
    };
    assert_eq!(strip(before), strip(after));
    // Radene peker på objektene med id; ved åpning nummereres de på nytt, så de sammenlignes
    // med navnet. (En rad fra et romverktøy kan ha slettet det teksten ikke lager, og gir hull.)
    // Merknaden «Fra figuren» faller bort når objektet har fått sin egen rad (se under), så det
    // er det radene regner ut, som sammenlignes.
    let rows = |s: &Session| {
        let name =
            |id: u64| s.construction().get(skolecas_geo::ObjectId(id)).map(|o| o.name.clone());
        s.cas_rows()
            .into_iter()
            .map(|r| {
                let shown = r.object.map(name);
                (r.input, r.mode, r.result, r.error, r.shown, shown)
            })
            .collect::<Vec<_>>()
    };
    // Objekter laget utenfor loggen (her med `eval_input`, som i Utforsk i en eldre fil) får hver
    // sin rad ved åpning, etter radene filen hadde, og raden viser objektet. (Et objekt uten
    // verdi, som `Punkter({1, 2}, n_5)` med ulike lengder, står med feilen sin også i raden.)
    let mut kept = rows(after);
    let given = kept.split_off(before.cas_rows().len());
    assert_eq!(rows(before), kept);
    for (input, _, _, _, _, shown) in &given {
        assert!(shown.is_some(), "{input} viser ikke objektet");
    }
}

struct Chosen(Mutex<Option<std::path::PathBuf>>);

impl FileChooser for Chosen {
    fn open_path(&self) -> Option<std::path::PathBuf> {
        self.0.lock().unwrap().clone()
    }

    fn save_path(&self, _suggested: &str) -> Option<std::path::PathBuf> {
        self.0.lock().unwrap().clone()
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("skolecas-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn every_variant_and_tool_survives_saving() {
    let mut s = everything();
    let covered: BTreeSet<&str> =
        s.construction().objects().map(|o| variant(&o.definition)).collect();
    assert_eq!(covered.len(), VARIANTS, "{covered:?}");
    let used = USED.with(|u| u.borrow().clone());
    for id in TOOLS.into_iter().filter_map(tool_id) {
        assert!(used.contains(id), "verktøyet «{id}» er ikke brukt");
    }

    let dir = scratch("roundtrip");
    let path = dir.join("alt.skcas");
    skolecas_doc::save(&s.to_document().unwrap(), &path).unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&skolecas_doc::load(&path).unwrap()).unwrap();
    assert!(!loaded.dirty() && !loaded.document_state().can_undo);
    assert_same(&mut s, &mut loaded);

    // Det lastede dokumentet henger fortsatt sammen: endringer forplanter seg likt.
    for session in [&mut s, &mut loaded] {
        let a =
            session.objects().into_iter().find(|o| o.name.as_deref() == Some("w_1")).unwrap().id;
        assert!(session.set_slider(a, 0.75, None));
        let p = session.objects().into_iter().find(|o| o.name.as_deref() == Some("A")).unwrap().id;
        assert!(session.move_point(p, 100.5, 99.0, 0.01, None));
        session.set_surface(SurfaceKind::Space);
        let q = id(session, "B_7");
        assert!(session.move_point3(q, [2.5, 0.25, 0.0], 0.01, None));
        let k = id(session, "k_7");
        assert!(session.set_slider(k, 1.2, None));
        session.set_surface(SurfaceKind::Plane);
    }
    assert_same(&mut s, &mut loaded);
    // En gang til: lagring av det lastede gir samme dokument.
    let second = dir.join("igjen.skcas");
    skolecas_doc::save(&loaded.to_document().unwrap(), &second).unwrap();
    let mut again = Session::new();
    again.load_document(&skolecas_doc::load(&second).unwrap()).unwrap();
    assert_same(&mut loaded, &mut again);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn files_are_only_written_where_the_user_chooses() {
    let dir = scratch("host");
    let host = Mutex::new(Host::new(Some(dir.join("data"))));
    let chooser = Chosen(Mutex::new(None));
    let run = |command: &str, args: serde_json::Value| {
        call(&mut host.lock().unwrap(), command, args).unwrap()
    };
    run("eval_input", serde_json::json!({ "text": "a = 2" }));
    // Avbrutt filvelger: ingenting skrives, og dokumentet er fortsatt ulagret.
    let cancelled = call_file(&host, "save", serde_json::json!({}), &chooser).unwrap();
    assert_eq!(cancelled["done"], false);
    assert!(host.lock().unwrap().session.dirty());

    let path = dir.join("prøve.skcas");
    *chooser.0.lock().unwrap() = Some(path.clone());
    assert_eq!(call_file(&host, "save", serde_json::json!({}), &chooser).unwrap()["done"], true);
    assert!(path.exists() && !host.lock().unwrap().session.dirty());
    assert_eq!(run("recent_files", serde_json::json!({}))[0]["name"], "prøve");
    // Kjent fil: lagring spør ikke på nytt.
    *chooser.0.lock().unwrap() = None;
    run("eval_input", serde_json::json!({ "text": "b = 3" }));
    assert_eq!(call_file(&host, "save", serde_json::json!({}), &chooser).unwrap()["done"], true);
    // Bare filer fra listen kan åpnes uten filvelger.
    let foreign = serde_json::json!({ "path": "/etc/hosts" });
    assert!(call_file(&host, "open", foreign, &chooser).is_err());
    run("new_document", serde_json::json!({}));
    let known = serde_json::json!({ "path": path.to_string_lossy() });
    assert_eq!(call_file(&host, "open", known, &chooser).unwrap()["done"], true);
    assert_eq!(host.lock().unwrap().session.objects().len(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unsaved_work_is_recovered_after_a_crash() {
    let dir = scratch("recovery");
    let data = dir.join("data");
    let mut host = Host::new(Some(data.clone()));
    assert!(host.recoverable().is_none());
    input(&mut host.session, "f(x) = k x");
    host.autosave().unwrap();
    drop(host);

    let mut next = Host::new(Some(data.clone()));
    assert!(next.recoverable().is_some());
    // Før brukeren har valgt, overskrives ikke kopien.
    input(&mut next.session, "z_1 = 1");
    next.autosave().unwrap();
    next.recover(true).unwrap();
    assert_eq!(next.session.objects().len(), 2);
    assert!(next.dirty() && next.path().is_none());
    next.new_document().unwrap();
    next.autosave().unwrap();
    assert!(Host::new(Some(data.clone())).recoverable().is_none());

    input(&mut next.session, "b = 1");
    next.autosave().unwrap();
    let mut third = Host::new(Some(data.clone()));
    third.recover(false).unwrap();
    assert!(Host::new(Some(data)).recoverable().is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Teksten grensesnittet viser for et skjæringspunkt mellom skrevne grafer, kan skrives inn i et
/// nytt dokument og redigeres inn igjen.
#[test]
fn the_shown_text_of_a_written_intersection_can_be_entered_again() {
    let run = |host: &mut Host, command: &str, args: serde_json::Value| {
        call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
    };
    let enter = |host: &mut Host, text: &str| {
        let reply = run(host, "eval_input", serde_json::json!({ "text": text }));
        assert_eq!(reply["status"], "ok", "{text}: {reply}");
        reply["object"].clone()
    };
    let mut first = Host::new(None);
    enter(&mut first, "Skjæring(x^2, x + 2)");
    let objects = run(&mut first, "objects", serde_json::json!({}));
    let points = objects.as_array().expect("en liste");
    assert_eq!(points.len(), 2, "{objects}");
    for (number, point) in points.iter().enumerate() {
        let shown = point["text"].as_str().expect("tekst");
        assert!(shown.ends_with(&format!("GrafSkjæring(x^2, x + 2, {})", number + 1)), "{shown}");
        let mut again = Host::new(None);
        let typed = enter(&mut again, shown);
        assert_eq!(typed["text"], point["text"]);
        assert_eq!(typed["decimalValue"], point["decimalValue"], "{shown}");
        let edit = serde_json::json!({ "ids": [typed["id"]], "patch": { "definition": shown } });
        let edited = run(&mut again, "update_object", edit);
        assert_eq!(edited["status"], "ok", "{shown}: {edited}");
        assert_eq!(edited["object"]["text"], point["text"]);
        assert_eq!(edited["object"]["decimalValue"], point["decimalValue"], "{shown}");
    }
}
