//! Matematikk lest opp: tekst laget av syntakstreet, til skjermlesere.
//!
//! Skjermlesere leser MathML ujevnt (VoiceOver i WKWebView særlig), så grensesnittet gir hver
//! formel en etikett herfra. Sammensatte deluttrykk avsluttes tydelig («slutt brøk»), så det går
//! an å høre hvor de slutter.

use skolecas_doc::Language;
use skolecas_expr::commands::{self, CasOp, OdeOp, Op, Owner};
use skolecas_expr::{
    BinaryOp, CATALOG_LANGUAGES, Constant, Expr, Message, Number, RelOp, UnaryOp, msg,
};
use skolecas_geo::angles;

/// Skilletegnet mellom koordinater og elementer.
const SEPARATOR: &str = ", ";

/// Ordene og skrivemåtene opplesningen bruker på språket.
pub(crate) trait Spoken: Copy {
    /// Et tall slik det sies: med punktum som desimaltegn på alle språk, «minus» foran negative
    /// tall og tierpotenser skrevet ut.
    fn number(self, text: &str) -> String;
    /// `(2, 3)`.
    fn tuple(self, parts: &[String]) -> String;
    /// `a`, `a og b`, `a, b og c`.
    fn series(self, parts: &[String]) -> String;
    fn times(self) -> &'static str;
    fn raised(self) -> &'static str;
    fn equals(self) -> &'static str;
    fn of(self) -> &'static str;
}

impl Spoken for Language {
    /// Et tall slik det sies: med punktum som desimaltegn på alle språk, «minus» foran negative
    /// tall og tierpotenser skrevet ut.
    fn number(self, text: &str) -> String {
        if let Some((mantissa, exponent)) = text.split_once("·10^") {
            return format!(
                "{} {} 10 {} {}",
                self.number(mantissa),
                self.times(),
                self.raised(),
                self.number(exponent)
            );
        }
        if let Some(rest) = text.strip_prefix('-') {
            return format!("minus {}", self.number(rest));
        }
        match text {
            "∞" => self.pick("uendelig", "uendeleg", "infinity").to_owned(),
            "?" => self.pick("udefinert", "udefinert", "undefined").to_owned(),
            _ => text.to_owned(),
        }
    }

    /// `(2, 3)`.
    fn tuple(self, parts: &[String]) -> String {
        format!("({})", parts.join(SEPARATOR))
    }

    /// `a`, `a og b`, `a, b og c`.
    fn series(self, parts: &[String]) -> String {
        match parts {
            [] => String::new(),
            [one] => one.clone(),
            [head @ .., last] => {
                let head = head.join(SEPARATOR);
                format!("{head} {} {last}", self.pick("og", "og", "and"))
            }
        }
    }

    fn times(self) -> &'static str {
        self.pick("ganger", "gonger", "times")
    }

    fn raised(self) -> &'static str {
        self.pick("opphøyd i", "opphøgd i", "to the power of")
    }

    fn equals(self) -> &'static str {
        self.pick("er lik", "er lik", "equals")
    }

    fn of(self) -> &'static str {
        self.pick("av", "av", "of")
    }
}

/// Uttrykket som setning.
pub(crate) fn speak(expr: &Expr, lang: Language) -> String {
    Speaker { lang }.say(expr, true)
}

struct Speaker {
    lang: Language,
}

#[derive(Clone, Copy)]
enum End {
    Fraction,
    Root,
    List,
    Matrix,
    Exponent,
    Pause,
}

/// Binding, brukt til å avgjøre hvor parentesene må sies.
fn level(e: &Expr) -> u8 {
    match e {
        Expr::Binary { op: BinaryOp::Or, .. } => 1,
        Expr::Binary { op: BinaryOp::And, .. } => 2,
        Expr::Equation { .. } | Expr::Relation { .. } | Expr::Assign { .. } => 3,
        Expr::Binary { op: BinaryOp::Add | BinaryOp::Sub, .. } => 4,
        Expr::Binary { op: BinaryOp::Mul, .. } => 5,
        Expr::Unary { op: UnaryOp::Neg, .. } => 6,
        Expr::Number(n) if n.is_negative() => 6,
        _ => 9,
    }
}

/// Kort nok til å stå foran en potens eller etter en funksjon uten avgrensning.
fn atom(e: &Expr) -> bool {
    match e {
        Expr::Number(Number::Rational { .. }) => false,
        Expr::Number(n) => !n.is_negative(),
        Expr::Symbol(_) | Expr::Constant(_) => true,
        _ => false,
    }
}

/// `x`, `x i andre`, `sin av x`: leses uten tvil som én enhet.
fn simple(e: &Expr) -> bool {
    match e {
        Expr::Binary { op: BinaryOp::Pow, lhs, rhs } => atom(lhs) && atom(rhs),
        Expr::Unary { op: UnaryOp::Neg, expr } => atom(expr),
        e => atom(e),
    }
}

