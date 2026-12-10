//! Symbolske uttrykk: CAS-kommandoer (`Deriver(f)`, `Løs(x^2 = 4)`), summer og følger, og
//! deriverte skrevet `f'(x)`.
//!
//! [`evaluate`] setter inn definisjonene fra et [`Lookup`] og lar `skolecas-cas` regne ut svaret.
//! Konstruksjonen bruker det for avhengige objekter (kommandoen lagres, svaret regnes ut på nytt
//! når noe endres), og CAS-visningen bruker det med sine egne definisjoner.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::collections::BTreeSet;

use skolecas_cas as cas;
use skolecas_expr::commands::{self, CasOp, Op, Owner};
use skolecas_expr::{
    BinaryOp, Constant, EmptyEnv, Env, Expr, Piece, UnaryOp, eval_f64, is_builtin_function,
};

use crate::angles;
use crate::command::is_command as is_geo_command;
use crate::construction::{State, literal};
use crate::expression::{self, GeoEnv};
use crate::{Construction, Definition, GeoError, ObjectId, ObjectKind};
use crate::{fit, lists, vectors};

/// Dypeste kjede av definisjoner som settes inn i hverandre.
const MAX_DEPTH: u32 = 32;
/// Flere noder enn dette gir ikke et svar.
const MAX_NODES: usize = 5_000;
/// Flest ledd i en sum, et produkt eller en følge.
const MAX_TERMS: f64 = 1_000.0;
/// Gjeldende siffer i tall som hentes fra konstruerte objekter.
const DIGITS: usize = 12;

mod evaluator;
mod families;
mod kinds;
mod piecewise;
mod scan;
mod sequence;
mod state;

pub(crate) use families::calls_engine;
pub use families::contains;
pub(crate) use families::is_solution;
pub(crate) use kinds::{check, derivative_name, derive, result_parameter, takes_over};
pub(crate) use scan::scan;
use sequence::Tables;
pub use sequence::{MAX_INDEX, Sequence};
pub(crate) use state::StateLookup;
pub use state::lookup;

use evaluator::Evaluator;
use families::{
    Family, Reading, command_variables, command_view, derived_function, family, is_command_call,
    primed, reading, series, series_body, series_flat,
};
use skolecas_expr::commands::SeriesOp as Series;

type Names = BTreeSet<String>;

/// Det et navn står for.
#[derive(Debug, Clone, PartialEq)]
pub enum Binding {
    Function {
        params: Vec<String>,
        /// Bitene i forskriften, i rekkefølgen eleven skrev dem. Betingelsen er definisjonsmengden:
        /// ulikheter om `params[0]` (se [`skolecas_expr::domain`]).
        pieces: Vec<Piece>,
    },
    /// Et uttrykk som kan vise til andre navn.
    Value(Expr),
    /// En rekursiv følge `a(n)`, regnet ut ett ledd om gangen.
    Sequence(Sequence),
    /// Navnet er et objekt som ikke kan regnes med symbolsk, eller som er udefinert.
    Unusable,
}

