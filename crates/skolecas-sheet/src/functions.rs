//! Regnearkfunksjonene og miljøet formler evalueres i.

use skolecas_expr::msg;
use std::cell::RefCell;

use skolecas_expr::commands::{self, Op, Owner};
use skolecas_expr::{BindVar, Env, EvalError, Expr, eval_f64};

use crate::aggregate::{Aggregate, Aggregates};
use crate::error::CellError;
use crate::formula::range_of;
use crate::refs::{CellRange, CellRef};
use crate::scan::RANGE;
use crate::sheet::{Sheet, Value, parse_number};

/// Likhet, skrevet om fra `=`.
pub(crate) const EQUALS: &str = "CellEquals";

use skolecas_expr::commands::SheetOp as Function;

/// Navnet parseren skal få, for et navn brukeren skrev (uavhengig av store og små bokstaver).
/// Navnene står i kommandoregisteret ([`skolecas_expr::commands`]).
pub(crate) fn canonical(written: &str) -> Option<&'static str> {
    match commands::find_any_case(Owner::Sheet, written)?.op {
        Op::Sheet(function) => Some(function.expression_name()),
        _ => None,
    }
}

/// Navnene en formel godtar (uavhengig av store og små bokstaver), for kommandohjelpen.
pub fn function_names() -> impl Iterator<Item = &'static str> {
    commands::names(Owner::Sheet)
}

pub(crate) fn is_function(name: &str) -> bool {
    function(name).is_some()
}

/// Regnearkfunksjonen med dette navnet i uttrykket. `If` regnes ut av den felles evaluatoren.
fn function(name: &str) -> Option<Function> {
    commands::of(Owner::Sheet).find_map(|row| match row.op {
        Op::Sheet(f) if f != Function::If && f.expression_name() == name => Some(f),
        _ => None,
    })
}

fn uses_cells(expr: &Expr) -> bool {
    match expr {
        Expr::Symbol(s) => CellRef::from_symbol(s).is_some(),
        _ => expr.children().into_iter().any(uses_cells),
    }
}

fn approx(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
}

fn truth(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

/// En side av en sammenlikning.
enum Operand {
    Number(f64),
    Text(String),
}

fn equal(a: &Operand, b: &Operand) -> bool {
    match (a, b) {
        (Operand::Number(a), Operand::Number(b)) => approx(*a, *b),
        (Operand::Text(a), Operand::Text(b)) => a.to_lowercase() == b.to_lowercase(),
        _ => false,
    }
}

/// Miljøet en formel evalueres i. [`Env`] kan ikke bære cellefeil, så den første feilen
/// huskes her og må leses etter evalueringen.
pub(crate) struct Scope<'a> {
    pub sheet: &'a Sheet,
    pub external: &'a dyn Env,
    /// Det andre formler i samme omregning har lest av områder.
    shared: Option<&'a RefCell<Aggregates>>,
    error: RefCell<Option<CellError>>,
}

impl<'a> Scope<'a> {
    pub fn new(sheet: &'a Sheet, external: &'a dyn Env) -> Self {
        Scope { sheet, external, shared: None, error: RefCell::new(None) }
    }

    /// Del det som leses av områder, med formlene som bruker samme `shared`. Bare for formler
    /// der alle cellene i områdene er ferdig utregnet.
    pub fn sharing(self, shared: &'a RefCell<Aggregates>) -> Self {
        Scope { shared: Some(shared), ..self }
    }

    fn fail(&self, e: CellError) -> f64 {
        self.error.borrow_mut().get_or_insert(e);
        f64::NAN
    }

    fn failed(&self) -> Option<CellError> {
        self.error.borrow().clone()
    }

    fn cell_number(&self, c: CellRef) -> f64 {
        match self.sheet.value(c) {
            Value::Empty => 0.0,
            Value::Number(v) => *v,
            Value::Text(_) => {
                self.fail(CellError::Value(msg!("cell.containsText", cell = c.to_string())))
            }
            Value::Error(e) => self.fail(e.clone()),
        }
    }

    /// Verdien en formel viser.
    pub fn value(&self, expr: &Expr) -> Value {
        let result = self.top(expr);
        match self.failed() {
            Some(e) => Value::Error(e),
            None => result,
        }
    }

