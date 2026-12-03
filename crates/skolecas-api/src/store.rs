//! Algebraobjektene: klassifisering, avhengigheter og evaluering.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use skolecas_expr::{Env, EvalError, Expr, ParseContext, eval_f64, is_builtin_function};

use crate::format::Value;
use crate::{Definition, Definitions, ErrorDto, ObjectKind, SliderDto};

/// Koordinatnavnene; de blir aldri glidere.
pub(crate) const COORDINATES: [&str; 3] = ["x", "y", "z"];

/// Fargene objektene får etter tur (CSS-variabler i grensesnittet).
pub(crate) const PALETTE: [&str; 6] =
    ["--obj-1", "--obj-2", "--obj-3", "--obj-4", "--obj-5", "--obj-6"];

/// Dypeste kjede av brukerdefinisjoner under evaluering.
const MAX_DEPTH: u32 = 64;
/// Flest oppslag av brukerdefinisjoner i én utregning.
const MAX_LOOKUPS: u32 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Range {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Default for Range {
    fn default() -> Self {
        Range { min: -5.0, max: 5.0, step: 0.1 }
    }
}

impl Range {
    pub(crate) fn is_valid(&self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.step.is_finite()
            && self.min < self.max
            && self.step > 0.0
    }

    /// Utvid intervallet så `value` ligger innenfor.
    pub(crate) fn include(&mut self, value: f64) {
        if value.is_finite() {
            self.min = self.min.min(value);
            self.max = self.max.max(value);
        }
    }

    /// Nærmeste verdi på steget, innenfor intervallet.
    pub(crate) fn snap(&self, value: f64) -> f64 {
        let steps = ((value - self.min) / self.step).round();
        (self.min + steps * self.step).clamp(self.min, self.max)
    }

    /// Antall desimaler som trengs for å skrive verdiene på steget.
    pub(crate) fn decimals(&self) -> usize {
        (0..12)
            .find(|d| {
                let scale = 10f64.powi(*d);
                [self.step, self.min].iter().all(|v| (v * scale - (v * scale).round()).abs() < 1e-6)
            })
            .unwrap_or(12) as usize
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Object {
    pub id: u64,
    pub expr: Expr,
    pub visible: bool,
    pub exact: bool,
    pub color: String,
    pub line_width: f32,
    /// Brukes bare når objektet er et fritt tall.
    pub range: Range,
}

/// Verdien av et uttrykk som er et tall skrevet rett ut (`3`, `-0.5`).
pub(crate) fn literal(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Number(n) => Some(n.to_f64()),
        Expr::Unary { op: skolecas_expr::UnaryOp::Neg, expr } => match &**expr {
            Expr::Number(n) => Some(-n.to_f64()),
            _ => None,
        },
        _ => None,
    }
}

/// Hvordan et objekt tegnes.
pub(crate) enum Shape<'a> {
    /// `y = body` med `param` bundet til x-koordinaten.
    Graph {
        param: &'a str,
        body: &'a Expr,
    },
    /// `x = value`.
    Vertical {
        value: &'a Expr,
    },
    Points(Vec<(&'a Expr, &'a Expr)>),
    None,
}

fn uses(expr: &Expr, name: &str) -> bool {
    expr.free_symbols().contains(name)
}

impl Object {
    pub(crate) fn name(&self) -> Option<&str> {
        match &self.expr {
            Expr::Assign { name, .. } => Some(name),
            _ => None,
        }
    }

    pub(crate) fn params(&self) -> Option<&[String]> {
        match &self.expr {
            Expr::Assign { params, .. } => params.as_deref(),
            _ => None,
        }
    }

    /// Høyresiden i en definisjon, ellers hele uttrykket.
    pub(crate) fn value(&self) -> &Expr {
        match &self.expr {
            Expr::Assign { value, .. } => value,
            other => other,
        }
    }

    pub(crate) fn kind(&self) -> ObjectKind {
        if self.params().is_some() {
            return ObjectKind::Function;
        }
        match self.value() {
            Expr::Tuple(items) if items.len() == 2 => ObjectKind::Point,
            Expr::List(_) => ObjectKind::List,
            Expr::Text(_) => ObjectKind::Text,
            Expr::Equation { .. } => ObjectKind::Equation,
            Expr::Tuple(_) | Expr::Relation { .. } | Expr::Matrix(_) | Expr::Interval { .. } => {
                ObjectKind::Expression
            }
            _ if self.name().is_some() => ObjectKind::Number,
            _ => ObjectKind::Expression,
        }
    }

    /// Verdien til et fritt tall, altså et tall som kan ha glider.
    pub(crate) fn free_number(&self) -> Option<f64> {
        match &self.expr {
            Expr::Assign { params: None, value, .. } => literal(value),
            _ => None,
        }
    }

    pub(crate) fn slider(&self) -> Option<SliderDto> {
        let value = self.free_number()?;
        let Range { min, max, step } = self.range;
        Some(SliderDto { value, min, max, step })
    }

    /// Et punkt der begge koordinatene er skrevet rett ut, kan dras.
    pub(crate) fn draggable(&self) -> bool {
        matches!(self.value(), Expr::Tuple(v) if v.len() == 2 && v.iter().all(|c| literal(c).is_some()))
            && self.params().is_none()
    }

    pub(crate) fn shape(&self) -> Shape<'_> {
        if let Some(params) = self.params() {
            return match params {
                [param] if !matches!(self.value(), Expr::Tuple(_) | Expr::List(_)) => {
                    Shape::Graph { param, body: self.value() }
                }
                _ => Shape::None,
            };
        }
        match self.value() {
            Expr::Tuple(v) if v.len() == 2 => Shape::Points(vec![(&v[0], &v[1])]),
            Expr::List(items) => Shape::Points(
                items
                    .iter()
                    .filter_map(|item| match item {
                        Expr::Tuple(v) if v.len() == 2 => Some((&v[0], &v[1])),
                        _ => None,
                    })
                    .collect(),
            ),
            Expr::Equation { lhs, rhs } => {
                for (side, other) in [(lhs, rhs), (rhs, lhs)] {
                    match &**side {
                        Expr::Symbol(s) if s == "y" && !uses(other, "y") => {
                            return Shape::Graph { param: "x", body: other };
                        }
                        Expr::Symbol(s) if s == "x" && !uses(other, "x") && !uses(other, "y") => {
                            return Shape::Vertical { value: other };
                        }
                        _ => {}
                    }
                }
                Shape::None
            }
            _ => Shape::None,
        }
    }
}