fn greek(c: char, lang: Language) -> Option<&'static str> {
    Some(match c {
        'α' => "alfa",
        'β' => "beta",
        'γ' => "gamma",
        'δ' => "delta",
        'ε' => "epsilon",
        'θ' => "theta",
        'λ' => "lambda",
        'μ' => "my",
        'π' => "pi",
        'ρ' => "rho",
        'σ' => "sigma",
        'τ' => "tau",
        'φ' => "fi",
        'ψ' => "psi",
        'ω' => "omega",
        'Δ' => lang.pick("stor delta", "stor delta", "capital delta"),
        'Σ' => lang.pick("stor sigma", "stor sigma", "capital sigma"),
        'Ω' => lang.pick("stor omega", "stor omega", "capital omega"),
        _ => return None,
    })
}

fn ordinal(n: u32, lang: Language) -> Option<&'static str> {
    let words: [&str; 9] = match lang {
        Language::Nb => [
            "andre", "tredje", "fjerde", "femte", "sjette", "sjuende", "åttende", "niende",
            "tiende",
        ],
        Language::Nn => [
            "andre", "tredje", "fjerde", "femte", "sjette", "sjuande", "åttande", "niande",
            "tiande",
        ],
        Language::En => {
            ["second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"]
        }
    };
    n.checked_sub(2).and_then(|i| words.get(i as usize)).copied()
}

impl Speaker {
    fn t(&self, nb: &'static str, nn: &'static str, en: &'static str) -> &'static str {
        self.lang.pick(nb, nn, en)
    }

    /// Et deluttrykk; `tail` er sant når ingenting følger etter det.
    fn say(&self, e: &Expr, tail: bool) -> String {
        match e {
            Expr::Number(Number::Rational { num, den }) => {
                self.fraction(self.lang.number(num), self.lang.number(den), tail)
            }
            Expr::Number(Number::Integer(s)) => self.lang.number(s),
            Expr::Number(Number::Decimal { text, .. }) => {
                let text = if text.starts_with('.') { format!("0{text}") } else { text.clone() };
                self.lang.number(&text)
            }
            Expr::Symbol(s) => self.symbol(s),
            Expr::Constant(c) => match c {
                Constant::Pi => "pi".to_owned(),
                Constant::E => "e".to_owned(),
                Constant::I => "i".to_owned(),
                Constant::Infinity => self.t("uendelig", "uendeleg", "infinity").to_owned(),
            },
            Expr::Unary { op, expr } => self.unary(*op, expr, tail),
            Expr::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs, tail),
            Expr::Call { name, args } => self.call(name, args, tail),
            Expr::List(items) if items.is_empty() => {
                self.t("tom liste", "tom liste", "empty list").to_owned()
            }
            Expr::List(items) if items.iter().any(is_marked) => self.alternatives(items, tail),
            Expr::List(items) => format!(
                "{}: {}{}",
                self.t("liste", "liste", "list"),
                self.items(items),
                self.end(tail, End::List)
            ),
            Expr::Tuple(items) => {
                let parts: Vec<String> = items.iter().map(|i| self.say(i, true)).collect();
                self.lang.tuple(&parts)
            }
            Expr::Equation { lhs, rhs } => {
                format!("{} {} {}", self.say(lhs, false), self.lang.equals(), self.say(rhs, tail))
            }
            Expr::Relation { op, lhs, rhs } => {
                let word = self.relation_word(*op);
                format!("{} {word} {}", self.say(lhs, false), self.say(rhs, tail))
            }
            Expr::Assign { name, params, pieces } => {
                let head = match params {
                    Some(p) => {
                        let p: Vec<String> = p.iter().map(|p| self.symbol(p)).collect();
                        format!("{} {} {}", self.symbol(name), self.lang.of(), self.lang.series(&p))
                    }
                    None => self.symbol(name),
                };
                // `k: x^2 + y^2 = 4` leses ikke «k er lik … er lik 4».
                let value = &pieces[0].value;
                let condition = matches!(
                    value,
                    Expr::Equation { .. }
                        | Expr::Relation { .. }
                        | Expr::Binary { op: BinaryOp::And | BinaryOp::Or, .. }
                        | Expr::Unary { op: UnaryOp::Not, .. }
                );
                if params.is_none() && condition && pieces.len() == 1 {
                    return format!("{head}: {}", self.say(value, tail));
                }
                // Hver bit leses med sin betingelse; bitene skilles med semikolon.
                let said: Vec<String> = pieces
                    .iter()
                    .map(|piece| {
                        let said = self.say(&piece.value, tail);
                        match &piece.condition {
                            Some(c) => format!("{said}, {}", self.say(c, tail)),
                            None => said,
                        }
                    })
                    .collect();
                format!("{head} {} {}", self.lang.equals(), said.join("; "))
            }
            Expr::Matrix(rows) => {
                let columns = rows.first().map_or(0, Vec::len);
                let mut out = match self.lang {
                    Language::Nb => {
                        format!("matrise med {} rader og {columns} kolonner", rows.len())
                    }
                    Language::Nn => {
                        format!("matrise med {} rader og {columns} kolonnar", rows.len())
                    }
                    Language::En => {
                        format!("matrix with {} rows and {columns} columns", rows.len())
                    }
                };
                for (i, row) in rows.iter().enumerate() {
                    let row_word = self.t("rad", "rad", "row");
                    out.push_str(&format!(". {row_word} {}: {}", i + 1, self.items(row)));
                }
                out.push_str(&self.end(tail, End::Matrix));
                out
            }
            Expr::Interval { start, end, start_closed, end_closed } => {
                let with = |closed: bool| {
                    if closed {
                        self.t("med", "med", "including")
                    } else {
                        self.t("uten", "utan", "excluding")
                    }
                };
                format!(
                    "{} {} {} {}, {} {}, {} {}",
                    self.t("intervallet fra", "intervallet frå", "the interval from"),
                    self.say(start, false),
                    self.t("til", "til", "to"),
                    self.say(end, true),
                    with(*start_closed),
                    self.t("startpunktet", "startpunktet", "the start"),
                    with(*end_closed),
                    self.t("endepunktet", "endepunktet", "the end"),
                )
            }
            Expr::Text(s) => s.clone(),
        }
    }

