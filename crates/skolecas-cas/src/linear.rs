//! Eliminasjon i motoren: eksakte brøker og symbolske koeffisienter. Selve skjelettet er
//! [`skolecas_num::linear::gauss_jordan`].

use num_rational::BigRational;
use num_traits::{One, Zero};
use skolecas_num::linear::{Elimination, gauss_jordan};

use crate::error::{CasError, Result};
use crate::node::{self, Node};
use crate::simplify::simplify;

type Rationals = Vec<Vec<BigRational>>;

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

/// Symbolske koeffisienter: et tall foretrekkes som pivot, og hver rad forenkles.
struct Symbolic;

impl Elimination for Symbolic {
    type Entry = Node;
    type Error = CasError;

    fn pivot(&mut self, rows: &[Vec<Node>], from: usize, column: usize) -> Option<usize> {
        let mut candidates = (from..rows.len()).filter(|&i| !rows[i][column].is_zero()).peekable();
        let first = candidates.peek().copied();
        candidates.find(|&i| rows[i][column].as_num().is_some()).or(first)
    }

    fn normalize(&mut self, row: &mut [Node], column: usize) -> Result<()> {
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
/// pivotkolonnene.
pub(crate) fn reduce_symbolic(rows: &mut [Vec<Node>], columns: usize) -> Result<Vec<usize>> {
    gauss_jordan(rows, columns, &mut Symbolic)
}
