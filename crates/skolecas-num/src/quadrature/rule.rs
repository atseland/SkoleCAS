//! Gauss–Kronrod-reglene begge integrasjonsdriverne bygger på.

/// En Gauss-regel inni en Kronrod-regel på `[-1, 1]`. Bare den positive halvdelen står, med
/// midtpunktet sist; annenhver node (oddetallsindeksene) er også Gauss-node.
pub(super) struct Rule {
    nodes: &'static [f64],
    pub(super) kronrod: &'static [f64],
    gauss: &'static [f64],
}

/// Flest noder på hver side av midtpunktet.
const PAIRS: usize = 10;

/// Integranden prøvd i nodene til en regel.
pub(super) struct Samples {
    /// Halve bredden av intervallet.
    pub(super) half: f64,
    /// Verdien i midtpunktet.
    pub(super) center: f64,
    /// Verdiene til venstre og høyre for midten, i rekkefølgen til nodene.
    pub(super) pairs: [(f64, f64); PAIRS],
    /// De vektede summene, ennå ikke ganget med `half`.
    pub(super) kronrod: f64,
    pub(super) gauss: f64,
}

impl Rule {
    pub(super) fn sample(&self, f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Samples {
        let center = 0.5 * (a + b);
        let half = 0.5 * (b - a);
        let middle = f(center);
        let count = self.nodes.len() - 1;
        let mut kronrod = self.kronrod[count] * middle;
        // Midtpunktet er Gauss-node bare når Gauss-regelen har et odde antall punkter.
        let mut gauss = self.gauss.get(count / 2).map_or(0.0, |w| w * middle);
        let mut pairs = [(0.0, 0.0); PAIRS];
        for (i, node) in self.nodes[..count].iter().enumerate() {
            let pair = (f(center - half * node), f(center + half * node));
            pairs[i] = pair;
            kronrod += self.kronrod[i] * (pair.0 + pair.1);
            if i % 2 == 1 {
                gauss += self.gauss[i / 2] * (pair.0 + pair.1);
            }
        }
        Samples { half, center: middle, pairs, kronrod, gauss }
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

/// 10-punkts Gauss i 21-punkts Kronrod.
pub(super) const RULE_21: Rule = Rule {
    nodes: &[
        0.995_657_163_025_808_1,
        0.973_906_528_517_171_7,
        0.930_157_491_355_708_2,
        0.865_063_366_688_984_5,
        0.780_817_726_586_416_9,
        0.679_409_568_299_024_4,
        0.562_757_134_668_604_7,
        0.433_395_394_129_247_2,
        0.294_392_862_701_460_2,
        0.148_874_338_981_631_2,
        0.0,
    ],
    kronrod: &[
        0.011_694_638_867_371_874,
        0.032_558_162_307_964_73,
        0.054_755_896_574_351_995,
        0.075_039_674_810_919_96,
        0.093_125_454_583_697_6,
        0.109_387_158_802_297_64,
        0.123_491_976_262_065_85,
        0.134_709_217_311_473_34,
        0.142_775_938_577_060_09,
        0.147_739_104_901_338_49,
        0.149_445_554_002_916_9,
    ],
    gauss: &[
        0.066_671_344_308_688_14,
        0.149_451_349_150_580_6,
        0.219_086_362_515_982_04,
        0.269_266_719_309_996_35,
        0.295_524_224_714_752_87,
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Begge reglene er eksakte til gradene de skal være: Kronrod til 22 og 31, Gauss til 13 og 19.
    #[test]
    fn exact_up_to_their_degrees() {
        for (rule, kronrod_degree, gauss_degree) in [(&RULE_15, 22, 13), (&RULE_21, 30, 19)] {
            for n in 0..=kronrod_degree {
                let s = rule.sample(&|x| x.powi(n), -1.0, 1.0);
                let want = if n % 2 == 0 { 2.0 / f64::from(n + 1) } else { 0.0 };
                assert!((s.kronrod - want).abs() < 1e-14, "Kronrod, grad {n}: {}", s.kronrod);
                if n <= gauss_degree {
                    assert!((s.gauss - want).abs() < 1e-14, "Gauss, grad {n}: {}", s.gauss);
                }
            }
        }
    }
}
