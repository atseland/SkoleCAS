//! Delbrøkoppspalting av rasjonale funksjoner i én variabel over de rasjonale tallene.

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use skolecas_expr::{BinaryOp, Expr, Number};

use crate::arith;
use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::mpoly::{self, MPoly};
use crate::node::{self, Node};
use crate::upoly::UPoly;

/// Høyeste grad av nevneren.
const MAX_DEGREE: usize = 30;

fn univariate(p: &MPoly, index: Option<usize>) -> Option<UPoly> {
    match index {
        Some(i) => {
            p.coeffs(i).iter().map(MPoly::as_constant).collect::<Option<Vec<_>>>().map(UPoly::new)
        }
        None => p.as_constant().map(UPoly::constant),
    }
}

fn polynomial_node(p: &UPoly, var: &str) -> Node {
    node::add(
        p.0.iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(i, c)| {
                node::mul(vec![node::num(c.clone()), node::pow(node::sym(var), node::n(i as i64))])
            })
            .collect(),
    )
}

/// Gauss-eliminasjon av et kvadratisk system med brøktall.
fn solve_linear(mut rows: Vec<Vec<BigRational>>) -> Result<Vec<BigRational>> {
    let n = rows.len();
    for col in 0..n {
        let Some(p) = (col..n).find(|i| !rows[*i][col].is_zero()) else {
            return Err(CasError::CannotSolve);
        };
        rows.swap(col, p);
        let inverse = rows[col][col].recip();
        for value in &mut rows[col] {
            *value = &*value * &inverse;
        }
        let pivot = rows[col].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            if i == col || row[col].is_zero() {
                continue;
            }
            if crate::budget::charge(4 * pivot.len() as u64) {
                return Err(CasError::TooLarge);
            }
            let factor = row[col].clone();
            for (value, p) in row.iter_mut().zip(&pivot) {
                *value = &*value - &factor * p;
            }
        }
    }
    Ok(rows.into_iter().map(|r| r[n].clone()).collect())
}

fn power(p: &UPoly, k: u32) -> UPoly {
    (0..k).fold(UPoly::from_ints(&[1]), |acc, _| acc.mul(p))
}

/// `teller/(L·f^k)` som uttrykk, og om leddet skal trekkes fra.
fn fraction(
    numerator: &UPoly,
    factor: &UPoly,
    k: u32,
    var: &str,
    leading: bool,
) -> Result<(bool, Expr)> {
    // Et ledd først i summen får fortegnet i telleren; senere ledd trekkes fra.
    let negative = numerator.lead().is_negative();
    let flip = negative && !leading;
    let top = if flip { numerator.scale(&arith::int(-1)) } else { numerator.clone() };
    let common = top.0.iter().fold(BigInt::one(), |l, c| l.lcm(c.denom()));
    let top = top.scale(&BigRational::from_integer(common.clone()));
    let mut bottom = convert::to_expr(&polynomial_node(factor, var))?;
    if k > 1 {
        bottom = Expr::binary(BinaryOp::Pow, bottom, Expr::int(i64::from(k)));
    }
    if !common.is_one() {
        bottom = Expr::binary(BinaryOp::Mul, Expr::Number(Number::integer(&common)), bottom);
    }
    let top = convert::to_expr(&polynomial_node(&top, var))?;
    Ok((negative && !leading, Expr::binary(BinaryOp::Div, top, bottom)))
}

