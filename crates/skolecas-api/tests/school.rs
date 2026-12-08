//! Matriser, rekker, prosent og trigonometri slik de tre inntastingsfeltene viser dem.

use skolecas_api::{CalcResult, CasMode, CasResult, InputResult, Session};
use skolecas_doc::AngleUnit;

fn session(degrees: bool) -> Session {
    let mut s = Session::new();
    let mut settings = s.settings();
    settings.angle_unit = if degrees { AngleUnit::Degrees } else { AngleUnit::Radians };
    s.set_settings(settings);
    s
}

/// Svaret i CAS-raden, kalkulatoren og algebrafeltet.
fn everywhere(degrees: bool, line: &str) -> [(String, String); 3] {
    let row = match session(degrees).cas_eval(1, line, CasMode::Exact) {
        CasResult::Ok { row } => row.output.unwrap_or_else(|| panic!("{line}: {:?}", row.error)),
        other => panic!("{line}: {other:?}"),
    };
    let calculated = match session(degrees).calculate(line, &[]) {
        CalcResult::Ok { answer } => answer,
        other => panic!("{line}: {other:?}"),
    };
    let object = match session(degrees).eval_input(line) {
        InputResult::Ok { object } => object,
        other => panic!("{line}: {other:?}"),
    };
    let exact = object.exact_value.unwrap_or_else(|| panic!("{line}: ingen eksakt verdi"));
    let decimal = object.decimal_value.map_or_else(String::new, |v| v.text);
    [
        (row.text, row.latex),
        (calculated.exact.text.clone(), calculated.decimal.text.clone()),
        (exact.text, decimal),
    ]
}

#[test]
fn periodic_solutions_follow_the_angle_unit() {
    let [cas, calculator, algebra] = everywhere(true, "Løs(sin(x) = 1/2; x)");
    let degrees = "x = 30° + k·360° ∨ x = 150° + k·360° (k ∈ ℤ)";
    assert_eq!(cas.0, degrees);
    assert_eq!(
        cas.1,
        r"x = 30^{\circ} + k \cdot 360^{\circ} \lor x = 150^{\circ} + k \cdot 360^{\circ} \quad (k \in \mathbb{Z})"
    );
    assert_eq!(calculator.0, degrees);
    assert_eq!(algebra.0, degrees);
    let radians = "x = π/6 + k·2π ∨ x = 5*π/6 + k·2π (k ∈ ℤ)";
    for (text, _) in everywhere(false, "Løs(sin(x) = 1/2; x)") {
        assert_eq!(text, radians);
    }
}

/// `asin` leses som grader, også i desimaltallene.
#[test]
fn inverse_functions_are_read_in_degrees() {
    let [cas, calculator, algebra] = everywhere(true, "Løs(sin(x) = 1/3; x)");
    let exact = "x = asin(1/3) + k·360° ∨ x = -asin(1/3) + 180° + k·360° (k ∈ ℤ)";
    let decimal = "x = 19.47122063° + k·360° ∨ x = 160.5287794° + k·360° (k ∈ ℤ)";
    assert_eq!(cas.0, exact);
    assert_eq!((calculator.0.as_str(), calculator.1.as_str()), (exact, decimal));
    assert_eq!((algebra.0.as_str(), algebra.1.as_str()), (exact, decimal));
}

#[test]
fn intervals_are_given_in_the_angle_unit() {
    for line in ["Løs(sin(x) = 1/2, 0 <= x <= 360; x)", "Løs(sin(x) = 1/2, 0° <= x <= 360°; x)"]
    {
        for (text, _) in everywhere(true, line) {
            assert_eq!(text, "x = 30° ∨ x = 150°", "{line}");
        }
    }
    for (text, _) in everywhere(true, "Løs(sin(x) > 1/2, 0 <= x <= 360; x)") {
        assert_eq!(text, "30° < x < 150°");
    }
    for (text, _) in everywhere(false, "Løs(sin(x) = 1/2, 0 <= x <= 2π; x)") {
        assert_eq!(text, "x = π/6 ∨ x = 5*π/6");
    }
    // Uten trigonometri er svaret et vanlig tall.
    for (text, _) in everywhere(true, "Løs(x^2 = 4, 0 <= x <= 5; x)") {
        assert_eq!(text, "x = 2");
    }
}

