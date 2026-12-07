//! Eliminasjon i motoren: eksakte brøker og symbolske koeffisienter. Selve skjelettet er
//! [`skolecas_num::linear::gauss_jordan`].

use num_rational::BigRational;
use num_traits::{One, Zero};
use skolecas_num::linear::{Elimination, gauss_jordan};

use crate::calculus;
use crate::error::{CasError, Result};
use crate::node::{self, Node};
use crate::simplify::simplify;

type Rationals = Vec<Vec<BigRational>>;

/// Koeffisientene `a₁, …, aₙ, b` når alle de deriverte av `f` er konstante i variablene, så
/// `f = Σ aᵢ·vᵢ + b`. Funksjoner med sprang har også konstante deriverte; den som må utelukke dem,
/// kontrollerer at raden gir `f` tilbake.
pub(crate) fn linear_row(f: &Node, vars: &[String]) -> Result<Option<Vec<Node>>> {
    let mut row = Vec::with_capacity(vars.len() + 1);
    let mut constant = f.clone();
    for v in vars {
        let Ok(d) = calculus::differentiate(f, v) else { return Ok(None) };
        let d = simplify(&d)?;
        if vars.iter().any(|w| d.depends_on(w)) {
            return Ok(None);
        }
        row.push(d);
    }
    for v in vars {
        constant = constant.subs(v, &node::n(0));
    }
    if constant == Node::Undefined {
        return Ok(None);
    }
    row.push(simplify(&constant)?);
    Ok(Some(row))
}

/// Flest biter et tall i en eksakt eliminasjon får ha.
const MAX_BITS: u64 = 20_000;

fn bits(rows: &[Vec<BigRational>]) -> u64 {
    rows.iter().flatten().map(|x| x.numer().bits() + x.denom().bits()).max().unwrap_or(0)
}

/// Eksakte brøker: første pivot som ikke er null, og produktet av pivotene med fortegn for
/// radbyttene (determinanten når matrisen er kvadratisk og har full rang).
struct Exact {
    factor: BigRational,
}

impl Elimination for Exact {
    type Entry = BigRational;
    type Error = CasError;

    fn pivot(&mut self, rows: &[Vec<BigRational>], from: usize, column: usize) -> Option<usize> {
        (from..rows.len()).find(|&i| !rows[i][column].is_zero())
    }

    fn swapped(&mut self) {
        self.factor = -&self.factor;
    }

    fn normalize(&mut self, row: &mut [BigRational], column: usize) -> Result<()> {
        let pivot = row[column].clone();
        self.factor *= &pivot;
        for x in row {
            *x /= &pivot;
        }
        Ok(())
    }

    fn eliminate(
        &mut self,
        row: &mut [BigRational],
        pivot: &[BigRational],
        column: usize,
    ) -> Result<()> {
        if !row[column].is_zero() {
            let k = row[column].clone();
            for (value, p) in row.iter_mut().zip(pivot) {
                *value -= &k * p;
            }
        }
        Ok(())
    }

    fn pivoted(&mut self, rows: &[Vec<BigRational>]) -> Result<()> {
        let big = bits(rows);
        let size = rows.len() * rows.first().map_or(0, Vec::len);
        if big > MAX_BITS || crate::budget::charge((size * (1 + big as usize / 64)) as u64) {
            return Err(CasError::TooLarge);
        }
        Ok(())
    }
}

/// Redusert trappeform (Gauss–Jordan) over de første `columns` kolonnene, med pivotkolonnene
/// og determinantfaktoren.
pub(crate) fn reduce(
    mut rows: Rationals,
    columns: usize,
) -> Result<(Rationals, Vec<usize>, BigRational)> {
    let mut rules = Exact { factor: BigRational::one() };
    let pivots = gauss_jordan(&mut rows, columns, &mut rules)?;
    Ok((rows, pivots, rules.factor))
}

/// Den entydige løsningen av et kvadratisk system gitt som totalmatrise, eller `None`.
pub(crate) fn solve_square(rows: Rationals) -> Result<Option<Vec<BigRational>>> {
    let n = rows.len();
    let (rows, pivots, _) = reduce(rows, n)?;
    Ok((pivots.len() == n).then(|| rows.into_iter().map(|mut r| r.swap_remove(n)).collect()))
}

/// Symbolske koeffisienter: et tall foretrekkes som pivot, og hver rad forenkles. `guards` er
/// pivotene som ikke er tall: løsningen gjelder bare der ingen av dem er null.
struct Symbolic {
    guards: Vec<Node>,
}

impl Elimination for Symbolic {
    type Entry = Node;
    type Error = CasError;

