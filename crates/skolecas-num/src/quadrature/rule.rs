//! Gauss–Kronrod-regelen integrasjonen bygger på.

/// En Gauss-regel inni en Kronrod-regel på `[-1, 1]`. Bare den positive halvdelen står, med
/// midtpunktet sist; annenhver node (oddetallsindeksene) er også Gauss-node.
pub(super) struct Rule {
    nodes: &'static [f64],
    pub(super) kronrod: &'static [f64],
    gauss: &'static [f64],
}

/// Integranden prøvd i nodene til en regel.
pub(super) struct Samples {
    /// Halve bredden av intervallet.
    pub(super) half: f64,
    /// De vektede summene, ennå ikke ganget med `half`.
    pub(super) kronrod: f64,
    pub(super) gauss: f64,
}

impl Rule {
    pub(super) fn sample(&self, f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Samples {
        let center = f64::midpoint(a, b);
        let half = 0.5 * (b - a);
        let middle = f(center);
        let count = self.nodes.len() - 1;
        let mut kronrod = self.kronrod[count] * middle;
        // Midtpunktet er Gauss-node bare når Gauss-regelen har et odde antall punkter.
        let mut gauss = self.gauss.get(count / 2).map_or(0.0, |w| w * middle);
        for (i, node) in self.nodes[..count].iter().enumerate() {
            let pair = (f(center - half * node), f(center + half * node));
            kronrod += self.kronrod[i] * (pair.0 + pair.1);
            if i % 2 == 1 {
                gauss += self.gauss[i / 2] * (pair.0 + pair.1);
            }
        }
        Samples { half, kronrod, gauss }
    }
}

/// 7-punkts Gauss i 15-punkts Kronrod.
pub(super) const RULE_15: Rule = Rule {
    nodes: &[
        0.991_455_371_120_812_6,
        0.949_107_912_342_758_5,
        0.864_864_423_359_769_1,
        0.741_531_185_599_394_4,
        0.586_087_235_467_691_1,
        0.405_845_151_377_397_2,
        0.207_784_955_007_898_47,
        0.0,
    ],
    kronrod: &[
        0.022_935_322_010_529_224,
        0.063_092_092_629_978_55,
        0.104_790_010_322_250_18,
        0.140_653_259_715_525_92,
        0.169_004_726_639_267_9,
        0.190_350_578_064_785_4,
        0.204_432_940_075_298_9,
        0.209_482_141_084_727_83,
    ],
    gauss: &[
        0.129_484_966_168_869_7,
        0.279_705_391_489_276_67,
        0.381_830_050_505_118_9,
        0.417_959_183_673_469_4,
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Regelen er eksakt til gradene den skal være: Kronrod til 22, Gauss til 13.
    #[test]
    fn exact_up_to_their_degrees() {
        for n in 0..=22 {
            let s = RULE_15.sample(&|x| x.powi(n), -1.0, 1.0);
            let want = if n % 2 == 0 { 2.0 / f64::from(n + 1) } else { 0.0 };
            assert!((s.kronrod - want).abs() < 1e-14, "Kronrod, grad {n}: {}", s.kronrod);
            if n <= 13 {
                assert!((s.gauss - want).abs() < 1e-14, "Gauss, grad {n}: {}", s.gauss);
            }
        }
    }
}