fn decompose(expr: &Expr, var: Option<&str>) -> Result<Expr> {
    let node = convert::from_expr(crate::body(expr)?)?;
    let symbols = node.symbols();
    let var = match var {
        Some(v) => v.to_owned(),
        None => crate::solve::default_variable(&symbols)?,
    };
    let not_rational = || {
        CasError::Unsupported(
            "Delbrøkoppspalting krever en rasjonal funksjon i én variabel med brøktall som \
             koeffisienter."
                .into(),
        )
    };
    if symbols.iter().any(|s| *s != var) {
        return Err(not_rational());
    }
    let (rat, gens) = mpoly::rational_form(&node, false)?;
    let index = gens.list.iter().position(|g| *g == node::sym(&var));
    let used: Vec<usize> = rat.n.vars().into_iter().chain(rat.d.vars()).collect();
    if used.iter().any(|v| Some(*v) != index) {
        return Err(not_rational());
    }
    let (Some(n), Some(d)) = (univariate(&rat.n, index), univariate(&rat.d, index)) else {
        return Err(not_rational());
    };
    if d.is_zero() {
        return Err(CasError::Undefined);
    }
    if d.degree() > MAX_DEGREE || n.degree() > 4 * MAX_DEGREE {
        return Err(CasError::TooLarge);
    }
    let common = n.gcd(&d);
    let (Some(n), Some(d)) = (n.exact_div(&common), d.exact_div(&common)) else {
        return Err(CasError::CannotSolve);
    };
    let (whole, rest) = n.divrem(&d);
    if d.degree() == 0 {
        let whole = whole.scale(&d.lead().recip());
        let rest = rest.scale(&d.lead().recip());
        return convert::to_expr(&polynomial_node(&whole.add(&rest), &var));
    }
    let (_, mut factors) = d.factor();
    for (f, _) in &factors {
        let (a, b, c) = (f.coeff(2), f.coeff(1), f.coeff(0));
        let splits =
            f.degree() == 2 && arith::rational_sqrt(&(&b * &b - arith::int(4) * a * c)).is_some();
        if f.degree() > 2 || splits {
            return unsupported(
                "Nevneren har en faktor av grad 3 eller høyere. Delbrøkoppspalting støtter \
                 lineære og irreduktible andregradsfaktorer.",
            );
        }
    }
    // Førstegradsfaktorer etter nullpunkt, så andregradsfaktorene.
    factors.sort_by(|(a, _), (b, _)| {
        a.degree().cmp(&b.degree()).then_with(|| {
            let key = |p: &UPoly| p.coeff(0) / p.lead();
            key(b).cmp(&key(a)).then_with(|| a.0.cmp(&b.0))
        })
    });
    // Ukjente: koeffisientene i hver teller. Kolonnen er `x^t · d / f^k`.
    let size = d.degree();
    let mut columns = Vec::new();
    for (f, m) in &factors {
        for k in 1..=*m {
            let Some(cofactor) = d.exact_div(&power(f, k)) else {
                return Err(CasError::CannotSolve);
            };
            for t in 0..f.degree() {
                let mut shift = vec![BigRational::zero(); t + 1];
                shift[t] = BigRational::one();
                columns.push(cofactor.mul(&UPoly::new(shift)));
            }
        }
    }
    if columns.len() != size {
        return Err(CasError::CannotSolve);
    }
    let rows = (0..size)
        .map(|i| columns.iter().map(|c| c.coeff(i)).chain([rest.coeff(i)]).collect())
        .collect();
    let unknowns = solve_linear(rows)?;
    // Kontroll: leddene skal gi resten eksakt.
    let check = columns
        .iter()
        .zip(&unknowns)
        .fold(UPoly::new(Vec::new()), |sum, (c, x)| sum.add(&c.scale(x)));
    if check != rest {
        return Err(CasError::CannotSolve);
    }
    let mut out: Option<Expr> = if whole.is_zero() {
        None
    } else {
        Some(convert::to_expr(&polynomial_node(&whole, &var))?)
    };
    let mut next = unknowns.into_iter();
    for (f, m) in &factors {
        for k in 1..=*m {
            let numerator = UPoly::new(next.by_ref().take(f.degree()).collect());
            if numerator.is_zero() {
                continue;
            }
            let (negative, term) = fraction(&numerator, f, k, &var, out.is_none())?;
            out = Some(match out {
                None => term,
                Some(sum) => {
                    let op = if negative { BinaryOp::Sub } else { BinaryOp::Add };
                    Expr::binary(op, sum, term)
                }
            });
        }
    }
    Ok(out.unwrap_or_else(|| Expr::int(0)))
}

/// Delbrøkoppspalting: `1/(x² - 1) = 1/(2(x - 1)) - 1/(2(x + 1))`.
pub fn partial_fractions(expr: &Expr, var: Option<&str>) -> Result<Expr> {
    crate::budget::run(&[expr], || decompose(expr, var))
}
