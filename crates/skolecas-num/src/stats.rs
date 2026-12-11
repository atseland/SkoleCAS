//! Beskrivende statistikk.
//!
//! Alle funksjonene gir `None` for et tomt datasett eller når et tall ikke er endelig.

use serde::{Deserialize, Serialize};
use skolecas_expr::commands::ListOp;

fn valid(data: &[f64]) -> bool {
    !data.is_empty() && data.iter().all(|x| x.is_finite())
}

fn sorted(data: &[f64]) -> Option<Vec<f64>> {
    valid(data).then(|| {
        let mut v = data.to_vec();
        v.sort_by(f64::total_cmp);
        v
    })
}

/// En sum som bygges ledd for ledd (Neumaier-kompensert). Den gir det samme svaret som [`sum`]
/// av de samme leddene i samme rekkefølge, så en sum kan utvides uten å begynne forfra.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RunningSum {
    total: f64,
    lost: f64,
}

impl RunningSum {
    pub fn add(&mut self, x: f64) {
        let next = self.total + x;
        self.lost += if self.total.abs() >= x.abs() {
            (self.total - next) + x
        } else {
            (x - next) + self.total
        };
        self.total = next;
    }

    /// Summen av leddene så langt.
    pub fn value(self) -> f64 {
        if self.total.is_finite() { self.total + self.lost } else { self.total }
    }
}

/// Summen (Neumaier-kompensert). Tomt datasett gir 0.
pub fn sum(data: &[f64]) -> f64 {
    let mut running = RunningSum::default();
    data.iter().for_each(|&x| running.add(x));
    running.value()
}

/// Aritmetisk gjennomsnitt.
pub fn mean(data: &[f64]) -> Option<f64> {
    valid(data).then(|| sum(data) / data.len() as f64)
}

/// Plassene medianen av `count` (minst 1) tall fra plass `from` i en sortert rekke står på: den
/// midterste, og ved partall antall også den over. Alle medianer og kvartiler leser plassene her,
/// også de eksakte i `skolecas-cas` og regnearkets.
pub fn median_places(from: usize, count: usize) -> (usize, Option<usize>) {
    let half = from + count / 2;
    if count % 2 == 1 { (half, None) } else { (half - 1, Some(half)) }
}

/// Nedre og øvre halvdel kvartilene tas av, som `(fra, antall)` i en sortert rekke med `n` tall
/// (minst 2): ved odde antall holdes medianen utenfor begge. Med ett tall er alle like, og det
/// håndteres av den som kaller.
pub fn quartile_halves(n: usize) -> ((usize, usize), (usize, usize)) {
    ((0, n / 2), (n - n / 2, n / 2))
}

/// Medianen av de `count` tallene fra plass `from` i en rekke sortert slik `at` gir den.
pub fn median_by(from: usize, count: usize, at: &dyn Fn(usize) -> f64) -> f64 {
    match median_places(from, count) {
        (k, None) => at(k),
        (k, Some(l)) => 0.5 * at(k) + 0.5 * at(l),
    }
}

/// Første og tredje kvartil av `n` (minst 1) sorterte tall gitt ved `at`; skolemetoden til
/// [`quartiles`].
pub fn quartiles_by(n: usize, at: &dyn Fn(usize) -> f64) -> (f64, f64) {
    if n == 1 {
        let m = at(0);
        return (m, m);
    }
    let (lower, upper) = quartile_halves(n);
    (median_by(lower.0, lower.1, at), median_by(upper.0, upper.1, at))
}

fn median_of_sorted(v: &[f64]) -> f64 {
    median_by(0, v.len(), &|k| v[k])
}

/// Medianen.
pub fn median(data: &[f64]) -> Option<f64> {
    sorted(data).map(|v| median_of_sorted(&v))
}

/// Femtallssammendrag.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quartiles {
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
}

impl Quartiles {}

