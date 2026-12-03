//! Symbolske uttrykk: CAS-kommandoer (`Deriver(f)`, `Løs(x^2 = 4)`), summer og følger, og
//! deriverte skrevet `f'(x)`.
//!
//! [`evaluate`] setter inn definisjonene fra et [`Lookup`] og lar `skolecas-cas` regne ut svaret.
//! Konstruksjonen bruker det for avhengige objekter (kommandoen lagres, svaret regnes ut på nytt
//! når noe endres), og CAS-visningen bruker det med sine egne definisjoner.

use std::collections::BTreeSet;

use skolecas_cas as cas;
use skolecas_expr::{
    BinaryOp, Constant, EmptyEnv, Env, Expr, UnaryOp, eval_f64, is_builtin_function,
};

use crate::angles;
use crate::command::is_command as is_geo_command;
use crate::construction::{State, literal};
use crate::expression::{self, GeoEnv};
// --- lists ---
use crate::{fit, lists, vectors};
// --- /lists ---
use crate::{Construction, Definition, GeoError, ObjectId, ObjectKind};

/// Dypeste kjede av definisjoner som settes inn i hverandre.
const MAX_DEPTH: u32 = 32;
/// Flere noder enn dette gir ikke et svar.
const MAX_NODES: usize = 5_000;
/// Flest ledd i en sum, et produkt eller en følge.
const MAX_TERMS: f64 = 1_000.0;
/// Gjeldende siffer i tall som hentes fra konstruerte objekter.
const DIGITS: usize = 12;

/// Det et navn står for.
#[derive(Debug, Clone, PartialEq)]
pub enum Binding {
    Function {
        params: Vec<String>,
        body: Expr,
    },
    /// Et uttrykk som kan vise til andre navn.
    Value(Expr),
    /// Navnet er et objekt som ikke kan regnes med symbolsk, eller som er udefinert.
    Unusable,
}

/// Definisjonene et uttrykk regnes ut mot.
pub trait Lookup {
    fn binding(&self, name: &str) -> Option<Binding>;

    /// Verdien av en målefunksjon (`x(A)`, `Distance(A, B)`).
    fn hook(&self, _name: &str, _args: &[Expr]) -> Option<Expr> {
        None
    }

    // --- lists ---
    /// Har brukeren gitt noe dette navnet? En cellereferanse som `R2` teller ikke.
    fn defines(&self, name: &str) -> bool {
        self.binding(name).is_some()
    }

    /// Står navnet for en liste?
    fn is_list(&self, name: &str) -> bool {
        matches!(self.binding(name), Some(Binding::Value(e)) if lists::looks_like_list(&e))
    }

    // --- matrix ---
    /// Står navnet for en matrise?
    fn is_matrix(&self, name: &str) -> bool {
        matches!(self.binding(name), Some(Binding::Value(Expr::Matrix(_))))
    }
    // --- /matrix ---

    /// Definisjonen bak navnet, slik den er skrevet.
    fn definition(&self, _name: &str) -> Option<Expr> {
        None
    }
    // --- /lists ---
}

/// Hva en kommando gjør, så langt det har betydning for variabler og typer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Solve,
    NumericSolve,
    Derivative,
    Integral,
    Substitute,
    /// Nullpunkter, ekstremalpunkter og vendepunkter.
    Analysis,
    Limit,
    Tangent,
    /// Forenkle, utvide, faktorisere og tilnærme.
    Rewrite,
    // --- ode ---
    /// `LøsODE`: den ukjente funksjonen og variabelen settes ikke inn.
    Ode,
}

fn family(name: &str) -> Option<Family> {
    if !cas::is_command(name) {
        return None;
    }
    Some(match name.to_lowercase().as_str() {
        "løs" | "los" | "solve" | "kløs" | "klos" | "csolve" => Family::Solve,
        "nløs" | "nlos" | "nsolve" => Family::NumericSolve,
        "deriver" | "derivert" | "derivative" => Family::Derivative,
        "integral" | "integrer" | "integrate" => Family::Integral,
        "substituer" | "substitute" => Family::Substitute,
        "nullpunkt" | "root" | "ekstremalpunkt" | "extremum" | "vendepunkt" | "inflectionpoint" => {
            Family::Analysis
        }
        "grense" | "grenseverdi" | "limit" => Family::Limit,
        // --- cas-matrices-series-growth-trig --- `Taylor(f, x, a, n)`: variabelen settes ikke inn.
        "taylor" | "taylorpolynom" | "taylorpolynomial" => Family::Integral,
        "tangent" => Family::Tangent,
        // --- ode ---
        "løsode" | "losode" | "solveode" => Family::Ode,
        _ => Family::Rewrite,
    })
}

// --- kommandonavn ---
/// Er uttrykket en løsning av en likning, `Løs(…)`, `NLøs(…)` eller `KLøs(…)`?
pub(crate) fn is_solution(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { name, .. }
        if matches!(family(name), Some(Family::Solve | Family::NumericSolve)))
}
// --- /kommandonavn ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Series {
    Sum,
    Product,
    Sequence,
}

const SERIES: &[(&str, Series)] = &[
    ("sum", Series::Sum),
    ("Sum", Series::Sum),
    ("Summer", Series::Sum),
    ("product", Series::Product),
    ("Product", Series::Product),
    ("Produkt", Series::Product),
    // --- cas-matrices-series-growth-trig ---
    ("Rekke", Series::Sum),
    ("Series", Series::Sum),
    // --- /cas-matrices-series-growth-trig ---
    ("Følge", Series::Sequence),
    ("Sequence", Series::Sequence),
];

/// Navnene på summer, produkter og følger.
pub(crate) fn series_names() -> impl Iterator<Item = &'static str> {
    SERIES.iter().map(|(n, _)| *n)
}

fn series(name: &str, args: &[Expr]) -> Option<Series> {
    let found = SERIES.iter().find(|(n, _)| *n == name)?.1;
    let most = if found == Series::Sequence { 5 } else { 4 };
    (4..=most).contains(&args.len()).then_some(found)
}

/// Løpevariabelen i en sum. `e` og `i` leses som konstanter av parseren, men er her vanlige navn.
fn series_variable(e: &Expr) -> Option<(String, Option<Constant>)> {
    match e {
        Expr::Symbol(s) => Some((s.clone(), None)),
        Expr::Constant(c @ Constant::E) => Some(("e".to_owned(), Some(*c))),
        Expr::Constant(c @ Constant::I) => Some(("i".to_owned(), Some(*c))),
        _ => None,
    }
}