    /// Øverst i en formel kan resultatet også være tekst.
    fn top(&self, expr: &Expr) -> Value {
        match expr {
            Expr::Text(t) => return Value::Text(t.clone()),
            Expr::Symbol(s) => {
                if let Some(c) = CellRef::from_symbol(s) {
                    return match self.sheet.value(c) {
                        Value::Empty => Value::Number(0.0),
                        v => v.clone(),
                    };
                }
            }
            Expr::Call { name, args } if name == "If" && args.len() >= 2 => {
                return self.branch(args);
            }
            _ => {}
        }
        match eval_f64(expr, self) {
            Err(e) => Value::Error(eval_error(e)),
            Ok(v) if v.is_finite() => Value::Number(v + 0.0),
            Ok(_) if self.failed().is_none() && self.divides_by_zero(expr) => {
                Value::Error(CellError::DivZero)
            }
            Ok(_) => Value::Error(CellError::Num),
        }
    }

    /// `Hvis(b1; v1; b2; v2; …; ellers)` øverst i en formel, der grenene også kan være tekst.
    fn branch(&self, args: &[Expr]) -> Value {
        let (pairs, rest) = args.as_chunks::<2>();
        for [test, value] in pairs {
            match eval_f64(test, self) {
                Err(e) => return Value::Error(eval_error(e)),
                Ok(c) if c.is_nan() => return Value::Error(CellError::Num),
                Ok(c) if c != 0.0 => return self.top(value),
                Ok(_) => {}
            }
        }
        rest.first().map_or(Value::Empty, |e| self.top(e))
    }

    fn divides_by_zero(&self, expr: &Expr) -> bool {
        use skolecas_expr::BinaryOp;
        let zero = |e: &Expr| eval_f64(e, self).is_ok_and(|v| v == 0.0);
        let here = match expr {
            Expr::Binary { op: BinaryOp::Div, rhs, .. } => zero(rhs),
            Expr::Binary { op: BinaryOp::Pow, lhs, rhs } => {
                zero(lhs) && eval_f64(rhs, self).is_ok_and(|v| v < 0.0)
            }
            Expr::Call { name, args } if name == "mod" => args.get(1).is_some_and(zero),
            Expr::Call { name, .. } if name == RANGE => false,
            _ => false,
        };
        here || expr.children().into_iter().any(|c| self.divides_by_zero(c))
    }

    fn operand(&self, expr: &Expr) -> Result<Operand, EvalError> {
        Ok(match expr {
            Expr::Text(t) => Operand::Text(t.clone()),
            Expr::Symbol(s) => match CellRef::from_symbol(s).map(|c| self.sheet.value(c)) {
                Some(Value::Text(t)) => Operand::Text(t.clone()),
                _ => Operand::Number(eval_f64(expr, self)?),
            },
            _ => Operand::Number(eval_f64(expr, self)?),
        })
    }

    fn equals(&self, args: &[Expr]) -> Result<f64, EvalError> {
        let [a, b] = args else {
            return Err(EvalError::Arity("=".into()));
        };
        // En tom celle er lik både 0 og den tomme teksten.
        let empty = |e: &Expr| matches!(e, Expr::Symbol(s) if CellRef::from_symbol(s).is_some_and(|c| *self.sheet.value(c) == Value::Empty));
        let blank = |e: &Expr| matches!(e, Expr::Text(t) if t.is_empty());
        if (empty(a) && blank(b)) || (blank(a) && empty(b)) {
            return Ok(1.0);
        }
        let (a, b) = (self.operand(a)?, self.operand(b)?);
        let unknown = |o: &Operand| matches!(o, Operand::Number(v) if v.is_nan());
        if unknown(&a) || unknown(&b) {
            return Ok(f64::NAN);
        }
        Ok(truth(equal(&a, &b)))
    }