/// Kvartiler etter skolemetoden: `q1` og `q3` er medianene i nedre og øvre halvdel av de sorterte
/// dataene. Ved odde antall holdes medianen utenfor begge halvdelene. Med ett tall er alle like.
pub fn quartiles(data: &[f64]) -> Option<Quartiles> {
    let v = sorted(data)?;
    let n = v.len();
    let median = median_of_sorted(&v);
    let (q1, q3) = quartiles_by(n, &|k| v[k]);
    Some(Quartiles { min: v[0], q1, median, q3, max: v[n - 1] })
}

/// Produktet. Tomt datasett gir 1.
pub fn product(data: &[f64]) -> f64 {
    data.iter().product()
}

/// Det minste tallet.
pub fn minimum(data: &[f64]) -> Option<f64> {
    valid(data).then(|| data.iter().copied().fold(f64::INFINITY, f64::min))
}

/// Det største tallet.
pub fn maximum(data: &[f64]) -> Option<f64> {
    valid(data).then(|| data.iter().copied().fold(f64::NEG_INFINITY, f64::max))
}

/// Oppsummeringen `op` av tallene, som flyttall: den ene regnemåten for `Sum`, `Maks`, `Snitt`,
/// `Median`, `Kvartil1`, `Standardavvik` og de andre i kommandoregisteret. `None` når den ikke har
/// noen verdi (for få tall, eller et tall som ikke er endelig). `Antall` og `Sum` er unntatt
/// kravet til endelige tall.
pub fn summarize(op: ListOp, data: &[f64]) -> Option<f64> {
    match op {
        ListOp::Count => Some(data.len() as f64),
        ListOp::Sum => Some(sum(data)),
        ListOp::Product => Some(product(data)),
        ListOp::Min => minimum(data),
        ListOp::Max => maximum(data),
        ListOp::Mean => mean(data),
        ListOp::Median => median(data),
        ListOp::Deviation => stddev_sample(data),
        ListOp::DeviationP => stddev_population(data),
        ListOp::Variance => variance_sample(data),
        ListOp::VarianceP => variance_population(data),
        ListOp::Quartile1 => quartiles(data).map(|q| q.q1),
        ListOp::Quartile3 => quartiles(data).map(|q| q.q3),
        _ => None,
    }
}

fn squared_deviations(data: &[f64]) -> Option<f64> {
    let m = mean(data)?;
    let squares: Vec<f64> = data.iter().map(|x| (x - m) * (x - m)).collect();
    // Korreksjonsleddet fjerner det meste av avrundingsfeilen i gjennomsnittet.
    let residual: Vec<f64> = data.iter().map(|x| x - m).collect();
    let r = sum(&residual);
    Some((sum(&squares) - r * r / data.len() as f64).max(0.0))
}

/// Populasjonsvarians (deler på `n`).
pub fn variance_population(data: &[f64]) -> Option<f64> {
    squared_deviations(data).map(|s| s / data.len() as f64)
}

/// Utvalgsvarians (deler på `n − 1`). Krever minst to tall.
pub fn variance_sample(data: &[f64]) -> Option<f64> {
    if data.len() < 2 {
        return None;
    }
    squared_deviations(data).map(|s| s / (data.len() - 1) as f64)
}

/// Populasjonsstandardavvik.
pub fn stddev_population(data: &[f64]) -> Option<f64> {
    variance_population(data).map(f64::sqrt)
}

/// Utvalgsstandardavvik.
pub fn stddev_sample(data: &[f64]) -> Option<f64> {
    variance_sample(data).map(f64::sqrt)
}

/// En klasse i et histogram: `[start, end⟩`, og den siste klassen `[start, end]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bin {
    pub start: f64,
    pub end: f64,
    pub count: usize,
    /// Frekvens delt på klassebredde (søylehøyden når klassene har ulik bredde).
    pub density: f64,
}

