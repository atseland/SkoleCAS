//! Matriser med eksakte elementer.
//!
//! Regnestykker (`+`, `−`, produkt, potens, transponering) arbeides ut på [`Expr`] før den
//! kanoniske formen, som ville byttet om på faktorene i et matriseprodukt. Alt som krever at et
//! element sammenliknes med null (invers, rang, trappeform, ligningssystemer) krever tall:
//! brøker og heltall. Med bokstaver kunne et pivotelement vært null uten at vi så det.

use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use skolecas_expr::{BinaryOp, Expr, UnaryOp};

use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Node};
use crate::simplify::{self, simplify};
use crate::solve::Solution;

/// Største antall rader eller kolonner.
const MAX_SIDE: usize = 20;
/// Største determinant med bokstaver (utviklet etter første rad).
const MAX_SYMBOLIC_SIDE: usize = 6;
/// Største eksponent i en matrisepotens.
const MAX_POWER: i64 = 100;

pub(crate) type Matrix = Vec<Vec<Node>>;
type Rationals = Vec<Vec<BigRational>>;

enum Value {
    Scalar(Node),
    Matrix(Matrix),
}

/// Står det en matrise et sted i uttrykket?
pub(crate) fn involves(e: &Expr) -> bool {
    matches!(e, Expr::Matrix(_)) || e.children().into_iter().any(involves)
}

fn rows(m: &Matrix) -> usize {
    m.len()
}

fn columns(m: &Matrix) -> usize {
    m.first().map_or(0, Vec::len)
}

fn size(m: &Matrix) -> String {
    format!("{}×{}", rows(m), columns(m))
}

fn check_size(r: usize, c: usize) -> Result<()> {
    if r == 0 || c == 0 {
        return invalid("En matrise må ha minst én rad og én kolonne.");
    }
    if r > MAX_SIDE || c > MAX_SIDE {
        return unsupported(format!("Matriser kan ha høyst {MAX_SIDE} rader og kolonner."));
    }
    Ok(())
}

fn charge(amount: usize) -> Result<()> {
    if crate::budget::charge(amount as u64) { Err(CasError::TooLarge) } else { Ok(()) }
}

fn entry(n: Node) -> Result<Node> {
    charge(10 + n.size())?;
    let n = simplify(&n)?;
    if n == Node::Undefined {
        return Err(CasError::Undefined);
    }
    // Uten utmultiplisering ville `a·b − b·a` blitt stående når elementene er sammensatte.
    if n.has_symbols() { simplify(&simplify::expand(&n)?) } else { Ok(n) }
}

fn literal(rows_in: &[Vec<Expr>]) -> Result<Matrix> {
    check_size(rows_in.len(), rows_in.first().map_or(0, Vec::len))?;
    if rows_in.iter().any(|r| r.len() != rows_in[0].len()) {
        return invalid("Alle radene i en matrise må ha like mange elementer.");
    }
    rows_in
        .iter()
        .map(|r| {
            r.iter()
                .map(|x| match value(x)? {
                    Value::Scalar(n) => entry(n),
                    Value::Matrix(_) => {
                        invalid("Et element i en matrise kan ikke være en matrise.")
                    }
                })
                .collect()
        })
        .collect()
}

fn map(m: &Matrix, f: impl Fn(&Node) -> Node) -> Result<Matrix> {
    m.iter().map(|r| r.iter().map(|x| entry(f(x))).collect()).collect()
}

fn add(a: &Matrix, b: &Matrix, minus: bool) -> Result<Matrix> {
    if rows(a) != rows(b) || columns(a) != columns(b) {
        return invalid(format!(
            "Matrisene har ulik størrelse ({} og {}) og kan ikke legges sammen eller trekkes fra \
             hverandre.",
            size(a),
            size(b)
        ));
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| {
            x.iter()
                .zip(y)
                .map(|(p, q)| {
                    let q = if minus { node::neg(q.clone()) } else { q.clone() };
                    entry(node::add(vec![p.clone(), q]))
                })
                .collect()
        })
        .collect()
}