/// Løpevariabelen og leddet, der konstanten med samme navn er byttet ut med variabelen.
fn series_body(args: &[Expr]) -> Option<(String, Expr)> {
    let (var, constant) = series_variable(&args[1])?;
    let body = match constant {
        Some(c) => rewrite(&args[0], &|e| {
            matches!(e, Expr::Constant(k) if *k == c).then(|| Expr::symbol(var.clone()))
        }),
        None => args[0].clone(),
    };
    Some((var, body))
}

/// Kopi av uttrykket der `f` får bytte ut noder; ellers beholdes de.
fn rewrite(expr: &Expr, f: &dyn Fn(&Expr) -> Option<Expr>) -> Expr {
    if let Some(new) = f(expr) {
        return new;
    }
    match map_children(expr, &mut |e| Ok::<_, std::convert::Infallible>(rewrite(e, f))) {
        Ok(out) => out,
        Err(never) => match never {},
    }
}

pub(crate) fn map_children<E>(
    expr: &Expr,
    f: &mut dyn FnMut(&Expr) -> Result<Expr, E>,
) -> Result<Expr, E> {
    let mut boxed = |e: &Expr| f(e).map(Box::new);
    Ok(match expr {
        Expr::Number(_) | Expr::Symbol(_) | Expr::Constant(_) | Expr::Text(_) => expr.clone(),
        Expr::Unary { op, expr } => Expr::Unary { op: *op, expr: boxed(expr)? },
        Expr::Binary { op, lhs, rhs } => {
            Expr::Binary { op: *op, lhs: boxed(lhs)?, rhs: boxed(rhs)? }
        }
        Expr::Equation { lhs, rhs } => Expr::Equation { lhs: boxed(lhs)?, rhs: boxed(rhs)? },
        Expr::Relation { op, lhs, rhs } => {
            Expr::Relation { op: *op, lhs: boxed(lhs)?, rhs: boxed(rhs)? }
        }
        Expr::Call { name, args } => {
            Expr::Call { name: name.clone(), args: args.iter().map(f).collect::<Result<_, _>>()? }
        }
        Expr::List(v) => Expr::List(v.iter().map(f).collect::<Result<_, _>>()?),
        Expr::Tuple(v) => Expr::Tuple(v.iter().map(f).collect::<Result<_, _>>()?),
        Expr::Assign { name, params, value } => {
            Expr::Assign { name: name.clone(), params: params.clone(), value: boxed(value)? }
        }
        Expr::Matrix(rows) => Expr::Matrix(
            rows.iter()
                .map(|r| r.iter().map(&mut *f).collect::<Result<Vec<_>, _>>())
                .collect::<Result<_, _>>()?,
        ),
        Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
            start: boxed(start)?,
            end: boxed(end)?,
            start_closed: *start_closed,
            end_closed: *end_closed,
        },
    })
}

fn substitute(expr: &Expr, values: &[(String, Expr)]) -> Expr {
    rewrite(expr, &|e| match e {
        Expr::Symbol(s) => values.iter().find(|(n, _)| n == s).map(|(_, v)| v.clone()),
        _ => None,
    })
}

fn size(expr: &Expr) -> usize {
    1 + expr.children().into_iter().map(size).sum::<usize>()
}

/// `f''` er funksjonen `f` derivert to ganger.
fn primed(name: &str) -> Option<(&str, u32)> {
    let base = name.trim_end_matches('\'');
    let order = name.len() - base.len();
    (order > 0 && !base.is_empty()).then_some((base, order as u32))
}

/// Definisjonen av den deriverte funksjonen `f'`, når `f` er en funksjon av én variabel og `f'`
/// ikke er definert selv.
fn derived_function(name: &str, lookup: &dyn Lookup) -> Option<(Vec<String>, Expr, u32)> {
    let (base, order) = primed(name)?;
    if lookup.binding(name).is_some() {
        return None;
    }
    match lookup.binding(base)? {
        Binding::Function { params, body } if params.len() == 1 => Some((params, body, order)),
        _ => None,
    }
}

fn is_command_call(name: &str, args: &[Expr], lookup: &dyn Lookup) -> bool {
    // --- lists --- `Sum(l)` av en liste er ikke CAS-summen.
    if fit::claims(name, args, lookup).is_some() {
        return true;
    }
    if series(name, args).is_none() && lists::claims(name, args, lookup).is_some() {
        return false;
    }
    // --- /lists ---
    series(name, args).is_some() || family(name).is_some() && lookup.binding(name).is_none()
}

/// Må uttrykket regnes ut av den symbolske motoren?
pub fn contains(expr: &Expr, lookup: &dyn Lookup) -> bool {
    // --- ode --- numeriske kurver regnes ut av grafikken, ikke av motoren.
    if crate::ode::is_call(expr) {
        return false;
    }
    let own = match expr {
        Expr::Call { name, args } => {
            is_command_call(name, args, lookup) || derived_function(name, lookup).is_some()
        }
        Expr::Symbol(name) => {
            derived_function(name, lookup).is_some()
                // --- matrix ---
                || crate::matrices::involves(expr, lookup)
        }
        // --- matrix ---
        _ => crate::matrices::involves(expr, lookup),
    };
    own || expr.children().into_iter().any(|c| contains(c, lookup))
}

fn symbols_in(e: &Expr) -> Vec<String> {
    match e {
        Expr::Symbol(s) => vec![s.clone()],
        Expr::Equation { lhs, .. } => symbols_in(lhs),
        Expr::Assign { name, .. } => vec![name.clone()],
        Expr::List(v) | Expr::Tuple(v) => v.iter().flat_map(symbols_in).collect(),
        _ => Vec::new(),
    }
}

