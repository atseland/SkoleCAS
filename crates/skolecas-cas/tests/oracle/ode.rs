//! Fasit for differensiallikninger: løsningen settes inn i likningen slik den ble skrevet, med
//! de deriverte regnet ut av differanser, og betingelsene kontrolleres i tallpunkter.

use skolecas_expr::{Expr, eval_f64, to_text};

use super::{Check, Rng, Vals};

/// En betingelse `y(at) = value` (`order` 0) eller `y'(at) = value` (`order` 1).
pub type Given = (u32, f64, f64);

/// Grenene i et svar: uttrykket for `y` og et eventuelt vilkår.
fn branches(answer: &Expr) -> Result<Vec<(Expr, Option<Expr>)>, String> {
    let one = |e: &Expr| -> Result<(Expr, Option<Expr>), String> {
        let (equation, condition) = match e {
            Expr::Call { name, args } if name == "Når" => (&args[0], args.get(1).cloned()),
            other => (other, None),
        };
        match equation {
            Expr::Equation { rhs, .. } => Ok(((**rhs).clone(), condition)),
            other => Err(format!("ikke en likning: {}", to_text(other))),
        }
    };
    match answer {
        Expr::List(items) => items.iter().map(one).collect(),
        other => Ok(vec![one(other)?]),
    }
}

/// Verdi, første og andre deriverte i `x`, bare der to skrittlengder er enige.
fn derivatives(y: &Expr, env: &Vals, var: &str, x: f64) -> Option<[f64; 3]> {
    let at =
        |t: f64| eval_f64(y, &env.with(var, t)).ok().filter(|v| v.is_finite() && v.abs() < 1e5);
    let with = |h: f64| -> Option<[f64; 3]> {
        let (a, b, c, d, e) = (at(x - 2.0 * h)?, at(x - h)?, at(x)?, at(x + h)?, at(x + 2.0 * h)?);
        let first = (-e + 8.0 * d - 8.0 * b + a) / (12.0 * h);
        let second = (-e + 16.0 * d - 30.0 * c + 16.0 * b - a) / (12.0 * h * h);
        Some([c, first, second])
    };
    let (coarse, fine) = (with(2e-3)?, with(1e-3)?);
    let agree = |i: usize| (coarse[i] - fine[i]).abs() <= 1e-5 * (1.0 + fine[i].abs());
    (agree(1) && agree(2)).then_some(fine)
}

const CONSTANTS: [f64; 5] = [0.37, 1.9, -0.8, 3.1, -2.4];
const POINTS: [f64; 16] =
    [-3.3, -2.1, -1.4, -0.9, -0.55, -0.23, -0.06, 0.05, 0.17, 0.33, 0.61, 0.95, 1.3, 1.8, 2.6, 3.9];

/// Verdiene av parametre og konstanter i runde `round`.
fn environment(names: &[String], round: usize) -> Vals {
    Vals(
        names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), CONSTANTS[(i + round) % CONSTANTS.len()]))
            .collect(),
    )
}

/// Oppfyller `y` likningen i alle punkter der begge sider er definert? Gir antall punkter.
fn satisfies(
    equation: &Expr,
    y: &Expr,
    condition: Option<&Expr>,
    var: &str,
    dep: &str,
    env: &Vals,
) -> Result<usize, String> {
    // `y' = 2y` skrevet øverst leses som en tilordning.
    let (lhs, rhs) = match equation {
        Expr::Equation { lhs, rhs } => ((**lhs).clone(), &**rhs),
        Expr::Assign { name, pieces, .. } => (Expr::symbol(name.clone()), &pieces[0].value),
        _ => return Err("ikke en likning".into()),
    };
    let mut checked = 0;
    for x in POINTS {
        let here = env.with(var, x);
        if let Some(Expr::Relation { lhs, .. }) = condition
            && !eval_f64(lhs, &here).is_ok_and(|v| v > 0.05)
        {
            continue;
        }
        let Some([v, first, second]) = derivatives(y, env, var, x) else { continue };
        let all =
            here.with(dep, v).with(&format!("{dep}'"), first).with(&format!("{dep}''"), second);
        let (Ok(l), Ok(r)) = (eval_f64(&lhs, &all), eval_f64(rhs, &all)) else { continue };
        if !l.is_finite() || !r.is_finite() {
            continue;
        }
        let scale = 1.0 + l.abs().max(r.abs()).max(v.abs()).max(first.abs()).max(second.abs());
        if (l - r).abs() > 3e-5 * scale {
            return Err(format!(
                "y = {} oppfyller ikke likningen i {var} = {x} ({l} mot {r}, {env:?})",
                to_text(y)
            ));
        }
        checked += 1;
    }
    Ok(checked)
}