    fn relation_word(&self, op: RelOp) -> &'static str {
        match op {
            RelOp::Lt => self.t("er mindre enn", "er mindre enn", "is less than"),
            RelOp::Le => self.t(
                "er mindre enn eller lik",
                "er mindre enn eller lik",
                "is less than or equal to",
            ),
            RelOp::Gt => self.t("er større enn", "er større enn", "is greater than"),
            RelOp::Ge => self.t(
                "er større enn eller lik",
                "er større enn eller lik",
                "is greater than or equal to",
            ),
            RelOp::Ne => self.t("er ulik", "er ulik", "is not equal to"),
        }
    }

    fn items(&self, items: &[Expr]) -> String {
        let parts: Vec<String> = items.iter().map(|i| self.say(i, false)).collect();
        parts.join(SEPARATOR)
    }

    /// Det som sies etter et sammensatt deluttrykk når noe følger.
    fn end(&self, tail: bool, end: End) -> String {
        if tail {
            return String::new();
        }
        let words = match end {
            End::Pause => return ",".to_owned(),
            End::Fraction => self.t("slutt brøk", "slutt brøk", "end fraction"),
            End::Root => self.t("slutt rot", "slutt rot", "end root"),
            End::List => self.t("slutt liste", "slutt liste", "end list"),
            End::Matrix => self.t("slutt matrise", "slutt matrise", "end matrix"),
            End::Exponent => self.t("slutt eksponent", "slutt eksponent", "end exponent"),
        };
        format!(", {words},")
    }

    fn fraction(&self, num: String, den: String, tail: bool) -> String {
        let (word, top, bottom) = match self.lang {
            Language::Nb => ("brøk", "teller", "nevner"),
            Language::Nn => ("brøk", "teljar", "nemnar"),
            Language::En => ("fraction", "numerator", "denominator"),
        };
        let end = self.end(tail, End::Fraction);
        format!("{word}: {top} {num}, {bottom} {den}{end}")
    }

    fn symbol(&self, name: &str) -> String {
        let bare = name.trim_end_matches('\'');
        let primes = name.len() - bare.len();
        let (base, sub) = match bare.split_once('_') {
            Some((b, s)) => (b, Some(s)),
            None => {
                let stem = bare.trim_end_matches(|c: char| c.is_ascii_digit());
                if stem.chars().count() == 1 && stem.len() < bare.len() {
                    (stem, Some(&bare[stem.len()..]))
                } else {
                    (bare, None)
                }
            }
        };
        let mut chars = base.chars();
        let mut out = match (chars.next(), chars.next()) {
            (Some(c), None) => greek(c, self.lang).map_or_else(|| base.to_owned(), str::to_owned),
            _ => base.to_owned(),
        };
        if let Some(sub) = sub {
            let sub = sub.trim_matches(['{', '}']);
            out = format!("{out} {} {sub}", self.t("indeks", "indeks", "sub"));
        }
        match primes {
            0 => out,
            1 => format!("{out} {}", self.t("derivert", "derivert", "prime")),
            2 => format!("{out} {}", self.t("dobbeltderivert", "dobbeltderivert", "double prime")),
            n => format!("{out} {} {n}", self.t("derivert av orden", "derivert av orden", "prime")),
        }
    }

    /// Deluttrykket, med parentesene sagt når det binder svakere enn `min`.
    fn grouped(&self, e: &Expr, min: u8, tail: bool) -> String {
        if level(e) < min {
            let (open, close) = match self.lang {
                Language::En => ("open parenthesis", "close parenthesis"),
                _ => ("parentes", "parentes slutt"),
            };
            format!("{open} {} {close}", self.say(e, false).trim_end_matches(','))
        } else {
            self.say(e, tail)
        }
    }

    fn unary(&self, op: UnaryOp, expr: &Expr, tail: bool) -> String {
        match op {
            UnaryOp::Neg => format!("minus {}", self.grouped(expr, 5, tail)),
            UnaryOp::Not => {
                format!("{} {}", self.t("ikke", "ikkje", "not"), self.grouped(expr, 4, tail))
            }
            UnaryOp::Factorial => {
                format!(
                    "{} {}",
                    self.grouped(expr, 7, false),
                    self.t("fakultet", "fakultet", "factorial")
                )
            }
            UnaryOp::Percent => {
                format!(
                    "{} {}",
                    self.grouped(expr, 7, false),
                    self.t("prosent", "prosent", "percent")
                )
            }
            UnaryOp::Degree => {
                format!(
                    "{} {}",
                    self.grouped(expr, 7, false),
                    self.t("grader", "grader", "degrees")
                )
            }
        }
    }

    fn binary(&self, op: BinaryOp, lhs: &Expr, rhs: &Expr, tail: bool) -> String {
        let join = |word: &str, left: u8, right: u8| {
            let right_negative = matches!(rhs, Expr::Unary { op: UnaryOp::Neg, .. })
                || matches!(rhs, Expr::Number(n) if n.is_negative());
            let right = if right_negative { 7 } else { right };
            format!("{} {word} {}", self.grouped(lhs, left, false), self.grouped(rhs, right, tail))
        };
        match op {
            BinaryOp::Add => join(self.t("pluss", "pluss", "plus"), 4, 4),
            BinaryOp::Sub => join("minus", 4, 5),
            BinaryOp::Mul => {
                // `a x` og `3 x i andre` sies uten «ganger», slik man leser det.
                let silent = matches!(lhs, Expr::Number(_) | Expr::Symbol(_) | Expr::Constant(_))
                    && atom(lhs)
                    && match rhs {
                        Expr::Symbol(_) | Expr::Constant(_) => true,
                        Expr::Binary { op: BinaryOp::Pow, lhs, rhs } => {
                            matches!(**lhs, Expr::Symbol(_)) && atom(rhs)
                        }
                        _ => false,
                    };
                if silent {
                    format!("{} {}", self.say(lhs, false), self.say(rhs, tail))
                } else {
                    join(self.lang.times(), 5, 5)
                }
            }
            BinaryOp::Cross => join(self.t("kryss", "kryss", "cross"), 5, 5),
            BinaryOp::Div => self.fraction(
                self.say(lhs, false).trim_end_matches(',').to_owned(),
                self.say(rhs, false).trim_end_matches(',').to_owned(),
                tail,
            ),
            BinaryOp::Pow => {
                let base = if atom(lhs) || matches!(lhs, Expr::Call { .. }) {
                    self.say(lhs, false)
                } else {
                    self.grouped(lhs, 10, false)
                };
                let small = match rhs {
                    Expr::Number(Number::Integer(s)) => s.parse::<u32>().ok(),
                    _ => None,
                };
                if let Some(word) = small.and_then(|n| ordinal(n, self.lang)) {
                    return match self.lang {
                        Language::En if small == Some(2) => format!("{base} squared"),
                        Language::En if small == Some(3) => format!("{base} cubed"),
                        Language::En => format!("{base} to the {word}"),
                        _ => format!("{base} i {word}"),
                    };
                }
                let exponent = self.say(rhs, false);
                let exponent = exponent.trim_end_matches(',');
                let end = if simple(rhs) { String::new() } else { self.end(tail, End::Exponent) };
                format!("{base} {} {exponent}{end}", self.lang.raised())
            }
            BinaryOp::And => join(self.t("og", "og", "and"), 2, 2),
            BinaryOp::Or => join(self.t("eller", "eller", "or"), 1, 1),
        }
    }

    /// `kvadratroten av x`, med «slutt rot» når argumentet er sammensatt og noe følger.
    fn wrapped(&self, word: &str, argument: &Expr, tail: bool, root: bool) -> String {
        let inner = self.say(argument, false);
        let inner = inner.trim_end_matches(',');
        let end = match (simple(argument), root) {
            (true, _) => String::new(),
            (false, true) => self.end(tail, End::Root),
            (false, false) => self.end(tail, End::Pause),
        };
        format!("{word} {inner}{end}")
    }

    fn call(&self, name: &str, args: &[Expr], tail: bool) -> String {
        if name == WHEN && !args.is_empty() {
            let (mut said, integer) = self.conditional(&args[0], &args[1..], tail);
            if let Some(k) = integer {
                said.push_str(&self.integer_note(&self.symbol(&k)));
            }
            return said;
        }
        // `Hvis(b1, v1, …, ellers)`: «v1 hvis b1, ellers …», som klammen eleven ser.
        if name == "If" && args.len() >= 2 {
            let when = self.t("hvis", "viss", "if");
            let (pairs, rest) = args.as_chunks::<2>();
            let mut parts: Vec<String> = pairs
                .iter()
                .map(|[b, v]| format!("{} {when} {}", self.say(v, false), self.say(b, false)))
                .collect();
            if let [otherwise] = rest {
                let word = self.t("ellers", "elles", "otherwise");
                parts.push(format!("{word} {}", self.say(otherwise, tail)));
            }
            return parts.join(", ");
        }
        // `Alle(x, y)`: alle verdier av de ukjente er løsning.
        if name == skolecas_cas::ALL {
            let names: Vec<String> = args.iter().map(|a| self.say(a, false)).collect();
            let and = format!(" {} ", self.t("og", "og", "and"));
            let all = self.t(
                "kan være alle reelle tall",
                "kan vere alle reelle tal",
                "are any real numbers",
            );
            return format!("{} {all}", names.join(&and));
        }
        if let [x] = args
            && let Some(word) = self.matrix_word(name)
        {
            return self.wrapped(word, x, tail, false);
        }
        if commands::proper(Owner::Cas, name) == Some(Op::Cas(CasOp::Ode))
            && let Some((equation, conditions)) = args.split_first()
        {
            let word = self.t(
                "løsningen av differensiallikningen",
                "løysinga av differensiallikninga",
                "the solution of the differential equation",
            );
            let mut said = format!("{word} {}", self.say(equation, conditions.is_empty() && tail));
            if !conditions.is_empty() {
                let with = self.t("med", "med", "with");
                let and = self.t("og", "og", "and");
                let parts: Vec<String> = conditions.iter().map(|c| self.say(c, false)).collect();
                said = format!(
                    "{}, {with} {}",
                    said.trim_end_matches(','),
                    parts.join(&format!(" {and} "))
                );
            }
            return said;
        }
        if let Some(Op::NumericOde(op)) = commands::proper(Owner::NumericOde, name)
            && let Some((equation, rest)) = args.split_first()
        {
            let word = if op == OdeOp::SlopeField {
                self.t("retningsfeltet til", "retningsfeltet til", "the slope field of")
            } else {
                self.t(
                    "den numeriske løsningen av",
                    "den numeriske løysinga av",
                    "the numerical solution of",
                )
            };
            let said = format!("{word} {}", self.say(equation, rest.is_empty() && tail));
            if rest.is_empty() {
                return said;
            }
            return format!("{}, {}", said.trim_end_matches(','), self.items(rest));
        }
        match (name, args) {
            ("sqrt", [x]) => self.wrapped(
                self.t("kvadratroten av", "kvadratrota av", "the square root of"),
                x,
                tail,
                true,
            ),
            ("cbrt", [x]) => self.wrapped(
                self.t("tredjeroten av", "tredjerota av", "the cube root of"),
                x,
                tail,
                true,
            ),
            ("root", [x, n]) => {
                let word = format!(
                    "{} {} {} {}",
                    self.t("rot av orden", "rot av orden", "root of order"),
                    self.say(n, false),
                    self.lang.of(),
                    self.say(x, false).trim_end_matches(','),
                );
                format!("{word}{}", self.end(tail, End::Root))
            }
            ("abs", [x]) => self.wrapped(
                self.t("absoluttverdien av", "absoluttverdien av", "the absolute value of"),
                x,
                tail,
                false,
            ),
            ("exp", [x]) => self.wrapped(
                self.t("e opphøyd i", "e opphøgd i", "e to the power of"),
                x,
                tail,
                false,
            ),
            ("log", [base, x]) => format!(
                "{} {} {} {}",
                self.t("logaritmen med grunntall", "logaritmen med grunntal", "log base"),
                self.say(base, false),
                self.lang.of(),
                self.say(x, tail)
            ),
            ("nCr" | "binom", [n, k]) => format!(
                "{} {} {}",
                self.say(n, false),
                self.t("over", "over", "choose"),
                self.say(k, tail)
            ),
            ("factorial", [x]) => self.unary(UnaryOp::Factorial, x, tail),
            ("floor", [x]) => self.wrapped(
                self.t("heltallsdelen av", "heiltalsdelen av", "the floor of"),
                x,
                tail,
                false,
            ),
            ("ceil", [x]) => self.wrapped(
                self.t("rundet opp av", "runda opp av", "the ceiling of"),
                x,
                tail,
                false,
            ),
            ("sum" | "product", [term, var, from, to]) => format!(
                "{} {} {} {} {} {} {} {}",
                if name == "sum" {
                    self.t("summen fra", "summen frå", "the sum from")
                } else {
                    self.t("produktet fra", "produktet frå", "the product from")
                },
                self.say(var, false),
                self.lang.equals(),
                self.say(from, false),
                self.t("til", "til", "to"),
                self.say(to, false),
                self.lang.of(),
                self.say(term, tail)
            ),
            _ => {
                let word = match name {
                    "sin" => "sinus".to_owned(),
                    "cos" => "cosinus".to_owned(),
                    "tan" => "tangens".to_owned(),
                    "asin" => "arcsinus".to_owned(),
                    "acos" => "arccosinus".to_owned(),
                    "atan" => "arctangens".to_owned(),
                    "ln" => self
                        .t(
                            "den naturlige logaritmen",
                            "den naturlege logaritmen",
                            "the natural log",
                        )
                        .to_owned(),
                    "lg" | "log10" | "log" => {
                        self.t("logaritmen", "logaritmen", "the logarithm").to_owned()
                    }
                    _ => self.symbol(name),
                };
                match args {
                    [] => word,
                    [x] => self.wrapped(&format!("{word} {}", self.lang.of()), x, tail, false),
                    _ => {
                        let parts: Vec<String> = args.iter().map(|a| self.say(a, false)).collect();
                        let end = self.end(tail, End::Pause);
                        format!("{word} {} {}{end}", self.lang.of(), self.lang.series(&parts))
                    }
                }
            }
        }
    }
}

