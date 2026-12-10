//! Navn som flere eiere har i kommandoregisteret: argumentene avgjør hvem som får kallet. Hvert
//! delte navn skal ha et tilfelle her, så et nytt delt navn tvinger fram et valg.

use std::collections::BTreeSet;

use skolecas_expr::commands::{self, Owner};
use skolecas_geo::{Construction, Dimension, ObjectId, ObjectKind as K};

/// Objektene i 2D-flaten. Hver flate har sine egne: et plan og et romobjekt kan ikke stå i samme
/// konstruksjon (to flater, `docs/to-flater.md`).
const PLANE_OBJECTS: &[&str] = &[
    "A = (0, 0)",
    "B = (4, 0)",
    "C = (1, 3)",
    "g = Linje(A, B)",
    "k = Sirkel(A, B)",
    "q = Ellipse(A, B, C)",
    "T = Mangekant(A, B, C)",
    "l = {1, 2, 6}",
    "u = Vektor(A, B)",
    "f(x) = x^2 - 1",
];

/// Objektene i 3D-flaten.
const SPACE_OBJECTS: &[&str] =
    &["P = (1, 2, 3)", "Q = (2, 2, 2)", "R = (0, 1, 0)", "E: x + y + z = 1"];

/// Kommandoen skrevet inn, og typen objektet får.
const CASES: &[(&str, K)] = &[
    // Konstruksjon eller målefunksjon i et uttrykk.
    ("Vinkel(A, B, C)", K::Angle),
    ("2 Vinkel(A, B, C)", K::Number),
    ("Areal(T)", K::Number),
    ("2 Areal(T)", K::Number),
    ("Avstand(A, B)", K::Number),
    ("Avstand(P, Q)", K::Number),
    ("Stigning(g)", K::Number),
    ("2 Stigning(g)", K::Number),
    // Antall i en liste, lengde av en vektor.
    ("Antall(l)", K::Number),
    ("Lengde(u)", K::Number),
    // Konstruksjon eller den symbolske motoren.
    ("Nullpunkt(f)", K::Point),
    ("Nullpunkt(x^2 - 1)", K::List),
    ("Ekstremalpunkt(f)", K::Point),
    ("Toppunkt(q)", K::Point),
    ("Toppunkt(f)", K::List),
    ("Toppunkt(x^2 - 1)", K::List),
    ("KjeglesnittToppunkt(q)", K::Point),
    ("Tangent(C, k)", K::Line),
    ("Tangent(1, f)", K::Line),
    ("Skjæring(g, k)", K::Point),
    ("Skjæring(Linje(P, Q), E)", K::Point3),
    // Rommet eller planet.
    ("Linje(A, B)", K::Line),
    ("Linje(P, Q)", K::Line3),
    ("Linjestykke(A, B)", K::Segment),
    ("Linjestykke(P, Q)", K::Segment3),
    ("Mangekant(A, B, C)", K::Polygon),
    ("Mangekant(P, Q, R)", K::Polygon3),
    ("Midtpunkt(A, B)", K::Point),
    ("Midtpunkt(P, Q)", K::Point3),
    ("Vinkelrett(g, C)", K::Line),
    ("Vinkelrett(P, E)", K::Line3),
    // Rommet, vektorregningen eller konstruksjonen.
    ("Vektor(A, B)", K::Vector),
    ("Vektor(A)", K::Vector),
    ("Vektor(P)", K::Vector3),
    ("Vektor(P, Q)", K::Vector3),
    // Fordeling eller konstruksjon.
    ("Normal(0, 1, 2)", K::Number),
    ("Normal(g, C)", K::Line),
    // Oppsummering av tall, og trekantens medianlinje.
    ("Median(l)", K::Number),
    ("Median(4, 2, 9)", K::Number),
    ("Medianlinje(A, B, C)", K::Segment),
    // Liste, sum/følge eller den symbolske motoren.
    ("Sum(l)", K::Number),
    ("Sum(n^2; n, 1, 3)", K::Number),
    ("Produkt(l)", K::Number),
    ("Produkt(n; n, 1, 4)", K::Number),
    ("Rekke(1/2^n; n, 1, 4)", K::Number),
];

fn input(c: &mut Construction, text: &str) -> Result<Vec<ObjectId>, String> {
    let expr = c.parse(text).map_err(|e| format!("{text}: {}", e.message))?;
    c.input(expr).map_err(|e| format!("{text}: {e}"))
}

