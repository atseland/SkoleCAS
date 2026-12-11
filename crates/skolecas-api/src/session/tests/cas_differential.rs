//! Differensialtest for radene etter en endring ([`cas_rows::Memo`]): tilfeldige dokumenter og
//! endringer, og etter hvert steg er radene fra gjenbruken de samme som en full utregning med en
//! egen motor uten hukommelse. Gjenbruken gjør bare noe galt i release (debug-bygg sammenligner
//! selv), så kjør den også der: `cargo nextest run --release -p skolecas-api cas_differential`.
//!
//! Frøene er faste, så en feil kan kjøres igjen. Testen skriver frøet og stegene til stderr.

use super::*;

/// Små, faste tilfeldige tall (splitmix64), så testen ikke trenger en avhengighet.
pub(crate) struct Dice(pub(crate) u64);

impl Dice {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub(crate) fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }

    /// Et lite utvalg verdier, så svar ofte skifter mellom feil (deling med null) og tall.
    pub(crate) fn small(&mut self) -> f64 {
        // Med et negativt tall, så fortegnet i radteksten skifter.
        [-1.0, 1.0, 2.0, 3.0][self.below(4)]
    }
}

/// Radene en CAS-rad kan få. `$@` og `#@` får et radnummer over raden.
const TEMPLATES: &[&str] = &[
    "a",
    "b",
    "a + b",
    "a := 1 / (k - 2)",
    "a := 1 / (x(P) - 2)",
    "a := 3",
    "b := a + 1",
    "b := A1 - 2",
    "f(x) := a x",
    "f(1)",
    "f(2) + b",
    "g(1)",
    "Normal(0, 1, g(1), false)",
    "1 / (A1 - 2)",
    "1 / (k - 2)",
    "k + x(P)",
    "Q := (2, 2)",
    "1 / (x(Q) - 2)",
    "Avstand(P, (0, 0))",
    "Løs(x^2 = a, x)",
    "x(P) + y(P)",
    "1 / 0",
    "$@ + 1",
    "$@",
    "#@ + 1",
    "h(x) := k x^2",
    "h(1)",
    "Q := (%, 2)",
    "R := P + (1, 0)",
    "1 / (x(R) - 3)",
    "l := {1, k, 3}",
    "Sum(l)",
    "1 / (Sum(l) - 6)",
    "b)",
    "a == 1",
    "a = 3",
    "c := f(k)",
    "c + a",
    "Løs(x^2 = k, x)",
    "Ekstremalpunkt(h)",
    "Linje(P, Q)",
    "m := Linje(P, (0, 0))",
    "Stigning(m)",
    "A1 + k",
    "u(1) := 2",
    "u(n) := u(n - 1) + a",
    "u(5)",
];

fn template(dice: &mut Dice, line: usize) -> String {
    let text = dice.pick(TEMPLATES).replace('%', &dice.small().to_string());
    match (text.contains('@'), line) {
        (false, _) => text,
        (true, 1) => "a".to_owned(),
        (true, _) => text.replace('@', &(1 + dice.below(line - 1)).to_string()),
    }
}

/// Exact oftest, noen ganger numerisk.
fn mode(dice: &mut Dice) -> CasMode {
    match dice.below(6) {
        0 => CasMode::Numeric,
        _ => CasMode::Exact,
    }
}

/// Radene fra gjenbruken og fra en full utregning med en ny motor.
fn compare(s: &Session, log: &[String]) {
    let remembered = s.cas_rows();
    let _format = s.format_scope();
    let c = &s.surface.construction;
    let rows = document::rows(c);
    let cas = crate::cas_engine::SymbolicCas::default();
    let form = s.frame.settings.answer_form;
    let mut fresh = cas_rows::evaluate(&rows, c, &cas, form);
    // Navnene grafikken viser, som `Session::cas_rows` legger på, uten noe husket.
    let mut names = crate::cas_names::Names::default();
    crate::cas_names::name_rows(&mut fresh, &rows, c, &cas, form, &mut names);
    if remembered != fresh {
        for (a, b) in remembered.iter().zip(&fresh) {
            if a != b {
                panic!(
                    "rad {} spilt av feil etter {:?}:\n  gjenbruk: {:?} {:?}\n  full:     {:?} {:?}",
                    a.row,
                    log,
                    a.output.as_ref().map(|o| &o.text),
                    a.error.as_ref().map(|e| &e.code),
                    b.output.as_ref().map(|o| &o.text),
                    b.error.as_ref().map(|e| &e.code),
                );
            }
        }
        panic!("ulikt antall rader etter {log:?}");
    }
}

/// Telling av hvor mye testen faktisk prøver gjenbruken.
#[derive(Default, Debug)]
struct Tally {
    steps: usize,
    /// Steg der bare noen av radene ble regnet ut på nytt.
    partial: usize,
    rows: usize,
    answered: usize,
    /// Steg der teksten i en rad ble skrevet om (raden til et flyttet punkt), og bare noen av
    /// radene ble regnet ut på nytt: tallunntaket ble prøvd.
    followed: usize,
}

/// Lagre dokumentet og last det inn igjen: objektene uten rad får rader, som i en åpnet fil.
fn reload(s: &mut Session) {
    let document = s.to_document().expect("dokument");
    let mut fresh = Session::new();
    fresh.load_document(&document).expect("lasting");
    *s = fresh;
}