/// Et svar slik det vises («x = 30° + k·360° ∨ … (k ∈ ℤ)», «x = a^2 når a ≥ 0»), lest opp.
/// `parse` tolker delene; `None` når teksten ikke er et slikt svar.
pub(crate) fn speak_answer(
    text: &str,
    lang: Language,
    parse: &dyn Fn(&str) -> Option<Expr>,
) -> Option<String> {
    let text = text.trim();
    if let Some(inner) = text.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
        split_conditions(inner)?;
        let said: Option<Vec<String>> =
            split_top(inner).into_iter().map(|i| speak_answer(i, lang, parse)).collect();
        return Some(said?.join("; "));
    }
    let (body, integer) = match text.strip_suffix(" ∈ ℤ)").and_then(|t| t.rsplit_once(" (")) {
        Some((body, k)) => (body, Some(k)),
        None => (text, None),
    };
    let alternatives: Vec<&str> = body.split(" ∨ ").collect();
    if integer.is_none() && alternatives.len() == 1 && split_conditions(body).is_none() {
        return None;
    }
    let speaker = Speaker { lang };
    let said = |part: &str| parse(part).map(|e| speaker.say(&e, true));
    let mut out = Vec::with_capacity(alternatives.len());
    for alternative in alternatives {
        let (base, conditions) = match split_conditions(alternative) {
            Some((base, conditions)) => (base, Some(conditions)),
            None => (alternative, None),
        };
        let mut line = said(base)?;
        if let Some(conditions) = conditions {
            let conditions: Option<Vec<String>> = conditions.into_iter().map(said).collect();
            let and = format!(" {} ", speaker.t("og", "og", "and"));
            line = format!("{line} {} {}", speaker.t("når", "når", "when"), conditions?.join(&and));
        }
        out.push(line);
    }
    let mut out = out.join(speaker.t(", eller ", ", eller ", ", or "));
    if let Some(k) = integer {
        out.push_str(&speaker.integer_note(&speaker.symbol(k)));
    }
    Some(out)
}

