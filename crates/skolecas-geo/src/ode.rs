//! Numeriske differensiallikninger i grafikken: `NLøsODE(y' = f(x, y); x0, y0)` er
//! løsningskurven gjennom et punkt, `Retningsfelt(y' = f(x, y))` feltet av stigninger. Begge er
//! samplede kurver; numerikken ligger i `skolecas-num`. `NLøsODE` med sluttverdi er et sted
//! (`GeoValue::Locus`), regnet ut av foreldrene og koblet på gjennom [`crate::paths`].

use skolecas_expr::msg;
use std::collections::BTreeSet;

use skolecas_expr::commands::{self, OdeOp, Op, Owner};
use skolecas_expr::{BinaryOp, BindVar, Env, Expr, eval_f64};
use skolecas_num::{Effort, Polyline, Viewport, slope_field, solve_ivp, solve_path};

use crate::construction::State;
use crate::expression::{self, Checked, GeoEnv, invalid};
use crate::{GeoError, ObjectKind, Point2};

/// Kommandoen med dette navnet.
fn command(name: &str) -> Option<OdeOp> {
    match commands::find(Owner::NumericOde, name)?.op {
        Op::NumericOde(op) => Some(op),
        _ => None,
    }
}

/// Er uttrykket en av kommandoene?
pub(crate) fn is_call(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { name, .. } if command(name).is_some())
}

/// Er uttrykket et retningsfelt?
pub(crate) fn is_field(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { name, .. } if command(name) == Some(OdeOp::SlopeField))
}

/// Høyresiden `f` og navnene på de to variablene i den.
struct Slope<'a> {
    body: &'a Expr,
    x: String,
    y: String,
}

/// Hva som tegnes.
enum Task {
    /// Løsningen gjennom `(x0, y0)`, til `to` eller over hele utsnittet.
    Solution {
        x0: Expr,
        y0: Expr,
        to: Option<Expr>,
    },
    Field {
        columns: Option<Expr>,
    },
}

struct Parts<'a> {
    slope: Slope<'a>,
    task: Task,
}

/// `y' = x - y`, `dN/dt = 0.2 N` eller bare uttrykket i `x` og `y`.
fn slope(expr: &Expr) -> Option<Slope<'_>> {
    let plain = |body| Some(Slope { body, x: "x".to_owned(), y: "y".to_owned() });
    let Expr::Equation { lhs, rhs } = expr else {
        return match expr {
            Expr::Assign { .. } | Expr::Relation { .. } | Expr::List(_) => None,
            other => plain(other),
        };
    };
    let (name, variable) = match &**lhs {
        Expr::Symbol(s) => (s, None),
        Expr::Call { name, args } => match args.as_slice() {
            [Expr::Symbol(v)] => (name, Some(v)),
            _ => return None,
        },
        _ => return None,
    };
    let dependent = name.strip_suffix('\'').filter(|d| !d.ends_with('\''))?;
    let x = match variable {
        Some(v) => v.clone(),
        None => {
            let free = rhs.free_symbols();
            let time = !free.contains("x") && free.contains("t") && dependent != "t";
            if time { "t".to_owned() } else { "x".to_owned() }
        }
    };
    (x != dependent).then(|| Slope { body: rhs, x, y: dependent.to_owned() })
}

/// Et punkt skrevet rett ut eller navnet på et punkt.
fn point(state: &State, expr: &Expr) -> Option<(Expr, Expr)> {
    match expr {
        Expr::Tuple(v) if v.len() == 2 => Some((v[0].clone(), v[1].clone())),
        Expr::Symbol(name) if state.by_name(name).is_ok_and(|o| o.kind == ObjectKind::Point) => {
            let coordinate = |c: &str| Expr::call(c, vec![expr.clone()]);
            Some((coordinate("x"), coordinate("y")))
        }
        _ => None,
    }
}

/// Startbetingelsen `y(0) = 1`.
fn condition(expr: &Expr, dependent: &str) -> Option<(Expr, Expr)> {
    let Expr::Equation { lhs, rhs } = expr else { return None };
    let at = match &**lhs {
        Expr::Call { name, args } if name == dependent && args.len() == 1 => &args[0],
        Expr::Binary { op: BinaryOp::Mul, lhs, rhs } if matches!(&**lhs, Expr::Symbol(s) if s == dependent) => {
            rhs
        }
        _ => return None,
    };
    Some((at.clone(), (**rhs).clone()))
}

