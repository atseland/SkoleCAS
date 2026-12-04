//! Gjenkjenning av 3D-objekter i det brukeren har skrevet.

use std::collections::BTreeSet;

use skolecas_expr::commands::{self, Owner};
use skolecas_expr::{BinaryOp, Env, EvalError, Expr, UnaryOp, eval_f64, is_builtin_function};

use crate::env::Bound;
use crate::{Plane, Point3, Vec3};

const SPACE: [&str; 3] = ["x", "y", "z"];

/// Et gjenkjent 3D-objekt. Uttrykkene beholdes så objektet kan regnes ut på nytt når glidere
/// endres; klassifiseringen bør da også gjøres på nytt (et plan har tallkoeffisienter).
#[derive(Debug, Clone, PartialEq)]
pub struct Input3 {
    pub name: Option<String>,
    pub kind: Kind3,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind3 {
    /// `(1, 2, 3)`: punkt eller vektor (det avgjør kalleren, f.eks. av navnet).
    Point([Expr; 3]),
    /// Likning av første grad i x, y, z (også `z = 3` og `z = x + y`), med verdiene fra miljøet.
    Plane(Plane),
    /// `z = f(x, y)` og `f(x, y) = …`. `vars` går langs x- og y-aksen.
    FunctionSurface { z: Expr, vars: [String; 2] },
    /// Andre likninger i x, y, z, som `F = 0`.
    ImplicitSurface(Expr),
    /// `(cos t, sin t, t)` eller `Curve(…, t, a, b)`.
    ParametricCurve { components: [Expr; 3], param: String, range: Option<[Expr; 2]> },
    /// `(u, v, u^2 + v^2)` eller `Surface(…, u, a, b, v, c, d)`.
    ParametricSurface { components: [Expr; 3], params: [String; 2], ranges: Option<[[Expr; 2]; 2]> },
}

/// Hva slags 3D-objekt uttrykket beskriver, eller `None` hvis det ikke er noe 3D-objekt eller har
/// ukjente navn. Navn `env` har en verdi for (glidere) regnes som tall, ikke som parametre.
pub fn classify(expr: &Expr, env: &dyn Env) -> Option<Input3> {
    classify_with(expr, env, &Expr::clone)
}

/// Som [`classify`], når `env` har brukerdefinerte funksjoner: `written_out` setter dem inn i et
/// uttrykk, så en likning som ikke kan være et plan, avsløres av oppbygningen.
pub fn classify_with(
    expr: &Expr,
    env: &dyn Env,
    written_out: &dyn Fn(&Expr) -> Expr,
) -> Option<Input3> {
    let (name, kind) = match expr {
        Expr::Assign { name, params: Some(params), value } => {
            (Some(name.clone()), classify_function(params, value, env)?)
        }
        Expr::Assign { name, params: None, value } => {
            (Some(name.clone()), classify_with(value, env, written_out)?.kind)
        }
        Expr::Equation { lhs, rhs } => (None, classify_equation(lhs, rhs, env, written_out)?),
        Expr::Tuple(items) => (None, classify_tuple(items, env)?),
        Expr::Call { name, args } if is_command(name) => (None, classify_command(name, args, env)?),
        other => {
            let free = unknown_symbols(other, env, &SPACE);
            let used = other.free_symbols();
            let both = used.contains("x") && used.contains("y") && !used.contains("z");
            if !is_scalar(other) || !free.is_empty() || !both {
                return None;
            }
            (None, Kind3::FunctionSurface { z: other.clone(), vars: ["x".into(), "y".into()] })
        }
    };
    Some(Input3 { name, kind })
}

/// Regner ut koordinatene til et punkt eller en vektor.
pub fn eval_point(components: &[Expr; 3], env: &dyn Env) -> Result<Point3, EvalError> {
    Ok(Vec3::new(
        eval_f64(&components[0], env)?,
        eval_f64(&components[1], env)?,
        eval_f64(&components[2], env)?,
    ))
}

fn triple(expr: &Expr) -> Option<[Expr; 3]> {
    match expr {
        Expr::Tuple(items) => items.clone().try_into().ok(),
        _ => None,
    }
}

/// Symboler som verken har en verdi i miljøet eller står i `bound`. Argumentene til
/// objektfunksjoner (`x(A)`) teller ikke med.
fn unknown_symbols(expr: &Expr, env: &dyn Env, bound: &[&str]) -> BTreeSet<String> {
    fn walk(expr: &Expr, env: &dyn Env, bound: &[&str], out: &mut BTreeSet<String>) {
        match expr {
            Expr::Symbol(s) => {
                if !bound.contains(&s.as_str()) && env.var(s).is_none() {
                    out.insert(s.clone());
                }
            }
            Expr::Call { name, args } if env.call_expr(name, args).is_some() => {}
            other => {
                for child in other.children() {
                    walk(child, env, bound, out);
                }
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(expr, env, bound, &mut out);
    out
}

fn classify_function(params: &[String], value: &Expr, env: &dyn Env) -> Option<Kind3> {
    let names: Vec<&str> = params.iter().map(String::as_str).collect();
    if !unknown_symbols(value, env, &names).is_empty() {
        return None;
    }
    match (params, triple(value)) {
        ([t], Some(components)) => {
            Some(Kind3::ParametricCurve { components, param: t.clone(), range: None })
        }
        ([u, v], Some(components)) => Some(Kind3::ParametricSurface {
            components,
            params: [u.clone(), v.clone()],
            ranges: None,
        }),
        ([x, y], None) if is_scalar(value) => {
            Some(Kind3::FunctionSurface { z: value.clone(), vars: [x.clone(), y.clone()] })
        }
        _ => None,
    }
}

/// Kan uttrykket være en tallverdi (ikke en liste, likning, ulikhet eller logisk uttrykk)?
fn is_scalar(expr: &Expr) -> bool {
    !matches!(
        expr,
        Expr::Tuple(_)
            | Expr::Relation { .. }
            | Expr::Binary { op: BinaryOp::And | BinaryOp::Or, .. }
            | Expr::List(_)
            | Expr::Matrix(_)
            | Expr::Equation { .. }
            | Expr::Interval { .. }
            | Expr::Text(_)
            | Expr::Assign { .. }
    )
}

fn classify_equation(
    lhs: &Expr,
    rhs: &Expr,
    env: &dyn Env,
    written_out: &dyn Fn(&Expr) -> Expr,
) -> Option<Kind3> {
    let difference = Expr::binary(BinaryOp::Sub, lhs.clone(), rhs.clone());
    if !unknown_symbols(&difference, env, &SPACE).is_empty() {
        return None;
    }
    let used = difference.free_symbols();
    if !SPACE.iter().any(|s| used.contains(*s)) {
        return None;
    }
    match affine(&difference, &written_out(&difference), env) {
        Affine::Plane(plane) => return Some(Kind3::Plane(plane)),
        Affine::Constant => return None,
        Affine::No => {}
    }
    let is_z = |e: &Expr| matches!(e, Expr::Symbol(s) if s == "z");
    for (side, other) in [(lhs, rhs), (rhs, lhs)] {
        if is_z(side) && !other.free_symbols().contains("z") {
            return Some(Kind3::FunctionSurface {
                z: other.clone(),
                vars: ["x".into(), "y".into()],
            });
        }
    }
    Some(Kind3::ImplicitSurface(difference))
}

enum Affine {
    Plane(Plane),
    /// Uavhengig av x, y, z.
    Constant,
    No,
}

/// `(nevner x, y eller z, har en byggestein som ikke kan være lineær i dem)`.
///
/// Stikkprøver alene går utenom knekker og smale utslag (`max(x, -5000)`,
/// `exp(-100000(x - 0.5)^2)`), så uttrykket her bør ha brukerdefinerte funksjoner satt inn.
/// Polynomledd (som kan oppheve hverandre) og kall som ikke lot seg sette inn (den deriverte `f'`,
/// svært store eller dype definisjoner) avgjøres av prøvene alene; det kan de ta feil om.
fn shape(e: &Expr, env: &dyn Env) -> (bool, bool) {
    if let Expr::Symbol(s) = e {
        return (SPACE.contains(&s.as_str()), false);
    }
    let parts: Vec<(bool, bool)> = e.children().into_iter().map(|c| shape(c, env)).collect();
    let spatial = parts.iter().any(|p| p.0);
    let bent = parts.iter().any(|p| p.1)
        || spatial
            && match e {
                Expr::Call { name, .. } => is_builtin_function(name),
                Expr::Unary { op: UnaryOp::Factorial, .. } => true,
                Expr::Binary { op: BinaryOp::Div, .. } => parts[1].0,
                Expr::Binary { op: BinaryOp::Pow, rhs, .. } => {
                    parts[1].0 || !eval_f64(rhs, env).is_ok_and(|n| n >= 0.0 && n.fract() == 0.0)
                }
                _ => false,
            };
    (spatial, bent)
}

/// Avgjør om `f` er `ax + by + cz − d`. Har `written_out` (samme uttrykk med funksjonene satt inn)
/// [ikke-lineære byggesteiner](shape), er det ikke det; ellers leses koeffisientene av i origo og
/// enhetspunktene, og kontrolleres i spredte punkter i flere størrelsesordener.
fn affine(f: &Expr, written_out: &Expr, env: &dyn Env) -> Affine {
    if shape(written_out, env).1 {
        return Affine::No;
    }
    let mut bound = Bound { names: SPACE, values: [0.0; 3], parent: env };
    let mut at = |p: [f64; 3]| {
        bound.values = p;
        eval_f64(f, &bound).ok().filter(|v| v.is_finite())
    };
    let (Some(f0), Some(fx), Some(fy), Some(fz)) =
        (at([0.0, 0.0, 0.0]), at([1.0, 0.0, 0.0]), at([0.0, 1.0, 0.0]), at([0.0, 0.0, 1.0]))
    else {
        return Affine::No;
    };
    let c = [fx - f0, fy - f0, fz - f0];
    const PROBES: [[f64; 3]; 10] = [
        [-1.0, -1.0, -1.0],
        [0.3719, -0.8243, 0.5561],
        [-2.7133, 1.9071, 3.1417],
        [5.0829, 4.4417, -6.3301],
        [-7.9013, -6.1229, -2.2307],
        [37.113, -53.917, 41.771],
        [-91.337, 77.713, -63.119],
        [1013.7, 977.3, 1103.9],
        [-1201.1, -887.9, -1009.7],
        [0.0013, 0.0027, -0.0031],
    ];
    for p in PROBES {
        let Some(value) = at(p) else {
            return Affine::No;
        };
        let terms = [c[0] * p[0], c[1] * p[1], c[2] * p[2], f0];
        let scale = 1.0 + terms.iter().map(|t| t.abs()).sum::<f64>();
        if (value - terms.iter().sum::<f64>()).abs() > 1e-8 * scale {
            return Affine::No;
        }
    }
    let largest = c.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    if largest <= 1e-12 * (1.0 + f0.abs()) {
        return Affine::Constant;
    }
    let [a, b, c] = c.map(|v| if v.abs() <= 1e-12 * largest { 0.0 } else { v });
    // `0.0 - f0` unngår −0.
    Plane::from_coefficients(a, b, c, 0.0 - f0).map_or(Affine::No, Affine::Plane)
}

fn classify_tuple(items: &[Expr], env: &dyn Env) -> Option<Kind3> {
    let components: [Expr; 3] = items.to_vec().try_into().ok()?;
    if !components.iter().all(is_scalar) {
        return None;
    }
    let mut free = BTreeSet::new();
    for c in &components {
        free.extend(unknown_symbols(c, env, &[]));
    }
    let mut free = free.into_iter();
    match (free.next(), free.next(), free.next()) {
        (None, _, _) => Some(Kind3::Point(components)),
        (Some(t), None, _) => Some(Kind3::ParametricCurve { components, param: t, range: None }),
        (Some(u), Some(v), None) => {
            Some(Kind3::ParametricSurface { components, params: [u, v], ranges: None })
        }
        _ => None,
    }
}

fn is_command(name: &str) -> bool {
    is_curve(name) || is_surface(name)
}

fn is_curve(name: &str) -> bool {
    commands::find(Owner::Curve, name).is_some()
}

fn is_surface(name: &str) -> bool {
    commands::find(Owner::Surface, name).is_some()
}

fn classify_command(name: &str, args: &[Expr], env: &dyn Env) -> Option<Kind3> {
    let symbol = |e: &Expr| match e {
        Expr::Symbol(s) => Some(s.clone()),
        _ => None,
    };
    let checked = |components: &[Expr; 3], names: &[&str]| {
        components.iter().all(|c| unknown_symbols(c, env, names).is_empty())
    };
    match args {
        [value, t, a, b] if is_curve(name) => {
            let (components, param) = (triple(value)?, symbol(t)?);
            checked(&components, &[&param]).then(|| Kind3::ParametricCurve {
                components,
                param,
                range: Some([a.clone(), b.clone()]),
            })
        }
        [value, u, a, b, v, c, d] if is_surface(name) => {
            let (components, u, v) = (triple(value)?, symbol(u)?, symbol(v)?);
            (u != v && checked(&components, &[&u, &v])).then(|| Kind3::ParametricSurface {
                components,
                params: [u, v],
                ranges: Some([[a.clone(), b.clone()], [c.clone(), d.clone()]]),
            })
        }
        _ => None,
    }
}