    /// Tallene i argumentene. Tomme celler og tekst hoppes over. Med `strict` gir en feilcelle
    /// feil, ellers hoppes den også over.
    fn numbers(&self, args: &[Expr], strict: bool, out: &mut Vec<f64>) -> Result<(), EvalError> {
        for arg in args {
            if let Some(range) = range_argument(arg) {
                self.sheet.for_each_value(range, |v| match v {
                    Value::Number(v) => out.push(*v),
                    Value::Error(e) if strict => _ = self.fail(e.clone()),
                    _ => {}
                });
                continue;
            }
            match arg {
                Expr::List(items) => self.numbers(items, strict, out)?,
                Expr::Text(_) => {}
                _ => {
                    let v = eval_f64(arg, self)?;
                    if v.is_finite() {
                        out.push(v);
                    } else if strict {
                        self.fail(CellError::Num);
                    }
                }
            }
        }
        Ok(())
    }

    fn apply(&self, f: Function, name: &str, args: &[Expr]) -> Result<f64, EvalError> {
        if f == Function::CountIf {
            return self.count_if(args);
        }
        if args.is_empty() {
            return Err(EvalError::Arity(name.into()));
        }
        if let Some(value) = self.aggregated(f, args) {
            return Ok(value);
        }
        let mut v = Vec::new();
        self.numbers(args, f != Function::Count, &mut v)?;
        if self.failed().is_some() {
            return Ok(f64::NAN);
        }
        let none = || self.no_numbers();
        let too_few = || self.fail(CellError::DivZero);
        use skolecas_num as num;
        Ok(match f {
            Function::Sum => num::sum(&v),
            Function::Count => v.len() as f64,
            Function::Mean => num::mean(&v).unwrap_or_else(too_few),
            Function::Median => num::median(&v).unwrap_or_else(none),
            Function::Min => v.iter().copied().reduce(f64::min).unwrap_or_else(none),
            Function::Max => v.iter().copied().reduce(f64::max).unwrap_or_else(none),
            Function::Stdev => num::stddev_sample(&v).unwrap_or_else(too_few),
            Function::Stdevp => num::stddev_population(&v).unwrap_or_else(too_few),
            Function::Variance => num::variance_sample(&v).unwrap_or_else(too_few),
            Function::Variancep => num::variance_population(&v).unwrap_or_else(too_few),
            Function::Quartile1 => num::quartiles(&v).map_or_else(none, |q| q.q1),
            Function::Quartile3 => num::quartiles(&v).map_or_else(none, |q| q.q3),
            Function::CountIf | Function::If => unreachable!("håndtert over"),
        })
    }

    fn no_numbers(&self) -> f64 {
        self.fail(CellError::Value(msg!("cell.noNumbers")))
    }

    /// Sum, antall, snitt, minste eller største verdi i ett område, ut fra det omregningen alt
    /// har lest. `None` når formelen må regnes ut fra tallene selv.
    fn aggregated(&self, f: Function, args: &[Expr]) -> Option<f64> {
        let shared = self.shared?;
        if !matches!(
            f,
            Function::Sum | Function::Count | Function::Mean | Function::Min | Function::Max
        ) {
            return None;
        }
        let [arg] = args else { return None };
        let Aggregate { totals, error } = shared.borrow_mut().of(self.sheet, range_argument(arg)?);
        // Antall hopper over feilceller; de andre arver feilen.
        if let Some(e) = error.filter(|_| f != Function::Count) {
            self.fail(e);
        }
        if self.failed().is_some() {
            return Some(f64::NAN);
        }
        let empty = totals.count == 0;
        Some(match f {
            Function::Sum => totals.sum.value(),
            Function::Count => f64::from(totals.count),
            Function::Mean if empty => self.fail(CellError::DivZero),
            Function::Mean => totals.sum.value() / f64::from(totals.count),
            _ if empty => self.no_numbers(),
            Function::Min => totals.min,
            _ => totals.max,
        })
    }

