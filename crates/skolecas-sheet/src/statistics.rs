//! Median, kvartiler og telling i det formlene har samlet: noen sorterte strekk og resten.

use crate::aggregate::{Collected, Ordered};

/// Likhet i regnearket, med litt slingringsmonn for avrunding.
pub(crate) fn approx(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
}

/// En sammenlikning med et tall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comparison {
    Equal,
    Unequal,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl Comparison {
    pub(crate) fn holds(self, v: f64, wanted: f64) -> bool {
        match self {
            Comparison::Equal => approx(v, wanted),
            Comparison::Unequal => !approx(v, wanted),
            Comparison::Less => v < wanted,
            Comparison::LessOrEqual => v <= wanted,
            Comparison::Greater => v > wanted,
            Comparison::GreaterOrEqual => v >= wanted,
        }
    }

    /// `v ∘ w` skrevet `w ∘' v`.
    pub(crate) fn mirrored(self) -> Comparison {
        match self {
            Comparison::Less => Comparison::Greater,
            Comparison::LessOrEqual => Comparison::GreaterOrEqual,
            Comparison::Greater => Comparison::Less,
            Comparison::GreaterOrEqual => Comparison::LessOrEqual,
            same => same,
        }
    }

    /// Antall tall i den sorterte lista som oppfyller sammenlikningen med det endelige tallet
    /// `wanted`. Tallene som er like nok, står samlet.
    fn count_sorted(self, sorted: &[f64], wanted: f64) -> usize {
        let before = |test: &dyn Fn(f64) -> bool| sorted.partition_point(|&v| test(v));
        let equal = || {
            before(&|v| v < wanted || approx(v, wanted))
                - before(&|v| v < wanted && !approx(v, wanted))
        };
        match self {
            Comparison::Equal => equal(),
            Comparison::Unequal => sorted.len() - equal(),
            Comparison::Less => before(&|v| v < wanted),
            Comparison::LessOrEqual => before(&|v| v <= wanted),
            Comparison::Greater => sorted.len() - before(&|v| v <= wanted),
            Comparison::GreaterOrEqual => sorted.len() - before(&|v| v < wanted),
        }
    }
}

impl Collected<Ordered> {
    pub(crate) fn number_count(&self) -> usize {
        self.stretches.iter().map(|s| s.data.numbers.len()).sum::<usize>()
            + self.loose.numbers.len()
    }

    pub(crate) fn text_count(&self) -> usize {
        self.stretches.iter().map(|s| s.data.texts.len()).sum::<usize>() + self.loose.texts.len()
    }

    /// Antall tall som oppfyller `comparison` med `wanted`.
    pub(crate) fn count_numbers(&self, comparison: Comparison, wanted: f64) -> usize {
        let one_by_one =
            |numbers: &[f64]| numbers.iter().filter(|&&v| comparison.holds(v, wanted)).count();
        let stretches = self.stretches.iter().map(|s| {
            // Uendelig og udefinert ordner seg ikke som endelige tall.
            if wanted.is_finite() {
                comparison.count_sorted(&s.data.numbers, wanted)
            } else {
                one_by_one(&s.data.numbers)
            }
        });
        stretches.sum::<usize>() + one_by_one(&self.loose.numbers)
    }

    /// Antall tekster lik `wanted`, som har små bokstaver.
    pub(crate) fn count_text(&self, wanted: &str) -> usize {
        let stretches = self.stretches.iter().map(|s| {
            let texts = &s.data.texts;
            texts.partition_point(|t| &**t <= wanted) - texts.partition_point(|t| &**t < wanted)
        });
        stretches.sum::<usize>() + self.loose.texts.iter().filter(|t| &***t == wanted).count()
    }

    /// Tallene som sorterte lister, til [`Sorted`].
    pub(crate) fn sorted(&mut self) -> Sorted<'_> {
        self.loose.numbers.sort_by(f64::total_cmp);
        let mut parts: Vec<&[f64]> = self.stretches.iter().map(|s| &*s.data.numbers).collect();
        parts.push(&self.loose.numbers);
        parts.retain(|p| !p.is_empty());
        Sorted { count: parts.iter().map(|p| p.len()).sum(), parts }
    }
}

/// Tall fordelt på sorterte lister, lest som én sortert rekke.
pub(crate) struct Sorted<'a> {
    parts: Vec<&'a [f64]>,
    pub count: usize,
}

