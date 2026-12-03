//! Midlertidig: de gamle utgavene, sammenlignet med de nye før de slettes.
#![allow(clippy::all)]

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use skolecas_expr::{BinaryOp, Expr, Number, parse, to_text};

use crate::arith;
use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::mpoly::{self, MPoly};
use crate::node::{self, Node};
use crate::simplify::{self, simplify};
use crate::upoly::UPoly;

type Rationals = Vec<Vec<BigRational>>;

fn bits(m: &Rationals) -> u64 {
    m.iter().flatten().map(|x| x.numer().bits() + x.denom().bits()).max().unwrap_or(0)
}

fn charge(amount: usize) -> Result<()> {
    if crate::budget::charge(amount as u64) { Err(CasError::TooLarge) } else { Ok(()) }
}

/// Redusert trappeform (Gauss–Jordan) over de første `pivots_in` kolonnene, med
/// pivotkolonnene og determinantfaktoren.
fn old_reduce(mut m: Rationals, pivots_in: usize) -> Result<(Rationals, Vec<usize>, BigRational)> {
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

fn old_gauss(mut rows: Vec<Vec<Node>>, vars: &[String]) -> Result<Option<Vec<(String, Node)>>> {
    let columns = vars.len();
    let mut pivots = Vec::new();
    let mut r = 0;
    for col in 0..columns {
        let candidates: Vec<usize> = (r..rows.len()).filter(|i| !rows[*i][col].is_zero()).collect();
        let Some(p) = candidates
            .iter()
            .copied()
            .find(|i| rows[*i][col].as_num().is_some())
            .or_else(|| candidates.first().copied())
        else {
            continue;
        };
        rows.swap(r, p);
        let inverse = node::pow(rows[r][col].clone(), node::n(-1));
        for value in &mut rows[r] {
            *value = simplify(&node::mul(vec![value.clone(), inverse.clone()]))?;
        }
        for i in 0..rows.len() {
            if i == r || rows[i][col].is_zero() {
                continue;
            }
            let factor = rows[i][col].clone();
            for k in 0..=columns {
                let value = node::sub(
                    rows[i][k].clone(),
                    node::mul(vec![factor.clone(), rows[r][k].clone()]),
                );
                rows[i][k] = simplify(&value)?;
            }
        }
        pivots.push((r, col));
        r += 1;
        if r == rows.len() {
            break;
        }
    }
    if rows.iter().skip(r).any(|row| !simplify::is_zero(&row[columns])) {
        return Ok(None);
    }
    let mut out = Vec::new();
    for (row, col) in pivots {
        let mut terms = vec![node::neg(rows[row][columns].clone())];
        for k in col + 1..columns {
            if !rows[row][k].is_zero() {
                terms.push(node::neg(node::mul(vec![rows[row][k].clone(), node::sym(&vars[k])])));
            }
        }
        out.push((vars[col].clone(), simplify(&node::add(terms))?));
    }
    Ok(Some(out))
}

/// Gauss-eliminasjon av et kvadratisk system med brøktall.
fn old_solve_linear(mut rows: Vec<Vec<BigRational>>) -> Result<Vec<BigRational>> {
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

fn func1(name: &str, u: Node) -> Node {
    node::func1(name, u)
}

fn upoly_node(p: &UPoly, x: &Node) -> Node {
    node::add(
        p.0.iter()
            .enumerate()
            .map(|(k, c)| {
                node::mul(vec![node::num(c.clone()), node::pow(x.clone(), node::n(k as i64))])
            })
            .collect(),
    )
}

fn old_integrate_fractions(numerator: &UPoly, denominator: &UPoly, x: &Node) -> Option<Vec<Node>> {
    let (unit, factors) = denominator.factor();
    if factors.iter().any(|(f, m)| f.degree() > 2 || (f.degree() == 2 && *m > 1)) {
        return None;
    }
    let monic = denominator.scale(&unit.recip());
    let numerator = numerator.scale(&unit.recip());
    // Én ukjent konstant per ledd; kolonnen er leddet ganget med hele nevneren.
    let mut columns = Vec::new();
    let mut parts = Vec::new();
    for (f, m) in &factors {
        let mut power = UPoly::from_ints(&[1]);
        for k in 1..=*m {
            power = power.mul(f);
            let cofactor = monic.exact_div(&power)?;
            if f.degree() == 1 {
                columns.push(cofactor);
                parts.push((f.clone(), k, 0));
            } else {
                columns.push(cofactor.clone());
                parts.push((f.clone(), k, 0));
                columns.push(cofactor.mul(&UPoly::from_ints(&[0, 1])));
                parts.push((f.clone(), k, 1));
            }
        }
    }
    let size = monic.degree();
    if columns.len() != size {
        return None;
    }
    let mut matrix: Vec<Vec<BigRational>> = (0..size)
        .map(|row| {
            let mut r: Vec<BigRational> = columns.iter().map(|c| c.coeff(row)).collect();
            r.push(numerator.coeff(row));
            r
        })
        .collect();
    for col in 0..size {
        let p = (col..size).find(|i| !matrix[*i][col].is_zero())?;
        matrix.swap(col, p);
        let inverse = matrix[col][col].recip();
        for v in &mut matrix[col] {
            *v *= &inverse;
        }
        for i in 0..size {
            if i != col && !matrix[i][col].is_zero() {
                let factor = matrix[i][col].clone();
                for k in 0..=size {
                    let t = &factor * &matrix[col][k];
                    matrix[i][k] -= t;
                }
            }
        }
    }
    let value: Vec<BigRational> = (0..size).map(|i| matrix[i][size].clone()).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let (f, k, _) = &parts[i];
        let k = i64::from(*k);
        if f.degree() == 1 {
            let a = value[i].clone();
            i += 1;
            if a.is_zero() {
                continue;
            }
            // f = p·x + q
            let p = f.coeff(1);
            let inner = upoly_node(f, x);
            out.push(if k == 1 {
                node::mul(vec![node::num(a / p), node::ln(func1("abs", inner))])
            } else {
                node::mul(vec![
                    node::num(a / (p * arith::int(1 - k))),
                    node::pow(inner, node::n(1 - k)),
                ])
            });
        } else {
            let (c, b) = (value[i].clone(), value[i + 1].clone());
            i += 2;
            // (b·x + c)/(p·x² + q·x + r)
            let (p, q, r) = (f.coeff(2), f.coeff(1), f.coeff(0));
            let inner = upoly_node(f, x);
            let log = b.clone() / (arith::int(2) * &p);
            if !log.is_zero() {
                let argument = func1("abs", inner);
                out.push(node::mul(vec![node::num(log.clone()), node::ln(argument)]));
            }
            let rest = c - &log * &q;
            if rest.is_zero() {
                continue;
            }
            let disc = arith::int(4) * &p * &r - &q * &q;
            let derivative = node::add(vec![
                node::mul(vec![node::num(arith::int(2) * &p), x.clone()]),
                node::num(q),
            ]);
            if disc.is_positive() {
                let root = node::sqrt(node::num(disc));
                out.push(node::mul(vec![
                    node::num(rest * arith::int(2)),
                    node::pow(root.clone(), node::n(-1)),
                    func1("atan", node::div(derivative, root)),
                ]));
            } else {
                let root = node::sqrt(node::num(-disc));
                let quotient = node::div(
                    node::sub(derivative.clone(), root.clone()),
                    node::add(vec![derivative, root.clone()]),
                );
                out.push(node::mul(vec![
                    node::num(rest),
                    node::pow(root, node::n(-1)),
                    node::ln(func1("abs", quotient)),
                ]));
            }
        }
    }
    Some(out)
}

fn old_decompose(expr: &Expr, var: Option<&str>) -> Result<Expr> {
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
    let unknowns = old_solve_linear(rows)?;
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

fn old_inline(mut matrix: Vec<Vec<BigRational>>) -> Option<Vec<BigRational>> {
    let size = matrix.len();
    for col in 0..size {
        let p = (col..size).find(|i| !matrix[*i][col].is_zero())?;
        matrix.swap(col, p);
        let inverse = matrix[col][col].recip();
        for v in &mut matrix[col] {
            *v *= &inverse;
        }
        for i in 0..size {
            if i != col && !matrix[i][col].is_zero() {
                let factor = matrix[i][col].clone();
                for k in 0..=size {
                    let t = &factor * &matrix[col][k];
                    matrix[i][k] -= t;
                }
            }
        }
    }
    Some((0..size).map(|i| matrix[i][size].clone()).collect())
}

fn old_dense(mut a: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let n = a.len();
    for col in 0..n {
        let p = (col..n).max_by(|i, j| a[*i][col].abs().total_cmp(&a[*j][col].abs()))?;
        if a[p][col].abs() < 1e-14 || !a[p][col].is_finite() {
            return None;
        }
        a.swap(col, p);
        for i in 0..n {
            if i != col {
                let f = a[i][col] / a[col][col];
                for k in col..=n {
                    a[i][k] -= f * a[col][k];
                }
            }
        }
    }
    Some((0..n).map(|i| a[i][n] / a[i][i]).collect())
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    fn int(&mut self, reach: i64) -> i64 {
        self.below(2 * reach as u64 + 1) as i64 - reach
    }
}

fn random_rationals(rng: &mut Rng, h: usize, w: usize) -> Rationals {
    let mut m: Rationals = (0..h)
        .map(|_| {
            (0..w).map(|_| arith::int(rng.int(3)) / arith::int(1 + rng.int(2).abs())).collect()
        })
        .collect();
    if h > 1 && rng.below(3) == 0 {
        let first = m[0].clone();
        m[h - 1] = first.iter().map(|x| x * arith::int(2)).collect();
    }
    m
}

#[test]
fn exact_elimination() {
    let mut rng = Rng(7);
    for _ in 0..4000 {
        let (h, w) = (1 + rng.below(5) as usize, 1 + rng.below(6) as usize);
        let pivots = rng.below(w as u64 + 1) as usize;
        let m = random_rationals(&mut rng, h, w);
        assert_eq!(
            old_reduce(m.clone(), pivots).unwrap(),
            crate::linear::reduce(m, pivots).unwrap()
        );
        let n = 1 + rng.below(6) as usize;
        let square = random_rationals(&mut rng, n, n + 1);
        let new = crate::linear::solve_square(square.clone()).unwrap();
        assert_eq!(old_solve_linear(square.clone()).ok(), new);
        assert_eq!(old_inline(square), new);
    }
}

#[test]
fn symbolic_elimination() {
    let atoms = ["0", "0", "1", "-1", "2", "1/3", "a", "b", "a - 1", "pi", "sqrt(2)", "a^2 + 1"];
    let node = |s: &str| convert::from_expr(&parse(s).unwrap()).unwrap();
    let mut rng = Rng(11);
    let mut solved = 0;
    for _ in 0..600 {
        let (h, columns) = (1 + rng.below(3) as usize, 1 + rng.below(3) as usize);
        let rows: Vec<Vec<Node>> = (0..h)
            .map(|_| {
                (0..=columns).map(|_| node(atoms[rng.below(atoms.len() as u64) as usize])).collect()
            })
            .collect();
        let vars: Vec<String> = ["x", "y", "z"][..columns].iter().map(|s| s.to_string()).collect();
        let run = |new: bool| {
            let (rows, vars) = (rows.clone(), vars.clone());
            crate::budget::run(&[], move || {
                if new { crate::solve::linear_system(rows, &vars) } else { old_gauss(rows, &vars) }
            })
        };
        let (old, new) = (run(false), run(true));
        solved += usize::from(matches!(old, Ok(Some(_))));
        assert_eq!(format!("{old:?}"), format!("{new:?}"), "{rows:?}");
    }
    assert!(solved > 200, "{solved}");
}

#[test]
fn float_elimination() {
    let mut rng = Rng(13);
    for _ in 0..20000 {
        let n = 1 + rng.below(4) as usize;
        let rows: Vec<Vec<f64>> = (0..n)
            .map(|_| {
                (0..=n)
                    .map(|_| match rng.below(8) {
                        0 => 0.0,
                        1 => 1e-15,
                        2 => rng.int(3) as f64,
                        _ => rng.int(1000) as f64 / 97.0,
                    })
                    .collect()
            })
            .collect();
        let bits =
            |v: Option<Vec<f64>>| v.map(|v| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>());
        assert_eq!(
            bits(old_dense(rows.clone())),
            bits(skolecas_num::linear::solve_dense(rows.clone())),
            "{rows:?}"
        );
    }
}

#[test]
fn partial_fraction_decompositions() {
    let factors = [
        "x",
        "(x - 1)",
        "(x + 2)",
        "(2x - 1)",
        "(3x + 2)",
        "(x^2 + 1)",
        "(x^2 + x + 1)",
        "(x^2 - 2)",
        "(2x^2 + 3)",
        "(x - 1/3)",
    ];
    let mut rng = Rng(17);
    let (mut split, mut integrated) = (0, 0);
    for _ in 0..1500 {
        let mut denominator = Vec::new();
        for _ in 0..1 + rng.below(3) {
            let f = factors[rng.below(factors.len() as u64) as usize];
            denominator.push(format!("{f}^{}", 1 + rng.below(3)));
        }
        let numerator: Vec<String> =
            (0..1 + rng.below(6)).map(|k| format!("({})*x^{k}", rng.int(5))).collect();
        let text = format!("({})/({})", numerator.join(" + "), denominator.join("*"));
        let e = parse(&text).unwrap();
        let old = crate::budget::run(&[&e], || old_decompose(&e, None));
        let new = crate::partial_fractions(&e, None);
        split += usize::from(old.is_ok());
        assert_eq!(
            old.map(|e| to_text(&e)).map_err(|e| e.to_string()),
            new.map(|e| to_text(&e)).map_err(|e| e.to_string()),
            "{text}"
        );
        let both = crate::budget::run(&[&e], || {
            let node = convert::from_expr(&e)?;
            let (rat, gens) = mpoly::rational_form(&node, false)?;
            let upoly =
                |p: &MPoly| univariate(p, gens.list.iter().position(|g| *g == node::sym("x")));
            let (Some(n), Some(d)) = (upoly(&rat.n), upoly(&rat.d)) else { return Ok(None) };
            if d.degree() == 0 || d.degree() > 12 {
                return Ok(None);
            }
            let (_, rest) = n.divrem(&d);
            if rest.is_zero() {
                return Ok(None);
            }
            let x = node::sym("x");
            Ok(Some((
                old_integrate_fractions(&rest, &d, &x),
                crate::integrate::integrate_fractions(&rest, &d, &x),
            )))
        });
        if let Ok(Some((old, new))) = both {
            integrated += usize::from(old.is_some());
            assert_eq!(old, new, "{text}");
        }
    }
    assert!(split > 800 && integrated > 300, "{split} {integrated}");
}
