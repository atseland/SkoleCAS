//! LaTeX-utskrift (for KaTeX).

use crate::builtins;
use crate::lexical;
use crate::msg;
use crate::text::{LEVEL_ADD, LEVEL_ATOM, LEVEL_MUL, LEVEL_NEG, LEVEL_REL, level};
use crate::{BinaryOp, Constant, Expr, Number, Piece, RelOp, UnaryOp};

/// Uttrykket som LaTeX.
pub fn to_latex(e: &Expr) -> String {
    match e {
        Expr::Number(n) => number(n),
        Expr::Symbol(s) => symbol(s),
        Expr::Constant(c) => match c {
            Constant::Pi => r"\pi".into(),
            Constant::E => "e".into(),
            Constant::I => "i".into(),
            Constant::Infinity => r"\infty".into(),
        },
        Expr::Unary { op, expr } => unary(*op, expr),
        Expr::Binary { op, lhs, rhs } => binary(*op, lhs, rhs),
        Expr::Call { name, args } => call(name, args),
        Expr::List(items) => fenced(r"\{", r"\}", &join(items)),
        Expr::Tuple(items) => parens(&join(items)),
        Expr::Equation { lhs, rhs } => format!("{} = {}", to_latex(lhs), signed(rhs)),
        Expr::Relation { op, lhs, rhs } => {
            let op = match op {
                RelOp::Lt => "<",
                RelOp::Le => r"\le",
                RelOp::Gt => ">",
                RelOp::Ge => r"\ge",
                RelOp::Ne => r"\ne",
            };
            format!("{} {op} {}", to_latex(lhs), signed(rhs))
        }
        Expr::Assign { name, params, pieces } => {
            let head = match params {
                Some(p) => {
                    let p: Vec<_> = p.iter().map(|p| symbol(p)).collect();
                    format!("{}{}", function_name(name), parens(&p.join(", ")))
                }
                None => symbol(name),
            };
            if let Some(parts) = crate::sequence::parts(e) {
                return format!("{head} = {}", signed(&crate::sequence::definition_call(&parts)));
            }
            let [Piece { value, condition: domain }] = pieces.as_slice() else {
                // Delt forskrift: en klamme med én rad per bit.
                let rows: Vec<String> = pieces
                    .iter()
                    .map(|p| match &p.condition {
                        Some(c) => format!("{}, & {}", to_latex(&p.value), domain_latex(c)),
                        None => to_latex(&p.value),
                    })
                    .collect();
                return format!("{head} = {}", cases_block(&rows));
            };
            let tail =
                domain.as_ref().map_or_else(String::new, |d| format!(r",\; {}", domain_latex(d)));
            if params.is_none() && level(value) < LEVEL_ADD {
                format!(r"{head}\colon\ {}{tail}", to_latex(value))
            } else {
                format!("{head} = {}{tail}", signed(value))
            }
        }
        Expr::Matrix(rows) => {
            let rows: Vec<String> = rows
                .iter()
                .map(|r| r.iter().map(to_latex).collect::<Vec<_>>().join(" & "))
                .collect();
            format!(r"\begin{{bmatrix}} {} \end{{bmatrix}}", rows.join(r" \\ "))
        }
        Expr::Interval { start, end, start_closed, end_closed } => fenced(
            if *start_closed { "[" } else { r"\langle" },
            if *end_closed { "]" } else { r"\rangle" },
            &format!("{}, {}", to_latex(start), signed(end)),
        ),
        Expr::Text(s) => format!(r"\text{{{}}}", escape_text(s)),
    }
}

fn join(items: &[Expr]) -> String {
    items.iter().map(signed).collect::<Vec<_>>().join(", ")
}

/// Utskriften av et uttrykk som står etter en operator, et skilletegn eller en åpningsparentes.
fn signed(e: &Expr) -> String {
    sign_group(to_latex(e))
}

