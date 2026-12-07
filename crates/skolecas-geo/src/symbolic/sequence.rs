//! Rekursive følger: `a(n) := 2a(n-1) + 3a(n-2)` med startverdier. Leddene regnes eksakt, ett for
//! ett fra start, og huskes mens uttrykket regnes ut. Det er aldri rekursive kall.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use super::*;
use skolecas_expr::Number;
use skolecas_expr::sequence::int_literal;

/// Høyeste leddnummer som regnes ut.
pub const MAX_INDEX: i64 = 10_000;
/// Flere sifre enn dette i et ledd gir ikke et svar (`a(n) = (a(n-1) - 1)^2` dobler sifrene).
const MAX_DIGITS: usize = 100_000;
/// Står i stedet for et ledd under første indeks, så en `Hvis` kan velge bort grenen.
const MISSING: &str = "\u{0}missing";

/// Definisjonen av en følge, samlet fra én eller flere rader.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sequence {
    /// Indeksvariabelen og formelen. Mangler den, er det bare startverdier så langt.
    pub formula: Option<(String, Expr)>,
    /// Første indeks formelen gjelder for, når eleven har skrevet `n >= k`.
    pub from: Option<i64>,
    pub starts: BTreeMap<i64, Expr>,
}

/// Leddene regnet ut så langt, fra første indeks.
pub(super) struct Table {
    first: i64,
    values: Vec<Expr>,
}

/// Hvor formelen starter, og hva den trenger.
struct Plan {
    first: i64,
    param: String,
    formula: Expr,
}

fn calls_of<'a>(expr: &'a Expr, name: &str, out: &mut Vec<&'a Expr>) {
    if let Expr::Call { name: n, args } = expr
        && n == name
    {
        out.extend(args);
    }
    for child in expr.children() {
        calls_of(child, name, out);
    }
}

fn mentions_if(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { name, .. } if name == "If")
        || expr.children().into_iter().any(mentions_if)
}

/// Det laveste tallet `n` sammenlignes med i formelen (`hvis(n = 1, …)`).
fn smallest_compared(expr: &Expr, param: &str) -> Option<i64> {
    let here = match expr {
        Expr::Equation { lhs, rhs } | Expr::Relation { lhs, rhs, .. } if matches!(&**lhs, Expr::Symbol(s) if s == param) => {
            int_literal(rhs)
        }
        _ => None,
    };
    expr.children().into_iter().filter_map(|c| smallest_compared(c, param)).chain(here).min()
}

fn names(name: &str, indices: impl Iterator<Item = i64>) -> String {
    indices.map(|i| format!("{name}({i})")).collect::<Vec<_>>().join(", ")
}

fn exact(expr: &Expr) -> Result<Expr, Message> {
    cas::simplify(expr).map_err(|e| e.message())
}

/// Heltallet et uttrykk er, når det ikke har noen ukjente.
fn index_of(expr: &Expr) -> Option<f64> {
    eval_f64(expr, &EmptyEnv).ok().filter(|v| v.is_finite())
}

impl Sequence {
    /// Er definisjonen hel nok til å regne ut leddene? Ellers feilen eleven får se.
    pub fn check(&self, name: &str) -> Result<(), Message> {
        self.plan(name).map(drop)
    }

    /// Hvor mange ledd tilbake formelen ser (`a(n-2)` gir 2), og feil når den viser til noe annet
    /// enn tidligere ledd.
    fn reach(&self, name: &str, param: &str, formula: &Expr) -> Result<i64, Message> {
        let mut args = Vec::new();
        calls_of(formula, name, &mut args);
        let mut reach = 0;
        for arg in args {
            let back = exact(&Expr::binary(BinaryOp::Sub, Expr::symbol(param), arg.clone()))?;
            match int_literal(&back) {
                Some(d) if d >= 1 => reach = reach.max(d),
                _ => return Err(msg!("sequence.reference", name = name)),
            }
        }
        Ok(reach)
    }