    fn count_if(&self, args: &[Expr]) -> Result<f64, EvalError> {
        let [target, criterion] = args else {
            return Err(EvalError::Arity("AntallHvis".into()));
        };
        let mut values = Vec::new();
        match range_argument(target) {
            Some(r) => self.sheet.for_each_value(r, |v| match v {
                Value::Number(v) => values.push(Operand::Number(*v)),
                Value::Text(t) => values.push(Operand::Text(t.clone())),
                _ => {}
            }),
            None => {
                let mut v = Vec::new();
                self.numbers(std::slice::from_ref(target), true, &mut v)?;
                values.extend(v.into_iter().map(Operand::Number));
            }
        }
        if criterion.free_symbols().contains("x") {
            let mut count = 0usize;
            for v in &values {
                if let Operand::Number(v) = v {
                    let bound = BindVar { name: "x", value: *v, parent: self };
                    let holds = eval_f64(criterion, &bound)?;
                    count += usize::from(!holds.is_nan() && holds != 0.0);
                }
            }
            return Ok(count as f64);
        }
        let (op, wanted) = match self.operand(criterion)? {
            Operand::Text(t) => {
                let (op, rest) = split_criterion(&t);
                match parse_number(rest) {
                    Some(v) => (op, Operand::Number(v)),
                    None if matches!(op, "=" | "<>") => (op, Operand::Text(rest.to_owned())),
                    None => {
                        return Ok(self.fail(CellError::Value(msg!("cell.criterion", text = &t))));
                    }
                }
            }
            number => ("=", number),
        };
        let count = values.iter().filter(|v| satisfies(v, op, &wanted)).count();
        Ok(count as f64)
    }
}

/// Området et argument viser til: `A1:B5` eller én celle.
fn range_argument(arg: &Expr) -> Option<CellRange> {
    match arg {
        Expr::Call { name, args } if name == RANGE => range_of(args),
        Expr::Symbol(s) => CellRef::from_symbol(s).map(CellRange::single),
        _ => None,
    }
}

fn satisfies(v: &Operand, op: &str, wanted: &Operand) -> bool {
    match (op, v, wanted) {
        ("=", v, w) => equal(v, w),
        ("<>", v, w) => !equal(v, w),
        ("<", Operand::Number(v), Operand::Number(w)) => v < w,
        ("<=", Operand::Number(v), Operand::Number(w)) => v <= w,
        (">", Operand::Number(v), Operand::Number(w)) => v > w,
        (">=", Operand::Number(v), Operand::Number(w)) => v >= w,
        _ => false,
    }
}

/// Del `">=4"` i operator og verdi.
fn split_criterion(s: &str) -> (&'static str, &str) {
    const OPERATORS: &[(&str, &str)] = &[
        (">=", ">="),
        ("<=", "<="),
        ("<>", "<>"),
        ("!=", "<>"),
        ("≥", ">="),
        ("≤", "<="),
        ("≠", "<>"),
        (">", ">"),
        ("<", "<"),
        ("=", "="),
    ];
    let s = s.trim();
    OPERATORS
        .iter()
        .find_map(|(written, op)| s.strip_prefix(written).map(|rest| (*op, rest.trim())))
        .unwrap_or(("=", s))
}

pub(crate) fn eval_error(e: EvalError) -> CellError {
    match e {
        EvalError::UnknownSymbol(_) | EvalError::UnknownFunction(_) => CellError::Name(e.message()),
        EvalError::Arity(_) | EvalError::NotNumeric => CellError::Value(e.message()),
    }
}

impl Env for Scope<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        match CellRef::from_symbol(name) {
            Some(c) => Some(self.cell_number(c)),
            None => self.external.var(name),
        }
    }

    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        // Hit kommer likheter inne i et vilkår i `x`, se `BindVar::call_expr`.
        match (name, args) {
            (EQUALS, [a, b]) if a.is_nan() || b.is_nan() => Some(f64::NAN),
            (EQUALS, [a, b]) => Some(truth(approx(*a, *b))),
            _ => self.external.call(name, args),
        }
    }

    fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
        if name == RANGE {
            return range_of(args).map(|r| {
                Ok(if r.start() == r.end() {
                    self.cell_number(r.start())
                } else {
                    self.fail(CellError::Value(msg!("cell.rangeOutsideFunction")))
                })
            });
        }
        if name == EQUALS {
            return Some(self.equals(args));
        }
        // Objektfunksjoner i appen har forrang når ingen celler er involvert.
        if !args.iter().any(uses_cells)
            && let Some(r) = self.external.call_expr(name, args)
        {
            return Some(r);
        }
        function(name).map(|f| self.apply(f, name, args))
    }

    fn degrees(&self) -> bool {
        self.external.degrees()
    }
}