/// Variablene kommandoen regner med; de settes ikke inn selv om navnet er definert.
fn command_variables(kind: Family, args: &[Expr], lookup: &dyn Lookup) -> BTreeSet<String> {
    // --- ode ---
    if kind == Family::Ode {
        return cas::ode_names(args).map_or_else(
            |_| BTreeSet::new(),
            |n| n.unknowns().into_iter().chain([n.independent.clone()]).collect(),
        );
    }
    // --- /ode ---
    let at = |i: usize| args.get(i).map(symbols_in).unwrap_or_default();
    let explicit = match (kind, args.len()) {
        (Family::Solve | Family::Derivative | Family::Analysis, 2) => at(1),
        // --- conditional-cas: Løs(likning, x, antakelse) ---
        (Family::Solve, 3..) => at(1),
        (Family::Derivative, 3) => at(1),
        (Family::NumericSolve, 2 | 4) => at(1),
        (Family::Integral, 2 | 4) => at(1),
        (Family::Substitute, 2 | 3) => at(1),
        (Family::Limit, 3) => at(1),
        _ => Vec::new(),
    };
    if !explicit.is_empty() {
        return explicit.into_iter().collect();
    }
    if matches!(kind, Family::Rewrite | Family::Substitute) {
        return BTreeSet::new();
    }
    // Uten oppgitt variabel: `x` hvis den står der, ellers det ene navnet som finnes.
    let Some(first) = args.first() else { return BTreeSet::new() };
    let free = first.free_symbols();
    if free.contains("x") {
        return BTreeSet::from(["x".to_owned()]);
    }
    let undefined: Vec<&String> = free
        .iter()
        .filter(|s| lookup.binding(s).is_none() && derived_function(s, lookup).is_none())
        .collect();
    match undefined.as_slice() {
        [] if free.len() == 1 && !matches!(first, Expr::Symbol(_)) => free
            .into_iter()
            .filter(|s| matches!(lookup.binding(s), Some(Binding::Value(_))))
            .collect(),
        [one] if !matches!(first, Expr::Symbol(_)) => BTreeSet::from([(*one).clone()]),
        _ => BTreeSet::new(),
    }
}

struct Evaluator<'a> {
    lookup: &'a dyn Lookup,
    /// Definisjoner satt inn så langt; stopper eksponentiell vekst.
    expansions: usize,
}

type Names = BTreeSet<String>;