fn parts<'a>(state: &State, expr: &'a Expr) -> Result<Parts<'a>, GeoError> {
    let form = if is_field(expr) { msg!("ode.fieldForm") } else { msg!("ode.solveForm") };
    let wrong = || invalid(form.clone());
    let Expr::Call { args, .. } = expr else { return Err(wrong()) };
    let (first, rest) = args.split_first().ok_or_else(wrong)?;
    let slope = slope(first).ok_or_else(wrong)?;
    let task = if is_field(expr) {
        match rest {
            [] => Task::Field { columns: None },
            [n] => Task::Field { columns: Some(n.clone()) },
            _ => return Err(wrong()),
        }
    } else {
        let start = rest.first().and_then(|a| point(state, a).or_else(|| condition(a, &slope.y)));
        let ((x0, y0), to) = match (start, rest) {
            (Some(start), [_]) => (start, None),
            (Some(start), [_, to]) => (start, Some(to.clone())),
            (None, [x0, y0]) => ((x0.clone(), y0.clone()), None),
            (None, [x0, y0, to]) => ((x0.clone(), y0.clone()), Some(to.clone())),
            _ => return Err(wrong()),
        };
        Task::Solution { x0, y0, to }
    };
    Ok(Parts { slope, task })
}

impl Task {
    fn numbers(&self) -> Vec<&Expr> {
        match self {
            Task::Solution { x0, y0, to } => [x0, y0].into_iter().chain(to).collect(),
            Task::Field { columns } => columns.iter().collect(),
        }
    }
}

/// Typesjekken: variablene i `f` er bundet, alt annet må være objekter som finnes.
pub(crate) fn check(state: &State, expr: &Expr) -> Result<Checked, GeoError> {
    let Parts { slope, task } = parts(state, expr)?;
    let mut parents = BTreeSet::new();
    let bound = [slope.x.clone(), slope.y.clone()];
    expression::walk(state, slope.body, &bound, &mut parents)?;
    for number in task.numbers() {
        expression::walk(state, number, &[], &mut parents)?;
    }
    Ok(Checked { kind: ObjectKind::Curve, parents: parents.into_iter().collect() })
}

/// Navnene uttrykket viser til; de udefinerte blir glidere.
pub(crate) fn free_names(expr: &Expr) -> Option<BTreeSet<String>> {
    if !is_call(expr) {
        return None;
    }
    let Expr::Call { args, .. } = expr else { return None };
    let (first, rest) = args.split_first()?;
    let slope = slope(first)?;
    let mut names = slope.body.free_symbols();
    names.remove(&slope.x);
    names.remove(&slope.y);
    for a in rest {
        match a {
            // `y(0) = 1`: bare tallene.
            Expr::Equation { lhs, rhs } => {
                if let Expr::Call { args, .. } = &**lhs {
                    args.iter().for_each(|a| names.extend(a.free_symbols()));
                } else if let Expr::Binary { rhs: at, .. } = &**lhs {
                    names.extend(at.free_symbols());
                }
                names.extend(rhs.free_symbols());
            }
            other => names.extend(other.free_symbols()),
        }
    }
    Some(names)
}

fn number(env: &GeoEnv<'_>, expr: &Expr) -> Option<f64> {
    eval_f64(expr, env).ok().filter(|v| v.is_finite())
}

fn function<'a>(slope: &'a Slope<'a>, env: &'a GeoEnv<'a>) -> impl Fn(f64, f64) -> f64 + 'a {
    move |x, y| {
        let with_x = BindVar { name: &slope.x, value: x, parent: env };
        let both = BindVar { name: &slope.y, value: y, parent: &with_x };
        eval_f64(slope.body, &both as &dyn Env).unwrap_or(f64::NAN)
    }
}