/// Et fortegnsminus først i en delformel settes i en egen gruppe. Da blir det til en egen
/// MathML-rad der minuset står først, og nettleseren setter det som fortegn og ikke som
/// regneart med luft på begge sider. (`{-1}` i LaTeX er en gruppe, ikke et tall.)
fn sign_group(latex: String) -> String {
    if latex.starts_with('-') { format!("{{{latex}}}") } else { latex }
}

/// Innholdet er så høyt at parenteser må vokse (`\left` og `\right`) for å dekke det.
fn is_tall(inner: &str) -> bool {
    [r"\frac", r"\dfrac", r"\binom", r"\begin", r"\sum", r"\prod", r"\int", r"\left"]
        .iter()
        .any(|tall| inner.contains(tall))
}

/// Innholdet omsluttet av `open` og `close`. Vanlige tegn når innholdet er lavt: nettleserne
/// setter `\left(`/`\right)` med luft rundt også om innholdet er en enkel `x - 2`. Er det
/// høyt (brøk, matrise, sum), brukes `\left`/`\right` så tegnene vokser.
pub fn fenced(open: &str, close: &str, inner: &str) -> String {
    let inner = sign_group(inner.to_owned());
    // Et kontrollord som `\lfloor` må skilles fra det som følger.
    let gap = if open.ends_with(|c: char| c.is_ascii_alphabetic()) { " " } else { "" };
    if is_tall(&inner) {
        format!(r"\left{open}{gap}{inner}\right{close}")
    } else {
        format!("{open}{gap}{inner}{close}")
    }
}

fn parens(inner: &str) -> String {
    fenced("(", ")", inner)
}

fn paren_if(e: &Expr, condition: bool) -> String {
    let s = to_latex(e);
    if condition { parens(&s) } else { s }
}

fn number(n: &Number) -> String {
    match n {
        Number::Integer(s) => s.clone(),
        Number::Rational { num, den } => {
            let negative = n.is_negative();
            let sign = if negative { "-" } else { "" };
            format!(
                r"{sign}\frac{{{}}}{{{}}}",
                num.trim_start_matches('-'),
                den.trim_start_matches('-')
            )
        }
        Number::Decimal { text, .. } => match text.strip_prefix('.') {
            Some(rest) => format!("0.{rest}"),
            None => text.clone(),
        },
    }
}

fn escape_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str(r"\textbackslash{}"),
            '^' => out.push_str(r"\textasciicircum{}"),
            '~' => out.push_str(r"\textasciitilde{}"),
            '{' | '}' | '$' | '&' | '#' | '%' | '_' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

fn letters(word: &str) -> String {
    let mut chars = word.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => match builtins::greek_latex(c) {
            Some(name) => format!(r"\{name}"),
            None if c.is_ascii() || lexical::is_greek(c) => c.to_string(),
            None => format!(r"\text{{{c}}}"),
        },
        _ if word.is_ascii() => format!(r"\mathrm{{{word}}}"),
        _ => format!(r"\text{{{word}}}"),
    }
}

/// `x1`, `a_ij` og `f'` med indeks og apostrofer.
fn symbol(name: &str) -> String {
    let bare = name.trim_end_matches('\'');
    let primes = &name[bare.len()..];
    let (base, sub) = match bare.split_once('_') {
        Some((b, s)) => (b, Some(s.to_owned())),
        None => {
            let stem = bare.trim_end_matches(|c: char| c.is_ascii_digit());
            if stem.chars().count() == 1 && stem.len() < bare.len() {
                (stem, Some(bare[stem.len()..].to_owned()))
            } else {
                (bare, None)
            }
        }
    };
    let mut out = letters(base);
    out.push_str(primes);
    if let Some(sub) = sub {
        out.push_str(&format!("_{{{sub}}}"));
    }
    out
}