fn product(a: &Matrix, b: &Matrix) -> Result<Matrix> {
    if columns(a) != rows(b) {
        return invalid(format!(
            "Kan ikke gange en {}-matrise med en {}-matrise: antall kolonner i den første må være \
             lik antall rader i den andre.",
            size(a),
            size(b)
        ));
    }
    charge(rows(a) * columns(b) * columns(a) * 5)?;
    (0..rows(a))
        .map(|i| {
            (0..columns(b))
                .map(|j| {
                    entry(node::add(
                        (0..columns(a))
                            .map(|k| node::mul(vec![a[i][k].clone(), b[k][j].clone()]))
                            .collect(),
                    ))
                })
                .collect()
        })
        .collect()
}

fn transposed(m: &Matrix) -> Matrix {
    (0..columns(m)).map(|j| m.iter().map(|r| r[j].clone()).collect()).collect()
}

fn square(m: &Matrix, what: &str) -> Result<usize> {
    if rows(m) != columns(m) {
        return invalid(format!("{what} krever en kvadratisk matrise, men denne er {}.", size(m)));
    }
    Ok(rows(m))
}

fn identity(n: usize) -> Matrix {
    (0..n).map(|i| (0..n).map(|j| node::n(i64::from(i == j))).collect()).collect()
}

fn power(m: &Matrix, exponent: &Node) -> Result<Matrix> {
    let Some(k) = exponent.as_num().filter(|r| r.is_integer()).and_then(|r| r.numer().to_i64())
    else {
        return invalid("Eksponenten i en matrisepotens må være et heltall (eller T).");
    };
    if k.unsigned_abs() > MAX_POWER as u64 {
        return Err(CasError::TooLarge);
    }
    let n = square(m, "En matrisepotens")?;
    let base = if k < 0 { inverse(m)? } else { m.clone() };
    let mut out = identity(n);
    for _ in 0..k.unsigned_abs() {
        out = product(&out, &base)?;
        if out.iter().flatten().any(|x| x.size() > 2_000) {
            return Err(CasError::TooLarge);
        }
    }
    Ok(out)
}

/// Verdien av et uttrykk som kan inneholde matriser.
fn value(e: &Expr) -> Result<Value> {
    if !involves(e) {
        return Ok(Value::Scalar(convert::from_expr(e)?));
    }
    charge(5)?;
    Ok(match e {
        Expr::Matrix(r) => Value::Matrix(literal(r)?),
        Expr::Unary { op: UnaryOp::Neg, expr } => match value(expr)? {
            Value::Scalar(n) => Value::Scalar(node::neg(n)),
            Value::Matrix(m) => Value::Matrix(map(&m, |x| node::neg(x.clone()))?),
        },
        Expr::Binary { op: op @ (BinaryOp::Add | BinaryOp::Sub), lhs, rhs } => {
            let minus = *op == BinaryOp::Sub;
            match (value(lhs)?, value(rhs)?) {
                (Value::Matrix(a), Value::Matrix(b)) => Value::Matrix(add(&a, &b, minus)?),
                _ => return invalid("Kan ikke legge sammen et tall og en matrise."),
            }
        }
        Expr::Binary { op: BinaryOp::Mul, lhs, rhs } => match (value(lhs)?, value(rhs)?) {
            (Value::Matrix(a), Value::Matrix(b)) => Value::Matrix(product(&a, &b)?),
            (Value::Scalar(s), Value::Matrix(m)) | (Value::Matrix(m), Value::Scalar(s)) => {
                Value::Matrix(map(&m, |x| node::mul(vec![s.clone(), x.clone()]))?)
            }
            (Value::Scalar(a), Value::Scalar(b)) => Value::Scalar(node::mul(vec![a, b])),
        },
        Expr::Binary { op: BinaryOp::Div, lhs, rhs } => match (value(lhs)?, value(rhs)?) {
            (Value::Matrix(m), Value::Scalar(s)) => {
                let s = simplify(&s)?;
                if simplify::is_zero(&s) {
                    return Err(CasError::Undefined);
                }
                Value::Matrix(map(&m, |x| node::div(x.clone(), s.clone()))?)
            }
            (_, Value::Matrix(_)) => {
                return invalid("Man kan ikke dele på en matrise. Bruk Invers(A) og gang.");
            }
            (Value::Scalar(a), Value::Scalar(b)) => Value::Scalar(node::div(a, b)),
        },
        Expr::Binary { op: BinaryOp::Pow, lhs, rhs } => {
            let base = value(lhs)?;
            match base {
                Value::Matrix(m) if matches!(&**rhs, Expr::Symbol(s) if s == "T") => {
                    Value::Matrix(transposed(&m))
                }
                Value::Matrix(m) => match value(rhs)? {
                    Value::Scalar(k) => Value::Matrix(power(&m, &simplify(&k)?)?),
                    Value::Matrix(_) => return invalid("Eksponenten kan ikke være en matrise."),
                },
                Value::Scalar(b) => match value(rhs)? {
                    Value::Scalar(k) => Value::Scalar(node::pow(b, k)),
                    Value::Matrix(_) => return unsupported("Matriser i eksponenten støttes ikke."),
                },
            }
        }
        Expr::Call { name, args } if crate::command::is_matrix_command(name) => {
            value(&crate::command::eval_command(name, args, crate::Mode::Exact)?)?
        }
        _ => return unsupported("Denne regneoperasjonen støttes ikke for matriser."),
    })
}