impl Sorted<'_> {
    /// Tallet på plass `k` (fra 0, og mindre enn `count`) i den sorterte rekken.
    fn at(&self, mut k: usize) -> f64 {
        if let [only] = self.parts[..] {
            return only[k];
        }
        // I hver liste: strekket tallet fortsatt kan stå i.
        let mut windows: Vec<&[f64]> = self.parts.clone();
        loop {
            let widest = windows.iter().copied().max_by_key(|w| w.len()).expect("minst én liste");
            let pivot = widest[widest.len() / 2];
            let bounds: Vec<(usize, usize)> = windows
                .iter()
                .map(|w| {
                    let below = w.partition_point(|v| v.total_cmp(&pivot).is_lt());
                    let through =
                        below + w[below..].partition_point(|v| v.total_cmp(&pivot).is_le());
                    (below, through)
                })
                .collect();
            let below: usize = bounds.iter().map(|b| b.0).sum();
            let through: usize = bounds.iter().map(|b| b.1).sum();
            if k < below {
                windows.iter_mut().zip(&bounds).for_each(|(w, b)| *w = &w[..b.0]);
            } else if k >= through {
                k -= through;
                windows.iter_mut().zip(&bounds).for_each(|(w, b)| *w = &w[b.1..]);
            } else {
                return pivot;
            }
        }
    }

    /// Medianen av de `count` tallene fra plass `from`.
    fn middle(&self, from: usize, count: usize) -> f64 {
        let half = from + count / 2;
        if count % 2 == 1 { self.at(half) } else { 0.5 * self.at(half - 1) + 0.5 * self.at(half) }
    }

    /// Medianen; rekken må ha minst ett tall.
    pub(crate) fn median(&self) -> f64 {
        self.middle(0, self.count)
    }

    /// Første og tredje kvartil, som [`skolecas_num::quartiles`]: medianene i nedre og øvre
    /// halvdel. Rekken må ha minst ett tall.
    pub(crate) fn quartiles(&self) -> (f64, f64) {
        let n = self.count;
        if n == 1 {
            return (self.median(), self.median());
        }
        (self.middle(0, n / 2), self.middle(n - n / 2, n / 2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tallene som er «like nok» som et tall, må stå samlet for at de skal kunne telles i en
    /// sortert liste.
    #[test]
    fn counting_in_a_sorted_list_agrees_with_one_by_one() {
        use Comparison::*;
        for wanted in [0.0, -0.0, 1.0, -3.0, 0.3, 1e-310, 5e-324, 1e15, 1e300, f64::MAX] {
            let mut sorted = vec![wanted, -wanted, 0.0, -0.0, wanted / 2.0, 1.0, -1.0];
            for scale in [1.0 - 1e-12, 1.0, 1.0 + 1e-12, 1.0 - 2e-12, 1.0 + 2e-12] {
                let mut v = wanted * scale;
                for _ in 0..40 {
                    v = v.next_down();
                }
                for _ in 0..80 {
                    sorted.push(v);
                    v = v.next_up();
                }
            }
            sorted.retain(|v| v.is_finite());
            sorted.sort_by(f64::total_cmp);
            for comparison in [Equal, Unequal, Less, LessOrEqual, Greater, GreaterOrEqual] {
                let slow = sorted.iter().filter(|&&v| comparison.holds(v, wanted)).count();
                assert_eq!(
                    comparison.count_sorted(&sorted, wanted),
                    slow,
                    "{comparison:?} {wanted}"
                );
            }
        }
    }

    #[test]
    fn selection_across_lists_agrees_with_one_sorted_list() {
        for lists in 1..9 {
            let parts: Vec<Vec<f64>> = (0..lists)
                .map(|i| {
                    let mut part: Vec<f64> = (0..(i * 7 + 1) % 23)
                        .map(|k| f64::from((k * 13 + i * 5) % 11) - 4.0)
                        .collect();
                    part.sort_by(f64::total_cmp);
                    part
                })
                .collect();
            let mut all: Vec<f64> = parts.concat();
            all.sort_by(f64::total_cmp);
            let sorted = Sorted {
                count: all.len(),
                parts: parts.iter().map(Vec::as_slice).filter(|p| !p.is_empty()).collect(),
            };
            for (k, wanted) in all.iter().enumerate() {
                assert_eq!(sorted.at(k), *wanted, "{lists} lister, plass {k}");
            }
            assert_eq!(Some(sorted.median()), skolecas_num::median(&all));
            let q = skolecas_num::quartiles(&all).unwrap();
            assert_eq!(sorted.quartiles(), (q.q1, q.q3));
        }
    }
}
