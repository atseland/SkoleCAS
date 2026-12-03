//! Egenskapstester for algoritmene det bare skal finnes én av (CAS-9, CAS-16, CAS-18):
//! delbrøkoppspaltingen, eliminasjonen og numerikken i `skolecas-num`.

mod oracle;

use oracle::{Rng, Vals, ev, p};
use skolecas_cas::{Mode, Solution, eval_command};
use skolecas_expr::{EmptyEnv, Expr, to_text};

fn command(text: &str) -> skolecas_cas::Result<Expr> {
    let Expr::Call { name, args } = p(text) else { panic!("ikke en kommando: {text}") };
    eval_command(&name, &args, Mode::Exact)
}

fn pick<'a>(rng: &mut Rng, list: &[&'a str]) -> &'a str {
    list[rng.below(list.len() as u64) as usize]
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * (1.0 + a.abs().max(b.abs()))
}

/// Prøvepunkter utenfor nullpunktene til faktorene under.
const POINTS: [f64; 7] = [-5.37, -2.71, -0.93, 0.17, 0.83, 3.19, 7.77];

fn rational_function(rng: &mut Rng, factors: &[&str]) -> String {
    let denominator: Vec<String> = (0..1 + rng.below(3))
        .map(|_| format!("{}^{}", pick(rng, factors), 1 + rng.below(2)))
        .collect();
    let numerator: Vec<String> =
        (0..1 + rng.below(4)).map(|k| format!("({})*x^{k}", rng.below(11) as i64 - 5)).collect();
    format!("({})/({})", numerator.join(" + "), denominator.join("*"))
}

#[test]
fn partial_fractions_add_up_to_the_input() {
    const FACTORS: [&str; 8] = [
        "x",
        "(x - 1)",
        "(x + 2)",
        "(2x - 1)",
        "(x^2 + 1)",
        "(x^2 + x + 1)",
        "(x^2 - 2)",
        "(x - 4)",
    ];
    let mut rng = Rng(21);
    let mut split = 0;
    for _ in 0..250 {
        let input = rational_function(&mut rng, &FACTORS);
        let Ok(output) = command(&format!("Delbrøk({input})")) else { continue };
        split += 1;
        let f = p(&input);
        for x in POINTS {
            let v = Vals::one("x", x);
            let (a, b) = (ev(&f, &v), ev(&output, &v));
            assert!(close(a, b, 1e-8), "{input} → {} i {x}: {a} mot {b}", to_text(&output));
        }
    }
    assert!(split > 150, "{split}");
}

#[test]
fn integrals_of_rational_functions_differentiate_back() {
    // Gjentatte andregradsfaktorer har ingen regel, så de er ikke med.
    const FACTORS: [&str; 5] = ["x", "(x - 1)", "(x + 2)", "(2x - 1)", "(x - 4)"];
    let mut rng = Rng(23);
    let mut found = 0;
    for _ in 0..150 {
        let mut input = rational_function(&mut rng, &FACTORS);
        if rng.below(2) == 0 {
            let quadratic = pick(&mut rng, &["x^2 + 1", "x^2 + x + 1", "x^2 - 2", "2x^2 + 3"]);
            input = format!("{input} + (x + 3)/({quadratic})");
        }
        let Ok(primitive) = command(&format!("Integral({input}, x)")) else { continue };
        found += 1;
        let f = p(&input);
        for x in POINTS {
            let h = 1e-5;
            let at = |x: f64| ev(&primitive, &Vals::one("x", x));
            let slope = (at(x - 2.0 * h) - 8.0 * at(x - h) + 8.0 * at(x + h) - at(x + 2.0 * h))
                / (12.0 * h);
            let want = ev(&f, &Vals::one("x", x));
            if slope.is_finite() {
                assert!(close(slope, want, 1e-4), "{input}: {slope} mot {want} i {x}");
            }
        }
    }
    assert!(found > 100, "{found}");
}

#[test]
fn symbolic_linear_systems_satisfy_their_equations() {
    const COEFFICIENTS: [&str; 8] = ["0", "1", "-2", "(1/3)", "a", "b", "pi", "sqrt(2)"];
    let mut rng = Rng(29);
    let mut solved = 0;
    for _ in 0..200 {
        let n = 2 + rng.below(2) as usize;
        let vars = &["x", "y", "z"][..n];
        let equations: Vec<String> = (0..n)
            .map(|_| {
                let left: Vec<String> =
                    vars.iter().map(|v| format!("{}*{v}", pick(&mut rng, &COEFFICIENTS))).collect();
                format!("{} = {}", left.join(" + "), pick(&mut rng, &COEFFICIENTS))
            })
            .collect();
        let input = p(&format!("{{{}}}", equations.join(", ")));
        let names: Vec<String> = vars.iter().map(|v| (*v).to_owned()).collect();
        let Ok(solutions) = skolecas_cas::solve(&input, &names) else { continue };
        for solution in &solutions {
            let Solution::Values { values, .. } = solution else { continue };
            solved += 1;
            // Parametre og frie ukjente får tilfeldige verdier.
            let mut v = Vals(vec![("a".into(), 1.7), ("b".into(), -2.3)]);
            for (k, name) in vars.iter().enumerate() {
                v = v.with(name, 0.41 + k as f64);
            }
            for (name, value) in values {
                let x = ev(value, &v);
                v = v.with(name, x);
            }
            for equation in &equations {
                let Expr::Equation { lhs, rhs } = p(equation) else { unreachable!() };
                let (l, r) = (ev(&lhs, &v), ev(&rhs, &v));
                assert!(close(l, r, 1e-8), "{equations:?}: {equation} gir {l} mot {r}");
            }
        }
    }
    assert!(solved > 80, "{solved}");
}

