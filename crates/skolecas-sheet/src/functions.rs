//! Regnearkfunksjonene og miljøet formler evalueres i.

use skolecas_expr::msg;
use std::cell::RefCell;

use skolecas_expr::commands::{self, Op, Owner};
use skolecas_expr::{BindVar, Env, EvalError, Expr, RelOp, UnaryOp, eval_f64};

use crate::aggregate::{Aggregates, Collected, Gathered, Ordered, Spread, Totals};
use crate::error::CellError;
use crate::formula::range_of;
use crate::refs::{CellRange, CellRef};
use crate::scan::RANGE;
use crate::sheet::{Sheet, Value, parse_number};
use crate::statistics::{Comparison, approx};
use skolecas_num::exact;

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

    /// Les et område inn i `out`, delt med de andre formlene i omregningen når det går. Gir
    /// feilen i den første feilcellen.
    fn read<T: Gathered>(&self, range: CellRange, out: &mut Collected<T>) -> Option<CellError> {
        match self.shared {
            Some(shared) => shared.borrow_mut().collect(self.sheet, range, out),
            None => Aggregates::default().collect(self.sheet, range, out),
        }
    }

    /// Verdiene i argumentene. Tomme celler hoppes over. Med `strict` gir en feilcelle feil,
    /// ellers hoppes den også over.
    fn gather<T: Gathered>(
        &self,
        args: &[Expr],
        strict: bool,
        out: &mut Collected<T>,
    ) -> Result<(), EvalError> {
        for arg in args {
            if let Some(range) = range_argument(arg) {
                if let Some(e) = self.read(range, out).filter(|_| strict) {
                    self.fail(e);
                }
                continue;
            }
            match arg {
                Expr::List(items) => self.gather(items, strict, out)?,
                Expr::Text(_) => {}
                _ => {
                    let v = eval_f64(arg, self)?;
                    if v.is_finite() {
                        out.loose.take(&Value::Number(v));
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
        match f {
            Function::Median | Function::Quartile1 | Function::Quartile3 => self.ranked(f, args),
            Function::Stdev | Function::Stdevp | Function::Variance | Function::Variancep => {
                self.spread(f, args)
            }
            _ => self.totals(f, args),
        }
    }

    fn no_numbers(&self) -> f64 {
        self.fail(CellError::Value(msg!("cell.noNumbers")))
    }

    fn too_few_numbers(&self) -> f64 {
        self.fail(CellError::DivZero)
    }

    /// Sum, antall, snitt, minste eller største verdi.
    fn totals(&self, f: Function, args: &[Expr]) -> Result<f64, EvalError> {
        let mut found = Collected::<Totals>::default();
        // Antall hopper over feilceller; de andre arver feilen.
        self.gather(args, f != Function::Count, &mut found)?;
        if self.failed().is_some() {
            return Ok(f64::NAN);
        }
        let mut all = found.loose;
        found.stretches.iter().for_each(|s| all.merge(&s.data));
        let empty = all.count == 0;
        Ok(match f {
            Function::Sum => all.sum.value(),
            Function::Count => all.count as f64,
            Function::Mean if empty => self.too_few_numbers(),
            Function::Mean => all.sum.divided(all.count),
            _ if empty => self.no_numbers(),
            Function::Min => all.min,
            Function::Max => all.max,
            _ => unreachable!("håndtert i apply"),
        })
    }

    /// Varians og standardavvik.
    fn spread(&self, f: Function, args: &[Expr]) -> Result<f64, EvalError> {
        let mut found = Collected::<Spread>::default();
        self.gather(args, true, &mut found)?;
        if self.failed().is_some() {
            return Ok(f64::NAN);
        }
        let mut all = found.loose;
        found.stretches.iter().for_each(|s| all.merge(&s.data));
        let sample = matches!(f, Function::Stdev | Function::Variance);
        let n = all.count;
        if n < 1 + u64::from(sample) {
            return Ok(self.too_few_numbers());
        }
        let divisor = n - u64::from(sample);
        Ok(match f {
            Function::Stdev | Function::Stdevp => {
                exact::deviation(&all.sum, &all.squares, n, divisor)
            }
            _ => exact::variance(&all.sum, &all.squares, n, divisor),
        })
    }

    /// Median og kvartiler.
    fn ranked(&self, f: Function, args: &[Expr]) -> Result<f64, EvalError> {
        let mut found = Collected::<Ordered>::default();
        self.gather(args, true, &mut found)?;
        if self.failed().is_some() {
            return Ok(f64::NAN);
        }
        let numbers = found.sorted();
        if numbers.count == 0 {
            return Ok(self.no_numbers());
        }
        Ok(match f {
            Function::Median => numbers.median(),
            Function::Quartile1 => numbers.quartiles().0,
            _ => numbers.quartiles().1,
        })
    }

    /// Det `AntallHvis` teller i: tall og tekst i et område, ellers tallene i uttrykket.
    fn counted(&self, target: &Expr) -> Result<Collected<Ordered>, EvalError> {
        let mut found = Collected::<Ordered>::default();
        match range_argument(target) {
            // Feilceller telles ikke.
            Some(range) => _ = self.read(range, &mut found),
            None => self.counted_in_order(target, &mut found.loose.numbers)?,
        }
        Ok(found)
    }

    /// Tallene `AntallHvis` teller i, i rekkefølge.
    fn counted_in_order(&self, target: &Expr, out: &mut Vec<f64>) -> Result<(), EvalError> {
        if let Some(range) = range_argument(target) {
            self.sheet.for_each_value(range, |v| out.extend(v.number()));
            return Ok(());
        }
        match target {
            Expr::List(items) => {
                for item in items {
                    match range_argument(item) {
                        Some(range) => self.sheet.for_each_value(range, |v| match v {
                            Value::Number(v) => out.push(*v),
                            Value::Error(e) => _ = self.fail(e.clone()),
                            _ => {}
                        }),
                        None => self.counted_in_order(item, out)?,
                    }
                }
            }
            Expr::Text(_) => {}
            _ => {
                let v = eval_f64(target, self)?;
                if v.is_finite() {
                    out.push(v);
                } else {
                    self.fail(CellError::Num);
                }
            }
        }
        Ok(())
    }

    fn count_if(&self, args: &[Expr]) -> Result<f64, EvalError> {
        let [target, criterion] = args else {
            return Err(EvalError::Arity("AntallHvis".into()));
        };
        if criterion.free_symbols().contains("x") {
            return self.count_where(target, criterion);
        }
        let found = self.counted(target)?;
        let (comparison, wanted) = match self.operand(criterion)? {
            Operand::Text(t) => {
                let (comparison, rest) = split_criterion(&t);
                match parse_number(rest) {
                    Some(v) => (comparison, Operand::Number(v)),
                    None if matches!(comparison, Comparison::Equal | Comparison::Unequal) => {
                        (comparison, Operand::Text(rest.to_owned()))
                    }
                    None => {
                        return Ok(self.fail(CellError::Value(msg!("cell.criterion", text = &t))));
                    }
                }
            }
            number => (Comparison::Equal, number),
        };
        let count = match wanted {
            // Tekst er aldri lik et tall.
            Operand::Number(v) if comparison == Comparison::Unequal => {
                found.count_numbers(comparison, v) + found.text_count()
            }
            Operand::Number(v) => found.count_numbers(comparison, v),
            Operand::Text(t) => {
                let equal = found.count_text(&t.to_lowercase());
                match comparison {
                    Comparison::Unequal => found.number_count() + found.text_count() - equal,
                    _ => equal,
                }
            }
        };
        Ok(count as f64)
    }

    /// `AntallHvis` med et vilkår i `x`. En sammenlikning av `x` med noe annet regnes ut én gang
    /// og slås opp; andre vilkår prøves for hvert tall.
    fn count_where(&self, target: &Expr, criterion: &Expr) -> Result<f64, EvalError> {
        if let Some((comparison, other)) = comparison_with_x(criterion) {
            let found = self.counted(target)?;
            if found.number_count() == 0 {
                return Ok(0.0);
            }
            let bound = BindVar { name: "x", value: 0.0, parent: self };
            let wanted = eval_f64(other, &bound)?;
            // Et ukjent tall gjør vilkåret ukjent for alle.
            if wanted.is_nan() {
                return Ok(0.0);
            }
            return Ok(found.count_numbers(comparison, wanted) as f64);
        }
        let mut numbers = Vec::new();
        self.counted_in_order(target, &mut numbers)?;
        let mut count = 0usize;
        for v in numbers {
            let bound = BindVar { name: "x", value: v, parent: self };
            let holds = eval_f64(criterion, &bound)?;
            count += usize::from(!holds.is_nan() && holds != 0.0);
        }
        Ok(count as f64)
    }
}

/// `x ∘ a` eller `a ∘ x`, der `a` ikke avhenger av `x`.
fn comparison_with_x(criterion: &Expr) -> Option<(Comparison, &Expr)> {
    let (comparison, lhs, rhs) = match criterion {
        Expr::Relation { op, lhs, rhs } => {
            let comparison = match op {
                RelOp::Lt => Comparison::Less,
                RelOp::Le => Comparison::LessOrEqual,
                RelOp::Gt => Comparison::Greater,
                RelOp::Ge => Comparison::GreaterOrEqual,
                RelOp::Ne => return None,
            };
            (comparison, &**lhs, &**rhs)
        }
        Expr::Call { name, args } if name == EQUALS => {
            let [a, b] = &args[..] else { return None };
            (Comparison::Equal, a, b)
        }
        // `x != a` er skrevet om til «ikke lik».
        Expr::Unary { op: UnaryOp::Not, expr } => {
            let (comparison, other) = comparison_with_x(expr)?;
            return (comparison == Comparison::Equal && matches!(&**expr, Expr::Call { .. }))
                .then_some((Comparison::Unequal, other));
        }
        _ => return None,
    };
    let is_x = |e: &Expr| matches!(e, Expr::Symbol(s) if s == "x");
    if is_x(lhs) && !rhs.mentions("x") {
        Some((comparison, rhs))
    } else if is_x(rhs) && !lhs.mentions("x") {
        Some((comparison.mirrored(), lhs))
    } else {
        None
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

/// Del `">=4"` i sammenlikning og verdi.
fn split_criterion(s: &str) -> (Comparison, &str) {
    use Comparison::*;
    const OPERATORS: &[(&str, Comparison)] = &[
        (">=", GreaterOrEqual),
        ("<=", LessOrEqual),
        ("<>", Unequal),
        ("!=", Unequal),
        ("≥", GreaterOrEqual),
        ("≤", LessOrEqual),
        ("≠", Unequal),
        (">", Greater),
        ("<", Less),
        ("=", Equal),
    ];
    let s = s.trim();
    OPERATORS
        .iter()
        .find_map(|(written, c)| s.strip_prefix(written).map(|rest| (*c, rest.trim())))
        .unwrap_or((Equal, s))
}

pub(crate) fn eval_error(e: EvalError) -> CellError {
    match e {
        EvalError::UnknownSymbol(_) | EvalError::UnknownFunction(_) => CellError::Name(e.message()),
        EvalError::Arity(_) | EvalError::NotNumeric | EvalError::Cross => {
            CellError::Value(e.message())
        }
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