fn to_expr(m: &Matrix) -> Result<Expr> {
    Ok(Expr::Matrix(
        m.iter()
            .map(|r| r.iter().map(convert::to_expr).collect::<Result<Vec<_>>>())
            .collect::<Result<_>>()?,
    ))
}

/// Regn ut uttrykket og bruk `f` på hvert element (eller på svaret, når det blir et tall).
pub(crate) fn apply(e: &Expr, f: &dyn Fn(Node) -> Result<Expr>) -> Result<Expr> {
    Ok(match value(e)? {
        Value::Scalar(n) => f(n)?,
        Value::Matrix(m) => Expr::Matrix(
            m.into_iter()
                .map(|r| r.into_iter().map(f).collect::<Result<Vec<_>>>())
                .collect::<Result<_>>()?,
        ),
    })
}

/// Matrisen et argument står for. En liste eller et punkt er ikke en matrise.
fn matrix_of(e: &Expr) -> Result<Matrix> {
    match value(e)? {
        Value::Matrix(m) => Ok(m),
        Value::Scalar(_) => invalid("Forventet en matrise, for eksempel [[1, 2], [3, 4]]."),
    }
}

/// En høyreside: en matrise, eller en kolonne skrevet som liste eller punkt.
fn matrix_or_column(e: &Expr) -> Result<Matrix> {
    match e {
        Expr::List(items) | Expr::Tuple(items) => {
            literal(&items.iter().map(|x| vec![x.clone()]).collect::<Vec<_>>())
        }
        other => matrix_of(other),
    }
}

fn rationals(m: &Matrix, what: &str) -> Result<Rationals> {
    m.iter()
        .map(|r| {
            r.iter()
                .map(|x| match x.as_num() {
                    Some(v) => Ok(v.clone()),
                    None => unsupported(format!(
                        "{what} støttes bare for matriser med tall (heltall og brøker) som \
                         elementer."
                    )),
                })
                .collect()
        })
        .collect()
}

fn nodes(m: Rationals) -> Matrix {
    m.into_iter().map(|r| r.into_iter().map(node::num).collect()).collect()
}

fn bits(m: &Rationals) -> u64 {
    m.iter().flatten().map(|x| x.numer().bits() + x.denom().bits()).max().unwrap_or(0)
}