/// Parameterområdet til kurven, eller `None` når startverdiene ikke er tall. Uten sluttverdi er
/// begge tallene startverdien.
pub(crate) fn range(env: &GeoEnv<'_>, expr: &Expr) -> Option<(f64, f64)> {
    match parts(env.state(), expr).ok()?.task {
        Task::Field { .. } => Some((0.0, 0.0)),
        Task::Solution { x0, y0, to } => {
            number(env, &y0)?;
            let from = number(env, &x0)?;
            let to = match to {
                Some(to) => number(env, &to)?,
                None => from,
            };
            Some((from, to))
        }
    }
}

/// Polylinjene i utsnittet.
pub(crate) fn curves(state: &State, expr: &Expr, view: &Viewport) -> Vec<Polyline> {
    let Ok(Parts { slope, task }) = parts(state, expr) else { return Vec::new() };
    let env = GeoEnv::new(state);
    let f = function(&slope, &env);
    match task {
        Task::Field { columns } => {
            let columns = columns.and_then(|n| number(&env, &n));
            slope_field(&f, view, columns)
        }
        Task::Solution { x0, y0, to } => {
            let (Some(x0), Some(y0)) = (number(&env, &x0), number(&env, &y0)) else {
                return Vec::new();
            };
            let bounds = (view.ymin, view.ymax);
            // Med sluttverdi er løsningen et sted, regnet ut av [`path`], ikke av utsnittet.
            if to.is_some() {
                return Vec::new();
            }
            // Gjennom hele utsnittet, i begge retninger fra startpunktet.
            let right = view.xmax.max(x0);
            let left = view.xmin.min(x0);
            let mut line = solve_ivp(&f, (x0, y0), left, bounds);
            line.reverse();
            line.extend(solve_ivp(&f, (x0, y0), right, bounds).into_iter().skip(1));
            if line.len() > 1 { vec![line] } else { Vec::new() }
        }
    }
}

/// Har uttrykket en sluttverdi (`NLøsODE(y' = f; x0, y0, x1)`)? Da er løsningen et sted
/// (`ObjectKind::Locus`) som [`path`] regner ut, ellers en kurve som samples over utsnittet.
pub(crate) fn ends(state: &State, expr: &Expr) -> bool {
    is_call(expr)
        && !is_field(expr)
        && matches!(parts(state, expr), Ok(Parts { task: Task::Solution { to: Some(_), .. }, .. }))
}

/// Løsningen med sluttverdi som grener av punkter, uavhengig av utsnittet. `None` når startverdiene
/// eller sluttverdien ikke er tall nå, eller løsningen ikke har mer enn startpunktet.
pub(crate) fn path(state: &State, expr: &Expr, effort: Effort) -> Option<Vec<Vec<Point2>>> {
    let Parts { slope, task: Task::Solution { x0, y0, to: Some(to) } } = parts(state, expr).ok()?
    else {
        return None;
    };
    let env = GeoEnv::new(state);
    let (x0, y0, to) = (number(&env, &x0)?, number(&env, &y0)?, number(&env, &to)?);
    let line = solve_path(&function(&slope, &env), (x0, y0), to, effort);
    (line.len() > 1).then(|| vec![line.into_iter().map(|(x, y)| Point2::new(x, y)).collect()])
}

/// Avstanden fra `p` til løsningskurven, når den er innenfor `tolerance`. Feltet kan ikke pekes
/// på; det ville tatt alle klikk.
pub(crate) fn distance(state: &State, expr: &Expr, p: Point2, tolerance: f64) -> Option<f64> {
    if is_field(expr) {
        return None;
    }
    let reach = tolerance * 200.0;
    let view = Viewport {
        xmin: p.x - tolerance,
        xmax: p.x + tolerance,
        ymin: p.y - reach,
        ymax: p.y + reach,
        px_width: 100.0,
        px_height: 100.0,
    };
    curves(state, expr, &view)
        .iter()
        .flat_map(|line| line.windows(2))
        .map(|pair| {
            let ends = pair.iter().map(|&(x, y)| Point2::new(x, y)).collect::<Vec<_>>();
            crate::geom::segment(ends[0], ends[1]).distance(p)
        })
        .min_by(f64::total_cmp)
        .filter(|d| *d <= tolerance)
}