/// Navnene i uttrykket: symboler og kall av brukerfunksjoner.
pub(crate) fn dependencies(expr: &Expr) -> BTreeSet<String> {
    let mut out = expr.free_symbols();
    called(expr, &mut |name, _| {
        out.insert(name.to_owned());
    });
    out
}

/// Alle kall av ikke-innebygde funksjoner, med antall argumenter.
fn called(expr: &Expr, found: &mut dyn FnMut(&str, usize)) {
    if let Expr::Call { name, args } = expr
        && !is_builtin_function(name)
    {
        found(name, args.len());
    }
    for child in expr.children() {
        called(child, found);
    }
}

pub(crate) fn find<'a>(objects: &'a [Object], name: &str) -> Option<&'a Object> {
    objects.iter().find(|o| o.name() == Some(name))
}

/// Avhenger objektet av seg selv, direkte eller gjennom andre?
pub(crate) fn is_circular(objects: &[Object], object: &Object) -> bool {
    let Some(own) = object.name() else {
        return false;
    };
    let mut seen = BTreeSet::new();
    let mut queue: Vec<String> = dependencies(&object.expr).into_iter().collect();
    while let Some(name) = queue.pop() {
        if name == own {
            return true;
        }
        if seen.insert(name.clone())
            && let Some(next) = find(objects, &name).filter(|o| o.id != object.id)
        {
            queue.extend(dependencies(&next.expr));
        }
    }
    false
}