    fn pivot(&mut self, rows: &[Vec<Node>], from: usize, column: usize) -> Option<usize> {
        let mut candidates = (from..rows.len()).filter(|&i| !rows[i][column].is_zero()).peekable();
        let first = candidates.peek().copied();
        candidates.find(|&i| rows[i][column].as_num().is_some()).or(first)
    }

    fn normalize(&mut self, row: &mut [Node], column: usize) -> Result<()> {
        if row[column].as_num().is_none() && !self.guards.contains(&row[column]) {
            self.guards.push(row[column].clone());
        }
        let inverse = node::pow(row[column].clone(), node::n(-1));
        for value in row {
            *value = simplify(&node::mul(vec![value.clone(), inverse.clone()]))?;
        }
        Ok(())
    }

    fn eliminate(&mut self, row: &mut [Node], pivot: &[Node], column: usize) -> Result<()> {
        if !row[column].is_zero() {
            let factor = row[column].clone();
            for (value, p) in row.iter_mut().zip(pivot) {
                let product = node::mul(vec![factor.clone(), p.clone()]);
                *value = simplify(&node::sub(value.clone(), product))?;
            }
        }
        Ok(())
    }
}

/// Redusert trappeform med symbolske koeffisienter over de første `columns` kolonnene. Gir
/// pivotkolonnene og pivotene som ikke er tall (de må være forskjellige fra null).
pub(crate) fn reduce_symbolic(
    rows: &mut [Vec<Node>],
    columns: usize,
) -> Result<(Vec<usize>, Vec<Node>)> {
    let mut rules = Symbolic { guards: Vec::new() };
    let pivots = gauss_jordan(rows, columns, &mut rules)?;
    Ok((pivots, rules.guards))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arith;

    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % n
        }

        fn fraction(&mut self) -> BigRational {
            arith::int(self.below(7) as i64 - 3) / arith::int(1 + self.below(3) as i64)
        }
    }

    /// Determinanten ved utvikling etter første rad: uavhengig av eliminasjonen.
    fn determinant(m: &Rationals) -> BigRational {
        let Some(first) = m.first() else { return BigRational::one() };
        first.iter().enumerate().fold(BigRational::zero(), |sum, (j, x)| {
            let minor: Rationals = m[1..]
                .iter()
                .map(|r| {
                    r.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, v)| v.clone()).collect()
                })
                .collect();
            let term = x * determinant(&minor);
            if j % 2 == 0 { sum + term } else { sum - term }
        })
    }

    #[test]
    fn square_systems_against_determinants() {
        let mut rng = Rng(5);
        let (mut regular, mut singular) = (0, 0);
        for _ in 0..1500 {
            let n = 1 + rng.below(4) as usize;
            let mut a: Rationals =
                (0..n).map(|_| (0..n).map(|_| rng.fraction()).collect()).collect();
            if n > 1 && rng.below(4) == 0 {
                a[n - 1] = a[0].iter().map(|x| x * arith::int(-2)).collect();
            }
            let b: Vec<BigRational> = (0..n).map(|_| rng.fraction()).collect();
            let augmented: Rationals =
                a.iter().zip(&b).map(|(r, b)| r.iter().chain([b]).cloned().collect()).collect();
            let det = determinant(&a);
            let (_, pivots, factor) = reduce(a.clone(), n).unwrap();
            assert_eq!(if pivots.len() == n { factor } else { BigRational::zero() }, det);
            match solve_square(augmented).unwrap() {
                Some(x) => {
                    regular += 1;
                    assert!(!det.is_zero());
                    for (row, b) in a.iter().zip(&b) {
                        let sum =
                            row.iter().zip(&x).fold(BigRational::zero(), |s, (a, x)| s + a * x);
                        assert_eq!(sum, *b);
                    }
                }
                None => {
                    singular += 1;
                    assert!(det.is_zero());
                }
            }
        }
        assert!(regular > 500 && singular > 100, "{regular} {singular}");
    }

    #[test]
    fn echelon_form_is_reduced() {
        let mut rng = Rng(9);
        for _ in 0..500 {
            let (h, w) = (1 + rng.below(4) as usize, 1 + rng.below(5) as usize);
            let m: Rationals = (0..h).map(|_| (0..w).map(|_| rng.fraction()).collect()).collect();
            let (reduced, pivots, _) = reduce(m, w).unwrap();
            for (row, &column) in pivots.iter().enumerate() {
                for (i, r) in reduced.iter().enumerate() {
                    assert_eq!(
                        r[column],
                        if i == row { BigRational::one() } else { BigRational::zero() }
                    );
                }
                assert!(reduced[row][..column].iter().all(Zero::is_zero));
            }
            assert!(reduced[pivots.len()..].iter().flatten().all(Zero::is_zero));
        }
    }
}