    fn plan(&self, name: &str) -> Result<Plan, Message> {
        let Some((param, formula)) = &self.formula else {
            return Err(msg!("sequence.noFormula", name = name));
        };
        let reach = self.reach(name, param, formula)?;
        let lazy = mentions_if(formula);
        let first = match (self.starts.keys().next(), self.starts.keys().next_back()) {
            (Some(&first), Some(&last)) => {
                let gaps = (first..=last).filter(|i| !self.starts.contains_key(i));
                let short = (last + 1..first + reach).filter(|_| !lazy);
                let missing = names(name, gaps.chain(short));
                if !missing.is_empty() {
                    return Err(msg!("sequence.missingStarts", name = name, missing = missing));
                }
                if let Some(from) = self.from
                    && from != last + 1
                {
                    let expected = last + 1;
                    return Err(msg!(
                        "sequence.fromMismatch",
                        name = name,
                        from = from,
                        expected = expected
                    ));
                }
                first
            }
            _ if lazy => self.from.or_else(|| smallest_compared(formula, param)).unwrap_or(1),
            _ if reach == 0 => self.from.unwrap_or(1),
            _ => {
                let missing = names(name, 1..=reach);
                return Err(msg!("sequence.missingStarts", name = name, missing = missing));
            }
        };
        Ok(Plan { first, param: param.clone(), formula: formula.clone() })
    }
}

impl Evaluator<'_> {
    /// Står det et kall av en følge i uttrykket?
    pub(super) fn has_sequence_call(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Call { name, .. }
            if matches!(self.lookup.binding(name), Some(Binding::Sequence(_))))
            || expr.children().into_iter().any(|c| self.has_sequence_call(c))
    }

    /// `a(arg)` for en følge `a`. En ukjent i leddnummeret lar kallet stå.
    pub(super) fn sequence_call(
        &mut self,
        name: &str,
        sequence: &Sequence,
        args: Vec<Expr>,
        depth: u32,
    ) -> Result<Expr, Message> {
        let [arg] = args.as_slice() else { return Err(msg!("arity", name = name)) };
        let arg = exact(arg)?;
        let Some(at) = index_of(&arg) else { return Ok(Expr::call(name, vec![arg])) };
        if at.fract() != 0.0 {
            return Err(msg!("sequence.notInteger", name = name));
        }
        if at > MAX_INDEX as f64 {
            return Err(msg!("sequence.tooFar", name = name, limit = MAX_INDEX));
        }
        let index = at as i64;
        if let Some(table) = self.sequences.get(name)
            && let Some(value) =
                table.values.get(usize::try_from(index - table.first).unwrap_or(usize::MAX))
        {
            return Ok(value.clone());
        }
        let plan = sequence.plan(name)?;
        if index < plan.first {
            return Err(msg!(
                "sequence.belowFirst",
                name = name,
                index = index,
                first = plan.first
            ));
        }
        let mut table = self
            .sequences
            .remove(name)
            .filter(|t| t.first == plan.first)
            .unwrap_or(Table { first: plan.first, values: Vec::new() });
        let filled = self.fill(name, sequence, &plan, &mut table, index, depth);
        let value = filled.map(|()| table.values[(index - plan.first) as usize].clone());
        self.sequences.insert(name.to_owned(), table);
        value
    }

    /// Regn ut leddene til og med `index`.
    fn fill(
        &mut self,
        name: &str,
        sequence: &Sequence,
        plan: &Plan,
        table: &mut Table,
        index: i64,
        depth: u32,
    ) -> Result<(), Message> {
        let saved = self.expansions;
        let result = (|| {
            while plan.first + table.values.len() as i64 <= index {
                let at = plan.first + table.values.len() as i64;
                let value = match sequence.starts.get(&at) {
                    Some(start) => start.clone(),
                    None => self.step(name, plan, table, at)?,
                };
                // Hvert ledd regnes ut for seg, så antallet oppslag i definisjoner teller ikke
                // sammen.
                self.expansions = 0;
                let walked = self.walk(&value, &Names::new(), &Names::new(), depth + 1)?;
                let value = exact(&walked)?;
                check_size(name, &value)?;
                table.values.push(value);
            }
            Ok(())
        })();
        self.expansions = saved;
        result
    }

    /// Formelen med `n` og de tidligere leddene satt inn.
    fn step(&mut self, name: &str, plan: &Plan, table: &Table, at: i64) -> Result<Expr, Message> {
        let failed: RefCell<Option<Message>> = RefCell::default();
        let known = |j: i64| usize::try_from(j - plan.first).ok().and_then(|i| table.values.get(i));
        let formula = substitute(&plan.formula, &[(plan.param.clone(), Expr::int(at))]);
        let out = rewrite(&formula, &|e| {
            let Expr::Call { name: n, args } = e else { return None };
            let ([arg], true) = (args.as_slice(), n == name) else { return None };
            let j = match exact(arg).map(|a| int_literal(&a)) {
                Ok(Some(j)) => j,
                Ok(None) => {
                    *failed.borrow_mut() = Some(msg!("sequence.reference", name = name));
                    return Some(Expr::int(0));
                }
                Err(e) => {
                    *failed.borrow_mut() = Some(e);
                    return Some(Expr::int(0));
                }
            };
            match known(j) {
                Some(value) => Some(value.clone()),
                // Under første indeks kan en `Hvis` ha valgt grenen bort.
                None if j < plan.first && mentions_if(&formula) => Some(Expr::symbol(MISSING)),
                None => {
                    *failed.borrow_mut() = Some(msg!(
                        "sequence.belowFirst",
                        name = name,
                        index = j,
                        first = plan.first
                    ));
                    Some(Expr::int(0))
                }
            }
        });
        if let Some(error) = failed.into_inner() {
            return Err(error);
        }
        Ok(out)
    }
}

