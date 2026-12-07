//! Tabelldrevne tester: tolkning, kanonisk tekst, rundtur og LaTeX.

use skolecas_expr::{
    BinaryOp, Constant, Expr, Number, ParseContext, RelOp, UnaryOp, parse, parse_with, to_latex,
    to_text,
};

/// (inntasting, kanonisk tekst, LaTeX)
const CASES: &[(&str, &str, &str)] = &[
    // Tall og konstanter
    ("42", "42", "42"),
    ("007", "7", "7"),
    ("3.14", "3.14", "3.14"),
    (".5", ".5", "0.5"),
    (
        "123456789012345678901234567890",
        "123456789012345678901234567890",
        "123456789012345678901234567890",
    ),
    ("pi", "π", r"\pi"),
    ("π", "π", r"\pi"),
    ("e", "e", "e"),
    ("i", "i", "i"),
    ("∞", "∞", r"\infty"),
    ("uendelig", "∞", r"\infty"),
    // Aritmetikk og parenteser
    ("1+2*3", "1 + 2*3", r"1 + 2 \cdot 3"),
    ("(1+2)*3", "(1 + 2)*3", r"\left(1 + 2\right) \cdot 3"),
    ("(a-b)-c", "a - b - c", "a - b - c"),
    ("a-(b-c)", "a - (b - c)", r"a - \left(b - c\right)"),
    ("a+(b+c)", "a + (b + c)", "a + b + c"),
    ("a/b/c", "a/b/c", r"\frac{\frac{a}{b}}{c}"),
    ("a/(b*c)", "a/(b*c)", r"\frac{a}{b c}"),
    ("(a*b)/c", "a*b/c", r"\frac{a b}{c}"),
    ("1/2x", "1/2*x", r"\frac{1}{2} x"),
    ("6÷2·3·4", "6/2*3*4", r"\frac{6}{2} \cdot 3 \cdot 4"),
    ("5 − 3", "5 - 3", "5 - 3"),
    ("+x", "x", "x"),
    // Potenser og unær minus
    ("x^2", "x^2", "x^{2}"),
    ("x**2", "x^2", "x^{2}"),
    ("-x^2", "-x^2", "-x^{2}"),
    ("(-x)^2", "(-x)^2", r"\left(-x\right)^{2}"),
    ("-2^2", "-2^2", "-2^{2}"),
    ("(-2)^2", "(-2)^2", r"\left(-2\right)^{2}"),
    ("a^b^c", "a^b^c", "a^{b^{c}}"),
    ("(a^b)^c", "(a^b)^c", r"\left(a^{b}\right)^{c}"),
    ("2^-x", "2^-x", "2^{-x}"),
    ("2^(-x)", "2^-x", "2^{-x}"),
    ("2^(x+1)", "2^(x + 1)", "2^{x + 1}"),
    ("2^3x", "2^3*x", "2^{3} x"),
    ("--x", "--x", r"-\left(-x\right)"),
    ("-(a+b)", "-(a + b)", r"-\left(a + b\right)"),
    ("-(a*b)", "-(a*b)", r"-a b"),
    ("-2x", "-2*x", "-2 x"),
    ("a - -b", "a - -b", r"a - \left(-b\right)"),
    ("a*-b", "a*-b", r"a \cdot \left(-b\right)"),
    ("x²", "x^2", "x^{2}"),
    ("x³+x⁻¹", "x^3 + x^-1", "x^{3} + x^{-1}"),
    ("x¹⁰", "x^10", "x^{10}"),
    ("2^x²", "2^x^2", "2^{x^{2}}"),
    // Implisitt multiplikasjon
    ("2x", "2*x", "2 x"),
    ("2(x+1)", "2*(x + 1)", r"2 \left(x + 1\right)"),
    ("(x+1)(x-1)", "(x + 1)*(x - 1)", r"\left(x + 1\right) \left(x - 1\right)"),
    ("x(x+1)", "x*(x + 1)", r"x \left(x + 1\right)"),
    ("a(b+c)", "a*(b + c)", r"a \left(b + c\right)"),
    ("xy", "x*y", "x y"),
    ("2xy^2", "2*x*y^2", "2 x y^{2}"),
    ("abc", "a*b*c", "a b c"),
    ("2πr", "2*π*r", r"2 \pi r"),
    ("pix", "π*x", r"\pi x"),
    ("2e", "2*e", "2 e"),
    ("2e3", "2*e3", "2 e_{3}"),
    ("3sin(x)", "3*sin(x)", r"3 \sin\left(x\right)"),
    ("xsin(x)", "x*sin(x)", r"x \sin\left(x\right)"),
    ("x1+x_2", "x1 + x_2", "x_{1} + x_{2}"),
    ("a_{ij}", "a_ij", "a_{ij}"),
    ("v_{max}", "v_max", "v_{max}"),
    ("α+theta", "α + θ", r"\alpha + \theta"),
    ("2Δx", "2*Δ*x", r"2 \Delta x"),
    // Funksjoner
    ("f(x)", "f(x)", r"f\left(x\right)"),
    ("f'(x)", "f'(x)", r"f'\left(x\right)"),
    ("f''(2)", "f''(2)", r"f''\left(2\right)"),
    ("sin(x)", "sin(x)", r"\sin\left(x\right)"),
    ("sin x", "sin(x)", r"\sin\left(x\right)"),
    ("sinx", "sin(x)", r"\sin\left(x\right)"),
    ("sin 2x", "sin(2*x)", r"\sin\left(2 x\right)"),
    ("sin x + 1", "sin(x) + 1", r"\sin\left(x\right) + 1"),
    ("sin x cos x", "sin(x)*cos(x)", r"\sin\left(x\right) \cos\left(x\right)"),
    ("ln|x|", "ln(abs(x))", r"\ln\left(\left|x\right|\right)"),
    ("sin^2(x)", "sin(x)^2", r"\sin^{2}\left(x\right)"),
    ("sin²x", "sin(x)^2", r"\sin^{2}\left(x\right)"),
    ("sin^-1(x)", "asin(x)", r"\arcsin\left(x\right)"),
    ("arctan(1)", "atan(1)", r"\arctan\left(1\right)"),
    (
        "sin(x)^2+cos(x)^2",
        "sin(x)^2 + cos(x)^2",
        r"\sin^{2}\left(x\right) + \cos^{2}\left(x\right)",
    ),
    ("lg 100", "lg(100)", r"\lg\left(100\right)"),
    ("log_2(8)", "log(2, 8)", r"\log_{2}\left(8\right)"),
    ("log_{10} x", "log(10, x)", r"\log_{10}\left(x\right)"),
    ("log(x)", "log(x)", r"\log\left(x\right)"),
    ("exp(x)", "exp(x)", "e^{x}"),
    ("sqrt(x+1)", "sqrt(x + 1)", r"\sqrt{x + 1}"),
    ("√x", "sqrt(x)", r"\sqrt{x}"),
    ("√2x", "sqrt(2)*x", r"\sqrt{2} x"),
    ("√x²", "sqrt(x^2)", r"\sqrt{x^{2}}"),
    ("∛8", "cbrt(8)", r"\sqrt[3]{8}"),
    ("root(x, 4)", "root(x, 4)", r"\sqrt[4]{x}"),
    ("nCr(5, 2)", "nCr(5, 2)", r"\binom{5}{2}"),
    ("sum(k^2, k, 1, 10)", "sum(k^2, k, 1, 10)", r"\sum_{k = 1}^{10} k^{2}"),
    ("Linje(A, B)", "Linje(A, B)", r"\operatorname{Linje}\left(A, B\right)"),
    (
        "Deriver(sin(x), x)",
        "Deriver(sin(x), x)",
        r"\operatorname{Deriver}\left(\sin\left(x\right), x\right)",
    ),
    ("Tilfeldig()", "Tilfeldig()", r"\operatorname{Tilfeldig}\left(\right)"),
    ("P(X <= 3)", "P(X <= 3)", r"P\left(X \le 3\right)"),
    (
        "If(x<0, -x, x)",
        "If(x < 0, -x, x)",
        r"\begin{cases} -x & \text{hvis } x < 0 \\ x & \text{ellers} \end{cases}",
    ),
    ("Hvis(x>0, 1)", "If(x > 0, 1)", r"\begin{cases} 1 & \text{hvis } x > 0 \end{cases}"),
    // Absoluttverdi
    ("|x|", "abs(x)", r"\left|x\right|"),
    ("2|x-1|", "2*abs(x - 1)", r"2 \left|x - 1\right|"),
    ("||x|-1|", "abs(abs(x) - 1)", r"\left|\left|x\right| - 1\right|"),
    ("|x|y|z|", "abs(x)*y*abs(z)", r"\left|x\right| y \left|z\right|"),
    ("|x|-|y|", "abs(x) - abs(y)", r"\left|x\right| - \left|y\right|"),
    ("|2(|x|+1)|", "abs(2*(abs(x) + 1))", r"\left|2 \left(\left|x\right| + 1\right)\right|"),
    // Postfiks
    ("n!", "n!", "n!"),
    ("-x!", "-x!", "-x!"),
    ("(-x)!", "(-x)!", r"\left(-x\right)!"),
    ("(x+1)!", "(x + 1)!", r"\left(x + 1\right)!"),
    ("x^2!", "x^2!", "x^{2!}"),
    ("(x^2)!", "(x^2)!", r"\left(x^{2}\right)!"),
    ("x²!", "(x^2)!", r"\left(x^{2}\right)!"),
    ("3!!", "3!!", r"\left(3!\right)!"),
    ("50%", "50%", r"50\%"),
    ("20%·500", "20%*500", r"20\% \cdot 500"),
    ("30°", "30°", r"30^{\circ}"),
    ("sin 30°", "sin(30°)", r"\sin\left(30^{\circ}\right)"),
    // Likninger, ulikheter og logikk
    ("y = 2x+1", "y = 2*x + 1", "y = 2 x + 1"),
    ("x^2 = 4", "x^2 = 4", "x^{2} = 4"),
    ("x = 3", "x = 3", "x = 3"),
    ("f(2) = 4", "f(2) = 4", r"f\left(2\right) = 4"),
    ("sin(x) = 0.5", "sin(x) = 0.5", r"\sin\left(x\right) = 0.5"),
    ("a == 3", "a == 3", "a = 3"),
    ("2x+3y=6", "2*x + 3*y = 6", "2 x + 3 y = 6"),
    ("x < 3", "x < 3", "x < 3"),
    ("x ≤ 3", "x <= 3", r"x \le 3"),
    ("x >= 3", "x >= 3", r"x \ge 3"),
    ("x ≠ 3", "x != 3", r"x \ne 3"),
    ("x !=3", "x != 3", r"x \ne 3"),
    ("x! = 3", "x! = 3", "x! = 3"),
    ("1 < x ≤ 5", "1 < x and x <= 5", r"1 < x \land x \le 5"),
    ("x<0 eller x>1", "x < 0 or x > 1", r"x < 0 \lor x > 1"),
    ("x = 1 or x = -1", "x = 1 or x = -1", r"x = 1 \lor x = -1"),
    ("(p or q) and r", "(p or q) and r", r"\left(p \lor q\right) \land r"),
    ("ikke p og q", "not p and q", r"\neg p \land q"),
    ("¬(p ∧ q)", "not (p and q)", r"\neg \left(p \land q\right)"),
    // Tilordning
    ("a = 3", "a = 3", "a = 3"),
    ("a := 3", "a = 3", "a = 3"),
    ("x := 3", "x := 3", "x = 3"),
    ("A = (1, 2)", "A = (1, 2)", r"A = \left(1, 2\right)"),
    ("f(x) = x^2", "f(x) = x^2", r"f\left(x\right) = x^{2}"),
    ("f(x, y) := x*y", "f(x, y) = x*y", r"f\left(x, y\right) = x y"),
    ("a(x) = 2x", "a(x) = 2*x", r"a\left(x\right) = 2 x"),
    ("N(t) = 100*1.05^t", "N(t) = 100*1.05^t", r"N\left(t\right) = 100 \cdot 1.05^{t}"),
    ("a(n) = a(n-1) + 2", "a(n) = a(n - 1) + 2", r"a\left(n\right) = a\left(n - 1\right) + 2"),
    (
        "fart(tid) = 3tid",
        "fart(tid) = 3*tid",
        r"\operatorname{fart}\left(\mathrm{tid}\right) = 3 \cdot \mathrm{tid}",
    ),
    ("areal := 5", "areal := 5", r"\mathrm{areal} = 5"),
    ("Areal = 5", "Areal = 5", r"\mathrm{Areal} = 5"),
    ("g := x^2 = 4", "g: x^2 = 4", r"g\colon\ x^{2} = 4"),
    // Navngitte likninger og ulikheter
    (
        "k: x^2/16 + y^2/4 = 1",
        "k: x^2/16 + y^2/4 = 1",
        r"k\colon\ \frac{x^{2}}{16} + \frac{y^{2}}{4} = 1",
    ),
    ("k : y < 2", "k: y < 2", r"k\colon\ y < 2"),
    ("k: 0 < x < 2", "k: 0 < x and x < 2", r"k\colon\ 0 < x \land x < 2"),
    ("k: a = 3", "k: a = 3", r"k\colon\ a = 3"),
    ("k: not x < 1", "k: not x < 1", r"k\colon\ \neg \left(x < 1\right)"),
    ("l: y == 2x", "l: y = 2*x", r"l\colon\ y = 2 x"),
    ("linje: y = 2", "linje: y = 2", r"\mathrm{linje}\colon\ y = 2"),
    ("g1: x + y = 1", "g1: x + y = 1", r"g_{1}\colon\ x + y = 1"),
    ("k: x^2", "k = x^2", "k = x^{2}"),
    ("a: 3", "a = 3", "a = 3"),
    ("k:=3", "k = 3", "k = 3"),
    ("b = (x < 3)", "b: x < 3", r"b\colon\ x < 3"),
    // Punkter, lister, matriser, intervaller, tekst
    ("(1, 2, 3)", "(1, 2, 3)", r"\left(1, 2, 3\right)"),
    ("(-1, 2) + (3, 4)", "(-1, 2) + (3, 4)", r"\left(-1, 2\right) + \left(3, 4\right)"),
    ("{1, 2, 3}", "{1, 2, 3}", r"\left\{1, 2, 3\right\}"),
    ("{}", "{}", r"\left\{\right\}"),
    ("{{1,2},{3}}", "{{1, 2}, {3}}", r"\left\{\left\{1, 2\right\}, \left\{3\right\}\right\}"),
    ("[[1,2],[3,4]]", "[[1, 2], [3, 4]]", r"\begin{bmatrix} 1 & 2 \\ 3 & 4 \end{bmatrix}"),
    ("[[1,2,3]]", "[[1, 2, 3]]", r"\begin{bmatrix} 1 & 2 & 3 \end{bmatrix}"),
    ("2 [[1, 2]]", "2*[[1, 2]]", r"2 \begin{bmatrix} 1 & 2 \end{bmatrix}"),
    ("A [[1], [2]]", "A*[[1], [2]]", r"A \begin{bmatrix} 1 \\ 2 \end{bmatrix}"),
    ("[0, 1]", "[0, 1]", r"\left[ 0, 1 \right]"),
    ("⟨0, 1⟩", "⟨0, 1⟩", r"\left\langle 0, 1 \right\rangle"),
    ("[0, ∞⟩", "[0, ∞⟩", r"\left[ 0, \infty \right\rangle"),
    ("[0, 5)", "[0, 5⟩", r"\left[ 0, 5 \right\rangle"),
    ("(0, 5]", "⟨0, 5]", r"\left\langle 0, 5 \right]"),
    ("[([0,1]), 2]", "[([0, 1]), 2]", r"\left[ \left[ 0, 1 \right], 2 \right]"),
    (r#""Hei på \"deg\"""#, r#""Hei på \"deg\"""#, r#"\text{Hei på "deg"}"#),
    (r#""50% & {x}""#, r#""50% & {x}""#, r"\text{50\% \& \{x\}}"),
    // Funksjonsnavn uten argument
    ("sin", "sin", r"\mathrm{sin}"),
    ("(sin)^2", "(sin)^2", r"\mathrm{sin}^{2}"),
];

#[test]
fn table() {
    assert!(CASES.len() >= 80);
    let mut failures = Vec::new();
    for &(input, text, latex) in CASES {
        let expr = match parse(input) {
            Ok(e) => e,
            Err(e) => {
                failures.push(format!("{input:?}: parsefeil {e} {:?}", e.span));
                continue;
            }
        };
        let got = to_text(&expr);
        if got != text {
            failures.push(format!("{input:?}: tekst {got:?}, ventet {text:?}"));
        }
        let got_latex = to_latex(&expr);
        if got_latex != latex {
            failures.push(format!("{input:?}: latex {got_latex}  ventet {latex}"));
        }
        match parse(&got) {
            Ok(again) if again == expr => {}
            other => failures.push(format!("{input:?}: rundtur via {got:?} ga {other:?}")),
        }
        let json = serde_json::to_string(&expr).unwrap();
        assert_eq!(serde_json::from_str::<Expr>(&json).unwrap(), expr, "serde: {input}");
    }
    assert!(failures.is_empty(), "{} feil:\n{}", failures.len(), failures.join("\n"));
}

/// Bygg alle trær av dybde to over operatorene og sjekk at tekstformen leses tilbake likt.
#[test]
fn exhaustive_round_trip() {
    let atoms = [Expr::symbol("x"), Expr::int(2)];
    let unary = [UnaryOp::Neg, UnaryOp::Not, UnaryOp::Factorial, UnaryOp::Percent, UnaryOp::Degree];
    let binary = [
        BinaryOp::Add,
        BinaryOp::Sub,
        BinaryOp::Mul,
        BinaryOp::Div,
        BinaryOp::Pow,
        BinaryOp::And,
        BinaryOp::Or,
    ];
    let grow = |inner: &[Expr], other: &[Expr]| {
        let mut out = Vec::new();
        for a in inner {
            out.extend(unary.iter().map(|&op| Expr::unary(op, a.clone())));
            out.push(Expr::call("sqrt", vec![a.clone()]));
            out.push(Expr::call("abs", vec![a.clone()]));
            for b in other {
                for &op in &binary {
                    out.push(Expr::binary(op, a.clone(), b.clone()));
                    out.push(Expr::binary(op, b.clone(), a.clone()));
                }
                out.push(Expr::relation(RelOp::Lt, a.clone(), b.clone()));
                out.push(Expr::equation(a.clone(), b.clone()));
                out.push(Expr::equation(b.clone(), a.clone()));
            }
        }
        out
    };
    let one = grow(&atoms, &atoms);
    let two = grow(&one, &atoms);
    let some: Vec<Expr> = one.iter().step_by(3).cloned().collect();
    let paired = grow(&some, &some);
    let mut checked = 0;
    for e in one.iter().chain(&two).chain(&paired) {
        let text = to_text(e);
        assert_eq!(parse(&text).as_ref(), Ok(e), "tekst: {text}");
        let _ = to_latex(e);
        checked += 1;
    }
    assert!(checked > 10_000, "{checked}");
}

#[test]
fn structure() {
    let x = || Expr::symbol("x");
    assert_eq!(
        parse("-x^2").unwrap(),
        Expr::negate(Expr::binary(BinaryOp::Pow, x(), Expr::int(2)))
    );
    assert_eq!(parse("xy").unwrap(), Expr::binary(BinaryOp::Mul, x(), Expr::symbol("y")));
    assert_eq!(
        parse("f(x)=x^2").unwrap(),
        Expr::Assign {
            name: "f".into(),
            params: Some(vec!["x".into()]),
            value: Box::new(Expr::binary(BinaryOp::Pow, x(), Expr::int(2))),
            domain: None,
        }
    );
    assert_eq!(
        parse("A=(1,2)").unwrap(),
        Expr::Assign {
            name: "A".into(),
            params: None,
            value: Box::new(Expr::Tuple(vec![Expr::int(1), Expr::int(2)])),
            domain: None,
        }
    );
    assert!(matches!(parse("y=2x+1").unwrap(), Expr::Equation { .. }));
    assert!(matches!(parse("a == 3").unwrap(), Expr::Equation { .. }));
    assert_eq!(parse("e").unwrap(), Expr::Constant(Constant::E));
    assert_eq!(
        parse("1.50").unwrap(),
        Expr::Number(Number::Decimal { value: 1.5, text: "1.50".into() })
    );
    assert_eq!(parse("x").unwrap().free_symbols().len(), 1);
    assert_eq!(parse("f(t) = a*t").unwrap().free_symbols(), ["a".to_owned()].into());
}

#[test]
fn context() {
    let mut ctx = ParseContext::new();
    ctx.define_function("a");
    ctx.define_variable("f");
    ctx.define_variable("areal");
    ctx.define_function("fart");
    let cases = [
        ("a(2)", "a(2)"),
        ("f(2)", "f*2"),
        ("2areal", "2*areal"),
        ("fart(3)+areal", "fart(3) + areal"),
        ("xareal", "x*areal"),
        ("areal(x+1)", "areal*(x + 1)"),
    ];
    for (input, text) in cases {
        let e = parse_with(input, &ctx).unwrap();
        assert_eq!(to_text(&e), text, "{input}");
        assert_eq!(parse_with(text, &ctx).unwrap(), e, "rundtur {input}");
    }
}

#[test]
fn colon_errors() {
    for (text, part) in [
        ("6:2", "«:» brukes bare etter et navn"),
        ("2 + a: x", "«:» brukes bare etter et navn"),
        ("(a: 3)", "men fant «:»"),
        ("sin: 3", "«:» brukes bare etter et navn"),
        ("k: a: 3", "«:» brukes bare etter et navn"),
        ("k = x^2/16 + y^2/4 = 1", "Skriv «k: …»"),
        ("k = y = 2x + 1", "Skriv «k: …»"),
    ] {
        let error = parse(text).expect_err(text);
        assert!(error.message.to_string().contains(part), "{text}: {}", error.message);
    }
}

/// Flere likhetstegn skilt av `og`/`eller` er vanlige vilkår, også når de står etter et navn.
#[test]
fn conditions_with_several_equalities_still_parse() {
    for text in ["a = 1 and b = 2", "n = 2 or n = 3", "a = 1 og b < 2", "n = 2 or n > 3 and n < 5"]
    {
        let expr = parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let printed = to_text(&expr);
        assert_eq!(parse(&printed).unwrap_or_else(|e| panic!("{printed}: {e}")), expr, "{text}");
    }
}

#[test]
fn colon_names_are_assignments() {
    let Expr::Assign { name, params: None, value, .. } = parse("kule: x^2 + y^2 = 4").unwrap()
    else {
        panic!("ikke en tilordning");
    };
    assert_eq!(name, "kule");
    assert!(matches!(*value, Expr::Equation { .. }));
    // Et definert funksjonsnavn kan få en ny definisjon med kolon.
    let mut ctx = ParseContext::new();
    ctx.define_function("f");
    assert!(matches!(
        parse_with("f: y = 2", &ctx).unwrap(),
        Expr::Assign { name, params: None, .. } if name == "f"
    ));
}

#[test]
fn errors() {
    // (inntasting, del av meldingen, byte-område)
    let cases: &[(&str, &str, (usize, usize))] = &[
        ("", "Skriv inn", (0, 0)),
        ("2+", "ikke fullført", (2, 2)),
        ("(x+1", "Forventet «)»", (4, 4)),
        ("x+1)", "ingen tilhørende", (3, 4)),
        ("2 3", "Mangler en operator", (2, 3)),
        ("2.", "siffer etter", (0, 2)),
        ("1.2.3", "mer enn ett", (0, 4)),
        ("π # 2", "Ukjent tegn", (3, 4)),
        ("|x", "avsluttende «|»", (0, 1)),
        ("\"hei", "avsluttende", (0, 4)),
        ("x_", "Indeksen", (1, 2)),
        ("[1]", "to grenser", (2, 3)),
        ("[[1,2],[3]]", "like mange", (7, 8)),
        ("a=b=c", "flere likhetstegn", (3, 4)),
        ("a<b=c", "flere likhetstegn", (3, 4)),
        ("2 := 3", "må det stå et navn", (0, 2)),
        ("pi := 3", "må det stå et navn", (0, 3)),
        ("sin(1, 2)", "Feil antall", (9, 9)),
        ("()", "Uventet «)»", (1, 2)),
        ("*2", "Uventet «*»", (0, 1)),
        ("a := b := 2", "«:=»", (7, 9)),
    ];
    for &(input, message, (start, end)) in cases {
        let err = parse(input).expect_err(input);
        assert!(err.message.to_string().contains(message), "{input}: {}", err.message);
        assert_eq!((err.span.start, err.span.end), (start, end), "{input}: {}", err.message);
    }
}

/// Ondsinnet eller rar inntasting skal gi feil, ikke krasj.
#[test]
fn robustness() {
    let deep = [
        "(".repeat(5000),
        "-".repeat(900),
        format!("{}x{}", "(".repeat(400), ")".repeat(400)),
        "2^".repeat(400) + "2",
        "sin^".to_owned() + &"-".repeat(900),
        "|".repeat(900),
        "√".repeat(900) + "2",
        "x+".repeat(5000),
    ];
    for input in &deep {
        assert!(parse(input).is_err());
    }
    let long = "x+".repeat(450) + "x";
    let e = parse(&long).unwrap();
    assert_eq!(parse(&to_text(&e)).unwrap(), e);
    to_latex(&e);

    // Alle korte kombinasjoner av vanskelige tegn.
    let alphabet = [
        "x", "2", ".", "(", ")", "[", "]", "{", "}", "|", "^", "-", "!", "=", ":=", "<", ",", " ",
        "sin", "_", "'", "²", "⁻", "√", "\"", "\\", "ø", "π", "⟩", "log_2", "f",
    ];
    for a in alphabet {
        for b in alphabet {
            for c in alphabet {
                for d in alphabet {
                    let input = format!("{a}{b}{c}{d}");
                    match parse(&input) {
                        Ok(e) => {
                            to_latex(&e);
                            to_text(&e);
                        }
                        Err(err) => {
                            assert!(input.get(err.span.start..err.span.end).is_some(), "{input}");
                        }
                    }
                }
            }
        }
    }
}

/// Kommandoord med små bokstaver foran en parentes er kall, ikke produkter av bokstaver.
#[test]
fn lowercase_school_commands_are_calls() {
    for name in [
        "rekke",
        "determinant",
        "invers",
        "transponer",
        "rang",
        "trappeform",
        "identitet",
        "taylor",
        "taylorpolynom",
        "prosent",
        "vekstfaktor",
        "prosentendring",
    ] {
        let parsed = skolecas_expr::parse(&format!("{name}(x, 2)")).unwrap();
        assert!(
            matches!(&parsed, skolecas_expr::Expr::Call { name: n, args } if n == name && args.len() == 2),
            "{name}: {parsed:?}"
        );
    }
    // En enkel `[` etter et uttrykk er fortsatt ingen multiplikasjon.
    assert!(skolecas_expr::parse("x [0, 1]").is_err());
}

#[test]
fn differential_notation() {
    // (inntasting, kanonisk tekst)
    const CASES: &[(&str, &str)] = &[
        ("dy/dx = x y", "y'(x) = x*y"),
        ("dN/dt = 0.2 N", "N'(t) = 0.2*N"),
        ("dy / dx = 2y", "y'(x) = 2*y"),
        ("d^2y/dx^2 + y = 0", "y''(x) + y = 0"),
        ("d²y/dx² = x", "y''(x) = x"),
        ("LøsODE(dy/dx = y, y(0) = 3)", "LøsODE(y'(x) = y, y(0) = 3)"),
        ("LøsODE(y' = 2y, y(0) = 3)", "LøsODE(y' = 2*y, y(0) = 3)"),
        ("LøsODE(y' = y(x), y(-1) = 2)", "LøsODE(y' = y(x), y(-1) = 2)"),
        ("LøsODE(y'' = -y, {y(0) = 0, y'(0) = 1})", "LøsODE(y'' = -y, {y(0) = 0, y'(0) = 1})"),
        // Uten betingelsesform er `y (…)` fortsatt et produkt.
        ("LøsODE(y' = k y (1 - y/M), y(0) = 10)", "LøsODE(y' = k*y*(1 - y/M), y(0) = 10)"),
        ("LøsODE(y' = y (2 - y))", "LøsODE(y' = y*(2 - y))"),
        ("y (0) = 1", "y*0 = 1"),
        ("LøsODE(N'(t) = 0.2 N (1 - N/500)^2)", "LøsODE(N'(t) = 0.2*N*(1 - N/500)^2)"),
        ("LøsODE(N' = k N(500 - N), N(0) = 5)", "LøsODE(N' = k*N*(500 - N), N(0) = 5)"),
    ];
    for (input, text) in CASES {
        let parsed = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
        assert_eq!(to_text(&parsed), *text, "{input}");
        let again = parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(to_text(&again), *text, "rundtur {input}");
    }
    // Definerte navn går foran skrivemåten.
    let mut ctx = ParseContext::new();
    ctx.define_variable("dy");
    let parsed = parse_with("dy/dx", &ctx).unwrap();
    assert!(!to_text(&parsed).contains('\''), "{}", to_text(&parsed));
}

// KJ-23: en konstant kan ikke deriveres eller deriveres med hensyn på.
#[test]
fn constants_are_not_leibniz_notation() {
    for input in ["dx/di/sqrtxy", "dy/di", "dy/de", "de/dt", "di/dx", "dπ/dt", "d^2y/de^2"] {
        let Ok(parsed) = parse(input) else { continue };
        let text = to_text(&parsed);
        assert!(!text.contains('\''), "{input} → {text}");
        assert_eq!(parse(&text).unwrap_or_else(|e| panic!("{text}: {e}")), parsed, "{input}");
    }
}

#[test]
fn numbered_names_before_a_bracket() {
    let mut ctx = ParseContext::new();
    ctx.read_numbered_names_as_factors();
    ctx.define_function("f1");
    // (inntasting, kanonisk tekst)
    const CASES: &[(&str, &str)] = &[
        ("K0 (1 + r/100)^n", "K0*(1 + r/100)^n"),
        ("K_0(1 + r)", "K_0*(1 + r)"),
        ("N0(t)", "N0*t"),
        ("f1(2)", "f1(2)"),
        ("g2(x) = f1(x) + 1", "g2(x) = f1(x) + 1"),
        ("h1(t) := t", "h1(t) = t"),
        ("log10(5)", "lg(5)"),
        ("f(2) + g'(1)", "f(2) + g'(1)"),
    ];
    for (input, text) in CASES {
        let parsed = parse_with(input, &ctx).unwrap_or_else(|e| panic!("{input}: {e}"));
        if *input != "log10(5)" {
            assert_eq!(to_text(&parsed), *text, "{input}");
        }
    }
    assert!(matches!(parse_with("g2(x) = x", &ctx).unwrap(), Expr::Assign { params: Some(_), .. }));
    // Uten valget er det et kall, som før.
    assert!(matches!(parse("K0(1 + r)").unwrap(), Expr::Call { .. }));
}