/// Redusert trappeform (Gauss–Jordan) over de første `pivots_in` kolonnene, med
/// pivotkolonnene og determinantfaktoren.
fn reduce(mut m: Rationals, pivots_in: usize) -> Result<(Rationals, Vec<usize>, BigRational)> {
    let height = m.len();
    let width = m.first().map_or(0, Vec::len);
    let mut pivots = Vec::new();
    let mut factor = BigRational::one();
    let mut r = 0;
    for col in 0..pivots_in.min(width) {
        if r == height {
            break;
        }
        let Some(p) = (r..height).find(|i| !m[*i][col].is_zero()) else { continue };
        if p != r {
            m.swap(p, r);
            factor = -factor;
        }
        let pivot = m[r][col].clone();
        factor *= &pivot;
        for x in &mut m[r] {
            *x /= &pivot;
        }
        for i in 0..height {
            if i == r || m[i][col].is_zero() {
                continue;
            }
            let k = m[i][col].clone();
            for j in 0..width {
                let delta = &k * &m[r][j];
                m[i][j] -= delta;
            }
        }
        let big = bits(&m);
        if big > 20_000 {
            return Err(CasError::TooLarge);
        }
        charge(height * width * (1 + big as usize / 64))?;
        pivots.push(col);
        r += 1;
    }
    Ok((m, pivots, factor))
}

/// Utvikling etter første rad; ingen divisjon, så den gjelder også med bokstaver.
fn cofactor(m: &Matrix) -> Result<Node> {
    if m.len() == 1 {
        return Ok(m[0][0].clone());
    }
    let mut terms = Vec::new();
    for (j, x) in m[0].iter().enumerate() {
        if x.is_zero() {
            continue;
        }
        let minor: Matrix = m[1..]
            .iter()
            .map(|r| {
                r.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, v)| v.clone()).collect()
            })
            .collect();
        let sign = node::n(if j % 2 == 0 { 1 } else { -1 });
        terms.push(node::mul(vec![sign, x.clone(), cofactor(&minor)?]));
    }
    entry(node::add(terms))
}

fn determinant(m: &Matrix) -> Result<Node> {
    let n = square(m, "Determinanten")?;
    if m.iter().flatten().any(|x| x.as_num().is_none()) {
        if n > MAX_SYMBOLIC_SIDE {
            return unsupported(format!(
                "Determinanten av en matrise med bokstaver støttes opp til {MAX_SYMBOLIC_SIDE}×\
                 {MAX_SYMBOLIC_SIDE}."
            ));
        }
        return cofactor(m);
    }
    let (_, pivots, factor) = reduce(rationals(m, "Determinant")?, n)?;
    Ok(node::num(if pivots.len() == n { factor } else { BigRational::zero() }))
}

