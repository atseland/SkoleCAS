//! To flater (brukerens valg 2026-12-10, `docs/to-flater.md`): en konstruksjon tolker uttrykk i
//! rommet den hører til. Kontrakten er tabellen i planen: samme rad, to rom.

use skolecas_expr::Param;
use skolecas_geo::{Construction, Dimension, GeoError, GeoValue, ObjectKind as K, SpaceValue};

fn construction(dimension: Dimension) -> Construction {
    match dimension {
        Dimension::Plane => Construction::new(),
        Dimension::Space => Construction::new_space(),
    }
}

/// Raden skrevet inn i en tom konstruksjon: typene den lager, eller feilen.
fn row(dimension: Dimension, text: &str) -> Result<Vec<K>, GeoError> {
    let mut c = construction(dimension);
    in_row(&mut c, text)
}

fn in_row(c: &mut Construction, text: &str) -> Result<Vec<K>, GeoError> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    c.input(expr).map(|ids| ids.iter().map(|id| c.get(*id).unwrap().kind).collect())
}

/// Feilkoden til en rad som ikke gikk.
#[track_caller]
fn code(dimension: Dimension, text: &str) -> String {
    match row(dimension, text) {
        Err(e) => e.message().code.to_string(),
        Ok(kinds) => panic!("{text} skulle feilet, ble {kinds:?}"),
    }
}