/// Et ledd har ikke for mange sifre og ikke for mange noder.
fn check_size(name: &str, value: &Expr) -> Result<(), Message> {
    if value.free_symbols().contains(MISSING) {
        return Err(msg!("sequence.reference", name = name));
    }
    if digits(value) > MAX_DIGITS || size(value) > MAX_TERM_NODES || left_as_arithmetic(value) {
        return Err(too_large());
    }
    Ok(())
}

/// Bare tall og regneartene, med en potens av et heltall: motoren har ikke villet skrive ut
/// svaret fordi det er for stort. (`2^(1/2)` er et eksakt svar og regnes ikke med.)
fn left_as_arithmetic(expr: &Expr) -> bool {
    fn plain(expr: &Expr, power: &mut bool) -> bool {
        match expr {
            Expr::Number(_) => true,
            Expr::Unary { op: UnaryOp::Neg, expr } => plain(expr, power),
            Expr::Binary { op, lhs, rhs } => {
                if *op == BinaryOp::Pow && int_literal(rhs).is_some() {
                    *power = true;
                }
                matches!(
                    op,
                    BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Pow
                ) && plain(lhs, power)
                    && plain(rhs, power)
            }
            _ => false,
        }
    }
    let mut power = false;
    !matches!(expr, Expr::Number(_)) && plain(expr, &mut power) && power
}

/// Største antall noder i et ledd. Motoren lar et stort tall stå i en potens i stedet for å
/// skrive det ut, og uten grensen vokser slike ledd for hvert trinn.
const MAX_TERM_NODES: usize = 200;

/// Det største antallet sifre i et tall i uttrykket.
fn digits(expr: &Expr) -> usize {
    let here = match expr {
        Expr::Number(Number::Integer(s)) => s.len(),
        Expr::Number(Number::Rational { num, den }) => num.len().max(den.len()),
        _ => 0,
    };
    expr.children().into_iter().map(digits).fold(here, usize::max)
}

/// Leddene som huskes mens ett uttrykk regnes ut.
pub(super) type Tables = HashMap<String, Table>;
