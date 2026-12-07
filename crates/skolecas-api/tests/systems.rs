//! Likningssett med parametre: betingelser som for én likning (L5).

use skolecas_api::{CasMode, CasResult, Session};

fn run(input: &str) -> String {
    let mut s = Session::new();
    match s.cas_eval(1, input, CasMode::Exact) {
        CasResult::Ok { row } => match (row.output, row.error) {
            (Some(o), _) => o.text,
            (None, error) => format!("FEIL {}", error.map(|e| e.message).unwrap_or_default()),
        },
        CasResult::Error { error, .. } => format!("FEIL {}", error.message),
    }
}

#[test]
fn parameter_in_denominator_gives_condition_two_unknowns() {
    assert_eq!(
        run("Løs(a x + y = 2, x - y = 0; x, y)"),
        "{{x = 2/(a + 1), y = 2/(a + 1)} når a ≠ -1, {} når a = -1}"
    );
    assert_eq!(run("Løs(a x + y = 2, x - y = 0)"), run("Løs(a x + y = 2, x - y = 0; x, y)"));
    assert_eq!(
        run("Løs(a x + 2 y = 1, 3 x + 4 y = a; x, y)"),
        "{{x = (-a + 2)/(2*a - 3), y = (a^2/2 - 3/2)/(2*a - 3)} når a ≠ 3/2, {} når a = 3/2}"
    );
}

#[test]
fn three_unknowns_use_the_determinant() {
    // Determinanten er (a + 2)(a − 1)²: ved a = 1 er løsningen ikke entydig (fri y og z), ved
    // a = −2 finnes ingen.
    assert_eq!(
        run("Løs(a x + y + z = 1, x + a y + z = 1, x + y + a z = 1; x, y, z)"),
        "{{x = 1/(a + 2), y = 1/(a + 2), z = 1/(a + 2)} når a ≠ -2 og a ≠ 1, \
         x = -y - z + 1 når a = 1, {} når a = -2}"
    );
}

#[test]
fn parameter_in_an_equation_denominator() {
    assert_eq!(
        run("Løs(x/a + y = 2, x - y = 0; x, y)"),
        "{{x = 2*a/(a + 1), y = 2*a/(a + 1)} når a ≠ 0 og a ≠ -1, {} når a = -1}"
    );
}

#[test]
fn parameters_that_never_give_an_exception_have_no_condition() {
    assert_eq!(run("Løs(x + y = 2, x - y = 0)"), "{{x = 1, y = 1}}");
    assert_eq!(run("Løs(2 x + y = a, x - y = 0; x, y)"), "{{x = a/3, y = a/3}}");
    assert_eq!(
        run("Løs(x + y + z = 6, x - y = a, y + z = 4; x, y, z)"),
        "{{x = 2, y = -a + 2, z = a + 2}}"
    );
}

#[test]
fn nonlinear_systems_keep_their_conditions() {
    assert_eq!(run("Løs(a x = a, y = 1; x, y)"), "{{x = 1, y = 1} når a ≠ 0, y = 1 når a = 0}");
    assert!(run("Løs(x y = a, x + y = 3; x, y)").contains("a ≤ 9/4"));
}

#[test]
fn parameter_dependent_consistency_gives_the_cases() {
    // Nullraden `0 = 2 − a`: løsning bare for a = 2; den frie ukjente er den siste (y).
    assert_eq!(run("Løs(x + y = 2, x + y = a; x, y)"), "{x = -y + 2 når a = 2, {} når a ≠ 2}");
    // Rekkefølgen etter `;` avgjør hvilken ukjent som er fri.
    assert_eq!(run("Løs(x + y = 2, x + y = a; y, x)"), "{y = -x + 2 når a = 2, {} når a ≠ 2}");
    // En nullrad uten løsning for noen parameter: bare `{}`.
    assert_eq!(run("Løs(x + y = 1, x + y = 2)"), "{}");
}

#[test]
fn several_parameters_give_conjunctions() {
    assert_eq!(run("Løs(x + y = a, x + y = b; x, y)"), "{x = b - y når a = b, {} når a ≠ b}");
    // Tilfellene overlapper ikke: `a ≠ b` er med når b skilles ut.
    assert_eq!(
        run("Løs(a x + b y = 1, x + y = 2; x, y)"),
        "{{x = (-2*b + 1)/(a - b), y = (2*a - 1)/(a - b)} når a ≠ b, \
         x = -y + 2 når a = 1/2 og b = 1/2, {} når a = b og b ≠ 1/2}"
    );
}

#[test]
fn cases_show_in_latex() {
    let mut s = Session::new();
    let CasResult::Ok { row } = s.cas_eval(1, "Løs(x + y = 2, x + y = a; x, y)", CasMode::Exact)
    else {
        panic!("feil")
    };
    let latex = row.output.unwrap().latex;
    // Ett tilfelle per rad i en klamme.
    assert_eq!(
        latex,
        r"\begin{cases} x = -y + 2 & \text{når } a = 2 \\ \left\{\right\} & \text{når } a \neq 2 \end{cases}"
    );
}

#[test]
fn a_set_where_every_unknown_is_free_for_one_value() {
    assert_eq!(
        run("Løs(a x = 0, a y = 0; x, y)"),
        "{{x = 0, y = 0} når a ≠ 0, x, y ∈ ℝ når a = 0}"
    );
}

fn input_latex(input: &str) -> String {
    let mut s = Session::new();
    match s.cas_eval(1, input, CasMode::Exact) {
        CasResult::Ok { row } => row.input_latex,
        CasResult::Error { .. } => String::new(),
    }
}

#[test]
fn equation_sets_show_a_brace_with_one_equation_per_line() {
    assert_eq!(
        input_latex("Løs(a x + y = 2, x - y = 0; x, y)"),
        r"\text{Løs}\left(\begin{cases} a x + y = 2 \\ x - y = 0 \end{cases}; x, y\right)"
    );
    // Betingelsen i settet står på egen linje.
    let with_condition = input_latex("Løs(sin(x) = 1/2, 0 <= x <= 2π)");
    assert!(with_condition.contains(r"\\ 0"), "{with_condition}");
    // En enkelt likning er uendret.
    assert!(!input_latex("Løs(x^2 = 4)").contains("cases"));
}