/// Deler «x = a^2 når a ≥ 0 og a ≠ 1» i svaret og betingelsene, med bindeordene motoren skriver
/// på et av språkene. `None` uten betingelser.
fn split_conditions(text: &str) -> Option<(&str, Vec<&str>)> {
    CATALOG_LANGUAGES.into_iter().find_map(|language| {
        let word = |m: Message| format!(" {} ", m.in_language(language));
        let (base, conditions) = text.split_once(&word(msg!("word.when")))?;
        Some((base, conditions.split(&word(msg!("word.and"))).collect()))
    })
}

/// Betingelsene alene, slik de står under et svar: «når a ≥ 0 og a ≠ 1». `None` når teksten ikke
/// begynner med «når». Må prøves før teksten tolkes som et uttrykk («når a» er et produkt).
pub(crate) fn speak_conditions(
    text: &str,
    lang: Language,
    parse: &dyn Fn(&str) -> Option<Expr>,
) -> Option<String> {
    let conditions = leading_conditions(text.trim())?;
    let speaker = Speaker { lang };
    let said: Option<Vec<String>> =
        conditions.into_iter().map(|c| parse(c).map(|e| speaker.say(&e, true))).collect();
    let and = format!(" {} ", speaker.t("og", "og", "and"));
    Some(format!("{} {}", speaker.t("når", "når", "when"), said?.join(&and)))
}