fn unary(op: UnaryOp, expr: &Expr) -> String {
    match op {
        UnaryOp::Neg => {
            let l = level(expr);
            format!("-{}", paren_if(expr, l <= LEVEL_ADD || l == LEVEL_NEG))
        }
        UnaryOp::Not => format!(r"\neg {}", paren_if(expr, level(expr) <= LEVEL_REL)),
        UnaryOp::Factorial => format!("{}!", paren_if(expr, !is_tight(expr))),
        UnaryOp::Percent => format!(r"{}\%", paren_if(expr, !is_tight(expr))),
        UnaryOp::Degree => format!(r"{}^{{\circ}}", paren_if(expr, !is_tight(expr))),
    }
}

/// Kan stå foran en postfiksoperator uten parentes.
fn is_tight(e: &Expr) -> bool {
    match e {
        Expr::Call { name, .. } => name != "exp",
        _ => level(e) == LEVEL_ATOM,
    }
}

fn binary(op: BinaryOp, lhs: &Expr, rhs: &Expr) -> String {
    match op {
        BinaryOp::Add | BinaryOp::Sub => {
            let sign = if op == BinaryOp::Add { "+" } else { "-" };
            let left = paren_if(lhs, level(lhs) < LEVEL_ADD);
            let right_min = if op == BinaryOp::Add { LEVEL_ADD } else { LEVEL_ADD + 1 };
            let right = paren_if(rhs, level(rhs) < right_min || starts_negative(rhs));
            format!("{left} {sign} {right}")
        }
        BinaryOp::Mul => product(lhs, rhs),
        BinaryOp::Cross => {
            let left = paren_if(lhs, level(lhs) < LEVEL_MUL);
            let right = paren_if(rhs, level(rhs) <= LEVEL_MUL);
            format!(r"{left} \times {right}")
        }
        BinaryOp::Div => format!(r"\frac{{{}}}{{{}}}", to_latex(lhs), to_latex(rhs)),
        BinaryOp::Pow => power(lhs, rhs),
        BinaryOp::And | BinaryOp::Or => {
            let (sym, own) = if op == BinaryOp::And { (r"\land", 2) } else { (r"\lor", 1) };
            let left = paren_if(lhs, level(lhs) < own);
            let right = paren_if(rhs, level(rhs) < own);
            format!("{left} {sym} {right}")
        }
    }
}

/// Definisjonsmengden som en kjede `0 \le x < 5` når den har to grenser.
fn domain_latex(domain: &Expr) -> String {
    if let Expr::Binary { op: BinaryOp::And, lhs, rhs } = domain
        && let (Expr::Relation { rhs: middle, .. }, Expr::Relation { op, lhs: again, rhs: end }) =
            (&**lhs, &**rhs)
        && middle == again
    {
        let sign = match op {
            RelOp::Lt => "<",
            RelOp::Le => r"\le",
            RelOp::Gt => ">",
            RelOp::Ge => r"\ge",
            RelOp::Ne => r"\ne",
        };
        return format!("{} {sign} {}", to_latex(lhs), to_latex(end));
    }
    to_latex(domain)
}

fn starts_negative(e: &Expr) -> bool {
    match e {
        Expr::Unary { op: UnaryOp::Neg, .. } => true,
        Expr::Number(n) => n.is_negative(),
        Expr::Binary { op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul, lhs, .. } => {
            starts_negative(lhs)
        }
        _ => false,
    }
}

/// Begynner utskriften med et siffer?
fn starts_with_digit(e: &Expr) -> bool {
    match e {
        Expr::Number(_) => true,
        Expr::Unary { op: UnaryOp::Factorial | UnaryOp::Percent | UnaryOp::Degree, expr } => {
            starts_with_digit(expr)
        }
        Expr::Binary { op: BinaryOp::Mul | BinaryOp::Pow, lhs, .. } => {
            level(lhs) >= LEVEL_MUL && starts_with_digit(lhs)
        }
        _ => false,
    }
}

fn is_long_name(e: &Expr) -> bool {
    match e {
        Expr::Symbol(s) => symbol(s).starts_with(r"\mathrm") || symbol(s).starts_with(r"\text{"),
        Expr::Binary { op: BinaryOp::Mul | BinaryOp::Pow, lhs, .. } => is_long_name(lhs),
        _ => false,
    }
}