fn run(seed: u64, steps: usize, tally: &mut Tally) {
    let mut dice = Dice(seed);
    let mut s = Session::new();
    let mut log = vec![format!("frø {seed}")];
    for input in ["P = (1, 2)", "k = 2", "g(x) = A1 x"] {
        if input.starts_with('g') {
            s.sheet_set("A1", "2").unwrap();
        }
        log.push(input.to_owned());
        assert!(matches!(s.eval_input(input), InputResult::Ok { .. }), "{input}");
    }
    let lines = 5 + dice.below(5);
    for line in 1..=lines {
        let text = template(&mut dice, line);
        let mode = mode(&mut dice);
        log.push(format!("rad {line}: {text} ({mode:?})"));
        s.cas_eval(line, &text, mode);
    }
    // Halvparten av løpene er en åpnet fil, der objektene fra algebrafeltet har rader.
    if dice.below(2) == 0 {
        reload(&mut s);
        log.push("last inn igjen".to_owned());
    }
    compare(&s, &log);
    let id = |s: &Session, name: &str| s.construction().find(name).map(|id| id.0);
    let inputs = |s: &Session| -> Vec<String> {
        document::rows(&s.surface.construction).into_iter().map(|r| r.input).collect()
    };
    // Radtekstene da radene sist ble hentet.
    let mut since = inputs(&s);
    for _ in 0..steps {
        let rows = document::rows(&s.surface.construction).len();
        let roll = dice.below(100);
        let step = match roll {
            0..40 => {
                let name = if dice.below(4) == 0 { "Q" } else { "P" };
                let (x, y) = (dice.small(), dice.small());
                match id(&s, name) {
                    Some(point) => {
                        s.move_point(point, x, y, 0.01, None);
                        format!("flytt {name} til ({x}, {y})")
                    }
                    None => continue,
                }
            }
            40..65 => {
                let v = dice.small();
                let Some(k) = id(&s, "k") else { continue };
                s.set_slider(k, v, None);
                format!("k = {v}")
            }
            65..80 => {
                let v = dice.small();
                s.sheet_set("A1", &v.to_string()).unwrap();
                format!("A1 = {v}")
            }
            80..83 if rows > 0 => {
                let line = 1 + dice.below(rows);
                let text = template(&mut dice, line);
                let mode = mode(&mut dice);
                s.cas_eval(line, &text, mode);
                format!("skriv rad {line}: {text} ({mode:?})")
            }
            83..86 => {
                let line = rows + 1;
                let text = template(&mut dice, line);
                let mode = mode(&mut dice);
                s.cas_eval(line, &text, mode);
                format!("ny rad {line}: {text} ({mode:?})")
            }
            86..88 if rows > 1 => {
                let line = 1 + dice.below(rows);
                s.cas_delete(line);
                format!("slett rad {line}")
            }
            88..90 if rows > 0 => {
                let line = 1 + dice.below(rows);
                let shown = dice.below(2) == 0;
                s.cas_show(line, shown);
                format!("vis rad {line}: {shown}")
            }
            90..91 if rows > 0 => {
                let line = 1 + dice.below(rows);
                s.cas_flip(line);
                format!("snu rad {line}")
            }
            91..93 => {
                let input = dice
                    .pick(&["P = (%, 1)", "k = %", "g(x) = A1 x + k", "g(x) = A1 x", "Q = (%, 3)"])
                    .replace('%', &dice.small().to_string());
                s.eval_input(&input);
                format!("algebrafeltet: {input}")
            }
            93..97 => {
                s.undo();
                "angre".to_owned()
            }
            _ => {
                s.redo();
                "gjør om".to_owned()
            }
        };
        log.push(step);
        // En tredjedel av gangene hentes ikke radene, så neste gjennomgang ser to endringer.
        if dice.below(3) == 0 {
            continue;
        }
        compare(&s, &log);
        let rows = s.cas_rows();
        let memo = s.surface.row_memo.borrow();
        let partial = memo.redone < rows.len();
        tally.steps += 1;
        tally.partial += usize::from(partial);
        tally.followed += usize::from(partial && inputs(&s) != since);
        tally.rows += rows.len();
        tally.answered += rows.iter().filter(|r| r.error.is_none()).count();
        drop(memo);
        since = inputs(&s);
    }
}

/// Mange korte løp med faste frø. Flere frø: `CAS_DIFF_SEEDS=2000` (fra `CAS_DIFF_FROM`).
#[test]
fn reused_rows_match_a_full_evaluation() {
    let number = |name: &str, default: u64| {
        std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
    };
    let from = number("CAS_DIFF_FROM", 0);
    let mut tally = Tally::default();
    for seed in from..from + number("CAS_DIFF_SEEDS", 40) {
        run(seed, 25, &mut tally);
    }
    eprintln!("{tally:?}");
    // Testen må faktisk prøve gjenbruken og tallunntaket, med rader som har svar.
    assert!(tally.partial * 3 > tally.steps, "{tally:?}");
    assert!(tally.followed * 20 > tally.steps, "{tally:?}");
    assert!(tally.answered * 2 > tally.rows, "{tally:?}");
}