/// Betingelsene i en tekst som begynner med «når»: «når a ≥ 0 og a ≠ 1».
fn leading_conditions(text: &str) -> Option<Vec<&str>> {
    CATALOG_LANGUAGES.into_iter().find_map(|language| {
        let when = format!("{} ", msg!("word.when").in_language(language));
        let and = format!(" {} ", msg!("word.and").in_language(language));
        Some(text.strip_prefix(&when)?.split(&and).collect())
    })
}

/// Delene mellom kommaene som ikke står inni parenteser.
fn split_top(text: &str) -> Vec<&str> {
    let mut depth = 0i32;
    let mut start = 0;
    let mut out = Vec::new();
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out
}

/// Kallet som bærer en betinget eller periodisk løsning.
const WHEN: &str = "Når";
const INTEGER: &str = "Heltall";
const DEGREES: &str = "Grader";

fn marker<'a>(e: &'a Expr, wanted: &str) -> Option<&'a [Expr]> {
    match e {
        Expr::Call { name, args } if name == wanted => Some(args),
        _ => None,
    }
}

fn is_marked(e: &Expr) -> bool {
    marker(e, WHEN).is_some_and(|args| {
        args.iter().skip(1).any(|c| marker(c, INTEGER).is_some() || marker(c, DEGREES).is_some())
    })
}