#[track_caller]
fn kinds(dimension: Dimension, text: &str) -> Vec<K> {
    row(dimension, text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

use Dimension::{Plane, Space};

#[test]
fn the_same_equation_is_a_line_in_2d_and_a_plane_in_3d() {
    for text in ["y = 2x", "x = 3", "x + y = 4"] {
        assert_eq!(kinds(Plane, text), [K::Line], "{text} i 2D");
        assert_eq!(kinds(Space, text), [K::Plane], "{text} i 3D");
    }
    // Verdien i rommet er et plan med normalen fra koeffisientene.
    let mut c = Construction::new_space();
    in_row(&mut c, "p: x + y = 4").unwrap();
    let GeoValue::Space(SpaceValue::Plane(plane)) = &c.get(c.find("p").unwrap()).unwrap().value
    else {
        panic!("p er ikke et plan")
    };
    assert_eq!((plane.normal.x, plane.normal.y, plane.normal.z, plane.d), (1.0, 1.0, 0.0, 4.0));
}

#[test]
fn a_surface_in_z_is_3d_only_and_needs_no_suggestion() {
    assert_eq!(kinds(Space, "z = x^2 + y^2"), [K::Surface]);
    assert_eq!(kinds(Space, "x^2 + y^2 = 4"), [K::Surface]);
    assert_eq!(code(Plane, "z = x^2 + y^2"), "plane.spaceValue");
}

/// Feilen har ingen «Mente du» utenom punktene: bare `space.planePoint` bærer en omskriving.
#[test]
fn a_surface_error_carries_no_rewrite() {
    let Err(e) = row(Plane, "z = x^2 + y^2") else { panic!() };
    assert!(e.message().params.is_empty());
}

#[test]
fn a_point_with_two_coordinates_is_a_plane_point_with_a_rewrite() {
    assert_eq!(kinds(Plane, "(2, 1)"), [K::Point]);
    assert_eq!(code(Space, "(2, 1)"), "space.planePoint");
    // Omskrivingen er hele det skrevne uttrykket med tre koordinater, så den kan settes inn i raden.
    for (text, rewrite) in [
        ("(2, 1)", "(2, 1, 0)"),
        ("A = (2, 1)", "A = (2, 1, 0)"),
        ("(-1.5, 2)", "(-1.5, 2, 0)"),
        ("Plan((0, 0), (1, 0), (0, 1))", "Plan((0, 0, 0), (1, 0, 0), (0, 1, 0))"),
        ("Avstand((0, 0), (3, 4))", "Avstand((0, 0, 0), (3, 4, 0))"),
        ("Vektor((1, 2))", "Vektor((1, 2, 0))"),
    ] {
        let Err(GeoError::InvalidExpression(m)) = row(Space, text) else { panic!("{text}") };
        assert_eq!(m.code, "space.planePoint", "{text}");
        assert_eq!(m.params.get("rewrite"), Some(&Param::Text(rewrite.to_owned())), "{text}");
        // Omskrivingen er et gyldig punkt i rommet.
        assert!(row(Space, rewrite).is_ok(), "{rewrite}");
    }
}

#[test]
fn space_values_in_2d_say_they_can_move_to_3d() {
    for text in [
        "(1, 2, 3)",
        "A = (1, 2, 3)",
        "z = x + y",
        "Plan((0, 0, 0), (1, 0, 0), (0, 1, 0))",
        "Kule((0, 0, 0), 2)",
        "Linje((0, 0, 0), (1, 1, 1))",
        "Midtpunkt((0, 0, 0), (2, 2, 2))",
        "Avstand((0, 0, 0), (1, 1, 1))",
        "Kurve(cos(t), sin(t), t, t, 0, 6)",
        "f(u, v) = (u, v, u v)",
        "m = Flate((u, v, u v), u, 0, 1, v, 0, 1)",
        "Kube((0, 0, 0), (1, 0, 0))",
        "Volum(Kube((0, 0, 0), (1, 0, 0)))",
    ] {
        assert_eq!(code(Plane, text), "plane.spaceValue", "{text}");
        // Raden er lovlig i rommet, så «Flytt til 3D» har et sted å gå.
        assert!(row(Space, text).is_ok(), "{text}: {:?}", row(Space, text));
    }
}

/// Q7: en vektor med tre koordinater hører til 3D, også som ledd i regning.
#[test]
fn a_vector_with_three_coordinates_is_a_space_vector_in_2d() {
    for text in [
        "Vektor(1, 2, 3)",
        "Vektor((1, 2, 3))",
        "u = Vektor((1, 2, 3))",
        "(1, 2, 3) + (0, 1, 1)",
        "2 (1, 2, 3)",
        "abs((2, 3, 6))",
        "Skalarprodukt((1, 2, 3), (2, -1, 1))",
        "(1, 2, 3) × (4, 5, 6)",
        // Også når den andre vektoren er for kort: koordinatene er tre.
        "(1, 2, 3) × (1, 2)",
    ] {
        assert_eq!(code(Plane, text), "plane.spaceVector", "{text}");
    }
    assert_eq!(code(Space, "Vektor((1, 2))"), "space.planePoint");
    assert_eq!(kinds(Space, "Vektor(1, 2, 3)"), [K::Vector3]);
    assert_eq!(kinds(Plane, "Vektor((1, 2))"), [K::Vector]);
}

#[test]
fn plane_vectors_have_no_cross_product() {
    // Geo regner ikke vektorproduktet av planvektorer, og kaller det ikke en romvektor. Svaret
    // `cas.crossProduct` kommer fra CAS-motoren i radene (`crates/skolecas-api/tests/vectors.rs`).
    let Err(e) = row(Plane, "(1, 2) × (3, 4)") else { panic!("skulle feilet") };
    assert_ne!(e.message().code, "plane.spaceVector");
}

#[test]
fn commands_that_only_exist_in_the_plane_are_refused_in_space() {
    for (text, command) in [
        ("Sirkel((0, 0, 0), 2)", "Sirkel"),
        ("Sirkel(A, 2)", "Sirkel"),
        ("Parallell(y = x, (1, 1, 0))", "Parallell"),
        ("Speil((1, 1, 0), y = x)", "Speil"),
        ("Roter((1, 1, 0), 30°, (0, 0, 0))", "Roter"),
        ("Forskyv((1, 1, 0), (0, 1, 0))", "Forskyv"),
        ("Ellipse((0, 0, 0), (2, 0, 0), (0, 1, 0))", "Ellipse"),
        ("Hyperbel((0, 0, 0), (2, 0, 0), (0, 1, 0))", "Hyperbel"),
        ("Parabel((0, 0, 0), (1, 1, 0))", "Parabel"),
        ("Kjeglesnitt((0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0), (2, 1, 0))", "Kjeglesnitt"),
        ("Midtnormal((0, 0, 0), (2, 0, 0))", "Midtnormal"),
        ("Areal(Sirkel((0, 0, 0), 2))", "Sirkel"),
    ] {
        let Err(GeoError::InvalidExpression(m)) = row(Space, text) else { panic!("{text}") };
        assert_eq!(m.code, "space.planeOnly", "{text}");
        assert_eq!(m.params.get("command"), Some(&Param::Text(command.to_owned())), "{text}");
    }
    // I 2D er de det samme som før.
    assert_eq!(kinds(Plane, "Sirkel((0, 0), 2)"), [K::Circle]);
    assert_eq!(kinds(Plane, "Parallell(y = x, (1, 1))"), [K::Line]);
}

/// Navn rommet og planet deler, eller som også er CAS-kommandoer eller målefunksjoner, nektes ikke.
#[test]
fn shared_and_measuring_names_are_not_plane_only() {
    for text in [
        "Avstand((0, 0, 0), (1, 1, 1))",
        "Midtpunkt((0, 0, 0), (2, 2, 2))",
        "Linje((0, 0, 0), (1, 1, 1))",
        "Nullpunkt(x^2 - 1)",
    ] {
        assert!(row(Space, text).is_ok(), "{text}: {:?}", row(Space, text));
    }
    // `Tangent` er ikke bare for planet, men tangenten til en graf er en linje i planet, og den
    // nektes på typen den gir (AF6).
    assert_eq!(code(Space, "Tangent(1, x^2)"), "space.planeObject");
}

/// Det som bare regner, virker likt i begge rom.
#[test]
fn computation_is_the_same_in_both_rooms() {
    for text in [
        "Løs(x^2 = 4)",
        "Løs(x^2 = 4; x)",
        "Deriver(x^2)",
        "Integral(x^2)",
        "2 + 3",
        "Sum(n; n, 1, 4)",
    ] {
        assert_eq!(kinds(Plane, text), kinds(Space, text), "{text}");
    }
    // `z` er en vanlig variabel for CAS-kommandoene i begge rom.
    for dimension in [Plane, Space] {
        assert!(row(dimension, "Løs(x + z = 3; z)").is_ok(), "{dimension:?}");
    }
}

#[test]
fn an_error_changes_nothing() {
    for (dimension, text) in [
        (Plane, "(1, 2, 3)"),
        (Plane, "Vektor(1, 2, 3)"),
        (Space, "(2, 1)"),
        (Space, "Sirkel(A, 2)"),
    ] {
        let mut c = construction(dimension);
        let revision = c.revision();
        assert!(in_row(&mut c, text).is_err(), "{text}");
        assert_eq!((c.len(), c.revision()), (0, revision), "{text}");
    }
}

#[test]
fn editing_a_row_into_the_other_room_is_refused() {
    let mut plane = Construction::new();
    let id = in_row_id(&mut plane, "a = 1");
    let expr = plane.parse("a = (1, 2, 3)").unwrap();
    let e = plane.edit_input(id, expr).unwrap_err();
    assert_eq!(e.message().code, "plane.spaceValue");
    let mut space = Construction::new_space();
    let id = in_row_id(&mut space, "A = (1, 2, 3)");
    let expr = space.parse("A = (1, 2)").unwrap();
    let e = space.edit_input(id, expr).unwrap_err();
    assert_eq!(e.message().code, "space.planePoint");
}

fn in_row_id(c: &mut Construction, text: &str) -> skolecas_geo::ObjectId {
    let expr = c.parse(text).unwrap();
    c.input(expr).unwrap()[0]
}

#[test]
fn the_room_is_fixed_for_the_construction() {
    let mut c = Construction::new_space();
    assert_eq!(c.dimension(), Space);
    in_row(&mut c, "A = (1, 2, 3)").unwrap();
    in_row(&mut c, "p: x + y = 4").unwrap();
    assert!(c.undo());
    assert_eq!(c.dimension(), Space);
    assert!(c.redo());
    assert_eq!(c.dimension(), Space);
    // Angring og gjenoppretting bytter ikke rom: `y = 2x` er fortsatt et plan.
    assert_eq!(in_row(&mut c, "y = 2x").unwrap(), [K::Plane]);
    assert_eq!(Construction::new().dimension(), Plane);
}

#[test]
fn a_saved_construction_is_read_in_its_own_room() {
    let mut c = Construction::new_space();
    for text in ["A = (1, 2, 3)", "p: x + y = 4", "s = Kule(A, 2)", "z = x^2 + y^2"] {
        in_row(&mut c, text).unwrap();
    }
    let records = c.export().unwrap();
    let back = Construction::import_in(Space, &records, Vec::new(), false).unwrap();
    assert_eq!(back.dimension(), Space);
    for (x, y) in c.objects().zip(back.objects()) {
        assert_eq!((&x.name, x.kind, &x.value), (&y.name, y.kind, &y.value));
    }
    // Leses de som 2D, er de romuttrykk.
    let e = Construction::import(&records, Vec::new()).unwrap_err();
    assert_eq!(e.reason.code, "plane.spaceValue");
}

// Rettingsrunde 1 (Codex-review): ett funn per test.

/// AF1: en bundet variabel i et vilkår er ikke en romlikning.
#[test]
fn a_bound_variable_in_a_condition_is_not_a_space_equation() {
    for text in [
        "f(z) = If(z == 0, 1, z)",
        "g(z) = If(z > 0 && z == 3, 1, 0)",
        "h(z) = z^2",
        // Likningen den symbolske motoren løser, er ikke en form i rommet.
        "Løs(x^2 = z; z)",
    ] {
        assert!(row(Plane, text).is_ok(), "{text}: {:?}", row(Plane, text));
    }
    // Skillet består: en likning i `z` som ikke er et vilkår eller bundet, er rom.
    assert_eq!(code(Plane, "z = x + y"), "plane.spaceValue");
}

/// AF2: symbolske ledd i et uttrykk slipper ikke romuttrykkene ved siden av gjennom.
#[test]
fn a_symbolic_term_does_not_hide_a_space_vector() {
    let mut c = Construction::new();
    in_row(&mut c, "f(x) = x^2").unwrap();
    for (text, expected) in [
        ("f'(1) + Skalarprodukt((1, 2, 3), (4, 5, 6))", "plane.spaceVector"),
        ("Løs(x^2 = 4) + (1, 2, 3)", "plane.spaceVector"),
        ("f'(1) + Kule((0, 0, 0), 2)", "plane.spaceValue"),
    ] {
        let e = in_row(&mut c, text).unwrap_err();
        assert_eq!(e.message().code, expected, "{text}");
    }
    // Det som bare regner, går fortsatt gjennom.
    assert!(in_row(&mut c, "f'(1) + 2").is_ok());
}

/// AF3: skrevne likninger i argumentene til en romkommando leses i rommet.
#[test]
fn equations_written_as_arguments_are_read_in_space() {
    assert_eq!(kinds(Space, "Skjæring(x = 1, y = 2)"), [K::Line3]);
    let mut named = Construction::new_space();
    for text in ["a: x = 1", "b: y = 2", "l = Skjæring(a, b)", "m = Skjæring(x = 1, y = 2)"] {
        in_row(&mut named, text).unwrap();
    }
    let value = |name: &str| named.get(named.find(name).unwrap()).unwrap().value.clone();
    assert_eq!(value("l"), value("m"));
    // Et plan skrevet rett inn virker også sammen med andre objekter.
    let mut c = Construction::new_space();
    in_row(&mut c, "S = Kule((0, 0, 0), 2)").unwrap();
    assert_eq!(in_row(&mut c, "Skjæring(z = 1, S)").unwrap(), [K::Circle3]);
    // Det som ikke er et plan, er ikke en kommando for et plan.
    assert_eq!(code(Space, "Skjæring(x = 1, x^2 + y^2 = 4)"), "geo.invalidDefinition");
    // I 2D er det fortsatt linjer.
    assert_eq!(kinds(Plane, "Skjæring(x = 1, y = 2)"), [K::Point]);
}

/// AF4: forslaget er en rad som virker; er koordinatene vektorer i planet, blir de det.
#[test]
fn the_rewrite_keeps_the_vector_type_where_it_is_needed() {
    let text = "Vinkel((1, 0), (0, 1))";
    assert_eq!(kinds(Plane, text), [K::Angle]);
    let rewrite = rewrite_of(Space, text).expect("et forslag");
    assert_eq!(rewrite, "Vinkel(Vektor((1, 0, 0)), Vektor((0, 1, 0)))");
    assert_eq!(kinds(Space, &rewrite), [K::Angle]);
}

/// AF5: forslaget er hele raden, ikke bare punktene i den.
#[test]
fn the_rewrite_is_the_whole_row() {
    for (text, expected) in [
        ("2 + Avstand((0, 0), (3, 4))", "2 + Avstand((0, 0, 0), (3, 4, 0))"),
        ("d = 2 Avstand((0, 0), (3, 4)) + 1", "d = 2*Avstand((0, 0, 0), (3, 4, 0)) + 1"),
    ] {
        let rewrite = rewrite_of(Space, text).expect("et forslag");
        assert_eq!(rewrite, expected);
        assert_eq!(kinds(Space, &rewrite), [K::Number]);
    }
}

/// Gir omskrivingen ikke en gyldig rad, er det ikke noe forslag: bedre ingen enn en feil.
#[test]
fn no_rewrite_is_better_than_one_that_does_not_work() {
    for text in ["(1, 2) + (3, 4)", "Vektor((1, 2)) * 2", "{(1, 2), (3, 4)}"] {
        let Err(GeoError::InvalidExpression(m)) = row(Space, text) else { panic!("{text}") };
        assert_eq!(m.code, "space.planePoint", "{text}");
        assert!(m.params.is_empty(), "{text}: {:?}", m.params);
    }
}

fn rewrite_of(dimension: Dimension, text: &str) -> Option<String> {
    let Err(GeoError::InvalidExpression(m)) = row(dimension, text) else { panic!("{text}") };
    assert_eq!(m.code, "space.planePoint", "{text}");
    match m.params.get("rewrite") {
        Some(Param::Text(rewrite)) => Some(rewrite.clone()),
        _ => None,
    }
}

/// AF6: rommet håndheves på den ferdige definisjonen, så ingen vei går utenom inntastingen.
#[test]
fn the_room_is_enforced_on_the_finished_definition() {
    // Et nullpunkt av en funksjon er et punkt i planet.
    let mut c = Construction::new_space();
    in_row(&mut c, "f(x) = x^2 - 1").unwrap();
    in_row(&mut c, "h(x) = x - 1").unwrap();
    let before = c.len();
    let e = in_row(&mut c, "A = Nullpunkt(h)").unwrap_err();
    assert_eq!(e.message().code, "space.planePoint", "{e:?}");
    assert_eq!(c.len(), before);
    // Heller ikke omdefinering av et punkt i rommet slipper gjennom.
    in_row(&mut c, "g(x) = x - 1").unwrap();
    let id = in_row_id(&mut c, "P = (1, 2, 3)");
    let expr = c.parse("P = Nullpunkt(g)").unwrap();
    let e = c.edit_input(id, expr).unwrap_err();
    assert_eq!(e.message().code, "space.planePoint", "{e:?}");
    assert_eq!(c.get(id).unwrap().kind, K::Point3);
    // Innlesing av en 2D-konstruksjon i rommet gir samme feil.
    let mut plane = Construction::new();
    in_row(&mut plane, "A = (1, 2)").unwrap();
    let records = plane.export().unwrap();
    let e = Construction::import_in(Space, &records, Vec::new(), false).unwrap_err();
    assert_eq!(e.reason.code, "space.planePoint");
    // Og omvendt: et plan (`z = x + y`) i en 2D-konstruksjon.
    let mut space = Construction::new_space();
    in_row(&mut space, "p: z = x + y").unwrap();
    let records = space.export().unwrap();
    let e = Construction::import(&records, Vec::new()).unwrap_err();
    assert_eq!(e.reason.code, "plane.spaceValue");
}