impl Binding {
    /// Parameterne og formelen til en funksjon med én bit. En delt forskrift har ingen felles
    /// formel; den som trenger en, må velge bit eller si fra at den ikke støttes.
    pub fn single_function(&self) -> Option<(&[String], &Expr)> {
        match self {
            Binding::Function { params, pieces } => match pieces.as_slice() {
                [piece] => Some((params, &piece.value)),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Definisjonene et uttrykk regnes ut mot.
pub trait Lookup {
    fn binding(&self, name: &str) -> Option<Binding>;

    /// Verdien av en målefunksjon (`x(A)`, `Distance(A, B)`).
    fn hook(&self, _name: &str, _args: &[Expr]) -> Option<Expr> {
        None
    }

    /// Har brukeren gitt noe dette navnet? En cellereferanse som `R2` teller ikke.
    fn defines(&self, name: &str) -> bool {
        self.binding(name).is_some()
    }

    /// Står navnet for en liste?
    fn is_list(&self, name: &str) -> bool {
        matches!(self.binding(name), Some(Binding::Value(e)) if lists::looks_like_list(&e))
    }

    /// Står navnet for en matrise?
    fn is_matrix(&self, name: &str) -> bool {
        matches!(self.binding(name), Some(Binding::Value(Expr::Matrix(_))))
    }

    /// Definisjonen bak navnet, slik den er skrevet.
    fn definition(&self, _name: &str) -> Option<Expr> {
        None
    }
}

/// Kopi av uttrykket der `f` får bytte ut noder; ellers beholdes de.
pub(crate) fn rewrite(expr: &Expr, f: &dyn Fn(&Expr) -> Option<Expr>) -> Expr {
    f(expr).unwrap_or_else(|| expr.map_children(|e| rewrite(e, f)))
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

fn simplified(expr: &Expr) -> Result<Expr, Message> {
    let simple = |e: &Expr| cas::simplify(e).map_err(|e| e.message());
    match expr {
        Expr::Tuple(v) => Ok(Expr::Tuple(v.iter().map(simple).collect::<Result<_, _>>()?)),
        other => simple(other),
    }
}

fn too_large() -> Message {
    msg!("tooLarge")
}

fn unusable(name: &str) -> Message {
    msg!("fn.unusable", name = name)
}

/// Tallet som eksakt uttrykk, avrundet til [`DIGITS`] gjeldende siffer.
pub fn number(value: f64) -> Result<Expr, Message> {
    let rounded: f64 =
        format!("{value:.precision$e}", precision = DIGITS - 1).parse().unwrap_or(value);
    literal(rounded).map_err(|_| msg!("geo.noValueDefined"))
}

/// Navnene kommandoen regner med som variabler, og som derfor ikke settes inn selv om de er
/// definert: den ukjente i `Løs(t^2 = 4)` når `t` er en glider.
pub fn command_unknowns(expr: &Expr, lookup: &dyn Lookup) -> BTreeSet<String> {
    let Expr::Call { name, args } = expr else { return BTreeSet::new() };
    let Some(kind) = family(name) else { return BTreeSet::new() };
    command_variables(kind, &command_view(kind, args), lookup)
}

/// Er hele uttrykket én kommando? Da beholdes formen motoren gir (f.eks. faktorisert).
pub fn is_single_command(expr: &Expr, lookup: &dyn Lookup) -> bool {
    match expr {
        Expr::Call { name, args } => is_command_call(name, args, lookup),
        Expr::Assign { .. } => expr.assigned_value().is_some_and(|v| is_single_command(v, lookup)),
        _ => false,
    }
}

/// Sett inn definisjonene, regn ut kommandoene og forenkle.
pub fn evaluate(expr: &Expr, lookup: &dyn Lookup) -> Result<Expr, Message> {
    let mut evaluator = Evaluator {
        lookup,
        expansions: 0,
        sequences: Tables::default(),
        restrictions: Vec::new(),
        graph: None,
    };
    match expr {
        Expr::Assign { name, params, pieces } => {
            let bound: Names = params.iter().flatten().cloned().collect();
            let mut out = Vec::with_capacity(pieces.len());
            for piece in pieces {
                let mut result = finish(&mut evaluator, &piece.value, &bound)?;
                // `f(x) = LøsODE(…)` er høyresiden i løsningen.
                if params.is_some() && is_ode(&piece.value, evaluator.lookup) {
                    result = match result {
                        Expr::Equation { rhs, .. } => *rhs,
                        _ => return Err(msg!("geo.noLongerOneFunction")),
                    };
                }
                out.extend(spread(result, piece, params.as_deref())?);
            }
            Ok(Expr::Assign { name: name.clone(), params: params.clone(), pieces: out })
        }
        other => finish(&mut evaluator, other, &Names::new()),
    }
}

/// Punktene `Nullpunkt(…)` eller `Ekstremalpunkt(…)` gir, som tall, med definisjonene satt inn og
/// funksjonenes definisjonsmengder med. Svaret sier om det er tilnærmet og om søket så alt.
pub fn graph_points(
    expr: &Expr,
    lookup: &dyn Lookup,
    at: cas::Where,
) -> Result<cas::GraphPoints, Message> {
    let mut evaluator = Evaluator {
        lookup,
        expansions: 0,
        sequences: Tables::default(),
        restrictions: Vec::new(),
        graph: Some(evaluator::GraphQuery { at, answer: None }),
    };
    evaluator.walk(expr, &Names::new(), &Names::new(), 0)?;
    evaluator.graph.and_then(|q| q.answer).ok_or_else(|| msg!("cas.cannotSolve"))
}

/// Bitene en definisjon får av en bit `piece` hvis svar er `result`. Er svaret selv en delt
/// forskrift (`g(x) := f(x) + 1`), blir bitene definisjonens egne, med betingelsen til `piece`.
fn spread(result: Expr, piece: &Piece, params: Option<&[String]>) -> Result<Vec<Piece>, Message> {
    let Expr::Assign { name, params: Some(inner), pieces } = result else {
        return Ok(vec![Piece::new(result, piece.condition.clone())]);
    };
    if !name.is_empty() {
        return Ok(vec![Piece::new(Expr::Assign { name, params: Some(inner), pieces }, None)]);
    }
    let rename = match (params, inner.as_slice()) {
        (Some([own]), [var]) if own != var => Some((var.clone(), Expr::symbol(own.clone()))),
        (Some([_]), [_]) | (None, [_]) => None,
        _ => return Err(msg!("fn.piecewiseUnsupported", name = "")),
    };
    let rename = |e: &Expr| match &rename {
        Some(pair) => substitute(e, std::slice::from_ref(pair)),
        None => e.clone(),
    };
    Ok(pieces
        .into_iter()
        .map(|p| {
            let own = p.condition.as_ref().map(rename);
            let condition = match (own, piece.condition.clone()) {
                (Some(a), Some(b)) => Some(Expr::binary(BinaryOp::And, b, a)),
                (a, b) => a.or(b),
            };
            Piece::new(rename(&p.value), condition)
        })
        .collect())
}

fn is_ode(expr: &Expr, lookup: &dyn Lookup) -> bool {
    matches!(expr, Expr::Call { name, .. }
        if family(name) == Some(Family::Ode) && lookup.binding(name).is_none())
}

fn finish(evaluator: &mut Evaluator<'_>, expr: &Expr, bound: &Names) -> Result<Expr, Message> {
    // `f(x) + 1` med en delt `f`: operasjonen gjøres i hver bit.
    if !is_single_command(expr, evaluator.lookup)
        && !matches!(expr, Expr::Text(_))
        && let Some(lifted) = evaluator.lift(expr, bound, &Names::new(), 0)?
    {
        let pieces = lifted
            .pieces
            .into_iter()
            .map(|p| Ok(Piece::new(simplified(&p.value)?, p.condition)))
            .collect::<Result<Vec<_>, Message>>()?;
        return Ok(Expr::Assign { name: String::new(), params: Some(vec![lifted.var]), pieces });
    }
    let walked = evaluator.walk(expr, bound, &Names::new(), 0)?;
    // `(1, 2, 3) + (3, 4, 5)`, `abs((3, 4))`, `Skalarprodukt(u, v)`.
    let walked = cas::lower_vectors(&walked).map_err(|e| e.message())?;
    if is_single_command(expr, evaluator.lookup) || matches!(expr, Expr::Text(_)) {
        Ok(walked)
    } else {
        cas::simplify(&walked).map_err(|e| e.message())
    }
}

/// Sett inn definisjonene uten å forenkle (kommandoene regnes ut).
pub fn expand(expr: &Expr, lookup: &dyn Lookup) -> Result<Expr, Message> {
    let mut evaluator = Evaluator {
        lookup,
        expansions: 0,
        sequences: Tables::default(),
        restrictions: Vec::new(),
        graph: None,
    };
    match expr {
        Expr::Assign { name, params, pieces } => {
            let bound: Names = params.iter().flatten().cloned().collect();
            let mut out = Vec::with_capacity(pieces.len());
            for piece in pieces {
                let result = evaluator.walk(&piece.value, &bound, &Names::new(), 0)?;
                out.push(Piece::new(result, piece.condition.clone()));
            }
            Ok(Expr::Assign { name: name.clone(), params: params.clone(), pieces: out })
        }
        other => evaluator.walk(other, &Names::new(), &Names::new(), 0),
    }
}

/// Spørsmålet med de definerte funksjonene av én variabel satt inn, uten å regne ut noe. Brukes
/// til å avgjøre om svaret på en likning er vinkler.
pub fn with_functions(expr: &Expr, lookup: &dyn Lookup) -> Expr {
    unfold(expr, lookup, 1, 0)
}

/// Uttrykket med kallene av alle definerte funksjoner satt inn, så oppbygningen viser hva som
/// faktisk regnes ut. Blir det for stort eller går det for dypt, står kallet igjen.
pub(crate) fn written_out(expr: &Expr, lookup: &dyn Lookup) -> Expr {
    unfold(expr, lookup, usize::MAX, 0)
}

/// Sett inn funksjonene med høyst `variables` variabler.
fn unfold(expr: &Expr, lookup: &dyn Lookup, variables: usize, depth: u32) -> Expr {
    let function = |name: &str| match lookup.binding(name)?.single_function() {
        Some((params, body)) if params.len() <= variables && depth < 6 => {
            Some((params.to_vec(), body.clone()))
        }
        _ => None,
    };
    match expr {
        Expr::Call { name, args } if !is_builtin_function(name) => {
            if let Some((params, body)) = function(name)
                && params.len() == args.len()
            {
                let values: Vec<(String, Expr)> = params
                    .into_iter()
                    .zip(args.iter().map(|a| unfold(a, lookup, variables, depth)))
                    .collect();
                return substitute(&unfold(&body, lookup, variables, depth + 1), &values);
            }
        }
        Expr::Symbol(name) => {
            if let Some((params, body)) = function(name)
                && params.len() == 1
            {
                return unfold(&body, lookup, variables, depth + 1);
            }
        }
        _ => {}
    }
    let out = expr.map_children(|e| unfold(e, lookup, variables, depth));
    if size(&out) <= MAX_NODES { out } else { expr.clone() }
}
