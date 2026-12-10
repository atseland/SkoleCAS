// De nye regresjonsmodellene gjennom hele konstruksjonen: proporsjonal, omvendt proporsjonal,
// a·e^(kx), harmonisk og egen modell (docs/regresjon.md), med R² fra `Forklaringsgrad`.
use skolecas_expr::to_text;
use skolecas_geo::{Construction, GeoError, ObjectId};

#[track_caller]
fn one(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

#[track_caller]
fn refused(c: &mut Construction, text: &str) -> GeoError {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    match c.input(expr) {
        Ok(_) => panic!("{text} ble godtatt"),
        Err(e) => e,
    }
}

fn shown(c: &Construction, id: ObjectId) -> String {
    match c.get(id).unwrap().symbolic_result() {
        Some(Ok(e)) => to_text(e),
        other => panic!("{other:?}"),
    }
}

#[track_caller]
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} != {b}");
}

fn at(c: &Construction, f: ObjectId, x: f64) -> f64 {
    c.eval_function(f, &[x]).unwrap_or(f64::NAN)
}

fn code(e: &GeoError) -> String {
    format!("{:?}", e.message())
}

#[test]
fn proportional_and_inverse() {
    let mut c = Construction::new();
    one(&mut c, "data := {(1, 2), (2, 4), (3, 5)}");
    let f = one(&mut c, "f(x) = RegProp(data)");
    // Funksjonen har koeffisientene rundet til 12 gjeldende siffer.
    near(at(&c, f, 1.0), 25.0 / 14.0, 1e-10);
    // R² sentrert, også for modellen gjennom origo.
    let r2 = c.regression_r_squared(f).unwrap();
    let k = 25.0 / 14.0;
    let data: [(f64, f64); 3] = [(1.0, 2.0), (2.0, 4.0), (3.0, 5.0)];
    let mean = 11.0 / 3.0;
    let sse: f64 = data.iter().map(|(x, y)| (y - k * x).powi(2)).sum();
    let sst: f64 = data.iter().map(|(_, y)| (y - mean).powi(2)).sum();
    near(r2, 1.0 - sse / sst, 1e-10);

    one(&mut c, "skjev := {(1, 11), (2, 12), (3, 13), (4, 14)}");
    let g = one(&mut c, "g(x) = RegProp(skjev)");
    assert!(c.regression_r_squared(g).unwrap() < 0.0);
    let r = one(&mut c, "r = Forklaringsgrad(g)");
    assert!(c.get(r).unwrap().value.as_number().unwrap() < 0.0);

    one(&mut c, "omvendt := {(1, 12), (2, 6), (3, 4), (6, 2)}");
    let h = one(&mut c, "h(x) = RegOmvProp(omvendt)");
    near(at(&c, h, 4.0), 3.0, 1e-12);
    assert_eq!(shown(&c, h), "h(x) = 12/x");
    one(&mut c, "null := {(0, 1), (2, 6)}");
    let e = refused(&mut c, "RegOmvProp(null)");
    assert!(code(&e).contains("stats.zeroX"), "{e:?}");
}

#[test]
fn natural_exponential() {
    let mut c = Construction::new();
    one(&mut c, "data := {(0, 3), (1, 4.4755), (2, 6.6766), (3, 9.9604)}");
    let f = one(&mut c, "f(x) = RegEkspE(data)");
    let text = shown(&c, f);
    assert!(text.contains("e^"), "{text}");
    let g = one(&mut c, "g(x) = RegEksp(data)");
    for x in [0.5, 2.5] {
        near(at(&c, f, x), at(&c, g, x), 1e-9);
    }
    near(at(&c, f, 0.0), 3.0, 1e-3);
}

#[test]
fn sine() {
    let mut c = Construction::new();
    let points: Vec<String> = (0..12)
        .map(|i| {
            let x = 0.5 * f64::from(i);
            format!("({x}, {})", 2.0 * (1.5 * x + 0.3).sin() + 4.0)
        })
        .collect();
    one(&mut c, &format!("data := {{{}}}", points.join(", ")));
    let f = one(&mut c, "f(x) = RegSin(data)");
    near(at(&c, f, 0.75), 2.0 * (1.5f64 * 0.75 + 0.3).sin() + 4.0, 1e-6);
    near(c.regression_r_squared(f).unwrap(), 1.0, 1e-9);
    one(&mut c, "tre := {(0, 1), (1, 2), (2, 0)}");
    let e = refused(&mut c, "RegSin(tre)");
    assert!(code(&e).contains("stats.tooFewPoints"), "{e:?}");
    one(&mut c, "flat := {(0, 1), (1, 1), (2, 1), (3, 1), (4, 1)}");
    let e = refused(&mut c, "RegSin(flat)");
    assert!(code(&e).contains("stats.noSine"), "{e:?}");
}

