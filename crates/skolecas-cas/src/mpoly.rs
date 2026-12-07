//! Glisne polynomer i flere variabler og rasjonale uttrykk.
//!
//! «Variablene» er generatorer: symboler og andre deluttrykk som behandles som ukjente
//! (`sin(x)`, `√2`, `e^x`, `π`).

use std::collections::{BTreeMap, BTreeSet};

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::arith;
use crate::error::{CasError, Result};
use crate::node::{self, Cn, Node};

const MAX_TERMS: usize = 5000;
const MAX_EXPONENT: i64 = 200;
/// Størst eksponenttall som skrives som en potens av en mindre generator.
const SMALL_MULTIPLE: i64 = 6;

#[derive(Debug, Default)]
pub(crate) struct Gens {
    pub list: Vec<Node>,
    /// For generatorer med `g^q = r` (tallrøtter og `i`).
    radical: Vec<Option<(u32, BigRational)>>,
    /// La `e^-x` bli `1/e^x` i stedet for en egen generator.
    unify_exp: bool,
    /// Største felles enhet for eksponentene til samme grunntall og samme ukjente del, så
    /// `e^(-0.368 t)` er én generator (`e^(46 t/125)` i første potens) og ikke grad 46.
    units: Vec<(Node, Node, BigRational)>,
}

/// Største rasjonale `g` slik at hver av tallene er et helt multiplum av `g`.
fn rational_gcd(a: &BigRational, b: &BigRational) -> BigRational {
    let denom = a.denom().lcm(b.denom());
    let int = |r: &BigRational| (r.numer() * (&denom / r.denom())).abs();
    BigRational::new(int(a).gcd(&int(b)), denom)
}

impl Gens {
    pub(crate) fn new(unify_exp: bool) -> Self {
        Gens { unify_exp, ..Gens::default() }
    }

    /// Registrer symbolene først, slik at de får faste plasser i alfabetisk rekkefølge.
    pub(crate) fn seed(&mut self, node: &Node) {
        for s in node.symbols() {
            self.index(Node::Sym(s));
        }
        self.collect_units(node);
    }

    fn collect_units(&mut self, node: &Node) {
        if let Node::Pow(b, x) = node
            && x.as_num().is_none()
        {
            let (c, v) = node::split_coeff(x);
            if !c.is_zero() {
                match self.units.iter_mut().find(|(ub, uv, _)| ub == &**b && *uv == v) {
                    Some((_, _, g)) => *g = rational_gcd(g, &c),
                    None => self.units.push(((**b).clone(), v, c.abs())),
                }
            }
        }
        for c in node.children() {
            self.collect_units(c);
        }
    }

    fn unit(&self, b: &Node, v: &Node) -> Option<&BigRational> {
        self.units.iter().find(|(ub, uv, _)| ub == b && uv == v).map(|(_, _, g)| g)
    }

    pub(crate) fn index(&mut self, g: Node) -> usize {
        if let Some(i) = self.list.iter().position(|x| *x == g) {
            return i;
        }
        let radical = match &g {
            Node::Const(Cn::I) => Some((2, arith::int(-1))),
            Node::Pow(b, x) => match (&**b, x.as_num()) {
                (Node::Num(r), Some(k)) if k.numer().is_one() => {
                    k.denom().to_u32().map(|q| (q, r.clone()))
                }
                _ => None,
            },
            _ => None,
        };
        self.list.push(g);
        self.radical.push(radical);
        self.list.len() - 1
    }

    pub(crate) fn radical(&self, i: usize) -> Option<&(u32, BigRational)> {
        self.radical.get(i).and_then(Option::as_ref)
    }
}

/// Eksponenter per generator, uten nuller på slutten. Rekkefølgen er leksikografisk.
pub(crate) type Mono = Vec<u32>;

fn trim(mut m: Mono) -> Mono {
    while m.last() == Some(&0) {
        m.pop();
    }
    m
}

