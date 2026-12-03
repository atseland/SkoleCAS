//! Regnearkfunksjonene og miljøet formler evalueres i.

use std::cell::RefCell;

use skolecas_expr::{BindVar, Env, EvalError, Expr, eval_f64};

use crate::error::CellError;
use crate::formula::range_of;
use crate::refs::{CellRange, CellRef};
use crate::scan::RANGE;
use crate::sheet::{Sheet, Value, parse_number};

/// Likhet, skrevet om fra `=`.
pub(crate) const EQUALS: &str = "CellEquals";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Function {
    Sum,
    Mean,
    Median,
    Min,
    Max,
    Count,
    Stdev,
    Stdevp,
    Variance,
    Variancep,
    Quartile1,
    Quartile3,
    CountIf,
}

/// Navnet i uttrykket (må leses som ett ord av parseren), funksjonen og aliasene.
const TABLE: &[(&str, Function, &[&str])] = &[
    ("Sum", Function::Sum, &["sum", "summer"]),
    ("Mean", Function::Mean, &["mean", "snitt", "gjennomsnitt", "average"]),
    ("Median", Function::Median, &["median"]),
    ("Min", Function::Min, &["min", "minimum"]),
    ("Max", Function::Max, &["max", "maks", "maksimum"]),
    ("Count", Function::Count, &["count", "antall"]),
    ("Stdev", Function::Stdev, &["stdev", "stdav", "stddev", "stdavs", "standardavvik"]),
    ("Stdevp", Function::Stdevp, &["stdevp", "stdavp", "stddevp", "standardavvikp"]),
    ("Variance", Function::Variance, &["variance", "varians", "var"]),
    ("Variancep", Function::Variancep, &["variancep", "variansp", "varp"]),
    ("Quartile1", Function::Quartile1, &["q1", "quartile1", "kvartil1"]),
    ("Quartile3", Function::Quartile3, &["q3", "quartile3", "kvartil3"]),
    ("CountIf", Function::CountIf, &["countif", "antallhvis"]),
];

/// Navnet parseren skal få, for et navn brukeren skrev (uavhengig av store og små bokstaver).
pub(crate) fn canonical(written: &str) -> Option<&'static str> {
    let lower = written.to_lowercase();
    if lower == "if" || lower == "hvis" {
        // Evaluatorens egen `If`, som bare regner ut grenen som velges.
        return Some("If");
    }
    TABLE.iter().find(|(_, _, a)| a.contains(&lower.as_str())).map(|(n, _, _)| *n)
}

/// Navnene en formel godtar (uavhengig av store og små bokstaver), for kommandohjelpen.
pub fn function_names() -> impl Iterator<Item = &'static str> {
    TABLE.iter().flat_map(|(_, _, aliases)| aliases.iter().copied()).chain(["if", "hvis"])
}

pub(crate) fn is_function(name: &str) -> bool {
    TABLE.iter().any(|(n, _, _)| *n == name)
}

fn function(name: &str) -> Option<Function> {
    TABLE.iter().find(|(n, _, _)| *n == name).map(|(_, f, _)| *f)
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
    error: RefCell<Option<CellError>>,
}

impl<'a> Scope<'a> {
    pub fn new(sheet: &'a Sheet, external: &'a dyn Env) -> Self {
        Scope { sheet, external, error: RefCell::new(None) }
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
            Value::Text(_) => self.fail(CellError::Value(format!("{c} inneholder tekst"))),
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
            let range = match arg {
                Expr::Call { name, args } if name == RANGE => range_of(args),
                Expr::Symbol(s) => CellRef::from_symbol(s).map(CellRange::single),
                _ => None,
            };
            if let Some(range) = range {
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
        let mut v = Vec::new();
        self.numbers(args, f != Function::Count, &mut v)?;
        if self.failed().is_some() {
            return Ok(f64::NAN);
        }
        let none = || self.fail(CellError::Value("det er ingen tall i området".into()));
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
            Function::CountIf => unreachable!("håndtert over"),
        })
    }

    fn count_if(&self, args: &[Expr]) -> Result<f64, EvalError> {
        let [target, criterion] = args else {
            return Err(EvalError::Arity("AntallHvis".into()));
        };
        let range = match target {
            Expr::Call { name, args } if name == RANGE => range_of(args),
            Expr::Symbol(s) => CellRef::from_symbol(s).map(CellRange::single),
            _ => None,
        };
        let mut values = Vec::new();
        match range {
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
                    None => return Ok(self.fail(CellError::Value(format!("ugyldig vilkår «{t}»")))),
                }
            }
            number => ("=", number),
        };
        let count = values.iter().filter(|v| satisfies(v, op, &wanted)).count();
        Ok(count as f64)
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
        EvalError::UnknownSymbol(_) | EvalError::UnknownFunction(_) => {
            CellError::Name(e.to_string())
        }
        EvalError::Arity(_) | EvalError::NotNumeric => CellError::Value(e.to_string()),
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
                    self.fail(CellError::Value("et område kan bare brukes i en funksjon".into()))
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