fn prepared(dimension: Dimension) -> Construction {
    let (mut c, objects) = match dimension {
        Dimension::Plane => (Construction::new(), PLANE_OBJECTS),
        Dimension::Space => (Construction::new_space(), SPACE_OBJECTS),
    };
    for line in objects {
        input(&mut c, line).unwrap();
    }
    c
}

/// Flaten kallet skrives i: den med romobjektene når kallet nevner dem.
fn dimension_of(command: &str) -> Dimension {
    let mut words = command.split(|c: char| !c.is_alphanumeric());
    if words.any(|w| matches!(w, "P" | "Q" | "R" | "E")) {
        Dimension::Space
    } else {
        Dimension::Plane
    }
}

#[test]
fn the_arguments_decide_who_gets_a_shared_name() {
    for (command, expected) in CASES {
        let dimension = dimension_of(command);
        let mut c = prepared(dimension);
        let made = input(&mut c, &format!("t = {command}")).unwrap();
        let object = c.get(made[0]).unwrap();
        assert_eq!(object.kind, *expected, "{command}");
        // Lagret og lest igjen er det samme valget.
        let records = c.export().unwrap();
        let copy = Construction::import_in(dimension, &records, Vec::new(), false).unwrap();
        let again = copy.get(copy.find("t").unwrap()).unwrap();
        assert_eq!((again.kind, &again.value), (object.kind, &object.value), "{command}");
    }
}

/// Eierne av et navn, uten regnearket, som tolker sine egne formler.
fn owners(name: &str) -> Vec<Owner> {
    commands::PRECEDENCE
        .into_iter()
        .filter(|o| *o != Owner::Sheet && commands::find(*o, name).is_some())
        .collect()
}

#[test]
fn every_shared_name_has_a_case() {
    let operations = |name: &str| {
        commands::named(name)
            .filter(|c| c.owner() != Owner::Sheet)
            .map(|c| format!("{:?}", c.op))
            .collect::<BTreeSet<_>>()
    };
    let covered: Vec<BTreeSet<String>> = CASES
        .iter()
        .flat_map(|(command, _)| command.split('(').filter_map(|head| head.rsplit(' ').next()))
        .map(operations)
        .collect();
    let missing: BTreeSet<&str> = commands::PRECEDENCE
        .into_iter()
        .flat_map(commands::names)
        .filter(|name| owners(name).len() > 1)
        .filter(|name| !covered.iter().any(|c| operations(name).is_subset(c)))
        .collect();
    assert!(missing.is_empty(), "delte navn uten tilfelle: {missing:?}");
}

/// Uttrykk som blander eiere med delte navn: summer og følger mot lister, og vektorregning mot
/// listekommandoer. Typen og verdien avhenger ikke av hvem som spørres først.
#[test]
fn mixed_expressions_keep_their_kind_and_value() {
    const MIXED: &[(&str, K, f64)] = &[
        ("Sum(l)", K::Number, 9.0),
        ("2 Sum(l) + Sum(n; n, 1, 3)", K::Number, 24.0),
        ("Produkt(l) - Produkt(n; n, 1, 3)", K::Number, 6.0),
        ("Sum(Følge(n; 1 <= n <= 4))", K::Number, 10.0),
        ("Sum(n; n, 1, Antall(l))", K::Number, 6.0),
        ("Element(l, 3) + u*u", K::Number, 22.0),
        ("Sum({u*u, 1})", K::Number, 17.0),
        ("abs(u) + max(l)", K::Number, 10.0),
    ];
    for (command, kind, value) in MIXED {
        let mut c = prepared(Dimension::Plane);
        let made = input(&mut c, &format!("t = {command}")).unwrap();
        let object = c.get(made[0]).unwrap();
        assert_eq!(object.kind, *kind, "{command}");
        let found = object.value.as_number().expect(command);
        assert!((found - value).abs() < 1e-9, "{command}: {found}");
    }
    for (command, kind) in [
        ("Følge(n; 1 <= n <= 3)", K::List),
        ("{u*u, Antall(l)}", K::List),
        ("u + Element({u, 2 u}, 2)", K::Point),
        ("Element({A, B}, 2) + u", K::Point),
    ] {
        let mut c = prepared(Dimension::Plane);
        let made = input(&mut c, &format!("t = {command}")).expect(command);
        let object = c.get(made[0]).unwrap();
        assert_eq!(object.kind, kind, "{command}");
        assert_ne!(object.value, skolecas_geo::GeoValue::Undefined, "{command}");
    }
}