/// Navnene som er definert, slik at de leses som hele ord.
pub(crate) fn context<'a>(objects: impl IntoIterator<Item = &'a Object>) -> ParseContext {
    let mut ctx = ParseContext::new();
    for object in objects {
        if let Expr::Assign { name, params, .. } = &object.expr {
            match params {
                Some(_) => ctx.define_function(name.clone()),
                None => ctx.define_variable(name.clone()),
            }
        }
    }
    ctx
}

pub(crate) fn definitions(objects: &[Object]) -> Definitions {
    objects
        .iter()
        .filter_map(|o| match &o.expr {
            Expr::Assign { name, params, value } => Some((
                name.clone(),
                Definition { params: params.clone(), value: (**value).clone() },
            )),
            _ => None,
        })
        .collect()
}

pub(crate) fn error(code: &str, name: Option<&str>) -> ErrorDto {
    let quoted = name.map(|n| format!(" «{n}»")).unwrap_or_default();
    let message = match code {
        "unknownName" => format!("Ukjent navn{quoted}."),
        "unknownFunction" => format!("Ukjent funksjon{quoted}."),
        "arity" => format!("Feil antall argumenter til{quoted}."),
        "notANumber" => format!("Navnet{quoted} er ikke et tall."),
        "circular" => format!("Definisjonen av{quoted} viser til seg selv."),
        "nameTaken" => format!("Navnet{quoted} er allerede i bruk."),
        "unknownRow" => format!("Det finnes ingen tidligere rad{quoted}."),
        "tooLarge" => "Uttrykket blir for stort.".to_owned(),
        "notFound" => "Objektet finnes ikke.".to_owned(),
        "invalidRange" => "Glideren må ha minst < størst og et positivt steg.".to_owned(),
        _ => "Kan ikke regne ut dette som et tall.".to_owned(),
    };
    ErrorDto { code: code.to_owned(), name: name.map(str::to_owned), message }
}

pub(crate) fn eval_error(e: &EvalError) -> ErrorDto {
    match e {
        EvalError::UnknownSymbol(n) => error("unknownName", Some(n)),
        EvalError::UnknownFunction(n) => error("unknownFunction", Some(n)),
        EvalError::Arity(n) => error("arity", Some(n)),
        EvalError::NotNumeric => error("notNumeric", None),
    }
}

/// Mangler objektet noe for å kunne brukes? Sjekkes statisk, uten å regne.
pub(crate) fn check(objects: &[Object], object: &Object) -> Option<ErrorDto> {
    if is_circular(objects, object) {
        return Some(error("circular", object.name()));
    }
    let params = object.params().unwrap_or_default();
    let is_equation = matches!(object.value(), Expr::Equation { .. } | Expr::Relation { .. });
    for symbol in object.expr.free_symbols() {
        if params.contains(&symbol) || (is_equation && COORDINATES.contains(&symbol.as_str())) {
            continue;
        }
        match find(objects, &symbol) {
            None => return Some(error("unknownName", Some(&symbol))),
            Some(o) if o.kind() != ObjectKind::Number => {
                return Some(error("notANumber", Some(&symbol)));
            }
            Some(_) => {}
        }
    }
    let mut problem = None;
    called(&object.expr, &mut |name, count| {
        if problem.is_some() {
            return;
        }
        match find(objects, name).map(Object::params) {
            Some(Some(p)) if p.len() == count => {}
            Some(Some(_)) => problem = Some(error("arity", Some(name))),
            _ => problem = Some(error("unknownFunction", Some(name))),
        }
    });
    if problem.is_some() {
        return problem;
    }
    // Feil lenger nede i kjeden gjør også dette objektet ubrukelig.
    dependencies(&object.expr)
        .iter()
        .filter_map(|name| find(objects, name))
        .find_map(|dependency| check(objects, dependency))
}