#[test]
fn school_commands_answer_in_every_field() {
    for (line, want) in [
        ("Sum(1/2^k; k, 1, ∞)", "1"),
        ("Rekke(1/3^k; k, 0, ∞)", "3/2"),
        ("Prosent(20, 500)", "100"),
        ("Vekstfaktor(-15)", "0.85"),
        ("Prosentendring(80, 100)", "25"),
        ("AritmetiskSum(2, 3, 10)", "155"),
        ("GeometriskSum(1, 1/2, ∞)", "2"),
        ("Taylor(e^x; x, 0, 3)", "1 + x + x^2/2 + x^3/6"),
    ] {
        for (text, _) in everywhere(false, line) {
            assert_eq!(text, want, "{line}");
        }
    }
    // En divergent rekke gir feilmelding, ikke et uregnet uttrykk.
    assert!(matches!(session(false).eval_input("Sum(2^k; k, 1, ∞)"), InputResult::Error { .. }));
}

#[test]
fn matrices_in_cas_rows_can_be_named() {
    let mut s = session(false);
    let mut run = |row, line: &str| match s.cas_eval(row, line, CasMode::Exact) {
        CasResult::Ok { row } => row.output.unwrap_or_else(|| panic!("{line}: {:?}", row.error)),
        other => panic!("{line}: {other:?}"),
    };
    run(1, "A := [[1, 2], [3, 4]]");
    run(2, "b := [[5], [11]]");
    assert_eq!(run(3, "Determinant(A)").text, "-2");
    assert_eq!(run(4, "A^2").text, "[[7, 10], [15, 22]]");
    assert_eq!(run(5, "Invers(A) b").text, "[[1], [2]]");
    assert_eq!(run(6, "Løs(A x = b; x)").text, "x = [[1], [2]]");
    let product = run(7, "A*A - 2A");
    assert_eq!(product.latex, r"\begin{bmatrix} 5 & 6 \\ 9 & 14 \end{bmatrix}");
}

/// Grensesnittet ber om opplesing av svarteksten slik den vises.
#[test]
fn answers_are_spoken_as_they_are_shown() {
    let spoken = |degrees: bool, line: &str| {
        let shown = match session(degrees).cas_eval(1, line, CasMode::Exact) {
            CasResult::Ok { row } => {
                row.output.unwrap_or_else(|| panic!("{line}: {:?}", row.error))
            }
            other => panic!("{line}: {other:?}"),
        };
        session(degrees).a11y_speech(&[shown.text], skolecas_api::Language::Nb).remove(0)
    };
    assert_eq!(
        spoken(true, "Løs(sin(x) = 1/2; x)"),
        "x er lik 30 grader pluss k ganger 360 grader, eller x er lik 150 grader pluss k ganger \
         360 grader, der k er et helt tall"
    );
    assert_eq!(
        spoken(true, "Løs(sin(x) = 1/2, 0 <= x <= 360; x)"),
        "x er lik 30 grader eller x er lik 150 grader"
    );
    // Løsninger skrevet med ∨ leses alltid med «eller».
    let said = spoken(false, "Løs(x^2 = 4; x)");
    assert!(said.contains("eller") && !said.contains('∨'), "{said}");
    let said = spoken(false, "Løs({x + y = 0, x^2 = 1}; x, y)");
    assert!(said.contains("eller") && !said.contains('∨'), "{said}");
    assert_eq!(
        spoken(true, "Løs(sin(x) > 1/2, 0 <= x <= 360; x)"),
        "30 grader er mindre enn x og x er mindre enn 150 grader"
    );
    for (degrees, line) in [
        (true, "Løs(sin(x) = 1/3; x)"),
        (false, "Løs(sin(x) = 1/2; x)"),
        (false, "Løs(sin(x) = 1/2, 0 <= x <= 2π; x)"),
        (false, "Løs(sin(x) > 1/2, 0 <= x <= 2π; x)"),
        (false, "Rekke(r^k; k, 0, ∞)"),
        (false, "Løs(sqrt(x) = a; x)"),
        (false, "Løs(K = K0 (1 + r/100)^n; r)"),
        (false, "Invers([[1, 2], [3, 4]])"),
    ] {
        let said = spoken(degrees, line);
        for raw in ["∨", "∈", "ℤ", "^", "*", "[["] {
            assert!(!said.contains(raw), "{line}: {said}");
        }
    }
}