#[test]
fn custom_model() {
    let mut c = Construction::new();
    // y = 2x² − 3·ln x + 0,5
    let points: Vec<String> = [1.0f64, 2.0, 3.0, 5.0, 8.0]
        .iter()
        .map(|x| format!("({x}, {})", 2.0 * x * x - 3.0 * x.ln() + 0.5))
        .collect();
    one(&mut c, &format!("data := {{{}}}", points.join(", ")));
    // `a` er en glider i dokumentet; i modellen er den en konstant som tilpasses.
    one(&mut c, "a = 7");
    let f = one(&mut c, "f(x) = RegModell(data; a x^2 + b ln(x) + c)");
    for x in [1.5, 4.0] {
        near(at(&c, f, x), 2.0 * x * x - 3.0 * x.ln() + 0.5, 1e-9);
    }
    let text = shown(&c, f);
    assert!(text.contains("- 3"), "{text}");
    assert!(!text.contains("a") || text.contains("ln"), "{text}");
    near(c.regression_r_squared(f).unwrap(), 1.0, 1e-12);
    // Med komma i stedet for semikolon, og et fast ledd uten konstant.
    let g = one(&mut c, "g(x) = RegModell(data, 2x^2 + k ln(x) + m)");
    near(at(&c, g, 4.0), 2.0 * 16.0 - 3.0 * 4.0f64.ln() + 0.5, 1e-9);

    let e = refused(&mut c, "RegModell(data; a sin(b x))");
    assert!(code(&e).contains("fit.notLinear"), "{e:?}");
    let e = refused(&mut c, "RegModell(data; (a + b) x)");
    assert!(code(&e).contains("stats.dependent"), "{e:?}");
    let e = refused(&mut c, "RegModell(data; x^2)");
    assert!(code(&e).contains("fit.noConstants"), "{e:?}");
    one(&mut c, "negativ := {(-1, 2), (1, 3), (2, 4)}");
    let e = refused(&mut c, "RegModell(negativ; a ln(x) + b)");
    assert!(code(&e).contains("fit.modelUndefined"), "{e:?}");
    // Ser lineær ut for konstanter over −3, men er det ikke (punktene ligger på y = −x).
    one(&mut c, "synkende := {(1, -1), (2, -2), (3, -3)}");
    for model in ["abs(a + 3) x", "abs(a + 5000) x", "a^2 x + b", "a b x"] {
        let e = refused(&mut c, &format!("RegModell(synkende; {model})"));
        assert!(code(&e).contains("fit.notLinear"), "{model}: {e:?}");
    }
}

/// I gradmodus tilpasses og regnes modellen fortsatt i radianer, så kurven treffer punktene.
#[test]
fn sine_in_degree_mode() {
    let mut c = Construction::new();
    c.set_degrees(true);
    let points: Vec<String> = (0..12)
        .map(|i| {
            let x = 0.5 * f64::from(i);
            format!("({x}, {})", 2.0 * (1.5 * x + 0.3).sin() + 4.0)
        })
        .collect();
    one(&mut c, &format!("data := {{{}}}", points.join(", ")));
    let f = one(&mut c, "f(x) = RegSin(data)");
    // Vinkelen skrevet i grader: (1,5x + 0,3)·180/π.
    assert!(shown(&c, f).contains("/π"), "{}", shown(&c, f));
    near(at(&c, f, 0.75), 2.0 * (1.5f64 * 0.75 + 0.3).sin() + 4.0, 1e-6);
    near(c.regression_r_squared(f).unwrap(), 1.0, 1e-9);
    // I en egen modell leses `sin` i grader, som ellers i dokumentet.
    let points: Vec<String> = (0..12)
        .map(|i| {
            let x = 30.0 * f64::from(i);
            format!("({x}, {})", 2.0 * (x + 20.0).to_radians().sin() + 4.0)
        })
        .collect();
    one(&mut c, &format!("grader := {{{}}}", points.join(", ")));
    let g = one(&mut c, "g(x) = RegModell(grader; a sin(x + 20) + b)");
    near(at(&c, g, 45.0), 2.0 * 65f64.to_radians().sin() + 4.0, 1e-9);
    assert_eq!(shown(&c, g), "g(x) = 2*sin(x + 20) + 4");
}

/// Modellen følger dataene når et tall rettes.
#[test]
fn models_follow_the_data() {
    let mut c = Construction::new();
    let data = one(&mut c, "data := {(1, 2), (2, 4), (3, 6)}");
    let f = one(&mut c, "f(x) = RegProp(data)");
    let g = one(&mut c, "g(x) = RegModell(data; k x)");
    near(at(&c, f, 10.0), 20.0, 1e-12);
    near(at(&c, g, 10.0), 20.0, 1e-12);
    let edit = c.parse("data := {(1, 3), (2, 6), (3, 9)}").unwrap();
    c.edit_input(data, edit).unwrap();
    near(at(&c, f, 10.0), 30.0, 1e-12);
    near(at(&c, g, 10.0), 30.0, 1e-12);
}