impl Speaker {
    fn matrix_word(&self, name: &str) -> Option<&'static str> {
        let Some(Op::Cas(op)) = commands::proper(Owner::Cas, name) else { return None };
        Some(match op {
            CasOp::Determinant => {
                self.t("determinanten til", "determinanten til", "the determinant of")
            }
            CasOp::Inverse => self.t("den inverse til", "den inverse til", "the inverse of"),
            CasOp::Transpose => {
                self.t("den transponerte til", "den transponerte til", "the transpose of")
            }
            CasOp::Rank => self.t("rangen til", "rangen til", "the rank of"),
            CasOp::Echelon => self.t(
                "redusert trappeform av",
                "redusert trappeform av",
                "the row echelon form of",
            ),
            _ => return None,
        })
    }

    /// Et ledd i en vinkel; `asin(c)` er allerede en vinkel og får ikke «grader».
    fn angle(&self, terms: &[(bool, Expr)], degrees: bool) -> String {
        let mut out = String::new();
        for (i, (negative, term)) in terms.iter().enumerate() {
            match (i, negative) {
                (0, true) => out.push_str("minus "),
                (0, false) => {}
                (_, true) => out.push_str(" minus "),
                (_, false) => out.push_str(self.t(" pluss ", " pluss ", " plus ")),
            }
            out.push_str(self.say(term, false).trim_end_matches(','));
            if degrees && !angles::has_inverse(term) {
                out.push(' ');
                out.push_str(self.t("grader", "grader", "degrees"));
            }
        }
        out
    }

    fn value(&self, e: &Expr, integer: Option<&str>, degrees: bool) -> String {
        if let Some(k) = integer
            && let Some((offsets, period)) = skolecas_cas::periodic_parts(e, k)
        {
            let step = format!(
                "{} {} {}",
                self.symbol(k),
                self.t("ganger", "gonger", "times"),
                self.angle(&[(false, period)], degrees)
            );
            if offsets.is_empty() {
                return step;
            }
            let plus = self.t("pluss", "pluss", "plus");
            return format!("{} {plus} {step}", self.angle(&offsets, degrees));
        }
        if degrees {
            self.angle(&skolecas_cas::signed_terms(e), true)
        } else {
            self.say(e, false).trim_end_matches(',').to_owned()
        }
    }

    fn side(&self, e: &Expr, degrees: bool) -> String {
        match e {
            Expr::Symbol(s) => self.symbol(s),
            other => self.value(other, None, degrees),
        }
    }

    fn line(&self, e: &Expr, integer: Option<&str>, degrees: bool) -> String {
        match e {
            Expr::Equation { lhs, rhs } => format!(
                "{} {} {}",
                self.say(lhs, false),
                self.lang.equals(),
                self.value(rhs, integer, degrees)
            ),
            Expr::Relation { op, lhs, rhs } if degrees => format!(
                "{} {} {}",
                self.side(lhs, true),
                self.relation_word(*op),
                self.side(rhs, true)
            ),
            Expr::Binary { op: BinaryOp::And, lhs, rhs } if degrees => format!(
                "{} {} {}",
                self.line(lhs, integer, true),
                self.t("og", "og", "and"),
                self.line(rhs, integer, true)
            ),
            other => self.say(other, false).trim_end_matches(',').to_owned(),
        }
    }

    /// En løsning med merker og betingelser, og heltallsparameteren som nevnes til slutt.
    fn conditional(&self, base: &Expr, rest: &[Expr], _tail: bool) -> (String, Option<String>) {
        let integer = rest.iter().find_map(|c| match marker(c, INTEGER) {
            Some([Expr::Symbol(k)]) => Some(k.clone()),
            _ => None,
        });
        let degrees = rest.iter().any(|c| marker(c, DEGREES).is_some());
        let mut said = self.line(base, integer.as_deref(), degrees);
        let conditions: Vec<String> = rest
            .iter()
            .filter(|c| marker(c, INTEGER).is_none() && marker(c, DEGREES).is_none())
            .map(|c| self.say(c, false).trim_end_matches(',').to_owned())
            .collect();
        if !conditions.is_empty() {
            let when = self.t("når", "når", "when");
            let and = self.t("og", "og", "and");
            said = format!("{said} {when} {}", conditions.join(&format!(" {and} ")));
        }
        (said, integer)
    }

    fn integer_note(&self, k: &str) -> String {
        match self.lang {
            Language::Nb => format!(", der {k} er et helt tall"),
            Language::Nn => format!(", der {k} er eit heilt tal"),
            Language::En => format!(", where {k} is an integer"),
        }
    }

    fn alternatives(&self, items: &[Expr], tail: bool) -> String {
        let mut integer = None;
        let said: Vec<String> = items
            .iter()
            .map(|i| match marker(i, WHEN) {
                Some([base, rest @ ..]) => {
                    let (said, k) = self.conditional(base, rest, tail);
                    integer = integer.take().or(k);
                    said
                }
                _ => self.say(i, false),
            })
            .collect();
        let mut out = said.join(self.t(", eller ", ", eller ", ", or "));
        if let Some(k) = integer {
            out.push_str(&self.integer_note(&self.symbol(&k)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str, lang: Language) -> String {
        speak(&skolecas_expr::parse(text).unwrap(), lang)
    }

    #[test]
    fn leser_uttrykk_pa_bokmal() {
        for (text, spoken) in [
            ("x^2", "x i andre"),
            ("f(x) = a x^3 - 3x", "f av x er lik a x i tredje minus 3 x"),
            ("1/2", "brøk: teller 1, nevner 2"),
            ("(x+1)/2 + 3", "brøk: teller x pluss 1, nevner 2, slutt brøk, pluss 3"),
            ("sqrt(8)", "kvadratroten av 8"),
            ("sqrt(x+1) - 2", "kvadratroten av x pluss 1, slutt rot, minus 2"),
            ("2.5 x", "2.5 x"),
            ("-4", "minus 4"),
            ("(x+1)^2", "parentes x pluss 1 parentes slutt i andre"),
            ("x^(n+1)", "x opphøyd i n pluss 1"),
            ("(1.5, 2)", "(1.5, 2)"),
            ("(2, 3)", "(2, 3)"),
            ("x <= 3", "x er mindre enn eller lik 3"),
            ("sin(x)", "sinus av x"),
            ("{}", "tom liste"),
        ] {
            assert_eq!(said(text, Language::Nb), spoken, "{text}");
        }
    }

    #[test]
    fn hvis_leses_pa_spraket() {
        let text = "g(x) = If(x > 1, x, 2)";
        assert_eq!(said(text, Language::Nb), "g av x er lik x hvis x er større enn 1, ellers 2");
        assert_eq!(said(text, Language::Nn), "g av x er lik x viss x er større enn 1, elles 2");
        assert_eq!(said(text, Language::En), "g of x equals x if x is greater than 1, otherwise 2");
    }

    #[test]
    fn leser_differensiallikninger() {
        for (text, spoken) in [
            ("y'' + y = 0", "y dobbeltderivert pluss y er lik 0"),
            ("y'(0) = 1", "y derivert av 0 er lik 1"),
            ("Retningsfelt(y' = x - y)", "retningsfeltet til y derivert er lik x minus y"),
            ("NLøsODE(y' = y; 0, 1)", "den numeriske løsningen av y derivert er lik y, 0, 1"),
            (
                "LøsODE(dy/dx = 2y, y(0) = 3)",
                "løsningen av differensiallikningen y derivert av x er lik 2 y, med y av 0 er lik 3",
            ),
        ] {
            assert_eq!(said(text, Language::Nb), spoken, "{text}");
        }
    }

    #[test]
    fn leser_matriser_og_periodiske_losninger() {
        for (text, spoken) in [
            ("[[1,2],[3,4]]", "matrise med 2 rader og 2 kolonner. rad 1: 1, 2. rad 2: 3, 4"),
            ("Determinant(A)", "determinanten til A"),
            (
                "{Når(x = 360k + 30, Heltall(k), Grader()), Når(x = 360k + 150, Heltall(k), Grader())}",
                "x er lik 30 grader pluss k ganger 360 grader, eller x er lik 150 grader pluss k ganger 360 grader, der k er et helt tall",
            ),
            (
                "Når(x = π k + π/4, Heltall(k))",
                "x er lik brøk: teller pi, nevner 4, slutt brøk pluss k ganger pi, der k er et helt tall",
            ),
            ("Når(x = 30, Grader())", "x er lik 30 grader"),
            ("Når(x = a^2, a >= 0)", "x er lik a i andre når a er større enn eller lik 0"),
        ] {
            assert_eq!(said(text, Language::Nb), spoken, "{text}");
        }
    }

    #[test]
    fn folger_spraket() {
        assert_eq!(said("1/2", Language::Nn), "brøk: teljar 1, nemnar 2");
        assert_eq!(said("sqrt(2)", Language::Nn), "kvadratrota av 2");
        assert_eq!(said("x^2 = 4", Language::En), "x squared equals 4");
        assert_eq!(said("2.5", Language::En), "2.5");
        assert_eq!(said("1/2", Language::En), "fraction: numerator 1, denominator 2");
    }
}