impl Evaluator<'_> {
    fn binding(&mut self, name: &str, depth: u32) -> Result<Option<Binding>, String> {
        let found = self.lookup.binding(name);
        if found.is_some() {
            self.expansions += 1;
            if depth >= MAX_DEPTH || self.expansions > MAX_NODES {
                return Err(too_large());
            }
        }
        Ok(found)
    }

    /// Den deriverte funksjonen bak `f'`, med definisjonene satt inn.
    fn derivative(
        &mut self,
        name: &str,
        keep: &Names,
        depth: u32,
    ) -> Result<Option<(String, Expr)>, String> {
        let Some((mut params, body, order)) = derived_function(name, self.lookup) else {
            return Ok(None);
        };
        self.expansions += 1;
        if depth >= MAX_DEPTH || self.expansions > MAX_NODES {
            return Err(too_large());
        }
        let param = params.remove(0);
        let body = self.walk(&body, &Names::from([param.clone()]), keep, depth + 1)?;
        let result = cas::derivative(&body, &param, order).map_err(|e| e.to_string())?;
        Ok(Some((param, result)))
    }

    /// Sett inn definisjonene og regn ut kommandoene. `bound` er variablene til en funksjon,
    /// `keep` variablene til en omsluttende kommando.
    fn walk(
        &mut self,
        expr: &Expr,
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, String> {
        let out = match expr {
            Expr::Symbol(name) if !bound.contains(name) && !keep.contains(name) => {
                if let Some((_, body)) = self.derivative(name, keep, depth)? {
                    body
                } else {
                    match self.binding(name, depth)? {
                        None => expr.clone(),
                        Some(Binding::Value(v)) => self.walk(&v, &Names::new(), keep, depth + 1)?,
                        Some(Binding::Function { params, body }) => {
                            let inner = params.into_iter().collect();
                            self.walk(&body, &inner, keep, depth + 1)?
                        }
                        Some(Binding::Unusable) => return Err(unusable(name)),
                    }
                }
            }
            Expr::Call { name, args } => self.call(name, args, bound, keep, depth)?,
            Expr::Assign { params: Some(params), .. } => {
                let mut inner = bound.clone();
                inner.extend(params.iter().cloned());
                map_children(expr, &mut |e| self.walk(e, &inner, keep, depth))?
            }
            other => map_children(other, &mut |e| self.walk(e, bound, keep, depth))?,
        };
        if size(&out) > MAX_NODES {
            return Err(too_large());
        }
        Ok(out)
    }

    fn call(
        &mut self,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, String> {
        if let Some(kind) = series(name, args)
            && self.lookup.binding(name).is_none()
        {
            return self.series(kind, name, args, bound, keep, depth);
        }
        // --- lists ---
        if let Some(command) = fit::claims(name, args, self.lookup) {
            return self.regression(command, args, bound, keep, depth);
        }
        if let Some(op) = lists::claims(name, args, self.lookup) {
            return self.list(op, name, args, bound, keep, depth);
        }
        // --- /lists ---
        if let Some(kind) = family(name)
            && self.lookup.binding(name).is_none()
        {
            return self.command(kind, name, args, bound, keep, depth);
        }
        if let Some(value) = self.lookup.hook(name, args) {
            return Ok(value);
        }
        let walked =
            args.iter().map(|a| self.walk(a, bound, keep, depth)).collect::<Result<Vec<_>, _>>()?;
        // --- lists --- vektorkommandoer på tallpar.
        if self.lookup.binding(name).is_none()
            && let Some(out) = vectors::literal(name, &walked)
        {
            return simplified(&out);
        }
        // --- /lists ---
        // --- ode --- `y(0)` i en betingelse er den ukjente, ikke noe dokumentet har definert.
        if keep.contains(name) {
            return Ok(Expr::call(name, walked));
        }
        // --- /ode ---
        if !is_builtin_function(name) {
            if let [argument] = walked.as_slice()
                && let Some((param, body)) = self.derivative(name, keep, depth)?
            {
                return Ok(substitute(&body, &[(param, argument.clone())]));
            }
            match self.binding(name, depth)? {
                Some(Binding::Function { params, body }) => {
                    if params.len() != walked.len() {
                        return Err(format!("Feil antall argumenter til «{name}»."));
                    }
                    let inner = params.iter().cloned().collect();
                    let body = self.walk(&body, &inner, keep, depth + 1)?;
                    let values: Vec<(String, Expr)> = params.into_iter().zip(walked).collect();
                    return Ok(substitute(&body, &values));
                }
                Some(_) => return Err(format!("«{name}» er ikke en funksjon.")),
                None => {}
            }
        }
        Ok(Expr::call(name, walked))
    }

    fn command(
        &mut self,
        kind: Family,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, String> {
        // --- ode ---
        if kind == Family::Ode {
            return self.ode(args, bound, keep, depth);
        }
        // --- /ode ---
        let mut inner = keep.clone();
        inner.extend(command_variables(kind, args, self.lookup));
        let mut ready = Vec::with_capacity(args.len());
        for a in args {
            // En funksjon gitt ved navn sendes med parameteren sin, så motoren kjenner variabelen.
            let function = match a {
                // `Tangent` skiller punktet fra funksjonen på de frie variablene, så den får bare
                // uttrykket.
                Expr::Symbol(s)
                    if kind != Family::Tangent && !bound.contains(s) && !inner.contains(s) =>
                {
                    match self.derivative(s, &inner, depth)? {
                        Some((param, body)) => Some((s.clone(), vec![param], body)),
                        None => match self.binding(s, depth)? {
                            Some(Binding::Function { params, body }) => {
                                let own = params.iter().cloned().collect();
                                let body = self.walk(&body, &own, &inner, depth + 1)?;
                                Some((s.clone(), params, body))
                            }
                            _ => None,
                        },
                    }
                }
                _ => None,
            };
            ready.push(match function {
                Some((name, params, body)) => {
                    Expr::Assign { name, params: Some(params), value: Box::new(body) }
                }
                None => self.walk(a, bound, &inner, depth)?,
            });
        }
        let result =
            cas::eval_command(name, &ready, cas::Mode::Exact).map_err(|e| e.to_string())?;
        Ok(match result {
            Expr::Assign { params: Some(_), value, .. } => *value,
            other => other,
        })
    }

    // --- ode ---
    /// Differensiallikningen med dokumentets verdier satt inn for parametrene.
    fn ode(
        &mut self,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, String> {
        let mut inner = keep.clone();
        inner.extend(command_variables(Family::Ode, args, self.lookup));
        // En likning skrevet øverst i argumentet kan være lest som en tilordning.
        let ready = self.walk_all(args, bound, &inner, depth)?;
        cas::solve_ode(&ready).map_err(|e| e.to_string())
    }
    // --- /ode ---

    // --- lists ---
    fn walk_all(
        &mut self,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Vec<Expr>, String> {
        args.iter().map(|a| self.walk(a, bound, keep, depth)).collect()
    }

    fn list(
        &mut self,
        op: lists::Op,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, String> {
        let walked = if op == lists::Op::Filter {
            // Variabelen i vilkåret settes inn ledd for ledd, ikke fra definisjonene.
            let mut inner = keep.clone();
            inner.extend(lists::bound_in_filter(args, self.lookup));
            let mut out = vec![
                self.walk(&args[0], bound, keep, depth)?,
                self.walk(&args[1], bound, &inner, depth)?,
            ];
            out.extend(args.get(2).cloned());
            out
        } else {
            self.walk_all(args, bound, keep, depth)?
        };
        lists::apply(op, name, &walked)
    }

    fn regression(
        &mut self,
        command: fit::Command,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, String> {
        let var = bound.iter().next().cloned().unwrap_or_else(|| "x".to_owned());
        let fit::Command::RSquared = command else {
            let fit::Command::Fit(model) = command else { unreachable!() };
            let walked = self.walk_all(args, &Names::new(), keep, depth)?;
            return fit::expression(model, &walked, &var);
        };
        // `Forklaringsgrad(f)` eller `Forklaringsgrad(RegLin(l))`: dataene står i regresjonen.
        let (data, function) = match args {
            [model] => {
                let written = match model {
                    Expr::Symbol(f) => self.lookup.definition(f),
                    other => Some(other.clone()),
                };
                let call = written.map(|e| match e {
                    Expr::Assign { value, .. } => *value,
                    other => other,
                });
                let Some(Expr::Call { name, args }) = &call else {
                    return Err(NOT_A_FIT.to_owned());
                };
                let Some(fit::Command::Fit(kind)) = fit::claims(name, args, self.lookup) else {
                    return Err(NOT_A_FIT.to_owned());
                };
                let data = if kind == fit::Model::Polynomial {
                    &args[..args.len() - 1]
                } else {
                    &args[..]
                };
                (data.to_vec(), model.clone())
            }
            [data @ .., function] => (data.to_vec(), function.clone()),
            [] => return Err(NOT_A_FIT.to_owned()),
        };
        let data = self.walk_all(&data, &Names::new(), keep, depth)?;
        let (var, body) = match &function {
            Expr::Symbol(f) => match self.binding(f, depth)? {
                Some(Binding::Function { mut params, body }) if params.len() == 1 => {
                    let var = params.remove(0);
                    let inner = Names::from([var.clone()]);
                    (var, self.walk(&body, &inner, keep, depth + 1)?)
                }
                _ => return Err(format!("«{f}» er ikke en funksjon av én variabel.")),
            },
            other => {
                let x = Names::from(["x".to_owned()]);
                ("x".to_owned(), self.walk(other, &x, keep, depth)?)
            }
        };
        let value = fit::r_squared(&data, &body, &var)?;
        number(value)
    }
    // --- /lists ---

    fn series(
        &mut self,
        kind: Series,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, String> {
        let Some((var, body)) = series_body(args) else {
            return Err(format!("Det andre argumentet til «{name}» må være en variabel."));
        };
        let mut inner = keep.clone();
        inner.insert(var.clone());
        let limits = args[2..]
            .iter()
            .map(|a| self.walk(a, bound, keep, depth))
            .collect::<Result<Vec<_>, _>>()?;
        let numbers: Option<Vec<f64>> =
            limits.iter().map(|e| eval_f64(e, &EmptyEnv).ok().filter(|v| v.is_finite())).collect();
        // --- conditional-cas: lukkede former når leddene ikke kan telles opp ---
        let countable = numbers
            .as_ref()
            .is_some_and(|n| (n[1] - n[0]) / n.get(2).copied().unwrap_or(1.0) < MAX_TERMS);
        if kind == Series::Sum && args.len() == 4 && !countable {
            let term = self.walk(&body, bound, &inner, depth)?;
            if let Ok(closed) = cas::sum(&term, &Expr::symbol(var.clone()), &limits[0], &limits[1])
            {
                return Ok(closed);
            }
        }
        // --- /conditional-cas ---
        // --- cas-matrices-series-growth-trig --- en divergent rekke skal gi feilmelding, ikke bli
        // stående uregnet.
        let infinite = limits.iter().any(|l| matches!(l, Expr::Constant(Constant::Infinity)));
        if kind == Series::Sum && args.len() == 4 && infinite {
            let term = self.walk(&body, bound, &inner, depth)?;
            return cas::sum(&term, &Expr::symbol(var), &limits[0], &limits[1])
                .map_err(|e| e.to_string());
        }
        // --- /cas-matrices-series-growth-trig ---
        let Some(numbers) = numbers else {
            // Ukjente grenser: la uttrykket stå.
            let body = self.walk(&body, bound, &inner, depth)?;
            let mut out = vec![body, Expr::symbol(var)];
            out.extend(limits);
            return Ok(Expr::call(name, out));
        };
        let (from, to) = (numbers[0], numbers[1]);
        let step = numbers.get(2).copied().unwrap_or(1.0);
        if kind != Series::Sequence && (from.fract() != 0.0 || to.fract() != 0.0) {
            return Err(format!("Grensene i «{name}» må være hele tall."));
        }
        if step == 0.0 {
            return Err("Steget kan ikke være null.".to_owned());
        }
        let count = ((to - from) / step + 1e-9).floor() + 1.0;
        if count > MAX_TERMS {
            return Err(too_large());
        }
        let count = count.max(0.0) as usize;
        let mut terms = Vec::with_capacity(count);
        let mut total = 0;
        for k in 0..count {
            let at = number(from + step * k as f64)?;
            let term = substitute(&body, &[(var.clone(), at)]);
            let term = self.walk(&term, bound, keep, depth)?;
            total += size(&term);
            if total > 4 * MAX_NODES {
                return Err(too_large());
            }
            terms.push(term);
        }
        let combined = match kind {
            Series::Sequence => Expr::List(terms),
            Series::Sum => balanced(BinaryOp::Add, terms).unwrap_or_else(|| Expr::int(0)),
            Series::Product => balanced(BinaryOp::Mul, terms).unwrap_or_else(|| Expr::int(1)),
        };
        cas::simplify(&combined).map_err(|e| e.to_string())
    }
}

// --- lists ---
const NOT_A_FIT: &str = "Oppgi en regresjon, eller datapunktene og en funksjon.";

fn simplified(expr: &Expr) -> Result<Expr, String> {
    let simple = |e: &Expr| cas::simplify(e).map_err(|e| e.to_string());
    match expr {
        Expr::Tuple(v) => Ok(Expr::Tuple(v.iter().map(simple).collect::<Result<_, _>>()?)),
        other => simple(other),
    }
}
// --- /lists ---

/// Et balansert tre, så lange summer ikke gir dype uttrykk.
pub(crate) fn balanced(op: BinaryOp, mut terms: Vec<Expr>) -> Option<Expr> {
    while terms.len() > 1 {
        let mut next = Vec::with_capacity(terms.len().div_ceil(2));
        let mut rest = terms.into_iter();
        while let Some(a) = rest.next() {
            next.push(match rest.next() {
                Some(b) => Expr::binary(op, a, b),
                None => a,
            });
        }
        terms = next;
    }
    terms.pop()
}

fn too_large() -> String {
    "Uttrykket blir for stort.".to_owned()
}

fn unusable(name: &str) -> String {
    format!("«{name}» kan ikke brukes her.")
}

/// Tallet som eksakt uttrykk, avrundet til [`DIGITS`] gjeldende siffer.
pub fn number(value: f64) -> Result<Expr, String> {
    let rounded: f64 =
        format!("{value:.precision$e}", precision = DIGITS - 1).parse().unwrap_or(value);
    literal(rounded).map_err(|_| "Verdien er ikke definert.".to_owned())
}

/// Er hele uttrykket én kommando? Da beholdes formen motoren gir (f.eks. faktorisert).
pub fn is_single_command(expr: &Expr, lookup: &dyn Lookup) -> bool {
    match expr {
        Expr::Call { name, args } => is_command_call(name, args, lookup),
        Expr::Assign { value, .. } => is_single_command(value, lookup),
        _ => false,
    }
}

/// Sett inn definisjonene, regn ut kommandoene og forenkle.
pub fn evaluate(expr: &Expr, lookup: &dyn Lookup) -> Result<Expr, String> {
    let mut evaluator = Evaluator { lookup, expansions: 0 };
    match expr {
        Expr::Assign { name, params, value } => {
            let bound: Names = params.iter().flatten().cloned().collect();
            let mut result = finish(&mut evaluator, value, &bound)?;
            // --- ode --- `f(x) = LøsODE(…)` er høyresiden i løsningen.
            if params.is_some() && is_ode(value, evaluator.lookup) {
                result = match result {
                    Expr::Equation { rhs, .. } => *rhs,
                    _ => return Err("Løsningen er ikke lenger én funksjon.".to_owned()),
                };
            }
            // --- /ode ---
            Ok(Expr::Assign { name: name.clone(), params: params.clone(), value: Box::new(result) })
        }
        other => finish(&mut evaluator, other, &Names::new()),
    }
}

// --- ode ---
fn is_ode(expr: &Expr, lookup: &dyn Lookup) -> bool {
    matches!(expr, Expr::Call { name, .. }
        if family(name) == Some(Family::Ode) && lookup.binding(name).is_none())
}

fn finish(evaluator: &mut Evaluator<'_>, expr: &Expr, bound: &Names) -> Result<Expr, String> {
    let walked = evaluator.walk(expr, bound, &Names::new(), 0)?;
    // --- lists --- `(1, 2) + (3, 4)`.
    if let Some(out) = vectors::literal_arithmetic(&walked) {
        return simplified(&out);
    }
    if is_single_command(expr, evaluator.lookup) || matches!(expr, Expr::Text(_)) {
        Ok(walked)
    } else {
        cas::simplify(&walked).map_err(|e| e.to_string())
    }
}

/// Sett inn definisjonene uten å forenkle (kommandoene regnes ut).
pub fn expand(expr: &Expr, lookup: &dyn Lookup) -> Result<Expr, String> {
    let mut evaluator = Evaluator { lookup, expansions: 0 };
    match expr {
        Expr::Assign { name, params, value } => {
            let bound: Names = params.iter().flatten().cloned().collect();
            let result = evaluator.walk(value, &bound, &Names::new(), 0)?;
            Ok(Expr::Assign { name: name.clone(), params: params.clone(), value: Box::new(result) })
        }
        other => evaluator.walk(other, &Names::new(), &Names::new(), 0),
    }
}

// --- ode --- trigonometrien kan skjule seg i en definert funksjon.
/// Spørsmålet med de definerte funksjonene av én variabel satt inn, uten å regne ut noe. Brukes
/// til å avgjøre om svaret på en likning er vinkler.
pub fn with_functions(expr: &Expr, lookup: &dyn Lookup) -> Expr {
    fn go(expr: &Expr, lookup: &dyn Lookup, depth: u32) -> Expr {
        let function = |name: &str| match lookup.binding(name) {
            Some(Binding::Function { mut params, body }) if params.len() == 1 && depth < 6 => {
                Some((params.remove(0), body))
            }
            _ => None,
        };
        match expr {
            Expr::Call { name, args } if args.len() == 1 && !is_builtin_function(name) => {
                if let Some((param, body)) = function(name) {
                    let argument = go(&args[0], lookup, depth);
                    let body = go(&body, lookup, depth + 1);
                    return substitute(&body, &[(param, argument)]);
                }
            }
            Expr::Symbol(name) => {
                if let Some((_, body)) = function(name) {
                    return go(&body, lookup, depth + 1);
                }
            }
            _ => {}
        }
        match map_children(expr, &mut |e| Ok::<_, std::convert::Infallible>(go(e, lookup, depth))) {
            Ok(out) if size(&out) <= MAX_NODES => out,
            _ => expr.clone(),
        }
    }
    go(expr, lookup, 0)
}
// --- /ode ---

// ---- Koblingen til konstruksjonen ------------------------------------------------------------

/// Konstruksjonens objekter sett fra den symbolske motoren.
pub(crate) struct StateLookup<'a>(pub &'a State);

impl Lookup for StateLookup<'_> {
    fn binding(&self, name: &str) -> Option<Binding> {
        let Ok(object) = self.0.by_name(name) else {
            // En celle i regnearket står for tallet i den.
            if !crate::sheet::refers_to_cell(self.0, name) {
                return None;
            }
            let value = crate::sheet::cell_value(self.0, name).and_then(|v| number(v).ok());
            return Some(value.map_or(Binding::Unusable, Binding::Value));
        };
        let derived = object.derived.is_some();
        let binding = match (object.kind, object.effective_expr()) {
            (ObjectKind::Function, Some(Expr::Assign { params: Some(p), value, .. }))
                if object.value.is_defined() =>
            {
                Binding::Function { params: p.clone(), body: (**value).clone() }
            }
            (ObjectKind::Function, _) => Binding::Unusable,
            // --- matrix ---
            (ObjectKind::Matrix, Some(e @ Expr::Matrix(_))) => Binding::Value(e.clone()),
            (ObjectKind::Matrix, _) => Binding::Unusable,
            // Uttrykk settes inn slik de er skrevet, så `1/3` og `√2` forblir eksakte.
            (ObjectKind::Number | ObjectKind::Angle | ObjectKind::List, Some(e))
                if !derived || object.value.is_defined() =>
            {
                // --- lists --- vektorregningen skrevet ut, så motoren ikke møter vektorene.
                Binding::Value(vectors::scalar(self.0, e).into_owned())
            }
            // --- conic ---
            (
                ObjectKind::Line | ObjectKind::Equation | ObjectKind::Conic,
                Some(e @ Expr::Equation { .. }),
            ) => Binding::Value(e.clone()),
            _ => match value_expr(&object.value) {
                // Målte vinkler står for det tallet brukeren ser.
                Some(_) if self.0.degrees && object.kind == ObjectKind::Angle => object
                    .value
                    .as_number()
                    .and_then(|v| number(v.to_degrees()).ok())
                    .map_or(Binding::Unusable, Binding::Value),
                Some(e) => Binding::Value(e),
                None => Binding::Unusable,
            },
        };
        // Motoren regner i radianer, også når definisjonene er skrevet i grader.
        Some(match binding {
            Binding::Function { params, body } if self.0.degrees => {
                Binding::Function { params, body: angles::radian_form(&body) }
            }
            Binding::Value(e) if self.0.degrees => Binding::Value(angles::radian_form(&e)),
            other => other,
        })
    }

    fn hook(&self, name: &str, args: &[Expr]) -> Option<Expr> {
        // --- lists --- `|u|` regnes eksakt av motoren, ikke hentet som et flyttall.
        if !expression::is_hook(name) {
            return None;
        }
        let value = GeoEnv::new(self.0).call_expr(name, args)?;
        number(value.ok()?).ok()
    }

    // --- lists ---
    fn defines(&self, name: &str) -> bool {
        self.0.by_name(name).is_ok()
    }

    fn is_list(&self, name: &str) -> bool {
        self.0.by_name(name).is_ok_and(|o| o.kind == ObjectKind::List)
    }

    // --- matrix ---
    fn is_matrix(&self, name: &str) -> bool {
        self.0.by_name(name).is_ok_and(|o| o.kind == ObjectKind::Matrix)
    }

    fn definition(&self, name: &str) -> Option<Expr> {
        self.0.by_name(name).ok()?.definition.expr().cloned()
    }
    // --- /lists ---
}

/// Definisjonene i konstruksjonen, slik den symbolske motoren ser dem.
pub fn lookup(construction: &Construction) -> impl Lookup + '_ {
    StateLookup(&construction.state)
}

/// Verdien av et konstruert objekt som uttrykk.
pub(crate) fn value_expr(value: &crate::GeoValue) -> Option<Expr> {
    use crate::GeoValue as V;
    let pair = |x: f64, y: f64| Some(Expr::Tuple(vec![number(x).ok()?, number(y).ok()?]));
    match value {
        V::Point(p) => pair(p.x, p.y),
        V::Vector { start, end } => pair(end.x - start.x, end.y - start.y),
        V::List(items) => items.iter().map(value_expr).collect::<Option<_>>().map(Expr::List),
        other => number(other.as_number()?).ok(),
    }
}

/// Navnene i et symbolsk uttrykk.
#[derive(Default)]
pub(crate) struct Scan {
    /// Objektene uttrykket avhenger av.
    pub parents: BTreeSet<ObjectId>,
    /// Udefinerte navn som kan bli glidere.
    pub missing: BTreeSet<String>,
    /// Et udefinert navn som må være et objekt fra før.
    pub unknown: Option<GeoError>,
}

pub(crate) fn scan(state: &State, expr: &Expr) -> Scan {
    let mut out = Scan::default();
    let bound = match expr {
        Expr::Equation { .. } | Expr::Relation { .. } => {
            Names::from(["x".to_owned(), "y".to_owned()])
        }
        _ => Names::new(),
    };
    scan_into(state, expr, &bound, true, &mut out);
    out
}

fn scan_into(state: &State, expr: &Expr, bound: &Names, sliders: bool, out: &mut Scan) {
    let lookup = StateLookup(state);
    let object = |name: &str| {
        state.by_name(name).ok().or_else(|| primed(name).and_then(|(b, _)| state.by_name(b).ok()))
    };
    match expr {
        Expr::Symbol(name) if !bound.contains(name) => match object(name) {
            Some(o) => {
                out.parents.insert(o.id);
            }
            None if expression::COORDINATES.contains(&name.as_str()) => {}
            None if crate::sheet::cell_name(name).is_some() => {}
            None if primed(name).is_some() => {
                out.unknown.get_or_insert(GeoError::UnknownName(name.clone()));
            }
            None if sliders => {
                out.missing.insert(name.clone());
            }
            None => {}
        },
        Expr::Call { name, args } => {
            if series(name, args).is_some()
                && let Some((var, body)) = series_body(args)
            {
                let mut inner = bound.clone();
                inner.insert(var);
                scan_into(state, &body, &inner, sliders, out);
                for a in &args[2..] {
                    scan_into(state, a, bound, sliders, out);
                }
                return;
            }
            // --- lists ---
            if fit::claims(name, args, &lookup).is_some() {
                for a in args {
                    scan_known(state, a, bound, out);
                }
                return;
            }
            if let Some(op) = lists::claims(name, args, &lookup) {
                for (i, a) in args.iter().enumerate() {
                    match i {
                        1 if op == lists::Op::Filter => {
                            let mut inner = bound.clone();
                            inner.extend(lists::bound_in_filter(args, &lookup));
                            scan_into(state, a, &inner, false, out);
                        }
                        2 if op == lists::Op::Filter => {}
                        _ => scan_known(state, a, bound, out),
                    }
                }
                return;
            }
            // --- /lists ---
            if let Some(kind) = family(name) {
                let variables = command_variables(kind, args, &lookup);
                let mut inner = bound.clone();
                inner.extend(variables);
                // Ukjente i likninger er parametre i svaret, ikke glidere.
                let mut own = sliders && !matches!(kind, Family::Solve | Family::NumericSolve);
                // --- ode --- med betingelser er løsningen en kurve, og parametrene glidere.
                if kind == Family::Ode {
                    own &= args.iter().skip(1).any(|a| !matches!(a, Expr::Symbol(_)));
                }
                if let Some(Expr::Symbol(s)) = args.first()
                    && kind != Family::Rewrite
                    && !inner.contains(s)
                    && object(s).is_none()
                {
                    out.unknown.get_or_insert(GeoError::UnknownName(s.clone()));
                    return;
                }
                for a in args {
                    scan_into(state, a, &inner, own, out);
                }
                return;
            }
            // --- ode --- `y(0)` og `y'(0)` hører til likningen.
            if bound.contains(name) {
                for a in args {
                    scan_into(state, a, bound, sliders, out);
                }
                return;
            }
            // --- /ode ---
            if !is_builtin_function(name) && !expression::is_hook(name) {
                match object(name) {
                    Some(o) => {
                        out.parents.insert(o.id);
                    }
                    None => {
                        out.unknown.get_or_insert(GeoError::UnknownFunction(name.clone()));
                    }
                }
            }
            for a in args {
                scan_into(state, a, bound, sliders, out);
            }
        }
        Expr::Assign { params, value, .. } => {
            let mut inner = bound.clone();
            inner.extend(params.iter().flatten().cloned());
            scan_into(state, value, &inner, sliders, out);
        }
        other => {
            for child in other.children() {
                scan_into(state, child, bound, sliders, out);
            }
        }
    }
}

// --- lists ---
/// Et argument der alle navn må finnes fra før.
fn scan_known(state: &State, expr: &Expr, bound: &Names, out: &mut Scan) {
    match expr {
        Expr::Symbol(name) if !bound.contains(name) && state.by_name(name).is_err() => {
            if !expression::COORDINATES.contains(&name.as_str()) {
                out.unknown.get_or_insert(GeoError::UnknownName(name.clone()));
            }
        }
        other => scan_into(state, other, bound, false, out),
    }
}
// --- /lists ---

/// Typen et symbolsk uttrykk får. Den følger av oppbygningen, så den ikke skifter med verdiene.
fn kind_of(expr: &Expr) -> ObjectKind {
    match expr {
        Expr::Assign { params: Some(_), .. } => ObjectKind::Function,
        Expr::List(_) => ObjectKind::List,
        Expr::Tuple(v) if v.len() == 2 => ObjectKind::Point,
        Expr::Equation { .. } if expression::is_linear_equation(expr) => ObjectKind::Line,
        // --- conic ---
        Expr::Equation { .. } if crate::conic::is_conic_equation(expr) => ObjectKind::Conic,
        Expr::Equation { .. } => ObjectKind::Equation,
        Expr::Relation { .. } => ObjectKind::Inequality,
        // --- lists ---
        e if fit::model_of(e).is_some() => ObjectKind::Function,
        Expr::Call { name, args } => match (series(name, args), family(name)) {
            (Some(Series::Sequence), _) => ObjectKind::List,
            // --- ode --- den generelle løsningen vises som en liste med likninger.
            (None, Some(Family::Ode)) => ObjectKind::List,
            (None, Some(Family::Solve | Family::NumericSolve | Family::Analysis)) => {
                ObjectKind::List
            }
            (None, Some(Family::Tangent)) => ObjectKind::Line,
            _ => ObjectKind::Number,
        },
        Expr::Unary { op: UnaryOp::Degree, .. } => ObjectKind::Angle,
        _ => ObjectKind::Number,
    }
}

/// Typesjekken av en symbolsk definisjon.
pub(crate) fn check(state: &State, expr: &Expr) -> Result<expression::Checked, GeoError> {
    let found = scan(state, expr);
    if let Some(e) = found.unknown {
        return Err(e);
    }
    if let Some(name) = found.missing.into_iter().next() {
        return Err(GeoError::UnknownName(name));
    }
    // --- lists ---
    let kind = lists::static_kind(state, expr).unwrap_or_else(|| kind_of(expr));
    // --- matrix ---
    if let Expr::Assign { params: Some(_), value, .. } = expr
        && crate::matrices::is_matrix_valued(value, &StateLookup(state))
    {
        return Err(GeoError::InvalidDefinition("en funksjon kan ikke gi en matrise"));
    }
    let kind = if crate::matrices::is_matrix_valued(expr, &StateLookup(state)) {
        ObjectKind::Matrix
    } else {
        kind
    };
    Ok(expression::Checked { kind, parents: found.parents.into_iter().collect() })
}

/// Svaret på en symbolsk definisjon, regnet ut mot gjeldende verdier.
pub(crate) fn derive(state: &State, definition: &Definition) -> Option<Result<Expr, String>> {
    let Definition::Expression(expr) = definition else { return None };
    let lookup = StateLookup(state);
    contains(expr, &lookup).then(|| {
        let result = if !state.degrees {
            evaluate(expr, &lookup)
        } else {
            evaluate(&angles::radian_form(expr), &lookup).map(|r| {
                // --- cas-matrices-series-growth-trig --- vinkelsvar vises med gradtegn.
                cas::degree_solutions(&with_functions(expr, &lookup), &r)
                    .unwrap_or_else(|| angles::degree_form(&r))
            })
        };
        // --- ode --- objektet er en liste med løsninger når det ikke er en funksjon.
        if is_ode(expr, &lookup) {
            return result.map(|r| match r {
                Expr::List(_) => r,
                other => Expr::List(vec![other]),
            });
        }
        result
    })
}

/// Variabelen en inntasting uten funksjonshode skal være en funksjon av, hvis svaret er en
/// funksjon: `Deriver(f)` blir `g(x) = Deriver(f)`. `sliders` er navnene som blir glidere.
pub(crate) fn result_parameter(
    state: &State,
    expr: &Expr,
    sliders: &BTreeSet<String>,
) -> Result<Option<String>, GeoError> {
    // --- lists --- en regresjon er en funksjon av x.
    if fit::model_of(expr).is_some() {
        return Ok(Some("x".to_owned()));
    }
    if lists::static_kind(state, expr).is_some_and(|k| k != ObjectKind::Number) {
        return Ok(None);
    }
    // --- matrix ---
    if crate::matrices::is_matrix_valued(expr, &StateLookup(state)) {
        return Ok(None);
    }
    // --- /lists ---
    // --- ode --- en løsning uten frie konstanter er en funksjon og kan tegnes.
    if let Expr::Call { name, args } = expr
        && is_ode(expr, &StateLookup(state))
    {
        debug_assert!(family(name) == Some(Family::Ode));
        let result = evaluate(expr, &StateLookup(state)).map_err(GeoError::Symbolic)?;
        let names = cas::ode_names(args).map_err(|e| GeoError::Symbolic(e.to_string()))?;
        let known =
            |s: &String| *s == names.independent || sliders.contains(s) || state.by_name(s).is_ok();
        let single = matches!(&result, Expr::Equation { rhs, .. }
            if rhs.free_symbols().iter().all(known));
        return Ok(single.then_some(names.independent));
    }
    // --- /ode ---
    if kind_of(expr) != ObjectKind::Number {
        return Ok(None);
    }
    let lookup = StateLookup(state);
    let result = evaluate(expr, &lookup).map_err(GeoError::Symbolic)?;
    let unbound = |s: &String| state.by_name(s).is_err() && !sliders.contains(s);
    if matches!(result, Expr::List(_) | Expr::Equation { .. } | Expr::Relation { .. }) {
        return Ok(None);
    }
    if let Expr::Call { name, args } = expr {
        let kind = family(name);
        let indefinite = kind == Some(Family::Integral) && args.len() <= 2;
        if kind == Some(Family::Derivative) || indefinite {
            let explicit = args.get(1).and_then(|a| match a {
                Expr::Symbol(s) => Some(s.clone()),
                _ => None,
            });
            let own = match args.first() {
                Some(Expr::Symbol(f)) => match lookup.binding(f) {
                    Some(Binding::Function { mut params, .. }) if params.len() == 1 => {
                        Some(params.remove(0))
                    }
                    _ => derived_function(f, &lookup).map(|(mut p, ..)| p.remove(0)),
                },
                _ => None,
            };
            let free = result.free_symbols();
            let left = free.iter().find(|s| unbound(s)).cloned();
            return Ok(Some(explicit.or(own).or(left).unwrap_or_else(|| "x".to_owned())));
        }
    }
    let free: Vec<String> = result.free_symbols().into_iter().filter(unbound).collect();
    Ok(if free.iter().any(|s| s == "x") { Some("x".to_owned()) } else { free.into_iter().next() })
}

/// Navnet `f'` for den deriverte av en navngitt funksjon.
pub(crate) fn derivative_name(expr: &Expr) -> Option<String> {
    let Expr::Call { name, args } = expr else { return None };
    match (family(name), args.first()) {
        (Some(Family::Derivative), Some(Expr::Symbol(f))) => Some(format!("{f}'")),
        _ => None,
    }
}

/// Skal en geometrikommando som ikke passer argumentene, overlates til den symbolske motoren?
/// `Tangent(a, f)` og `Nullpunkt(x^2 - 1)` er symbolske; `Tangent(A, B)` er en feil.
pub(crate) fn takes_over(state: &State, name: &str, args: &[Expr]) -> bool {
    debug_assert!(is_geo_command(name));
    family(name).is_some()
        && args.iter().any(|a| match a {
            Expr::Symbol(s) => state.by_name(s).is_ok_and(|o| o.kind == ObjectKind::Function),
            _ => true,
        })
}