/// Evalueringsmiljøet over objektene. Vern mot sykluser og eksponentielle kjeder.
pub(crate) struct StoreEnv<'a> {
    objects: &'a [Object],
    depth: Cell<u32>,
    lookups: Cell<u32>,
    /// Den innerste feilen; `Env` kan bare svare «ukjent».
    cause: RefCell<Option<EvalError>>,
}

/// Parametrene til en brukerfunksjon, med globale navn bak.
struct Scope<'a, 'b> {
    names: &'a [String],
    values: &'a [f64],
    global: &'a StoreEnv<'b>,
}

impl Env for Scope<'_, '_> {
    fn var(&self, name: &str) -> Option<f64> {
        match self.names.iter().position(|n| n == name) {
            Some(i) => self.values.get(i).copied(),
            None => self.global.var(name),
        }
    }

    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        self.global.call(name, args)
    }
}

impl<'a> StoreEnv<'a> {
    pub(crate) fn new(objects: &'a [Object]) -> Self {
        StoreEnv { objects, depth: Cell::new(0), lookups: Cell::new(0), cause: RefCell::new(None) }
    }

    fn guarded(&self, evaluate: impl FnOnce() -> Result<f64, EvalError>) -> Option<f64> {
        if self.depth.get() >= MAX_DEPTH || self.lookups.get() >= MAX_LOOKUPS {
            return None;
        }
        self.depth.set(self.depth.get() + 1);
        self.lookups.set(self.lookups.get() + 1);
        let result = evaluate();
        self.depth.set(self.depth.get() - 1);
        match result {
            Ok(v) => Some(v),
            Err(e) => {
                self.cause.borrow_mut().get_or_insert(e);
                None
            }
        }
    }

    /// Regn ut et uttrykk. Hver utregning får sitt eget budsjett av oppslag.
    pub(crate) fn eval(&self, expr: &Expr) -> Result<f64, EvalError> {
        self.lookups.set(0);
        self.cause.borrow_mut().take();
        eval_f64(expr, self).map_err(|e| self.cause.borrow_mut().take().unwrap_or(e))
    }

    /// Verdien av `body` med `param = x`; NaN når den ikke kan regnes ut.
    pub(crate) fn at(&self, param: &str, body: &Expr, x: f64) -> f64 {
        self.lookups.set(0);
        let names = [param.to_owned()];
        let scope = Scope { names: &names, values: &[x], global: self };
        eval_f64(body, &scope).unwrap_or(f64::NAN)
    }

    /// Verdien av et tall, punkt eller en liste.
    pub(crate) fn value(&self, expr: &Expr) -> Result<Value, EvalError> {
        let all = |items: &[Expr]| items.iter().map(|i| self.value(i)).collect::<Result<_, _>>();
        match expr {
            Expr::Tuple(items) => Ok(Value::Tuple(all(items)?)),
            Expr::List(items) => Ok(Value::List(all(items)?)),
            Expr::Symbol(name) => match find(self.objects, name) {
                Some(o) if o.params().is_none() && o.kind() != ObjectKind::Number => {
                    if is_circular(self.objects, o) {
                        Err(EvalError::NotNumeric)
                    } else {
                        self.value(o.value())
                    }
                }
                _ => self.eval(expr).map(Value::Number),
            },
            other => self.eval(other).map(Value::Number),
        }
    }
}

impl Env for StoreEnv<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        let object = find(self.objects, name).filter(|o| o.params().is_none())?;
        self.guarded(|| eval_f64(object.value(), self))
    }

    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        let object = find(self.objects, name)?;
        let names = object.params().filter(|p| p.len() == args.len())?;
        self.guarded(|| eval_f64(object.value(), &Scope { names, values: args, global: self }))
    }
}