fn product(lhs: &Expr, rhs: &Expr) -> String {
    let wrap_left = level(lhs) < LEVEL_MUL;
    let wrap_right = level(rhs) < LEVEL_MUL || starts_negative(rhs);
    let left = paren_if(lhs, wrap_left);
    let right = paren_if(rhs, wrap_right);
    let fraction = matches!(rhs, Expr::Binary { op: BinaryOp::Div, .. })
        || matches!(rhs, Expr::Number(Number::Rational { .. }));
    // `f·(x+1)` må ikke se ut som et funksjonskall.
    let looks_like_call = wrap_right
        && matches!(lhs, Expr::Symbol(s)
            if s.starts_with(|c: char| c.is_alphabetic()
                && !lexical::is_greek(c)
                && !builtins::FACTOR_LETTERS.contains(c)));
    let dot = (!wrap_right && starts_with_digit(rhs))
        || starts_negative(rhs)
        || fraction
        || looks_like_call
        || is_long_name(rhs)
        || is_long_name(lhs);
    if dot { format!(r"{left} \cdot {right}") } else { format!("{left} {right}") }
}

fn power(base: &Expr, exponent: &Expr) -> String {
    let exp = to_latex(exponent);
    if let Expr::Call { name, args } = base {
        let small = matches!(exponent, Expr::Number(n @ Number::Integer(_)) if !n.is_negative());
        if let (true, Some(f), [arg]) = (small, trig_latex(name), args.as_slice()) {
            return format!("{f}^{{{exp}}}{}", parens(&to_latex(arg)));
        }
    }
    format!("{}^{{{exp}}}", paren_if(base, !is_tight(base)))
}

fn trig_latex(name: &str) -> Option<&'static str> {
    Some(match name {
        "sin" => r"\sin",
        "cos" => r"\cos",
        "tan" => r"\tan",
        "cot" => r"\cot",
        "sec" => r"\sec",
        "csc" => r"\csc",
        "sinh" => r"\sinh",
        "cosh" => r"\cosh",
        "tanh" => r"\tanh",
        _ => return None,
    })
}

fn function_name(name: &str) -> String {
    if let Some(f) = trig_latex(name) {
        return f.to_owned();
    }
    match name {
        "asin" => r"\arcsin".into(),
        "acos" => r"\arccos".into(),
        "atan" => r"\arctan".into(),
        "ln" => r"\ln".into(),
        "lg" => r"\lg".into(),
        "log" => r"\log".into(),
        "log10" => r"\log_{10}".into(),
        "log2" => r"\log_{2}".into(),
        "min" => r"\min".into(),
        "max" => r"\max".into(),
        "gcd" => r"\gcd".into(),
        _ if builtins::is_builtin_function(name) => format!(r"\operatorname{{{name}}}"),
        _ if name.trim_end_matches('\'').chars().count() > 1 && !name.contains('_') => {
            let bare = name.trim_end_matches('\'');
            if bare.is_ascii() {
                let stem = bare.trim_end_matches(|c: char| c.is_ascii_digit());
                if stem.len() == 1 {
                    return symbol(name);
                }
                format!(r"\operatorname{{{bare}}}{}", &name[bare.len()..])
            } else {
                symbol(name)
            }
        }
        _ => symbol(name),
    }
}