fn inverse(m: &Matrix) -> Result<Matrix> {
    let n = square(m, "Invers")?;
    let mut augmented = rationals(m, "Invers")?;
    for (i, row) in augmented.iter_mut().enumerate() {
        row.extend((0..n).map(|j| if i == j { BigRational::one() } else { BigRational::zero() }));
    }
    let (reduced, pivots, _) = reduce(augmented, n)?;
    if pivots.len() < n {
        return invalid("Matrisen er singulær (determinanten er 0) og har ingen invers.");
    }
    Ok(nodes(reduced.into_iter().map(|r| r[n..].to_vec()).collect()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Determinant,
    Inverse,
    Transpose,
    Rank,
    Echelon,
}

pub(crate) fn operation(op: Operation, argument: &Expr) -> Result<Expr> {
    crate::budget::run(&[argument], || {
        let m = matrix_of(argument)?;
        match op {
            Operation::Determinant => convert::to_expr(&determinant(&m)?),
            Operation::Inverse => to_expr(&inverse(&m)?),
            Operation::Transpose => to_expr(&transposed(&m)),
            Operation::Rank => {
                let width = columns(&m);
                let (_, pivots, _) = reduce(rationals(&m, "Rang")?, width)?;
                Ok(Expr::int(pivots.len() as i64))
            }
            Operation::Echelon => {
                let width = columns(&m);
                let (reduced, ..) = reduce(rationals(&m, "Trappeform")?, width)?;
                to_expr(&nodes(reduced))
            }
        }
    })
}

/// Identitetsmatrisen av orden `n`.
pub(crate) fn identity_expr(n: &Expr) -> Result<Expr> {
    let k = simplify(&convert::from_expr(n)?)?;
    match k
        .as_num()
        .filter(|r| r.is_integer() && r.is_positive())
        .and_then(|r| r.numer().to_usize())
    {
        Some(k) if k <= MAX_SIDE => to_expr(&identity(k)),
        _ => invalid(format!("Identitet(n) krever et heltall fra 1 til {MAX_SIDE}.")),
    }
}

fn values(var: &str, value: Expr) -> Solution {
    Solution::Values { values: vec![(var.to_owned(), value)], exact: true, conditions: Vec::new() }
}

/// Et lineært system gitt ved totalmatrisen `[A | b]`.
fn augmented(m: &Matrix, vars: &[String]) -> Result<Vec<Solution>> {
    if columns(m) < 2 {
        return invalid("En totalmatrise må ha minst to kolonner: koeffisientene og høyresiden.");
    }
    let unknowns = columns(m) - 1;
    let names: Vec<String> = if !vars.is_empty() {
        vars.to_vec()
    } else if unknowns <= 3 {
        ["x", "y", "z"][..unknowns].iter().map(|s| (*s).to_owned()).collect()
    } else {
        (1..=unknowns).map(|i| format!("x_{i}")).collect()
    };
    if names.len() != unknowns {
        return invalid(format!(
            "Totalmatrisen har {unknowns} ukjente, men det er oppgitt {}.",
            names.len()
        ));
    }
    if names.iter().enumerate().any(|(i, n)| names[..i].contains(n)) {
        return invalid("De ukjente må ha ulike navn.");
    }
    let (reduced, pivots, _) = reduce(rationals(m, "Gauss-eliminasjon")?, unknowns)?;
    // En rad uten pivot med høyreside ulik null betyr at systemet ikke har løsning.
    if reduced.iter().skip(pivots.len()).any(|r| !r[unknowns].is_zero()) {
        return Ok(Vec::new());
    }
    if pivots.is_empty() {
        return Ok(vec![Solution::All { vars: names }]);
    }
    let mut list = Vec::with_capacity(pivots.len());
    for (r, col) in pivots.iter().enumerate() {
        let mut terms = vec![node::num(reduced[r][unknowns].clone())];
        for free in (0..unknowns).filter(|j| !pivots.contains(j)) {
            terms.push(node::mul(vec![
                node::num(-reduced[r][free].clone()),
                node::sym(&names[free]),
            ]));
        }
        list.push((names[*col].clone(), convert::to_expr(&entry(node::add(terms))?)?));
    }
    Ok(vec![Solution::Values { values: list, exact: true, conditions: Vec::new() }])
}

/// `A·X + C` der `X` er den ukjente.
struct Linear {
    /// Faktoren og om den står til venstre for den ukjente.
    factor: Option<(Expr, bool)>,
    constants: Vec<(Expr, bool)>,
}

fn linear(side: &Expr, var: &str) -> Option<Linear> {
    let has = |e: &Expr| e.free_symbols().contains(var);
    match side {
        Expr::Symbol(s) if s == var => Some(Linear { factor: None, constants: Vec::new() }),
        Expr::Binary { op: BinaryOp::Mul, lhs, rhs } => match (&**lhs, &**rhs) {
            (a, Expr::Symbol(s)) if s == var && !has(a) => {
                Some(Linear { factor: Some((a.clone(), true)), constants: Vec::new() })
            }
            (Expr::Symbol(s), a) if s == var && !has(a) => {
                Some(Linear { factor: Some((a.clone(), false)), constants: Vec::new() })
            }
            _ => None,
        },
        Expr::Binary { op: op @ (BinaryOp::Add | BinaryOp::Sub), lhs, rhs } => {
            let minus = *op == BinaryOp::Sub;
            if has(lhs) && !has(rhs) {
                let mut out = linear(lhs, var)?;
                out.constants.push(((**rhs).clone(), minus));
                Some(out)
            } else if has(rhs) && !has(lhs) && !minus {
                let mut out = linear(rhs, var)?;
                out.constants.push(((**lhs).clone(), false));
                Some(out)
            } else {
                None
            }
        }
        _ => None,
    }
}

const SHAPE: &str = "Matrislikninger må ha formen A x = b, x A = B eller A x + C = B, der x er den \
                     ukjente.";

fn equation(lhs: &Expr, rhs: &Expr, vars: &[String]) -> Result<Vec<Solution>> {
    let mut symbols = lhs.free_symbols();
    symbols.extend(rhs.free_symbols());
    let var = match vars {
        [v] => v.clone(),
        [] => crate::solve::default_variable(&symbols)?,
        _ => return unsupported("Matrislikninger løses for én ukjent matrise."),
    };
    let has = |e: &Expr| e.free_symbols().contains(&var);
    let (side, other) = match (has(lhs), has(rhs)) {
        (true, false) => (lhs, rhs),
        (false, true) => (rhs, lhs),
        _ => return unsupported(SHAPE),
    };
    let Some(parts) = linear(side, &var) else { return unsupported(SHAPE) };
    let mut b = matrix_or_column(other)?;
    for (c, subtracted) in &parts.constants {
        b = add(&b, &matrix_or_column(c)?, !subtracted)?;
    }
    let (a, left) = match &parts.factor {
        None => return Ok(vec![values(&var, to_expr(&b)?)]),
        Some((a, left)) => match value(a)? {
            Value::Matrix(m) => (m, *left),
            Value::Scalar(s) => {
                let s = simplify(&s)?;
                let Some(s) = s.as_num().filter(|r| !r.is_zero()) else {
                    return unsupported(
                        "Faktoren foran den ukjente må være en matrise eller et tall ulik 0.",
                    );
                };
                let inverse = node::num(s.recip());
                let x = map(&b, |v| node::mul(vec![inverse.clone(), v.clone()]))?;
                return Ok(vec![values(&var, to_expr(&x)?)]);
            }
        },
    };
    // `X A = B` er `Aᵀ Xᵀ = Bᵀ`.
    let (a, b) = if left { (a, b) } else { (transposed(&a), transposed(&b)) };
    if rows(&a) != rows(&b) {
        let original = if left { (rows(&a), rows(&b)) } else { (columns(&a), columns(&b)) };
        return invalid(format!(
            "Dimensjonene passer ikke: matrisen og høyresiden må ha like mange {} ({} og {}).",
            if left { "rader" } else { "kolonner" },
            if left { original.0 } else { rows(&a) },
            if left { original.1 } else { rows(&b) },
        ));
    }
    let unknowns = columns(&a);
    let system: Rationals = rationals(&a, "Matrislikninger")?
        .into_iter()
        .zip(rationals(&b, "Matrislikninger")?)
        .map(|(mut r, s)| {
            r.extend(s);
            r
        })
        .collect();
    let (reduced, pivots, _) = reduce(system, unknowns)?;
    if reduced.iter().skip(pivots.len()).any(|r| r[unknowns..].iter().any(|x| !x.is_zero())) {
        return Ok(Vec::new());
    }
    if pivots.len() < unknowns {
        return unsupported(
            "Matrisen foran den ukjente er singulær, og likningen har uendelig mange løsninger. \
             Løs totalmatrisen med Løs([[…]]) for å se dem.",
        );
    }
    let x: Rationals = reduced.into_iter().take(unknowns).map(|r| r[unknowns..].to_vec()).collect();
    let x = nodes(x);
    let x = if left { x } else { transposed(&x) };
    Ok(vec![values(&var, to_expr(&x)?)])
}

/// `Løs` når første argument har matriser: en totalmatrise eller en matrislikning.
pub(crate) fn solve(first: &Expr, vars: &[String]) -> Result<Vec<Solution>> {
    crate::budget::run(&[first], || match first {
        Expr::Equation { lhs, rhs } => equation(lhs, rhs, vars),
        Expr::Assign { name, params: None, value } => {
            equation(&Expr::symbol(name.clone()), value, vars)
        }
        Expr::Relation { .. } | Expr::List(_) => {
            unsupported("Ulikheter og systemer av matrislikninger støttes ikke.")
        }
        other => augmented(&matrix_of(other)?, vars),
    })
}