fn mono_mul(a: &Mono, b: &Mono) -> Mono {
    let len = a.len().max(b.len());
    (0..len)
        .map(|i| a.get(i).copied().unwrap_or(0).saturating_add(b.get(i).copied().unwrap_or(0)))
        .collect()
}

fn mono_div(a: &Mono, b: &Mono) -> Option<Mono> {
    if b.len() > a.len() {
        return None;
    }
    let mut out = a.clone();
    for (i, k) in b.iter().enumerate() {
        out[i] = out[i].checked_sub(*k)?;
    }
    Some(trim(out))
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct MPoly(pub BTreeMap<Mono, BigRational>);

impl MPoly {
    pub(crate) fn zero() -> Self {
        MPoly::default()
    }

    pub(crate) fn constant(c: BigRational) -> Self {
        Self::term(Vec::new(), c)
    }

    pub(crate) fn one() -> Self {
        Self::constant(BigRational::one())
    }

    pub(crate) fn term(m: Mono, c: BigRational) -> Self {
        let mut p = MPoly::zero();
        p.insert(m, c);
        p
    }

    pub(crate) fn var(i: usize, k: u32) -> Self {
        let mut m = vec![0; i + 1];
        m[i] = k;
        Self::term(trim(m), BigRational::one())
    }

    fn insert(&mut self, m: Mono, c: BigRational) {
        if c.is_zero() {
            return;
        }
        let entry = self.0.entry(m);
        match entry {
            std::collections::btree_map::Entry::Vacant(v) => {
                v.insert(c);
            }
            std::collections::btree_map::Entry::Occupied(mut o) => {
                *o.get_mut() += c;
                if o.get().is_zero() {
                    o.remove();
                }
            }
        }
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn as_constant(&self) -> Option<BigRational> {
        match self.0.len() {
            0 => Some(BigRational::zero()),
            1 => self.0.get(&Vec::new()).cloned(),
            _ => None,
        }
    }

    pub(crate) fn add(&self, o: &Self) -> Self {
        let mut out = self.clone();
        for (m, c) in &o.0 {
            out.insert(m.clone(), c.clone());
        }
        out
    }

    pub(crate) fn neg(&self) -> Self {
        self.scale(&arith::int(-1))
    }

    pub(crate) fn sub(&self, o: &Self) -> Self {
        self.add(&o.neg())
    }

    pub(crate) fn scale(&self, k: &BigRational) -> Self {
        if k.is_zero() {
            return MPoly::zero();
        }
        MPoly(self.0.iter().map(|(m, c)| (m.clone(), c * k)).collect())
    }

    pub(crate) fn mul(&self, o: &Self) -> Result<Self> {
        if self.0.len().saturating_mul(o.0.len()) > MAX_TERMS * 20 {
            return Err(CasError::TooLarge);
        }
        let words = |p: &MPoly| {
            p.0.values().next().map_or(0, |k| k.numer().bits().max(k.denom().bits())) / 64 + 1
        };
        let work = (self.0.len() * o.0.len()) as u64;
        if crate::budget::charge(work.saturating_mul(words(self) * words(o))) {
            return Err(CasError::TooLarge);
        }
        let mut out = MPoly::zero();
        for (a, x) in &self.0 {
            for (b, y) in &o.0 {
                out.insert(mono_mul(a, b), x * y);
            }
        }
        if out.0.len() > MAX_TERMS { Err(CasError::TooLarge) } else { Ok(out) }
    }

    pub(crate) fn pow(&self, k: u32) -> Result<Self> {
        let mut out = MPoly::one();
        for _ in 0..k {
            out = out.mul(self)?;
            if out.0.values().any(|c| c.numer().bits() > 20_000) {
                return Err(CasError::TooLarge);
            }
        }
        Ok(out)
    }

    /// Bruk `g^q = r` for tallrøtter og `i`.
    pub(crate) fn reduce(&self, gens: &Gens) -> Self {
        let mut out = MPoly::zero();
        for (m, c) in &self.0 {
            let mut m = m.clone();
            let mut c = c.clone();
            for (i, k) in m.iter_mut().enumerate() {
                if let Some((q, r)) = gens.radical(i)
                    && *k >= *q
                    && let Some(f) = arith::pow_int(r, i64::from(*k / q))
                {
                    c *= f;
                    *k %= q;
                }
            }
            out.insert(trim(m), c);
        }
        out
    }

    pub(crate) fn vars(&self) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        for m in self.0.keys() {
            out.extend(m.iter().enumerate().filter(|(_, k)| **k > 0).map(|(i, _)| i));
        }
        out
    }

    pub(crate) fn degree(&self, v: usize) -> u32 {
        self.0.keys().map(|m| m.get(v).copied().unwrap_or(0)).max().unwrap_or(0)
    }

    pub(crate) fn total_degree(&self) -> u32 {
        self.0.keys().map(|m| m.iter().sum()).max().unwrap_or(0)
    }

    /// Koeffisientene sett som polynom i variabel `v`, fra grad 0.
    pub(crate) fn coeffs(&self, v: usize) -> Vec<MPoly> {
        let mut out = vec![MPoly::zero(); self.degree(v) as usize + 1];
        for (m, c) in &self.0 {
            let mut m = m.clone();
            let k = m.get(v).copied().unwrap_or(0);
            if v < m.len() {
                m[v] = 0;
            }
            out[k as usize].insert(trim(m), c.clone());
        }
        out
    }

    pub(crate) fn derivative(&self, v: usize) -> Self {
        let mut out = MPoly::zero();
        for (m, c) in &self.0 {
            let k = m.get(v).copied().unwrap_or(0);
            if k == 0 {
                continue;
            }
            let mut m = m.clone();
            m[v] -= 1;
            out.insert(trim(m), c * arith::int(i64::from(k)));
        }
        out
    }

    fn leading(&self) -> Option<(&Mono, &BigRational)> {
        self.0.iter().next_back()
    }

    /// Del eksakt, eller `None` når `d` ikke går opp i `self`.
    pub(crate) fn exact_div(&self, d: &Self) -> Option<Self> {
        let (dm, dc) = d.leading()?;
        let mut rest = self.clone();
        let mut q = MPoly::zero();
        let mut steps = 0;
        while let Some((m, c)) = rest.leading() {
            let size = c.numer().bits() / 64 + 1;
            let t = MPoly::term(mono_div(m, dm)?, c / dc);
            rest = rest.sub(&t.mul(d).ok()?);
            q = q.add(&t);
            steps += 1;
            if crate::budget::charge((rest.0.len() + d.0.len()) as u64 * size)
                || steps > MAX_TERMS
                || rest.0.len() > MAX_TERMS
            {
                return None;
            }
        }
        Some(q)
    }

    /// Koeffisienten til leddet med høyest totalgrad.
    fn display_leading(&self) -> Option<&BigRational> {
        self.0
            .iter()
            .max_by(|(a, _), (b, _)| {
                a.iter().sum::<u32>().cmp(&b.iter().sum::<u32>()).then_with(|| a.cmp(b))
            })
            .map(|(_, c)| c)
    }

    /// Del i tallinnhold (med fortegn) og et primitivt heltallspolynom med positiv ledende
    /// koeffisient.
    pub(crate) fn primitive(&self) -> (BigRational, Self) {
        crate::budget::charge(self.0.len() as u64);
        if self.is_zero() {
            return (BigRational::zero(), MPoly::zero());
        }
        let mut num = BigInt::zero();
        let mut den = BigInt::one();
        for c in self.0.values() {
            num = num.gcd(c.numer());
            den = den.lcm(c.denom());
        }
        let mut unit = BigRational::new(num, den);
        if self.display_leading().is_some_and(Signed::is_negative) {
            unit = -unit;
        }
        let p = self.scale(&unit.recip());
        (unit, p)
    }

    pub(crate) fn to_node(&self, gens: &Gens) -> Node {
        node::add(
            self.0
                .iter()
                .map(|(m, c)| {
                    let mut f = vec![node::num(c.clone())];
                    for (i, k) in m.iter().enumerate() {
                        if *k > 0 {
                            f.push(node::pow(gens.list[i].clone(), node::n(i64::from(*k))));
                        }
                    }
                    node::mul(f)
                })
                .collect(),
        )
    }

    /// Eksakt kvadratrot av et polynom.
    pub(crate) fn sqrt(&self) -> Option<Self> {
        let (m, c) = self.leading()?;
        if m.iter().any(|k| k % 2 != 0) || c.is_negative() {
            return None;
        }
        let first = MPoly::term(m.iter().map(|k| k / 2).collect(), arith::rational_sqrt(c)?);
        let (fm, fc) = first.leading().map(|(m, c)| (m.clone(), c.clone()))?;
        let mut root = first;
        for _ in 0..100 {
            let rest = self.sub(&root.mul(&root).ok()?);
            let Some((m, c)) = rest.leading() else {
                return Some(root);
            };
            let q = mono_div(m, &fm)?;
            if q >= fm {
                return None;
            }
            root = root.add(&MPoly::term(q, c / (&fc * arith::int(2))));
        }
        None
    }
}

/// Innholdet til `p` sett som polynom i `v`: største felles divisor for koeffisientene.
pub(crate) fn content(p: &MPoly, v: usize) -> MPoly {
    let mut g = MPoly::zero();
    for c in p.coeffs(v) {
        if crate::budget::exhausted() {
            return MPoly::one();
        }
        if c.is_zero() {
            continue;
        }
        g = gcd(&g, &c);
        if g.as_constant().is_some() {
            break;
        }
    }
    g
}

fn pseudo_rem(a: &MPoly, b: &MPoly, v: usize) -> Option<MPoly> {
    let db = b.degree(v);
    let lb = b.coeffs(v).pop()?;
    let mut r = a.clone();
    let mut steps = 0;
    while !r.is_zero() && r.degree(v) >= db {
        let dr = r.degree(v);
        let lr = r.coeffs(v).pop()?;
        let shift = if dr > db { MPoly::var(v, dr - db) } else { MPoly::one() };
        r = r.mul(&lb).ok()?.sub(&lr.mul(&shift).ok()?.mul(b).ok()?);
        steps += 1;
        if crate::budget::exhausted()
            || steps > 500
            || r.0.values().any(|c| c.numer().bits() > 20_000)
        {
            return None;
        }
    }
    Some(r)
}

/// Største felles divisor, normalisert til et primitivt polynom.
pub(crate) fn gcd(a: &MPoly, b: &MPoly) -> MPoly {
    if crate::budget::charge((a.0.len() + b.0.len()) as u64) {
        return MPoly::one();
    }
    if a.is_zero() {
        return b.primitive().1;
    }
    if b.is_zero() {
        return a.primitive().1;
    }
    if a.as_constant().is_some() || b.as_constant().is_some() {
        return MPoly::one();
    }
    if a.total_degree() > 100 || b.total_degree() > 100 {
        return MPoly::one();
    }
    let va = a.vars();
    let vb = b.vars();
    if let Some(v) = va.symmetric_difference(&vb).next().copied() {
        // En variabel som bare finnes i den ene kan ikke være med i fellesfaktoren.
        return if va.contains(&v) { gcd(&content(a, v), b) } else { gcd(a, &content(b, v)) };
    }
    let Some(v) = va.iter().next().copied() else {
        return MPoly::one();
    };
    let ca = content(a, v);
    let cb = content(b, v);
    let (Some(mut pa), Some(mut pb)) = (a.exact_div(&ca), b.exact_div(&cb)) else {
        return MPoly::one();
    };
    let c = gcd(&ca, &cb);
    if pa.degree(v) < pb.degree(v) {
        std::mem::swap(&mut pa, &mut pb);
    }
    while !pb.is_zero() {
        if pb.degree(v) == 0 {
            pa = MPoly::one();
            break;
        }
        let Some(r) = pseudo_rem(&pa, &pb, v) else {
            return c;
        };
        pa = pb;
        pb = if r.is_zero() {
            r
        } else {
            match r.primitive().1.exact_div(&content(&r.primitive().1, v)) {
                Some(p) => p,
                None => return c,
            }
        };
    }
    c.mul(&pa).map(|g| g.primitive().1).unwrap_or_else(|_| MPoly::one())
}

/// Brøk av to polynomer.
#[derive(Debug, Clone)]
pub(crate) struct Rat {
    pub n: MPoly,
    pub d: MPoly,
}

impl Rat {
    fn poly(n: MPoly) -> Self {
        Rat { n, d: MPoly::one() }
    }

    fn add(&self, o: &Rat, gens: &Gens) -> Result<Rat> {
        if self.d == o.d {
            return Ok(Rat { n: self.n.add(&o.n), d: self.d.clone() });
        }
        let g = gcd(&self.d, &o.d);
        let a = self.d.exact_div(&g).unwrap_or_else(|| self.d.clone());
        let b = o.d.exact_div(&g).unwrap_or_else(|| o.d.clone());
        let n = self.n.mul(&b)?.add(&o.n.mul(&a)?).reduce(gens);
        let d = self.d.mul(&b)?.reduce(gens);
        Ok(Rat { n, d })
    }

    fn mul(&self, o: &Rat, gens: &Gens) -> Result<Rat> {
        Ok(Rat { n: self.n.mul(&o.n)?.reduce(gens), d: self.d.mul(&o.d)?.reduce(gens) })
    }

    fn pow(&self, k: i64, gens: &Gens) -> Result<Rat> {
        let e = u32::try_from(k.unsigned_abs()).map_err(|_| CasError::TooLarge)?;
        let n = self.n.pow(e)?.reduce(gens);
        let d = self.d.pow(e)?.reduce(gens);
        if k >= 0 {
            return Ok(Rat { n, d });
        }
        if n.is_zero() {
            return Err(CasError::Undefined);
        }
        Ok(Rat { n: d, d: n })
    }

    /// Fjern felles faktorer og gjør nevneren primitiv.
    pub(crate) fn cancel(&self) -> Result<Rat> {
        if self.d.is_zero() {
            return Err(CasError::Undefined);
        }
        if self.n.is_zero() {
            return Ok(Rat::poly(MPoly::zero()));
        }
        let g = gcd(&self.n, &self.d);
        let (n, d) = match (self.n.exact_div(&g), self.d.exact_div(&g)) {
            (Some(n), Some(d)) => (n, d),
            _ => (self.n.clone(), self.d.clone()),
        };
        let (unit, d) = d.primitive();
        Ok(Rat { n: n.scale(&unit.recip()), d })
    }

    /// Fjern kvadratrøtter av tall (og `i`) fra nevneren.
    pub(crate) fn rationalize(&self, gens: &Gens) -> Result<Rat> {
        let mut r = self.clone();
        for _ in 0..6 {
            let Some(v) = r.d.vars().into_iter().find(|v| matches!(gens.radical(*v), Some((2, _))))
            else {
                return Ok(r);
            };
            let c = r.d.coeffs(v);
            let a = c.first().cloned().unwrap_or_default();
            let b = c.get(1).cloned().unwrap_or_default();
            let g = MPoly::var(v, 1);
            let conj = if a.is_zero() { g } else { a.sub(&b.mul(&g)?) };
            let d = r.d.mul(&conj)?.reduce(gens);
            if d.is_zero() {
                return Ok(r);
            }
            r = Rat { n: r.n.mul(&conj)?.reduce(gens), d }.cancel()?;
        }
        Ok(r)
    }
}

/// Oversett en node til en brøk av polynomer i generatorene.
pub(crate) fn to_rat(node: &Node, gens: &mut Gens) -> Result<Rat> {
    Ok(match node {
        Node::Undefined => return Err(CasError::Undefined),
        Node::Num(r) => Rat::poly(MPoly::constant(r.clone())),
        Node::Add(terms) => {
            let mut acc = Rat::poly(MPoly::zero());
            for t in terms {
                let r = to_rat(t, gens)?;
                acc = acc.add(&r, gens)?;
                if acc.n.0.len() > MAX_TERMS {
                    return Err(CasError::TooLarge);
                }
            }
            acc
        }
        Node::Mul(factors) => {
            let mut acc = Rat::poly(MPoly::one());
            for f in factors {
                let r = to_rat(f, gens)?;
                acc = acc.mul(&r, gens)?;
            }
            acc
        }
        Node::Pow(b, x) => power(node, b, x, gens)?,
        other => generator(other.clone(), 1, gens)?,
    })
}

fn generator(g: Node, k: i64, gens: &mut Gens) -> Result<Rat> {
    let i = gens.index(g);
    Rat::poly(MPoly::var(i, 1)).pow(k, gens)
}

fn power(whole: &Node, b: &Node, x: &Node, gens: &mut Gens) -> Result<Rat> {
    if let Some(r) = x.as_num() {
        if r.is_integer() {
            return match arith::to_i64(r).filter(|k| k.abs() <= MAX_EXPONENT) {
                Some(k) => to_rat(b, gens)?.pow(k, gens),
                None => generator(whole.clone(), 1, gens),
            };
        }
        // `e^(104/25)` er ett tall, ikke `(e^(1/25))^104`: en potens av en ukjent størrelse med så
        // høy grad gjør alle brøker rundt den uhåndterlige. Tallrøtter (`2^(5/2)`) trekkes sammen
        // av `radical`, og beholder derfor potensene.
        let atomic = b.as_num().is_none()
            && !b.has_symbols()
            && r.numer().abs() > BigInt::from(SMALL_MULTIPLE);
        let p = r.numer().to_i64().filter(|p| p.abs() <= MAX_EXPONENT && !atomic);
        return match p {
            Some(p) => {
                let q = BigRational::new(BigInt::one(), r.denom().clone());
                generator(Node::Pow(Box::new(b.clone()), Box::new(node::num(q))), p, gens)
            }
            None => generator(whole.clone(), 1, gens),
        };
    }
    let (c, v) = node::split_coeff(x);
    // Eksponenten er `c·v = k · (enhet·v)`, med heltallig `k`.
    // Små heltall (`e^(2x) - 1 = (e^x - 1)(e^x + 1)`) beholder potensene; store tall (`e^(-60k)`)
    // ville ellers gitt polynomer av høy grad.
    let unit = match gens.unit(b, &v) {
        Some(g) if !g.is_zero() && c.numer().abs() > BigInt::from(SMALL_MULTIPLE) => g.clone(),
        _ => BigRational::new(BigInt::one(), c.denom().clone()),
    };
    let k = (&c / &unit).to_integer().to_i64().filter(|k| k.abs() <= MAX_EXPONENT);
    let Some(mut k) = k else {
        return generator(whole.clone(), 1, gens);
    };
    let mut v = if unit.is_one() { v } else { node::mul(vec![node::num(unit), v]) };
    if k < 0 && !gens.unify_exp {
        k = -k;
        v = node::neg(v);
    }
    if v.is_one() {
        return generator(whole.clone(), 1, gens);
    }
    generator(node::pow(b.clone(), v), k, gens)
}

/// Brøkform med felles faktorer forkortet.
pub(crate) fn rational_form(node: &Node, unify_exp: bool) -> Result<(Rat, Gens)> {
    let mut gens = Gens::new(unify_exp);
    gens.seed(node);
    let rat = to_rat(node, &mut gens)?.cancel()?;
    Ok((rat, gens))
}