/// Histogram med gitte klassegrenser (stigende, minst to). Tall utenfor grensene telles ikke.
#[expect(clippy::float_cmp, reason = "siste klasse tar med det høyre endepunktet")]
pub fn histogram(data: &[f64], edges: &[f64]) -> Option<Vec<Bin>> {
    let v = sorted(data)?;
    if edges.len() < 2 || !valid(edges) || edges.windows(2).any(|w| w[0] >= w[1]) {
        return None;
    }
    let last = edges.len() - 2;
    Some(
        edges
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let (start, end) = (w[0], w[1]);
                let from = v.partition_point(|&x| x < start);
                let to = v.partition_point(|&x| x < end || (i == last && x == end));
                let count = to - from;
                Bin { start, end, count, density: count as f64 / (end - start) }
            })
            .collect(),
    )
}

/// Histogram med `bins` like brede klasser fra minste til største verdi (høyst 10 000 klasser).
#[expect(clippy::float_cmp, reason = "alle dataene er det samme tallet")]
pub fn histogram_equal_width(data: &[f64], bins: usize) -> Option<Vec<Bin>> {
    let q = quartiles(data)?;
    if bins == 0 || bins > 10_000 {
        return None;
    }
    let (lo, hi) = if q.min == q.max { (q.min - 0.5, q.max + 0.5) } else { (q.min, q.max) };
    histogram(data, &crate::linspace(lo, hi, bins + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: [f64; 8] = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];

    #[test]
    fn centre_and_spread() {
        assert_eq!(sum(&DATA), 40.0);
        assert_eq!(mean(&DATA), Some(5.0));
        assert_eq!(median(&DATA), Some(4.5));
        assert_eq!(variance_population(&DATA), Some(4.0));
        assert_eq!(stddev_population(&DATA), Some(2.0));
        assert!((variance_sample(&DATA).unwrap() - 32.0 / 7.0).abs() < 1e-15);
        assert!((stddev_sample(&DATA).unwrap() - (32.0f64 / 7.0).sqrt()).abs() < 1e-15);
        assert_eq!(sum(&[1e16, 1.0, -1e16]), 1.0);
        assert_eq!(variance_population(&[1e9 + 1.0, 1e9 + 2.0, 1e9 + 3.0]), Some(2.0 / 3.0));
    }

    #[test]
    fn quartiles_even_and_odd() {
        let q = quartiles(&[7.0, 1.0, 3.0, 5.0, 2.0, 8.0, 4.0, 6.0]).unwrap();
        assert_eq!((q.q1, q.median, q.q3), (2.5, 4.5, 6.5));
        let q = quartiles(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]).unwrap();
        assert_eq!((q.min, q.q1, q.median, q.q3, q.max), (1.0, 2.0, 4.0, 6.0, 7.0));
        let q = quartiles(&[3.0]).unwrap();
        assert_eq!((q.q1, q.q3), (3.0, 3.0));
    }

    #[test]
    fn invalid_input() {
        assert_eq!(mean(&[]), None);
        assert_eq!(median(&[1.0, f64::NAN]), None);
        assert_eq!(variance_sample(&[1.0]), None);
        assert_eq!(histogram(&DATA, &[1.0, 1.0]), None);
        assert_eq!(histogram_equal_width(&DATA, 0), None);
    }

    #[test]
    fn histograms() {
        let h = histogram(&DATA, &[0.0, 4.0, 5.0, 9.0]).unwrap();
        assert_eq!(h.iter().map(|b| b.count).collect::<Vec<_>>(), vec![1, 3, 4]);
        assert_eq!(h[2].density, 1.0);
        let h = histogram_equal_width(&DATA, 7).unwrap();
        assert_eq!(h.iter().map(|b| b.count).sum::<usize>(), 8);
        assert_eq!(h[6].count, 1);
        assert_eq!(histogram_equal_width(&[2.0, 2.0], 1).unwrap()[0].count, 2);
    }
}