/// De to søkene i num (grafens og motorens) skal finne de samme røttene i greie tilfeller.
#[test]
fn both_root_searches_agree_on_well_behaved_functions() {
    let mut rng = Rng(31);
    for _ in 0..150 {
        let mut roots: Vec<i64> = (0..1 + rng.below(3)).map(|_| rng.below(17) as i64 - 8).collect();
        roots.sort_unstable();
        roots.dedup();
        let factors: Vec<String> = roots.iter().map(|r| format!("(x - ({r}) - 0.25)")).collect();
        let positive = pick(&mut rng, &["1", "(x^2 + 1)", "exp(x/9)", "(2 + cos(x))"]);
        let text = format!("{}*{positive}", factors.join("*"));
        let f = p(&text);
        let want: Vec<f64> = roots.iter().map(|&r| r as f64 + 0.25).collect();
        let graph = skolecas_num::roots_checked(&f, "x", &EmptyEnv, -10.0, 10.5);
        let motor: Vec<f64> = skolecas_cas::nsolve_interval(&f, "x", -10.0, 10.5)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
            .iter()
            .map(|s| match s {
                Solution::Values { values, .. } => ev(&values[0].1, &Vals::default()),
                other => panic!("{text}: {other:?}"),
            })
            .collect();
        assert!(graph.complete, "{text}");
        for found in [&graph.points, &motor] {
            assert_eq!(found.len(), want.len(), "{text}: {found:?}");
            assert!(found.iter().zip(&want).all(|(a, b)| close(*a, *b, 1e-8)), "{text}: {found:?}");
        }
    }
}

/// Et produkt har minst røttene til hver faktor, så sant de ligger i definisjonsmengden til hele
/// produktet.
#[test]
fn roots_of_a_product_include_the_roots_of_its_factors() {
    const LEFT: [&str; 6] = ["x + 1", "x - 2", "x^2 - 1/4", "2x - 7", "x", "x + 3"];
    const RIGHT: [&str; 8] = [
        "root(x, 2)",
        "root(x, 3)",
        "ln(x + 2)",
        "cot(x + 1/7)",
        "sec(x)",
        "csc(x + 1/3)",
        "sqrt(4 - x)",
        "1/(x - 2)",
    ];
    let solve = |text: &str| -> Option<Vec<f64>> {
        let e = p(text);
        let list = skolecas_cas::nsolve_interval(&e, "x", -4.0, 4.5).ok()?;
        Some(
            list.iter()
                .filter_map(|s| match s {
                    Solution::Values { values, .. } => Some(ev(&values[0].1, &Vals::default())),
                    _ => None,
                })
                .collect(),
        )
    };
    let mut checked = 0;
    for left in LEFT {
        for right in RIGHT {
            let (Some(factor), Some(product)) = (solve(left), solve(&format!("({left})*{right}")))
            else {
                continue;
            };
            for x in factor {
                let defined = ev(&p(right), &Vals::one("x", x)).is_finite();
                let found = product.iter().any(|y| close(*y, x, 1e-6));
                assert_eq!(found, defined, "({left})*{right} i {x}: {product:?}");
                checked += 1;
            }
        }
    }
    assert!(checked > 40, "{checked}");
}

/// Grafens integral og motorens skal være enige når begge svarer.
#[test]
fn both_integrators_agree() {
    let mut rng = Rng(37);
    let mut compared = 0;
    for _ in 0..80 {
        let c = rng.below(9) as i64 - 4;
        let g = pick(
            &mut rng,
            &[
                "exp(-(x - C)^2)",
                "sin(x^2 + C)",
                "1/(1 + (x - C)^4)",
                "abs(x - C/3)",
                "sqrt(x^2 + 5 + C)",
            ],
        )
        .replace('C', &format!("({c})"));
        let graph = skolecas_num::integrate(&p(&g), "x", &EmptyEnv, -3.0, 4.0);
        let Ok(motor) = command(&format!("Integral({g}, x, -3, 4)")) else { continue };
        assert!(graph.converged, "{g}: {graph:?}");
        let value = ev(&motor, &Vals::default());
        assert!(close(value, graph.value, 1e-8), "{g}: {value} mot {}", graph.value);
        compared += 1;
    }
    assert!(compared > 60, "{compared}");
}