fn call(name: &str, args: &[Expr]) -> String {
    // `sum(k^2; k, 1, 10)`: valgene etter semikolonet er den løpende variabelen og grensene.
    if matches!(name, "sum" | "product")
        && let (main @ [_], Some(options @ [_, _, _])) = Expr::call_groups(name, args)
    {
        let all: Vec<Expr> = main.iter().chain(options).cloned().collect();
        return call(name, &all);
    }
    if let Some((main, options)) = equation_set(name, args) {
        // Likningssett: klamme med én likning (eller betingelse) per linje, valgene etter den.
        let rows: Vec<String> = main.iter().map(to_latex).collect();
        let set = cases_block(&rows);
        let inside = match options {
            Some(options) => format!("{set}; {}", join(options)),
            None => set,
        };
        return format!("{}{}", function_name(name), parens(&inside));
    }
    match (name, args) {
        ("sqrt", [x]) => format!(r"\sqrt{{{}}}", to_latex(x)),
        ("cbrt", [x]) => format!(r"\sqrt[3]{{{}}}", to_latex(x)),
        ("root", [x, n]) => format!(r"\sqrt[{}]{{{}}}", to_latex(n), to_latex(x)),
        ("abs", [x]) => fenced("|", "|", &to_latex(x)),
        ("floor", [x]) => fenced(r"\lfloor", r"\rfloor", &to_latex(x)),
        ("ceil", [x]) => fenced(r"\lceil", r"\rceil", &to_latex(x)),
        ("exp", [x]) => format!("e^{{{}}}", to_latex(x)),
        ("factorial", [x]) => unary(UnaryOp::Factorial, x),
        ("log", [b, x]) => format!(r"\log_{{{}}}{}", to_latex(b), parens(&to_latex(x))),
        ("nCr" | "binom", [n, k]) => format!(r"\binom{{{}}}{{{}}}", to_latex(n), to_latex(k)),
        ("sum" | "product", [term, var, from, to]) => {
            let op = if name == "sum" { r"\sum" } else { r"\prod" };
            format!(
                "{op}_{{{} = {}}}^{{{}}} {}",
                to_latex(var),
                to_latex(from),
                to_latex(to),
                paren_if(term, level(term) <= LEVEL_ADD)
            )
        }
        ("If", [_, _, ..]) => cases(args),
        _ => match Expr::call_groups(name, args) {
            (main, Some(options)) => format!(
                "{}{}",
                function_name(name),
                parens(&format!("{}; {}", join(main), join(options)))
            ),
            (_, None) => format!("{}{}", function_name(name), parens(&join(args))),
        },
    }
}

/// Likningene og valgene i et kall til `Løs`, `NLøs` eller `KLøs` med flere likninger eller
/// betingelser foran valgene.
fn equation_set<'a>(name: &str, args: &'a [Expr]) -> Option<(&'a [Expr], Option<&'a [Expr]>)> {
    let (main, options) = Expr::call_groups(name, args);
    (is_solver(name) && main.len() > 1 && main.iter().all(|e| !matches!(e, Expr::List(_))))
        .then_some((main, options))
}

/// Er uttrykket et kall som løser et likningssett (flere likninger eller betingelser)?
pub fn is_equation_set(e: &Expr) -> bool {
    matches!(e, Expr::Call { name, args } if equation_set(name, args).is_some())
}

/// Er `name` en av kommandoene som løser likninger (`Løs`, `NLøs`, `KLøs`)?
fn is_solver(name: &str) -> bool {
    use crate::commands::{CasOp, Op, Owner, find_any_case};
    find_any_case(Owner::Cas, name).is_some_and(|c| {
        matches!(c.op, Op::Cas(CasOp::Solve | CasOp::ComplexSolve | CasOp::NumericSolve))
    })
}

/// `If(b1, v1, b2, v2, …, ellers)`.
fn cases(args: &[Expr]) -> String {
    let (pairs, rest) = args.as_chunks::<2>();
    let when = msg!("word.caseIf").localized();
    let mut rows: Vec<String> = pairs
        .iter()
        .map(|[condition, value]| {
            format!(r"{} & \text{{{when} }} {}", to_latex(value), to_latex(condition))
        })
        .collect();
    if let [otherwise] = rest {
        let word = msg!("word.caseElse").localized();
        rows.push(format!(r"{} & \text{{{word}}}", to_latex(otherwise)));
    }
    cases_block(&rows)
}

/// En klamme med én rad per element: delt forskrift, likningssett og svar med flere tilfeller.
pub fn cases_block(rows: &[String]) -> String {
    format!(r"\begin{{cases}} {} \end{{cases}}", rows.join(r" \\ "))
}