/// Kontroller svaret på en differensiallikning med de oppgitte betingelsene. `constants` er
/// antall frie konstanter en generell løsning skal ha.
pub fn solution(
    equation: &Expr,
    var: &str,
    dep: &str,
    order: u32,
    given: &[Given],
    answer: &Expr,
) -> Check {
    let all = branches(answer)?;
    if all.is_empty() {
        return Err("tomt svar".into());
    }
    let constants: &[&str] = if order == 1 { &["C_1"] } else { &["C_1", "C_2"] };
    let mut total = 0;
    for (y, condition) in &all {
        let free: Vec<String> = y
            .free_symbols()
            .into_iter()
            .chain(equation.free_symbols())
            .filter(|s| s != var && !s.starts_with(dep))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        for round in 0..CONSTANTS.len() {
            let env = environment(&free, round);
            total += satisfies(equation, y, condition.as_ref(), var, dep, &env)?;
        }
        if !given.is_empty() {
            if constants.iter().any(|c| y.free_symbols().contains(*c)) {
                return Err(format!("konstanten er ikke bestemt: {}", to_text(y)));
            }
            let env = environment(&free, 0);
            for &(derivative, at, value) in given {
                let found = if derivative == 0 {
                    eval_f64(y, &env.with(var, at)).unwrap_or(f64::NAN)
                } else {
                    derivatives(y, &env, var, at).map_or(f64::NAN, |d| d[1])
                };
                if (found - value).abs() > 1e-5 * (1.0 + value.abs()) || found.is_nan() {
                    return Err(format!(
                        "y = {}: betingelse {derivative} i {at} gir {found}, ikke {value}",
                        to_text(y)
                    ));
                }
            }
        }
    }
    if total < 3 {
        return Err(format!("for få punkter å kontrollere: {}", to_text(answer)));
    }
    if given.is_empty() {
        general(&all[0].0, var, constants)?;
    }
    Ok(())
}

/// En generell løsning må virkelig avhenge av alle konstantene, uavhengig av hverandre.
fn general(y: &Expr, var: &str, constants: &[&str]) -> Check {
    let mut rng = Rng(7);
    let mut independent = 0;
    for _ in 0..40 {
        let mut env = Vals::default();
        for s in y.free_symbols() {
            env = env.with(&s, rng.uniform(0.2, 1.7));
        }
        let x = rng.uniform(0.1, 1.2);
        let column = |c: &str| -> Option<[f64; 2]> {
            let h = 1e-4;
            let base = env.0.iter().find(|(n, _)| n == c)?.1;
            let up = derivatives(y, &env.with(c, base + h), var, x)?;
            let down = derivatives(y, &env.with(c, base - h), var, x)?;
            Some([(up[0] - down[0]) / (2.0 * h), (up[1] - down[1]) / (2.0 * h)])
        };
        let found = match constants {
            [c] => column(c).map(|a| a[0].abs() > 1e-6),
            [c, d] => match (column(c), column(d)) {
                (Some(a), Some(b)) => Some((a[0] * b[1] - a[1] * b[0]).abs() > 1e-6),
                _ => None,
            },
            _ => None,
        };
        if found == Some(true) {
            independent += 1;
        }
    }
    if independent == 0 {
        return Err(format!("konstantene er ikke uavhengige i {}", to_text(y)));
    }
    Ok(())
}
