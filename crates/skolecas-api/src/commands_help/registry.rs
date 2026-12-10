//! Registeret over kommandoer, innebygde funksjoner og konstanter, med egne hjelpetekster.
//!
//! Testene i `tests.rs` holder registeret i takt med motorene: hvert navn motorene tolker må stå
//! her, hvert navn her må tolkes av en motor, og hvert eksempel må kunne kjøres.

use super::{ALGEBRA, CALCULATOR, CAS, Category, Entry, Example, Form, MORE, SHEET};
// Parameternavnene CAS skriver i brukstekstene sine.
use skolecas_expr::commands::signature;

/// Algebrafeltet.
const A: u8 = ALGEBRA;
/// CAS-radene.
const C: u8 = CAS;
/// Kalkulatoren.
const K: u8 = CALCULATOR;
/// Regnearket.
const S: u8 = SHEET;
/// Overalt.
const ALL: u8 = A | C | K | S;
/// Der symbolske svar kan vises.
const SYM: u8 = A | C | K;
/// Fordelinger og målinger: kalkulatoren regner dem ikke ut.
const M: u8 = A | C | S;

const fn f(contexts: u8, params: &'static [&'static str]) -> Form {
    Form { contexts, params }
}

const fn ex(contexts: u8, line: &'static str) -> Example {
    Example { contexts, setup: &[], line }
}

/// Et eksempel som trenger objekter laget på forhånd.
const fn with(setup: &'static [&'static str], line: &'static str) -> Example {
    Example { contexts: A, setup, line }
}

/// En måling av objekter laget på forhånd.
const fn measure(setup: &'static [&'static str], line: &'static str) -> Example {
    Example { contexts: M, setup, line }
}

const fn command(
    category: Category,
    names: &'static [&'static str],
    forms: &'static [Form],
    text: [&'static str; 3],
    examples: &'static [Example],
) -> Entry {
    Entry::command(category, names, forms, text, examples)
}

const fn function(
    category: Category,
    names: &'static [&'static str],
    forms: &'static [Form],
    text: [&'static str; 3],
    examples: &'static [Example],
) -> Entry {
    Entry::function(category, names, forms, text, examples)
}

const fn constant(
    names: &'static [&'static str],
    forms: &'static [Form],
    text: [&'static str; 3],
    examples: &'static [Example],
) -> Entry {
    Entry::constant(Category::Algebra, names, forms, text, examples)
}

const CONSTANT: &[Form] = &[f(ALL, &[])];
const SYMBOLIC_CONSTANT: &[Form] = &[f(SYM, &[])];
const IMAGINARY: &[Form] = &[f(C | K, &[])];

/// En funksjon av ett tall.
const ANGLE: &[Form] = &[f(ALL, &["Vinkel"])];
const NUMBER: &[Form] = &[f(ALL, &["Tall"])];

const AB: &[&str] = &["A = (0, 0)", "B = (4, 2)"];
const ABC: &[&str] = &["A = (0, 0)", "B = (4, 0)", "C = (1, 3)"];
const LINE_P: &[&str] = &["A = (0, 0)", "B = (4, 2)", "g = Linje(A, B)", "P = (1, 3)"];
const CIRCLE: &[&str] = &["M = (0, 0)", "c = Sirkel(M, 2)"];
const TRIANGLE: &[&str] = &["A = (0, 0)", "B = (4, 0)", "C = (1, 3)", "poly = Mangekant(A, B, C)"];
const PARABOLA: &[&str] = &["f(x) = x^2 - 4"];
const CUBIC: &[&str] = &["f(x) = x^3 - 3x"];
/// Definisjonsmengden hører til funksjonen.
const DOMAIN: &[&str] = &["f(x) := x^3, -1 <= x <= 2"];
const TWO_GRAPHS: &[&str] = &["f(x) = x^2 - 4", "g(x) = x + 2"];
const SPACE3: &[&str] = &["A = (0, 0, 0)", "B = (3, 0, 0)", "C = (0, 3, 0)", "D = (0, 0, 3)"];
const BASE3: &[&str] =
    &["A = (0, 0, 0)", "B = (3, 0, 0)", "C = (0, 3, 0)", "grunnflate = Mangekant(A, B, C)"];
const SOLID: &[&str] = &["M = (0, 0, 0)", "terning = Kube(M, 2)"];
const FOCI: &[&str] = &["F = (-3, 0)", "G = (3, 0)", "P = (0, 4)"];
const FOCI_RIGHT: &[&str] = &["F = (-3, 0)", "G = (3, 0)", "P = (4, 3)"];
const FOCUS_LINE: &[&str] = &["F = (0, 1)", "A = (0, -1)", "B = (2, -1)", "d = Linje(A, B)"];
const FIVE: &[&str] = &["A = (3, 0)", "B = (-3, 0)", "C = (0, 2)", "D = (0, -2)", "P = (2, 1.5)"];
const ELLIPSE: &[&str] = &["F = (-3, 0)", "G = (3, 0)", "k = Ellipse(F, G, 5)"];
const HYPERBOLA: &[&str] = &["F = (-3, 0)", "G = (3, 0)", "h = Hyperbel(F, G, 2)"];
const POLE: &[&str] = &["F = (-3, 0)", "G = (3, 0)", "k = Ellipse(F, G, 5)", "P = (8, 2)"];
const LOCUS_CIRCLE: &[&str] =
    &["O = (0, 0)", "c = Sirkel(O, 2)", "A = PunktPå(c, 1)", "B = (4, 0)", "M = Midtpunkt(A, B)"];

/// Det elever oftest slår opp, i rekkefølgen den fulle listen viser det under «Mye brukt».
pub(super) const COMMON: &[&str] = &[
    "Løs",
    "Forenkle",
    "Utvid",
    "Faktoriser",
    "Nullpunkt",
    "Ekstremalpunkt",
    "Skjæring",
    "Deriver",
    "Integral",
    "Tangent",
    "NLøs",
    "Linje",
    "Mangekant",
    "RegLin",
    "Normalfordeling",
    "Binomisk",
];

pub(super) static ENTRIES: &[Entry] = &[
    // Algebra.
    command(
        Category::Algebra,
        &["Løs", "Solve"],
        &[
            f(SYM, signature::SOLVE),
            f(SYM, &["Likning"]),
            f(SYM, &["Likning", "Antakelse"]),
            f(C | K, &["Matrise"]),
        ],
        [
            "Løser en likning, en ulikhet eller et system eksakt. En betingelse som v > 0 eller 0 <= x <= 2π avgrenser svaret. Ukjente skrives etter semikolon.",
            "Løyser ei likning, ein ulikskap eller eit system eksakt. Eit vilkår som v > 0 eller 0 <= x <= 2π avgrensar svaret. Ukjende skrivast etter semikolon.",
            "Solves an equation, inequality or system exactly. A condition such as v > 0 or 0 <= x <= 2π narrows the answer. Unknowns go after a semicolon.",
        ],
        &[
            ex(SYM, "Løs(x^2 - 5x + 6 = 0)"),
            ex(SYM, "Løs({x + y = 5, x - y = 1}; x, y)"),
            ex(SYM, "Løs(sin(x) = 1/2, 0 <= x <= 2π)"),
        ],
    )
    .hidden(&["Los"]),
    command(
        Category::Algebra,
        &["Forenkle", "Simplify"],
        &[f(SYM, signature::EXPRESSION)],
        [
            "Skriver et uttrykk på en enklere form.",
            "Skriv eit uttrykk på ei enklare form.",
            "Rewrites an expression in a simpler form.",
        ],
        &[ex(SYM, "Forenkle((x^2 - 1)/(x - 1))"), ex(SYM, "Forenkle(sqrt(50))")],
    ),
    command(
        Category::Algebra,
        &["Utvid", "Expand"],
        &[f(SYM, signature::EXPRESSION)],
        [
            "Ganger ut parenteser og samler like ledd.",
            "Gongar ut parentesar og samlar like ledd.",
            "Multiplies out brackets and collects like terms.",
        ],
        &[ex(SYM, "Utvid((x + 2)^3)"), ex(C | K, "Utvid((a - b)(a + b))")],
    ),
    command(
        Category::Algebra,
        &["Faktoriser", "Factor"],
        &[f(SYM, signature::EXPRESSION)],
        [
            "Skriver et uttrykk eller et helt tall som et produkt av faktorer.",
            "Skriv eit uttrykk eller eit heilt tal som eit produkt av faktorar.",
            "Writes an expression or an integer as a product of factors.",
        ],
        &[ex(SYM, "Faktoriser(x^2 - 9)"), ex(SYM, "Faktoriser(360)")],
    ),
    command(
        Category::Algebra,
        &["Delbrøk", "PartialFractions"],
        &[f(SYM, &["Brøk"]), f(SYM, signature::PARTIAL_FRACTIONS)],
        [
            "Spalter en rasjonal funksjon i en sum av delbrøker.",
            "Spaltar ein rasjonal funksjon i ein sum av delbrøkar.",
            "Splits a rational function into a sum of partial fractions.",
        ],
        &[ex(SYM, "Delbrøk(1/(x^2 - 1))"), ex(SYM, "Delbrøk((3x + 5)/(x^2 + 3x + 2); x)")],
    ),
    command(
        Category::Algebra,
        &["Substituer", "Substitute"],
        &[f(SYM, &["Uttrykk", "Variabel", "Verdi"]), f(SYM, signature::SUBSTITUTE)],
        [
            "Setter en verdi eller et annet uttrykk inn for en variabel.",
            "Set ein verdi eller eit anna uttrykk inn for ein variabel.",
            "Puts a value or another expression in place of a variable.",
        ],
        &[ex(SYM, "Substituer(x^2 + 1; x, 3)"), ex(SYM, "Substituer(a b + 1; {a = 2, b = 5})")],
    ),
    constant(
        &["pi", "π"],
        CONSTANT,
        [
            "Tallet pi, forholdet mellom omkretsen og diameteren i en sirkel.",
            "Talet pi, forholdet mellom omkrinsen og diameteren i ein sirkel.",
            "The number pi, the ratio of a circle's circumference to its diameter.",
        ],
        &[ex(ALL, "2*pi*3")],
    ),
    constant(
        &["e"],
        CONSTANT,
        [
            "Eulers tall, grunntallet i den naturlige logaritmen.",
            "Eulers tal, grunntalet i den naturlege logaritmen.",
            "Euler's number, the base of the natural logarithm.",
        ],
        &[ex(ALL, "e^2")],
    ),
    constant(
        &["i"],
        IMAGINARY,
        [
            "Den imaginære enheten, der i² er lik −1.",
            "Den imaginære eininga, der i² er lik −1.",
            "The imaginary unit, where i² equals −1.",
        ],
        &[ex(C | K, "(1 + i)^2")],
    ),
    constant(
        &["inf", "infinity", "uendelig", "∞"],
        SYMBOLIC_CONSTANT,
        [
            "Uendelig, brukt blant annet i grenser og integraler.",
            "Uendeleg, brukt mellom anna i grenser og integral.",
            "Infinity, used for instance in limits and integrals.",
        ],
        &[ex(SYM, "Grense(1/x; x, uendelig)")],
    ),
    // CAS.
    command(
        Category::Cas,
        &["NLøs", "NSolve"],
        &[
            f(SYM, &["Likning"]),
            f(SYM, &["Likning", "Antakelse"]),
            f(SYM, signature::NUMERIC_SOLVE),
        ],
        [
            "Løser en likning numerisk, eventuelt innenfor et område gitt som betingelse: NLøs(sin(x) = 0.5, 6 <= x <= 12).",
            "Løyser ei likning numerisk, eventuelt innanfor eit område gitt som vilkår: NLøs(sin(x) = 0.5, 6 <= x <= 12).",
            "Solves an equation numerically, optionally within a range given as a condition: NSolve(sin(x) = 0.5, 6 <= x <= 12).",
        ],
        &[
            ex(SYM, "NLøs(cos(x) = x)"),
            ex(SYM, "NLøs(x^3 = 20, 0 <= x <= 5)"),
            ex(SYM, "NLøs(sin(x) = 0.5, 6 <= x <= 12)"),
        ],
    )
    .hidden(&["NLos"]),
    command(
        Category::Cas,
        &["KLøs", "CSolve"],
        &[f(C | K, &["Likning"]), f(C | K, signature::COMPLEX_SOLVE)],
        [
            "Løser en likning over de komplekse tallene.",
            "Løyser ei likning over dei komplekse tala.",
            "Solves an equation over the complex numbers.",
        ],
        &[ex(C | K, "KLøs(x^2 + 4 = 0)")],
    )
    .hidden(&["KLos"]),
    command(
        Category::Cas,
        &["Numerisk", "Numeric", "Tilnærm"],
        &[f(SYM, &["Uttrykk"]), f(SYM, signature::NUMERIC)],
        [
            "Regner ut et uttrykk som desimaltall med så mange gjeldende siffer du ønsker.",
            "Reknar ut eit uttrykk som desimaltal med så mange gjeldande siffer du vil ha.",
            "Evaluates an expression as a decimal number with the number of digits you choose.",
        ],
        &[ex(SYM, "Numerisk(pi; 12)"), ex(SYM, "Numerisk(sqrt(2))")],
    ),
    // Funksjoner.
    command(
        Category::Functions,
        &["Deriver", "Derivative", "Derivert"],
        &[
            f(SYM, &["Funksjon"]),
            f(SYM, &["Funksjon", "Variabel"]),
            f(SYM, signature::DERIVATIVE),
        ],
        [
            "Finner den deriverte av en funksjon eller et uttrykk, også av høyere orden.",
            "Finn den deriverte av ein funksjon eller eit uttrykk, òg av høgare orden.",
            "Finds the derivative of a function or expression, also of higher order.",
        ],
        &[ex(SYM, "Deriver(x^3 - 2x)"), ex(SYM, "Deriver(sin(t)^2; t, 2)")],
    ),
    command(
        Category::Functions,
        &["Integral", "Integrate", "Integrer"],
        &[
            f(SYM, &["Funksjon"]),
            f(SYM, &["Funksjon", "Variabel"]),
            f(SYM, &["Funksjon", "Fra", "Til"]),
            f(SYM, signature::INTEGRAL),
        ],
        [
            "Finner en antiderivert, eller det bestemte integralet mellom to grenser.",
            "Finn ein antiderivert, eller det bestemde integralet mellom to grenser.",
            "Finds an antiderivative, or the definite integral between two limits.",
        ],
        &[ex(SYM, "Integral(3x^2)"), ex(SYM, "Integral(x^2; x, 0, 3)")],
    ),
    command(
        Category::Functions,
        &["Grense", "Limit", "Grenseverdi"],
        &[f(SYM, &["Funksjon", "Verdi"]), f(SYM, signature::LIMIT)],
        [
            "Finner grenseverdien når variabelen nærmer seg en verdi. Fjerde argument er + for grensen ovenfra eller - for grensen nedenfra; utelat det for tosidig grense.",
            "Finn grenseverdien når variabelen nærmar seg ein verdi. Fjerde argument er + for grensa ovanfrå eller - for grensa nedanfrå; utelat det for tosidig grense.",
            "Finds the limit as the variable approaches a value. The fourth argument is + for the limit from above or - for the limit from below; leave it out for a two-sided limit.",
        ],
        &[
            ex(SYM, "Grense(sin(x)/x; x, 0)"),
            ex(SYM, "Grense((2x + 1)/(x - 3); x, uendelig)"),
            ex(SYM, "Grense(abs(x)/x; x, 0, +)"),
        ],
    ),
    command(
        Category::Functions,
        &["Nullpunkt", "Root"],
        &[
            f(SYM, signature::FUNCTION),
            f(C | K, &["Funksjon", "Variabel"]),
        ],
        [
            "Finner nullpunktene til en funksjon. I Utforsk blir de punkter på grafen.",
            "Finn nullpunkta til ein funksjon. I Utforsk blir dei punkt på grafen.",
            "Finds the zeros of a function. In Explore they become points on the graph.",
        ],
        &[with(PARABOLA, "Nullpunkt(f)"), ex(SYM, "Nullpunkt(x^2 - 2)")],
    ),
    command(
        Category::Functions,
        &["Ekstremalpunkt", "Extremum"],
        &[
            f(SYM, signature::FUNCTION),
            f(C | K, &["Funksjon", "Variabel"]),
        ],
        [
            "Finner topp- og bunnpunktene til en funksjon, hver merket med typen. Terrassepunkter er ikke ekstremalpunkter; de finnes med Terrassepunkt. Har funksjonen en definisjonsmengde, f(x) := …, 0 <= x <= 5, teller de lukkede endepunktene med. I Utforsk blir topp- og bunnpunktene punkter på grafen.",
            "Finn topp- og botnpunkta til ein funksjon, kvart merkt med typen. Terrassepunkt er ikkje ekstremalpunkt; dei finst med Terrassepunkt. Har funksjonen ei definisjonsmengd, f(x) := …, 0 <= x <= 5, tel dei lukka endepunkta med. I Utforsk blir topp- og botnpunkta punkt på grafen.",
            "Finds the maximum and minimum points of a function, each labelled with its type. Stationary inflection points are not extrema; use StationaryInflection for them. If the function has a domain, f(x) := …, 0 <= x <= 5, its closed end points count. In Explore the maximum and minimum points become points on the graph.",
        ],
        &[with(CUBIC, "Ekstremalpunkt(f)"), ex(C | K, "Ekstremalpunkt(x^2 - 4x + 1)"), with(DOMAIN, "Ekstremalpunkt(f)")],
    ),
    command(
        Category::Functions,
        &["Toppunkt", "LocalMaximum"],
        &[
            f(SYM, signature::FUNCTION),
            f(C | K, &["Funksjon", "Variabel"]),
        ],
        [
            "Finner toppunktene til en funksjon: der den deriverte skifter fra pluss til minus. Har funksjonen en definisjonsmengde, f(x) := …, 0 <= x <= 5, og et lukket endepunkt der funksjonen synker inn i intervallet fra venstre (eller stiger inn fra høyre), er et toppunkt. For kjeglesnitt heter kommandoen KjeglesnittToppunkt. I Utforsk blir svaret en liste.",
            "Finn toppunkta til ein funksjon: der den deriverte skiftar frå pluss til minus. Har funksjonen ei definisjonsmengd, f(x) := …, 0 <= x <= 5, og eit lukka endepunkt der funksjonen søkk inn i intervallet frå venstre (eller stig inn frå høgre), er eit toppunkt. For kjeglesnitt heiter kommandoen KjeglesnittToppunkt. I Utforsk blir svaret ei liste.",
            "Finds the local maximum points of a function: where the derivative changes from plus to minus. If the function has a domain, f(x) := …, 0 <= x <= 5, a closed end point where the function leads into the interval downwards is a maximum point too. For conics the command is KjeglesnittToppunkt (Vertex). In Explore the answer is a list.",
        ],
        &[ex(SYM, "Toppunkt(x^3 - 3x)"), with(DOMAIN, "Toppunkt(f)")],
    ),
    command(
        Category::Functions,
        &["Bunnpunkt", "LocalMinimum"],
        &[
            f(SYM, signature::FUNCTION),
            f(C | K, &["Funksjon", "Variabel"]),
        ],
        [
            "Finner bunnpunktene til en funksjon: der den deriverte skifter fra minus til pluss. Har funksjonen en definisjonsmengde, f(x) := …, 0 <= x <= 5, og et lukket endepunkt der funksjonen stiger inn i intervallet fra venstre (eller synker inn fra høyre), er et bunnpunkt. I Utforsk blir svaret en liste.",
            "Finn botnpunkta til ein funksjon: der den deriverte skiftar frå minus til pluss. Har funksjonen ei definisjonsmengd, f(x) := …, 0 <= x <= 5, og eit lukka endepunkt der funksjonen stig inn i intervallet frå venstre (eller søkk inn frå høgre), er eit botnpunkt. I Utforsk blir svaret ei liste.",
            "Finds the local minimum points of a function: where the derivative changes from minus to plus. If the function has a domain, f(x) := …, 0 <= x <= 5, a closed end point where the function leads into the interval upwards is a minimum point too. In Explore the answer is a list.",
        ],
        &[ex(SYM, "Bunnpunkt(x^3 - 3x)"), ex(SYM, "Bunnpunkt(x^4)"), with(DOMAIN, "Bunnpunkt(f)")],
    ),
    command(
        Category::Functions,
        &["Terrassepunkt", "StationaryInflection"],
        &[
            f(SYM, signature::FUNCTION),
            f(C | K, &["Funksjon", "Variabel"]),
        ],
        [
            "Finner terrassepunktene til en funksjon: der den deriverte er null uten å skifte fortegn, som x^3 i origo. I Utforsk blir svaret en liste.",
            "Finn terrassepunkta til ein funksjon: der den deriverte er null utan å skifte forteikn, som x^3 i origo. I Utforsk blir svaret ei liste.",
            "Finds the stationary inflection points of a function: where the derivative is zero without changing sign, like x^3 at the origin. In Explore the answer is a list.",
        ],
        &[ex(SYM, "Terrassepunkt(x^3)")],
    ),
    command(
        Category::Functions,
        &["Vendepunkt", "InflectionPoint"],
        &[
            f(SYM, signature::FUNCTION),
            f(SYM, &["Funksjon", "Variabel"]),
        ],
        [
            "Finner punktene der grafen skifter krumning.",
            "Finn punkta der grafen skiftar krumming.",
            "Finds the points where the graph changes its curvature.",
        ],
        &[ex(SYM, "Vendepunkt(x^3 - 3x^2)")],
    ),
    command(
        Category::Functions,
        &["Tangent"],
        &[
            f(SYM, signature::TANGENT),
            f(A, &["Punkt", "Sirkel"]),
            f(A, &["Punkt", "Sirkel", "Nummer"]),
            f(A, &["Punkt", "Kjeglesnitt"]),
        ],
        [
            "Tangenten til en graf ved en x-verdi, eller tangentene fra eller i et punkt til en sirkel eller et kjeglesnitt.",
            "Tangenten til ein graf ved ein x-verdi, eller tangentane frå eller i eit punkt til ein sirkel eller eit kjeglesnitt.",
            "The tangent to a graph at an x value, or the tangents from or at a point to a circle or conic.",
        ],
        &[
            ex(SYM, "Tangent(2, x^2)"),
            with(&["M = (0, 0)", "c = Sirkel(M, 2)", "P = (4, 0)"], "Tangent(P, c)"),
            with(POLE, "Tangent(P, k)"),
        ],
    ),
    command(
        Category::Functions,
        &["SkjæringYAkse", "YIntercept"],
        &[f(A, &["Funksjon"])],
        [
            "Punktet der grafen skjærer y-aksen.",
            "Punktet der grafen skjer y-aksen.",
            "The point where the graph crosses the y-axis.",
        ],
        &[with(PARABOLA, "SkjæringYAkse(f)")],
    ),
    command(
        Category::Functions,
        &["GrafSkjæring", "GraphIntersect"],
        &[f(A, &["Funksjon", "Funksjon", "Nummer", "Fra", "Til"])],
        [
            "Skjæringspunkt nummer n mellom to grafer i et intervall.",
            "Skjeringspunkt nummer n mellom to grafar i eit intervall.",
            "Intersection number n of two graphs within an interval.",
        ],
        &[with(TWO_GRAPHS, "GrafSkjæring(f, g, 1, -10, 10)")],
    ),
    command(
        Category::Functions,
        &["Kurve", "Curve"],
        &[
            f(A, &["x(t)", "y(t)", "Parameter", "Fra", "Til"]),
            f(A, &["x(t)", "y(t)", "z(t)", "Parameter", "Fra", "Til"]),
        ],
        [
            "En parameterkurve i planet eller i rommet.",
            "Ein parameterkurve i planet eller i rommet.",
            "A parametric curve in the plane or in space.",
        ],
        &[
            ex(A, "Kurve(3cos(t), 2sin(t), t, 0, 2pi)"),
            ex(A, "Kurve(cos(t), sin(t), t/4, t, 0, 4pi)"),
        ],
    ),
    function(
        Category::Functions,
        &["sin"],
        ANGLE,
        ["Sinus til en vinkel.", "Sinus til ein vinkel.", "The sine of an angle."],
        &[ex(ALL, "sin(pi/6)")],
    ),
    function(
        Category::Functions,
        &["cos"],
        ANGLE,
        ["Cosinus til en vinkel.", "Cosinus til ein vinkel.", "The cosine of an angle."],
        &[ex(ALL, "cos(pi/3)")],
    ),
    function(
        Category::Functions,
        &["tan"],
        ANGLE,
        ["Tangens til en vinkel.", "Tangens til ein vinkel.", "The tangent of an angle."],
        &[ex(ALL, "tan(pi/4)")],
    ),
    function(
        Category::Functions,
        &["cot"],
        ANGLE,
        ["Cotangens til en vinkel.", "Cotangens til ein vinkel.", "The cotangent of an angle."],
        &[ex(ALL, "cot(pi/4)")],
    ),
    function(
        Category::Functions,
        &["sec"],
        ANGLE,
        ["Sekans, 1 delt på cosinus.", "Sekans, 1 delt på cosinus.", "Secant, 1 over cosine."],
        &[ex(ALL, "sec(pi/3)")],
    ),
    function(
        Category::Functions,
        &["csc"],
        ANGLE,
        ["Kosekans, 1 delt på sinus.", "Kosekans, 1 delt på sinus.", "Cosecant, 1 over sine."],
        &[ex(ALL, "csc(pi/6)")],
    ),
    function(
        Category::Functions,
        &["asin", "arcsin"],
        NUMBER,
        [
            "Vinkelen som har den gitte sinusverdien.",
            "Vinkelen som har den gitte sinusverdien.",
            "The angle with the given sine.",
        ],
        &[ex(ALL, "asin(0.5)")],
    ),
    function(
        Category::Functions,
        &["acos", "arccos"],
        NUMBER,
        [
            "Vinkelen som har den gitte cosinusverdien.",
            "Vinkelen som har den gitte cosinusverdien.",
            "The angle with the given cosine.",
        ],
        &[ex(ALL, "acos(0.5)")],
    ),
    function(
        Category::Functions,
        &["atan", "arctan"],
        NUMBER,
        [
            "Vinkelen som har den gitte tangensverdien.",
            "Vinkelen som har den gitte tangensverdien.",
            "The angle with the given tangent.",
        ],
        &[ex(ALL, "atan(1)")],
    ),
    function(
        Category::Functions,
        &["acot"],
        NUMBER,
        [
            "Vinkelen som har den gitte cotangensverdien.",
            "Vinkelen som har den gitte cotangensverdien.",
            "The angle with the given cotangent.",
        ],
        &[ex(ALL, "acot(1)")],
    ),
    function(
        Category::Functions,
        &["atan2"],
        &[f(ALL, &["y", "x"])],
        [
            "Retningsvinkelen til punktet (x, y), i riktig kvadrant.",
            "Retningsvinkelen til punktet (x, y), i rett kvadrant.",
            "The direction angle of the point (x, y), in the correct quadrant.",
        ],
        &[ex(ALL, "atan2(1, -1)")],
    ),
    function(
        Category::Functions,
        &["sinh"],
        NUMBER,
        ["Hyperbolsk sinus.", "Hyperbolsk sinus.", "Hyperbolic sine."],
        &[ex(ALL, "sinh(1)")],
    ),
    function(
        Category::Functions,
        &["cosh"],
        NUMBER,
        ["Hyperbolsk cosinus.", "Hyperbolsk cosinus.", "Hyperbolic cosine."],
        &[ex(ALL, "cosh(1)")],
    ),
    function(
        Category::Functions,
        &["tanh"],
        NUMBER,
        ["Hyperbolsk tangens.", "Hyperbolsk tangens.", "Hyperbolic tangent."],
        &[ex(ALL, "tanh(1)")],
    ),
    function(
        Category::Functions,
        &["asinh"],
        NUMBER,
        ["Invers hyperbolsk sinus.", "Invers hyperbolsk sinus.", "Inverse hyperbolic sine."],
        &[ex(ALL, "asinh(1)")],
    ),
    function(
        Category::Functions,
        &["acosh"],
        NUMBER,
        ["Invers hyperbolsk cosinus.", "Invers hyperbolsk cosinus.", "Inverse hyperbolic cosine."],
        &[ex(ALL, "acosh(2)")],
    ),
    function(
        Category::Functions,
        &["atanh"],
        NUMBER,
        ["Invers hyperbolsk tangens.", "Invers hyperbolsk tangens.", "Inverse hyperbolic tangent."],
        &[ex(ALL, "atanh(0.5)")],
    ),
    function(
        Category::Functions,
        &["sqrt"],
        NUMBER,
        ["Kvadratroten av et tall.", "Kvadratrota av eit tal.", "The square root of a number."],
        &[ex(ALL, "sqrt(144)")],
    ),
    function(
        Category::Functions,
        &["cbrt"],
        NUMBER,
        ["Tredjeroten av et tall.", "Tredjerota av eit tal.", "The cube root of a number."],
        &[ex(ALL, "cbrt(27)")],
    ),
    function(
        Category::Functions,
        &["root"],
        &[f(ALL, &["Tall", "n"])],
        ["Den n-te roten av et tall.", "Den n-te rota av eit tal.", "The n-th root of a number."],
        &[ex(ALL, "root(32, 5)")],
    ),
    function(
        Category::Functions,
        &["exp"],
        NUMBER,
        ["e opphøyd i et tall.", "e opphøgd i eit tal.", "e raised to a number."],
        &[ex(ALL, "exp(2)")],
    ),
    function(
        Category::Functions,
        &["ln"],
        NUMBER,
        [
            "Den naturlige logaritmen, med grunntall e.",
            "Den naturlege logaritmen, med grunntal e.",
            "The natural logarithm, base e.",
        ],
        &[ex(ALL, "ln(e^3)")],
    ),
    function(
        Category::Functions,
        &["lg", "log10"],
        NUMBER,
        [
            "Briggs logaritme, med grunntall 10.",
            "Briggs logaritme, med grunntal 10.",
            "The common logarithm, base 10.",
        ],
        &[ex(ALL, "lg(1000)")],
    ),
    function(
        Category::Functions,
        &["log"],
        &[f(ALL, &["Grunntall", "Tall"]), f(ALL, &["Tall"])],
        [
            "Logaritmen med et valgt grunntall. Med ett argument brukes grunntall 10.",
            "Logaritmen med eit valt grunntal. Med eitt argument blir grunntal 10 brukt.",
            "The logarithm to a chosen base. With one argument the base is 10.",
        ],
        &[ex(ALL, "log(2, 8)")],
    ),
    function(
        Category::Functions,
        &["log2"],
        NUMBER,
        ["Logaritmen med grunntall 2.", "Logaritmen med grunntal 2.", "The logarithm base 2."],
        &[ex(ALL, "log2(64)")],
    ),
    function(
        Category::Functions,
        &["abs"],
        NUMBER,
        [
            "Absoluttverdien, avstanden fra tallet til null.",
            "Absoluttverdien, avstanden frå talet til null.",
            "The absolute value, the distance from the number to zero.",
        ],
        &[ex(ALL, "abs(-7)")],
    ),
    function(
        Category::Functions,
        &["floor"],
        NUMBER,
        [
            "Runder ned til nærmeste hele tall.",
            "Rundar ned til næraste heile tal.",
            "Rounds down to the nearest integer.",
        ],
        &[ex(ALL, "floor(3.7)")],
    ),
    function(
        Category::Functions,
        &["ceil"],
        NUMBER,
        [
            "Runder opp til nærmeste hele tall.",
            "Rundar opp til næraste heile tal.",
            "Rounds up to the nearest integer.",
        ],
        &[ex(ALL, "ceil(3.2)")],
    ),
    function(
        Category::Functions,
        &["round"],
        NUMBER,
        [
            "Runder av til nærmeste hele tall.",
            "Rundar av til næraste heile tal.",
            "Rounds to the nearest integer.",
        ],
        &[ex(ALL, "round(2.5)")],
    ),
    function(
        Category::Functions,
        &["sign"],
        NUMBER,
        [
            "Fortegnet til et tall: −1, 0 eller 1.",
            "Forteiknet til eit tal: −1, 0 eller 1.",
            "The sign of a number: −1, 0 or 1.",
        ],
        &[ex(ALL, "sign(-12)")],
    ),
    function(
        Category::Functions,
        &["mod"],
        &[f(ALL, &["Tall", "Divisor"])],
        [
            "Resten når et tall deles på et annet.",
            "Resten når eit tal blir delt på eit anna.",
            "The remainder when one number is divided by another.",
        ],
        &[ex(ALL, "mod(17, 5)")],
    ),
    function(
        Category::Functions,
        &["gcd"],
        &[f(C | K, &["Heltall", "Heltall"])],
        [
            "Største felles divisor av hele tall.",
            "Største felles divisor av heile tal.",
            "The greatest common divisor of integers.",
        ],
        &[ex(C | K, "gcd(84, 36)")],
    ),
    function(
        Category::Functions,
        &["lcm"],
        &[f(C | K, &["Heltall", "Heltall"])],
        [
            "Minste felles multiplum av hele tall.",
            "Minste felles multiplum av heile tal.",
            "The least common multiple of integers.",
        ],
        &[ex(C | K, "lcm(4, 6)")],
    ),
    // Lister.
    command(
        Category::Lists,
        &["Sum", "sum", "Summer"],
        &[
            f(SYM, signature::SERIES),
            f(S, &["Område"]),
            f(ALL, &["Tall", "Tall", "…"]),
            f(SYM, &["Liste"]),
        ],
        [
            "Summerer et uttrykk over hele tall (også til en bokstavgrense), tallene i en liste eller celler i regnearket.",
            "Summerer eit uttrykk over heile tal (òg til ei bokstavgrense), tala i ei liste eller celler i reknearket.",
            "Adds up an expression over integers (also to a symbolic limit), the numbers in a list or cells in the spreadsheet.",
        ],
        &[
            ex(SYM, "Sum(k^2; k, 1, 10)"),
            ex(C | K, "Sum(k^2; k, 1, n)"),
            ex(ALL, "Sum(2, 4, 9)"),
        ],
    ),
    command(
        Category::Lists,
        &["Produkt", "Product", "product"],
        &[
            f(SYM, signature::SERIES),
            f(S, &["Område"]),
            f(ALL, &["Tall", "Tall", "…"]),
            f(SYM, &["Liste"]),
        ],
        [
            "Ganger sammen et uttrykk for hele tall fra og til, eller tallene i en liste.",
            "Gongar saman eit uttrykk for heile tal frå og til, eller tala i ei liste.",
            "Multiplies an expression over a range of integers, or the numbers in a list.",
        ],
        &[
            ex(SYM, "Produkt(k; k, 1, 5)"),
            ex(ALL, "Produkt(2, 3, 4)"),
            ex(SYM, "Produkt({2, 3, 4})"),
        ],
    ),
    command(
        Category::Lists,
        &["Liste", "List"],
        &[f(A | C, &["Tall", "Tall", "…"])],
        [
            "Lager en liste av leddene. Det samme som å sette leddene i krøllparenteser.",
            "Lagar ei liste av ledda. Det same som å setje ledda i krøllparentesar.",
            "Makes a list of the items. The same as putting the items in braces.",
        ],
        &[ex(A | C, "Liste(1, 2, 3)")],
    ),
    command(
        Category::Lists,
        &["Matrise", "Matrix"],
        &[f(C | K, &["Tall", "Tall", "…"])],
        [
            "Lager en matrise. Radene skilles med semikolon, tallene i en rad med komma.",
            "Lagar ei matrise. Radene blir skilde med semikolon, tala i ei rad med komma.",
            "Makes a matrix. Rows are separated by semicolons, the numbers in a row by commas.",
        ],
        &[ex(C | K, "Matrise(1, 2; 3, 4)")],
    ),
    command(
        Category::Lists,
        &["Følge", "Sequence"],
        &[f(SYM, &["Uttrykk", "Betingelse"])],
        [
            "Følger. En endelig følge er en liste: Følge(2n + 1; 1 <= n <= 5). En eksplisitt følge defineres som a(n) := Følge(2n + 1; n >= 1), en rekursiv med startverdier: a(n) := Følge(2a(n - 1), a(1) = 2; n >= 2). Uten valg er første indeks 1.",
            "Fylgjer. Ei endeleg fylgje er ei liste: Følge(2n + 1; 1 <= n <= 5). Ei eksplisitt fylgje blir definert som a(n) := Følge(2n + 1; n >= 1), ei rekursiv med startverdiar: a(n) := Følge(2a(n - 1), a(1) = 2; n >= 2). Utan val er første indeks 1.",
            "Sequences. A finite sequence is a list: Sequence(2n + 1; 1 <= n <= 5). An explicit sequence is defined as a(n) := Sequence(2n + 1; n >= 1), a recursive one with starting values: a(n) := Sequence(2a(n - 1), a(1) = 2; n >= 2). Without options the first index is 1.",
        ],
        &[ex(SYM, "Følge(2n + 1; 1 <= n <= 5)"), ex(SYM, "Følge(k^2; 0 <= k <= 10)")],
    ),
    command(
        Category::Lists,
        &["Element"],
        &[f(A | C, &["Liste", "Nummer"])],
        [
            "Leddet med et bestemt nummer i en liste, regnet fra 1.",
            "Leddet med eit bestemt nummer i ei liste, rekna frå 1.",
            "The item with a given number in a list, counting from 1.",
        ],
        &[ex(A | C, "Element({4, 7, 9}, 2)")],
    ),
    command(
        Category::Lists,
        &["Sorter", "Sort"],
        &[f(A | C, &["Liste"])],
        [
            "Listen i stigende rekkefølge. Punkter sorteres etter x, deretter y.",
            "Lista i stigande rekkjefølgje. Punkt blir sorterte etter x, deretter y.",
            "The list in increasing order. Points are ordered by x, then y.",
        ],
        &[ex(A | C, "Sorter({3, 1, 2})")],
    ),
    command(
        Category::Lists,
        &["Snu", "Reverse"],
        &[f(A | C, &["Liste"])],
        ["Listen i motsatt rekkefølge.", "Lista i motsett rekkjefølgje.", "The list in reverse order."],
        &[ex(A | C, "Snu({1, 2, 3})")],
    ),
    command(
        Category::Lists,
        &["Unik", "Unique"],
        &[f(A | C, &["Liste"])],
        [
            "Listen uten gjentakelser; hvert ledd står der det først forekommer.",
            "Lista utan gjentakingar; kvart ledd står der det først førekjem.",
            "The list without repeats; each item stays where it first occurs.",
        ],
        &[ex(A | C, "Unik({2, 1, 2, 3, 1})")],
    ),
    command(
        Category::Lists,
        &["Filtrer", "Filter"],
        &[f(A | C, &["Liste", "Vilkår"]), f(A | C, &["Liste", "Vilkår", "Variabel"])],
        [
            "Leddene som oppfyller vilkåret. Bruk x for leddet (x og y for punkter), eller oppgi variabelen.",
            "Ledda som oppfyller vilkåret. Bruk x for leddet (x og y for punkt), eller oppgi variabelen.",
            "The items that meet the condition. Use x for the item (x and y for points), or name the variable.",
        ],
        &[ex(A | C, "Filtrer({1, 5, 2, 8}, x > 3)"), ex(A | C, "Filtrer({1, 5, 2, 8}, k < 3, k)")],
    ),
    command(
        Category::Lists,
        &["Del", "Take"],
        &[f(A | C, &["Liste", "Antall"]), f(A | C, &["Liste", "Fra", "Til"])],
        [
            "De første leddene i en liste, eller leddene fra ett nummer til et annet.",
            "Dei første ledda i ei liste, eller ledda frå eitt nummer til eit anna.",
            "The first items of a list, or the items from one number to another.",
        ],
        &[ex(A | C, "Del({4, 5, 6, 7}, 2)"), ex(A | C, "Del({4, 5, 6, 7}, 2, 3)")],
    ),
    command(
        Category::Lists,
        &["Kombiner", "Join"],
        &[f(A | C, &["Liste", "Liste", "…"])],
        [
            "Setter lister etter hverandre til én liste.",
            "Set lister etter kvarandre til éi liste.",
            "Puts lists one after another into one list.",
        ],
        &[ex(A | C, "Kombiner({1, 2}, {3, 4})")],
    ),
    command(
        Category::Lists,
        &["Punkter", "Points"],
        &[f(A | C, &["x-liste", "y-liste"]), f(A | C, &["Sted"])],
        [
            "Lager en liste med punkter av en liste med x-verdier og en med y-verdier, eller av punktene til et sted (GeometriskSted, Polylinje, løsning av en differensiallikning). Punktene fra en numerisk løsning av en differensiallikning er ujevnt fordelt: de ligger tett der kurven krummer mest. En liste med jevne x-verdier lager du med Følge og Verdi.",
            "Lagar ei liste med punkt av ei liste med x-verdiar og ei med y-verdiar, eller av punkta til eit stad (GeometriskSted, Polylinje, løysing av ei differensiallikning). Punkta frå ei numerisk løysing av ei differensiallikning er ujamt fordelte: dei ligg tett der kurva krummar mest. Ei liste med jamne x-verdiar lagar du med Følge og Verdi.",
            "Makes a list of points from a list of x values and a list of y values, or from the points of a locus (Locus, Polyline, a differential equation solution). The points of a numeric differential equation solution are unevenly spaced: they are dense where the curve bends most. A list with even x values is made with Sequence and ValueAt.",
        ],
        &[
            ex(A | C, "Punkter({1, 2, 3}, {2, 4, 8})"),
            with(&["s = Polylinje({(0, 1), (2, 5), (4, 3)})"], "Punkter(s)"),
        ],
    ),
    command(
        Category::Lists,
        &["Polylinje", "Polyline"],
        &[f(A, &["Punktliste"])],
        [
            "Et sted (en kurve) gjennom punktene i en liste, i rekkefølgen de står. Listen kan bygge på objekter og følger dem. Et udefinert punkt deler kurven i grener. Stedet kan brukes med PunktPå, Skjæring, Verdi og Punkter.",
            "Eit stad (ei kurve) gjennom punkta i ei liste, i den rekkjefølgja dei står. Lista kan byggje på objekt og følgjer dei. Eit udefinert punkt deler kurva i greiner. Staden kan brukast med PunktPå, Skjæring, Verdi og Punkter.",
            "A locus (a curve) through the points of a list, in the order they stand. The list can build on objects and follows them. An undefined point splits the curve into branches. The locus works with PointOn, Intersect, ValueAt and Points.",
        ],
        &[
            ex(A, "Polylinje({(1, 2), (3, 4), (5, 1)})"),
            with(&["A = (0, 0)", "B = (2, 3)"], "Polylinje({A, B, (4, 1)})"),
        ],
    ),
    command(
        Category::Lists,
        &["Verdi", "ValueAt"],
        &[f(A, &["Sted", "x-verdi"])],
        [
            "y-verdien til et sted ved x, med rett linje mellom nabopunktene. Stedet må være en graf: x vokser (eller avtar) hele veien i hver gren, uten loddrette stykker, og grenene overlapper ikke i x. Utenfor punktenes x-område er verdien udefinert. x kan være x(A), og verdien følger punktet.",
            "y-verdien til eit stad ved x, med rett line mellom nabopunkta. Staden må vere ein graf: x veks (eller minkar) heile vegen i kvar grein, utan loddrette stykke, og greinene overlappar ikkje i x. Utanfor x-området til punkta er verdien udefinert. x kan vere x(A), og verdien følgjer punktet.",
            "The y value of a locus at x, with straight lines between neighbouring points. The locus must be a graph: x keeps increasing (or decreasing) in every branch, with no vertical parts, and branches do not overlap in x. Outside the x range of the points the value is undefined. x can be x(A), and the value follows the point.",
        ],
        &[
            with(&["s = Polylinje({(0, 0), (2, 4), (6, 0)})"], "Verdi(s, 1)"),
            with(&["s = Polylinje({(0, 0), (2, 4), (6, 0)})", "A = (5, 0)"], "Verdi(s, x(A))"),
        ],
    ),
    command(
        Category::Lists,
        &["Min"],
        &[f(A | C, &["Liste"])],
        ["Det minste tallet i en liste.", "Det minste talet i ei liste.", "The smallest number in a list."],
        &[ex(A | C, "Min({4, 2, 9})")],
    ),
    command(
        Category::Lists,
        &["Maks", "Max"],
        &[f(A | C, &["Liste"])],
        ["Det største tallet i en liste.", "Det største talet i ei liste.", "The largest number in a list."],
        &[ex(A | C, "Maks({4, 2, 9})")],
    ),
    command(
        Category::Statistics,
        &["RegLin", "FitLine"],
        &[
            f(A | C, &["Punkt", "Punkt", "…"]),
            f(A | C, &["Punktliste"]),
            f(A | C, &["x-liste", "y-liste"]),
        ],
        [
            "Rett linje tilpasset punktene med minste kvadraters metode. Punktene skrives som argumenter, som en liste, eller som x-verdiene og y-verdiene skilt med semikolon.",
            "Rett linje tilpassa punkta med minste kvadrats metode. Punkta blir skrivne som argument, som ei liste, eller som x-verdiane og y-verdiane skilde med semikolon.",
            "The least-squares straight line through the points. Write the points as arguments, as a list, or as the x-values and y-values separated by a semicolon.",
        ],
        &[
            ex(A | C, "RegLin((0, 1), (1, 3), (2, 4))"),
            ex(A | C, "RegLin({(0, 1), (1, 3), (2, 4)})"),
            ex(A | C, "RegLin(0, 1, 2; 1, 3, 4)"),
        ],
    ),
    command(
        Category::Statistics,
        &["RegProp", "FitProp"],
        &[f(A | C, &["Punktliste"]), f(A | C, &["x-liste", "y-liste"])],
        [
            "Proporsjonal sammenheng y = k·x tilpasset punktene: linjen gjennom origo.",
            "Proporsjonal samanheng y = k·x tilpassa punkta: linja gjennom origo.",
            "The proportional relation y = k·x fitted to the points: the line through the origin.",
        ],
        &[ex(A | C, "RegProp({(1, 2.1), (2, 3.9), (3, 6.2)})")],
    ),
    command(
        Category::Statistics,
        &["RegOmvProp", "FitInvProp"],
        &[f(A | C, &["Punktliste"]), f(A | C, &["x-liste", "y-liste"])],
        [
            "Omvendt proporsjonal sammenheng y = k/x tilpasset punktene. Ingen x-verdi kan være 0.",
            "Omvendt proporsjonal samanheng y = k/x tilpassa punkta. Ingen x-verdi kan vere 0.",
            "The inverse proportional relation y = k/x fitted to the points. No x value can be 0.",
        ],
        &[ex(A | C, "RegOmvProp({(1, 12), (2, 6.1), (4, 2.9)})")],
    ),
    command(
        Category::Statistics,
        &["RegPoly", "FitPoly"],
        &[f(A | C, &["Punktliste", "Grad"])],
        [
            "Polynom av valgt grad tilpasset punktene.",
            "Polynom av vald grad tilpassa punkta.",
            "A polynomial of the chosen degree fitted to the points.",
        ],
        &[ex(A | C, "RegPoly((0, 1), (1, 3), (2, 9), (3, 19); 2)")],
    ),
    command(
        Category::Statistics,
        &["RegEksp", "FitExp"],
        &[f(A | C, &["Punktliste"]), f(A | C, &["x-liste", "y-liste"])],
        [
            "Eksponentialfunksjonen a·b^x tilpasset punktene. y-verdiene må være positive.",
            "Eksponentialfunksjonen a·b^x tilpassa punkta. y-verdiane må vere positive.",
            "The exponential a·b^x fitted to the points. The y values must be positive.",
        ],
        &[ex(A | C, "RegEksp({(0, 2), (1, 5), (2, 13)})")],
    ),
    command(
        Category::Statistics,
        &["RegEkspE", "FitExpE"],
        &[f(A | C, &["Punktliste"]), f(A | C, &["x-liste", "y-liste"])],
        [
            "Eksponentialfunksjonen a·e^(kx) tilpasset punktene, samme kurve som a·b^x. y-verdiene må være positive.",
            "Eksponentialfunksjonen a·e^(kx) tilpassa punkta, same kurve som a·b^x. y-verdiane må vere positive.",
            "The exponential a·e^(kx) fitted to the points, the same curve as a·b^x. The y values must be positive.",
        ],
        &[ex(A | C, "RegEkspE({(0, 2), (1, 5), (2, 13)})")],
    ),
    command(
        Category::Statistics,
        &["RegPot", "FitPow"],
        &[f(A | C, &["Punktliste"]), f(A | C, &["x-liste", "y-liste"])],
        [
            "Potensfunksjonen a·x^b tilpasset punktene. Alle verdier må være positive.",
            "Potensfunksjonen a·x^b tilpassa punkta. Alle verdiar må vere positive.",
            "The power function a·x^b fitted to the points. All values must be positive.",
        ],
        &[ex(A | C, "RegPot({(1, 3), (2, 11), (3, 28)})")],
    ),
    command(
        Category::Statistics,
        &["RegLog", "FitLog"],
        &[f(A | C, &["Punktliste"]), f(A | C, &["x-liste", "y-liste"])],
        [
            "Logaritmefunksjonen a + b·ln x tilpasset punktene. x-verdiene må være positive.",
            "Logaritmefunksjonen a + b·ln x tilpassa punkta. x-verdiane må vere positive.",
            "The logarithmic function a + b·ln x fitted to the points. The x values must be positive.",
        ],
        &[ex(A | C, "RegLog({(1, 1), (2, 2), (4, 3)})")],
    ),
    command(
        Category::Statistics,
        &["RegLogistisk", "FitLogistic"],
        &[f(A | C, &["Punktliste"]), f(A | C, &["x-liste", "y-liste"])],
        [
            "Logistisk funksjon tilpasset punktene, for vekst mot en øvre grense.",
            "Logistisk funksjon tilpassa punkta, for vekst mot ei øvre grense.",
            "A logistic function fitted to the points, for growth towards a limit.",
        ],
        &[ex(A | C, "RegLogistisk({(0, 1), (1, 2.3), (2, 4.5), (3, 7), (4, 8.6), (5, 9.5)})")],
    ),
    command(
        Category::Statistics,
        &["RegSin", "FitSin"],
        &[f(A | C, &["Punktliste"]), f(A | C, &["x-liste", "y-liste"])],
        [
            "Sinusfunksjonen a·sin(bx + c) + d tilpasset punktene, for svingninger. Krever minst fire punkter.",
            "Sinusfunksjonen a·sin(bx + c) + d tilpassa punkta, for svingingar. Krev minst fire punkt.",
            "The sine function a·sin(bx + c) + d fitted to the points, for oscillations. Needs at least four points.",
        ],
        &[ex(A | C, "RegSin({(0, 3), (1, 5.5), (2, 4.8), (3, 1.9), (4, 0.6), (5, 2.4), (6, 5.1)})")],
    ),
    command(
        Category::Statistics,
        &["RegModell", "FitModel"],
        &[f(A | C, &["Punktliste", "Modell"])],
        [
            "Din egen modell tilpasset punktene. Skriv modellen etter semikolon med konstanter som skal finnes, som a x^2 + b ln(x) + c. Alle navn utenom x er konstanter, og modellen må være en sum av ledd med én konstant foran hver.",
            "Din eigen modell tilpassa punkta. Skriv modellen etter semikolon med konstantar som skal finnast, som a x^2 + b ln(x) + c. Alle namn utanom x er konstantar, og modellen må vere ein sum av ledd med éin konstant framfor kvart.",
            "Your own model fitted to the points. Write the model after a semicolon with the constants to find, as in a x^2 + b ln(x) + c. Every name except x is a constant, and the model must be a sum of terms with one constant in front of each.",
        ],
        &[ex(A | C, "RegModell({(1, 2.4), (2, 7.5), (3, 16.3), (4, 29.6)}; a x^2 + b ln(x) + c)")],
    ),
    command(
        Category::Statistics,
        &["Forklaringsgrad", "R2", "RSquared"],
        &[f(A | C, &["Regresjon"]), f(A | C, &["Punktliste", "Funksjon"])],
        [
            "Forklaringsgraden R² til en regresjon, eller til en funksjon mot datapunkter.",
            "Forklaringsgraden R² til ein regresjon, eller til ein funksjon mot datapunkt.",
            "The coefficient of determination R² of a fit, or of a function against data points.",
        ],
        &[
            ex(A | C, "Forklaringsgrad(RegLin({(0, 1), (1, 3), (2, 4)}))"),
            with(&["l = {(0, 1), (1, 3), (2, 4)}", "f = RegLin(l)"], "Forklaringsgrad(f)"),
            with(&["f(x) = 2x + 1"], "Forklaringsgrad({(0, 1), (1, 3), (2, 4)}, f)"),
        ],
    ),
    command(
        Category::Geometry,
        &["Skalarprodukt", "ScalarProduct"],
        &[f(A | C, &["Vektor", "Vektor"])],
        [
            "Skalarproduktet u·v av to vektorer i planet.",
            "Skalarproduktet u·v av to vektorar i planet.",
            "The scalar product u·v of two plane vectors.",
        ],
        &[
            ex(A | C, "Skalarprodukt((1, 2), (3, 4))"),
            with(&["u = Vektor((1, 2))", "v = Vektor((3, 4))"], "Skalarprodukt(u, v)"),
        ],
    ),
    command(
        Category::Geometry,
        &["Projeksjon", "Projection"],
        &[f(A | C, &["Vektor", "Vektor"])],
        [
            "Projeksjonen av den første vektoren på den andre.",
            "Projeksjonen av den første vektoren på den andre.",
            "The projection of the first vector onto the second.",
        ],
        &[ex(A | C, "Projeksjon((3, 4), (1, 1))")],
    ),
    command(
        Category::Geometry,
        &["Enhetsvektor", "UnitVector"],
        &[f(A | C, &["Vektor"])],
        [
            "Vektoren med lengde 1 i samme retning.",
            "Vektoren med lengd 1 i same retning.",
            "The vector of length 1 in the same direction.",
        ],
        &[ex(A | C, "Enhetsvektor((3, 4))")],
    ),
    command(
        Category::Geometry,
        &["ErParallell", "IsParallel"],
        &[f(A, &["Vektor eller linje", "Vektor eller linje"])],
        [
            "Sant når to vektorer eller linjer er parallelle.",
            "Sant når to vektorar eller linjer er parallelle.",
            "True when two vectors or lines are parallel.",
        ],
        &[with(&["u = Vektor((1, 2))", "v = Vektor((2, 4))"], "ErParallell(u, v)")],
    ),
    command(
        Category::Geometry,
        &["ErVinkelrett", "IsPerpendicular"],
        &[f(A, &["Vektor eller linje", "Vektor eller linje"])],
        [
            "Sant når to vektorer eller linjer står vinkelrett på hverandre.",
            "Sant når to vektorar eller linjer står vinkelrett på kvarandre.",
            "True when two vectors or lines are perpendicular.",
        ],
        &[with(&["u = Vektor((1, 2))", "v = Vektor((-2, 1))"], "ErVinkelrett(u, v)")],
    ),
    function(
        Category::Lists,
        &["min"],
        &[f(ALL, &["Tall", "Tall", "…"]), f(SYM, &["Liste"])],
        ["Det minste av tallene.", "Det minste av tala.", "The smallest of the numbers."],
        &[ex(ALL, "min(4, 2, 9)"), ex(SYM, "min({4, 2, 9})")],
    )
    .hidden(&["minimum"]),
    function(
        Category::Lists,
        &["max"],
        &[f(ALL, &["Tall", "Tall", "…"]), f(SYM, &["Liste"])],
        ["Det største av tallene.", "Det største av tala.", "The largest of the numbers."],
        &[ex(ALL, "max(4, 2, 9)"), ex(SYM, "max({4, 2, 9})")],
    )
    .hidden(&["maks", "maksimum"]),
    // Statistikk.
    command(
        Category::Statistics,
        &["Snitt", "Mean", "Gjennomsnitt", "Average"],
        &[
            f(S, &["Område"]),
            f(ALL, &["Tall", "Tall", "…"]),
            f(SYM, &["Liste"]),
        ],
        ["Gjennomsnittet av tallene.", "Gjennomsnittet av tala.", "The mean of the numbers."],
        &[ex(ALL, "Snitt(3, 5, 10)"), ex(SYM, "Snitt({3, 5, 10})")],
    ),
    command(
        Category::Statistics,
        &["Median"],
        &[
            f(S, &["Område"]),
            f(ALL, &["Tall", "Tall", "…"]),
            f(SYM, &["Liste"]),
        ],
        [
            "Den midterste verdien når tallene sorteres.",
            "Den midtarste verdien når tala blir sorterte.",
            "The middle value when the numbers are sorted.",
        ],
        &[ex(ALL, "Median(7, 1, 4, 9)"), ex(SYM, "Median({7, 1, 4, 9})")],
    ),
    command(
        Category::Statistics,
        &["Standardavvik", "Stdev", "Stdav"],
        &[
            f(S, &["Område"]),
            f(ALL, &["Tall", "Tall", "…"]),
            f(SYM, &["Liste"]),
        ],
        [
            "Standardavviket til et utvalg (deler på n − 1).",
            "Standardavviket til eit utval (deler på n − 1).",
            "The standard deviation of a sample (divides by n − 1).",
        ],
        &[ex(ALL, "Standardavvik(2, 4, 6, 8)"), ex(SYM, "Standardavvik({2, 4, 6, 8})")],
    )
    .hidden(&["stddev", "stdavs"]),
    command(
        Category::Statistics,
        &["StandardavvikP", "Stdevp", "Stdavp"],
        &[
            f(S, &["Område"]),
            f(ALL, &["Tall", "Tall", "…"]),
            f(SYM, &["Liste"]),
        ],
        [
            "Standardavviket til en hel populasjon (deler på n).",
            "Standardavviket til ein heil populasjon (deler på n).",
            "The standard deviation of a whole population (divides by n).",
        ],
        &[ex(ALL, "StandardavvikP(2, 4, 6, 8)"), ex(SYM, "StandardavvikP({2, 4, 6, 8})")],
    )
    .hidden(&["stddevp"]),
    command(
        Category::Statistics,
        &["Varians", "Variance"],
        &[
            f(S, &["Område"]),
            f(ALL, &["Tall", "Tall", "…"]),
            f(SYM, &["Liste"]),
        ],
        ["Variansen til et utvalg.", "Variansen til eit utval.", "The variance of a sample."],
        &[ex(ALL, "Varians(2, 4, 6, 8)"), ex(SYM, "Varians({2, 4, 6, 8})")],
    )
    .hidden(&["var"]),
    command(
        Category::Statistics,
        &["VariansP", "Variancep"],
        &[
            f(S, &["Område"]),
            f(ALL, &["Tall", "Tall", "…"]),
            f(SYM, &["Liste"]),
        ],
        [
            "Variansen til en hel populasjon.",
            "Variansen til ein heil populasjon.",
            "The variance of a whole population.",
        ],
        &[ex(ALL, "VariansP(2, 4, 6, 8)"), ex(SYM, "VariansP({2, 4, 6, 8})")],
    )
    .hidden(&["varp"]),
    command(
        Category::Statistics,
        &["Kvartil1", "Quartile1"],
        &[f(S, &["Område"]), f(ALL, &["Tall", "Tall", "…"]), f(SYM, &["Liste"])],
        ["Den nedre kvartilen.", "Den nedre kvartilen.", "The lower quartile."],
        &[ex(ALL, "Kvartil1(1, 3, 5, 7, 9)"), ex(SYM, "Kvartil1({1, 3, 5, 7, 9})")],
    )
    .hidden(&["Q1"]),
    command(
        Category::Statistics,
        &["Kvartil3", "Quartile3"],
        &[f(S, &["Område"]), f(ALL, &["Tall", "Tall", "…"]), f(SYM, &["Liste"])],
        ["Den øvre kvartilen.", "Den øvre kvartilen.", "The upper quartile."],
        &[ex(ALL, "Kvartil3(1, 3, 5, 7, 9)"), ex(SYM, "Kvartil3({1, 3, 5, 7, 9})")],
    )
    .hidden(&["Q3"]),
    // Regneark.
    command(
        Category::Sheet,
        &["Antall", "Count"],
        &[f(S, &["Område"]), f(S, &["Verdi", "Verdi", "…"]), f(SYM, &["Liste"]), f(SYM, &["Tall", "Tall", "…"])],
        ["Hvor mange tall det er.", "Kor mange tal det er.", "How many numbers there are."],
        &[ex(S, "Antall(3, 8, 12)"), ex(SYM, "Antall({3, 8, 12})"), ex(SYM, "Antall(3, 8, 12)")],
    ),
    command(
        Category::Sheet,
        &["AntallHvis", "CountIf"],
        &[f(S, &["Område", "Vilkår"])],
        [
            "Teller verdiene som oppfyller et vilkår, f.eks. \">=4\" eller x > 4.",
            "Tel verdiane som oppfyller eit vilkår, t.d. \">=4\" eller x > 4.",
            "Counts the values that meet a condition, such as \">=4\" or x > 4.",
        ],
        &[ex(S, "AntallHvis({2, 5, 8}, \">=4\")"), ex(S, "AntallHvis({2, 5, 8}, x > 4)")],
    ),
    command(
        Category::Sheet,
        &["Hvis", "If", "if"],
        &[f(A | S, &["Vilkår", "Hvis sant"]), f(A | S, &["Vilkår", "Hvis sant", "Hvis usant"])],
        [
            "Velger mellom to verdier etter om et vilkår er sant.",
            "Vel mellom to verdiar etter om eit vilkår er sant.",
            "Chooses between two values depending on whether a condition is true.",
        ],
        &[ex(A | S, "Hvis(3 > 2, 10, 20)")],
    ),
    // Sannsynlighet.
    command(
        Category::Probability,
        &["Fakultet", "Factorial"],
        &[f(SYM, signature::FACTORIAL)],
        [
            "Fakultetet n!, produktet av de hele tallene fra 1 til n.",
            "Fakultetet n!, produktet av dei heile tala frå 1 til n.",
            "The factorial n!, the product of the integers from 1 to n.",
        ],
        &[ex(SYM, "Fakultet(6)")],
    ),
    function(
        Category::Probability,
        &["factorial", "fakultet"],
        &[f(ALL, &["Heltall"])],
        [
            "Fakultetet n!, antall måter å ordne n elementer på.",
            "Fakultetet n!, talet på måtar å ordne n element på.",
            "The factorial n!, the number of ways to order n items.",
        ],
        &[ex(ALL, "factorial(5)")],
    ),
    function(
        Category::Probability,
        &["nCr", "binom"],
        &[f(ALL, &["n", "r"])],
        [
            "Antall måter å velge r av n elementer på når rekkefølgen ikke teller.",
            "Talet på måtar å velje r av n element på når rekkjefølgja ikkje tel.",
            "The number of ways to choose r of n items when order does not matter.",
        ],
        &[ex(ALL, "nCr(10, 3)")],
    ),
    function(
        Category::Probability,
        &["nPr"],
        &[f(ALL, &["n", "r"])],
        [
            "Antall ordnede utvalg av r blant n elementer.",
            "Talet på ordna utval av r blant n element.",
            "The number of ordered selections of r from n items.",
        ],
        &[ex(ALL, "nPr(10, 3)")],
    ),
    command(
        Category::Probability,
        &["Binomisk", "Binomial"],
        &[
            f(M, &["Antall forsøk", "Sannsynlighet", "k"]),
            f(M, &["Antall forsøk", "Sannsynlighet", "k", "Kumulativ"]),
        ],
        [
            "Binomisk fordeling: P(X = k), eller P(X ≤ k) når kumulativ er sann.",
            "Binomisk fordeling: P(X = k), eller P(X ≤ k) når kumulativ er sann.",
            "Binomial distribution: P(X = k), or P(X ≤ k) when cumulative is true.",
        ],
        &[ex(M, "Binomisk(10, 0.5, 3)"), ex(M, "Binomisk(10, 0.5, 3, sann)")],
    ),
    command(
        Category::Probability,
        &["InversBinomisk", "InverseBinomial"],
        &[f(M, &["Antall forsøk", "Sannsynlighet", "p"])],
        [
            "Minste k der P(X ≤ k) er minst p i en binomisk fordeling.",
            "Minste k der P(X ≤ k) er minst p i ei binomisk fordeling.",
            "The smallest k with P(X ≤ k) at least p in a binomial distribution.",
        ],
        &[ex(M, "InversBinomisk(10, 0.5, 0.9)")],
    ),
    command(
        Category::Probability,
        &["Hypergeometrisk", "Hypergeometric", "HyperGeometric"],
        &[
            f(M, &["Populasjon", "Antall merkede", "Utvalg", "k"]),
            f(M, &["Populasjon", "Antall merkede", "Utvalg", "k", "Kumulativ"]),
        ],
        [
            "Hypergeometrisk fordeling: trekk uten tilbakelegging.",
            "Hypergeometrisk fordeling: trekk utan tilbakelegging.",
            "Hypergeometric distribution: drawing without replacement.",
        ],
        &[ex(M, "Hypergeometrisk(20, 8, 5, 2)")],
    ),
    command(
        Category::Probability,
        &["InversHypergeometrisk", "InverseHypergeometric"],
        &[f(M, &["Populasjon", "Antall merkede", "Utvalg", "p"])],
        [
            "Minste k der den kumulative sannsynligheten er minst p.",
            "Minste k der det kumulative sannsynet er minst p.",
            "The smallest k where the cumulative probability is at least p.",
        ],
        &[ex(M, "InversHypergeometrisk(20, 8, 5, 0.5)")],
    ),
    command(
        Category::Probability,
        &["Poisson"],
        &[f(M, &["Forventning", "k"]), f(M, &["Forventning", "k", "Kumulativ"])],
        [
            "Poissonfordeling: antall hendelser når forventningen er kjent.",
            "Poissonfordeling: talet på hendingar når forventinga er kjend.",
            "Poisson distribution: the number of events when the expectation is known.",
        ],
        &[ex(M, "Poisson(3, 2)"), ex(M, "Poisson(3, 2, sann)")],
    ),
    command(
        Category::Probability,
        &["InversPoisson", "InversePoisson"],
        &[f(M, &["Forventning", "p"])],
        [
            "Minste k der P(X ≤ k) er minst p i en poissonfordeling.",
            "Minste k der P(X ≤ k) er minst p i ei poissonfordeling.",
            "The smallest k with P(X ≤ k) at least p in a Poisson distribution.",
        ],
        &[ex(M, "InversPoisson(3, 0.95)")],
    ),
    command(
        Category::Probability,
        &["Normalfordeling", "Normal"],
        &[
            f(M, &["Forventning", "Standardavvik", "x"]),
            f(M, &["Forventning", "Standardavvik", "x", "Kumulativ"]),
        ],
        [
            "Normalfordeling: P(X ≤ x), eller tettheten når kumulativ er usann. Den kan også skrives Normal(μ, σ, x) med tall.",
            "Normalfordeling: P(X ≤ x), eller tettleiken når kumulativ er usann. Ho kan òg skrivast Normal(μ, σ, x) med tal.",
            "Normal distribution: P(X ≤ x), or the density when cumulative is false. Normal(μ, σ, x) with numbers means the same.",
        ],
        &[ex(M, "Normalfordeling(0, 1, 1.96)"), ex(M, "Normalfordeling(100, 15, 120, usann)")],
    ),
    command(
        Category::Probability,
        &["InversNormal", "InverseNormal"],
        &[f(M, &["Forventning", "Standardavvik", "p"])],
        [
            "Verdien x der P(X ≤ x) er lik p i en normalfordeling.",
            "Verdien x der P(X ≤ x) er lik p i ei normalfordeling.",
            "The value x with P(X ≤ x) equal to p in a normal distribution.",
        ],
        &[ex(M, "InversNormal(0, 1, 0.975)")],
    ),
    command(
        Category::Probability,
        &["Uniform"],
        &[f(M, &["Fra", "Til", "x"]), f(M, &["Fra", "Til", "x", "Kumulativ"])],
        [
            "Uniform (jevn) fordeling på et intervall.",
            "Uniform (jamn) fordeling på eit intervall.",
            "Uniform distribution on an interval.",
        ],
        &[ex(M, "Uniform(0, 10, 3)")],
    ),
    command(
        Category::Probability,
        &["InversUniform", "InverseUniform"],
        &[f(M, &["Fra", "Til", "p"])],
        [
            "Verdien x der P(X ≤ x) er lik p i en uniform fordeling.",
            "Verdien x der P(X ≤ x) er lik p i ei uniform fordeling.",
            "The value x with P(X ≤ x) equal to p in a uniform distribution.",
        ],
        &[ex(M, "InversUniform(0, 10, 0.25)")],
    ),
    command(
        Category::Probability,
        &["Eksponential", "Exponential"],
        &[f(M, &["Rate", "x"]), f(M, &["Rate", "x", "Kumulativ"])],
        [
            "Eksponentialfordeling, ofte brukt om ventetider.",
            "Eksponentialfordeling, ofte brukt om ventetider.",
            "Exponential distribution, often used for waiting times.",
        ],
        &[ex(M, "Eksponential(0.5, 2)")],
    ),
    command(
        Category::Probability,
        &["InversEksponential", "InverseExponential"],
        &[f(M, &["Rate", "p"])],
        [
            "Verdien x der P(X ≤ x) er lik p i en eksponentialfordeling.",
            "Verdien x der P(X ≤ x) er lik p i ei eksponentialfordeling.",
            "The value x with P(X ≤ x) equal to p in an exponential distribution.",
        ],
        &[ex(M, "InversEksponential(0.5, 0.5)")],
    ),
    command(
        Category::Probability,
        &["TFordeling", "StudentT"],
        &[f(M, &["Frihetsgrader", "x"]), f(M, &["Frihetsgrader", "x", "Kumulativ"])],
        ["Students t-fordeling.", "Students t-fordeling.", "Student's t distribution."],
        &[ex(M, "TFordeling(10, 2)")],
    ),
    command(
        Category::Probability,
        &["InversT", "InverseT"],
        &[f(M, &["Frihetsgrader", "p"])],
        [
            "Verdien t der P(T ≤ t) er lik p i en t-fordeling.",
            "Verdien t der P(T ≤ t) er lik p i ei t-fordeling.",
            "The value t with P(T ≤ t) equal to p in a t distribution.",
        ],
        &[ex(M, "InversT(10, 0.975)")],
    ),
    command(
        Category::Probability,
        &["Kjikvadrat", "ChiSquared"],
        &[f(M, &["Frihetsgrader", "x"]), f(M, &["Frihetsgrader", "x", "Kumulativ"])],
        ["Kjikvadratfordeling.", "Kjikvadratfordeling.", "Chi-squared distribution."],
        &[ex(M, "Kjikvadrat(4, 9.49)")],
    ),
    command(
        Category::Probability,
        &["InversKjikvadrat", "InverseChiSquared"],
        &[f(M, &["Frihetsgrader", "p"])],
        [
            "Verdien x der P(X ≤ x) er lik p i en kjikvadratfordeling.",
            "Verdien x der P(X ≤ x) er lik p i ei kjikvadratfordeling.",
            "The value x with P(X ≤ x) equal to p in a chi-squared distribution.",
        ],
        &[ex(M, "InversKjikvadrat(4, 0.95)")],
    ),
    // Geometri.
    command(
        Category::Geometry,
        &["Midtpunkt", "Midpoint"],
        &[f(A, &["Punkt", "Punkt"]), f(A, &["Objekt"])],
        [
            "Midtpunktet mellom to punkter eller på et linjestykke, eller sentrum i en sirkel.",
            "Midtpunktet mellom to punkt eller på eit linjestykke, eller sentrum i ein sirkel.",
            "The midpoint of two points or of a segment, or the centre of a circle.",
        ],
        &[
            with(AB, "Midtpunkt(A, B)"),
            with(CIRCLE, "Midtpunkt(c)"),
            with(&[], "Midtpunkt((1, 1), (3, 5))"),
        ],
    ),
    command(
        Category::Geometry,
        &["Sentrum", "Center"],
        &[f(A, &["Sirkel"]), f(A, &["Kjeglesnitt"])],
        [
            "Sentrum i en sirkel, ellipse eller hyperbel.",
            "Sentrum i ein sirkel, ellipse eller hyperbel.",
            "The centre of a circle, ellipse or hyperbola.",
        ],
        &[with(CIRCLE, "Sentrum(c)"), with(ELLIPSE, "Sentrum(k)")],
    ),
    command(
        Category::Geometry,
        &["Linje", "Line"],
        &[f(A, &["Punkt", "Punkt"]), f(A, &["Punkt", "Retning"])],
        [
            "Linjen gjennom to punkter. I rommet kan retningen være en vektor eller en linje.",
            "Linja gjennom to punkt. I rommet kan retninga vere ein vektor eller ei linje.",
            "The line through two points. In space the direction may be a vector or a line.",
        ],
        &[with(AB, "Linje(A, B)"), with(&[], "Linje((0, 2), (1, 2))")],
    ),
    command(
        Category::Geometry,
        &["Linjestykke", "Segment"],
        &[f(A, &["Punkt", "Punkt"])],
        [
            "Linjestykket mellom to punkter.",
            "Linjestykket mellom to punkt.",
            "The segment between two points.",
        ],
        &[with(AB, "Linjestykke(A, B)")],
    ),
    command(
        Category::Geometry,
        &["Stråle", "Ray"],
        &[f(A, &["Startpunkt", "Punkt"])],
        [
            "Strålen fra et startpunkt gjennom et annet punkt.",
            "Strålen frå eit startpunkt gjennom eit anna punkt.",
            "The ray from a start point through another point.",
        ],
        &[with(AB, "Stråle(A, B)")],
    ),
    command(
        Category::Geometry,
        &["Vektor", "Vector"],
        &[f(A, &["Startpunkt", "Endepunkt"]), f(A, &["Punkt"]), f(A, &["x", "y", "z"])],
        [
            "Vektoren fra ett punkt til et annet. I rommet gir ett punkt eller tre tall vektoren fra origo; (1, 2, 3) alene er et punkt.",
            "Vektoren frå eitt punkt til eit anna. I rommet gir eitt punkt eller tre tal vektoren frå origo; (1, 2, 3) åleine er eit punkt.",
            "The vector from one point to another. In space one point or three numbers give the vector from the origin; (1, 2, 3) alone is a point.",
        ],
        &[with(AB, "Vektor(A, B)"), ex(A, "Vektor((1, 2, 3))"), ex(A, "Vektor(1, 2, 3)")],
    ),
    command(
        Category::Geometry,
        &["Parallell", "Parallel"],
        &[f(A, &["Linje", "Punkt"])],
        [
            "Linjen gjennom et punkt som er parallell med en gitt linje.",
            "Linja gjennom eit punkt som er parallell med ei gitt linje.",
            "The line through a point parallel to a given line.",
        ],
        &[with(LINE_P, "Parallell(g, P)")],
    ),
    command(
        Category::Geometry,
        &["Vinkelrett", "Perpendicular", "Normal"],
        &[f(A, &["Linje", "Punkt"]), f(A, &["Punkt", "Plan"])],
        [
            "Linjen gjennom et punkt som står vinkelrett på en linje eller et plan (normalen). Normal(g, P) betyr det samme; Normal med tall er normalfordelingen.",
            "Linja gjennom eit punkt som står vinkelrett på ei linje eller eit plan (normalen). Normal(g, P) tyder det same; Normal med tal er normalfordelinga.",
            "The line through a point perpendicular to a line or a plane. Normal(g, P) means the same; Normal with numbers is the normal distribution.",
        ],
        &[with(LINE_P, "Vinkelrett(g, P)")],
    ),
    command(
        Category::Geometry,
        &["Midtnormal", "PerpendicularBisector"],
        &[f(A, &["Punkt", "Punkt"]), f(A, &["Linjestykke"])],
        [
            "Linjen som står midt på og vinkelrett på avstanden mellom to punkter.",
            "Linja som står midt på og vinkelrett på avstanden mellom to punkt.",
            "The line that cuts the distance between two points in half at a right angle.",
        ],
        &[with(AB, "Midtnormal(A, B)")],
    ),
    command(
        Category::Geometry,
        &["Halveringslinje", "AngleBisector"],
        &[f(A, &["Punkt", "Toppunkt", "Punkt"]), f(A, &["Linje", "Linje"])],
        [
            "Linjen som deler en vinkel i to like store deler.",
            "Linja som deler ein vinkel i to like store delar.",
            "The line that divides an angle into two equal parts.",
        ],
        &[with(ABC, "Halveringslinje(B, A, C)")],
    ),
    command(
        Category::Geometry,
        &["Sirkel", "Circle"],
        &[
            f(A, &["Sentrum", "Radius"]),
            f(A, &["Sentrum", "Punkt"]),
            f(A, &["Punkt", "Punkt", "Punkt"]),
        ],
        [
            "En sirkel gitt ved sentrum og radius, sentrum og et punkt, eller tre punkter.",
            "Ein sirkel gitt ved sentrum og radius, sentrum og eit punkt, eller tre punkt.",
            "A circle given by centre and radius, centre and a point, or three points.",
        ],
        &[
            with(&["M = (0, 0)"], "Sirkel(M, 2)"),
            with(ABC, "Sirkel(A, B, C)"),
            with(&[], "Sirkel((0, 0), 3)"),
        ],
    ),
    command(
        Category::Geometry,
        &["Mangekant", "Polygon"],
        &[f(A, &["Punkt", "Punkt", "Punkt", "…"])],
        [
            "Mangekanten med hjørner i de gitte punktene.",
            "Mangekanten med hjørne i dei gitte punkta.",
            "The polygon with vertices at the given points.",
        ],
        &[with(ABC, "Mangekant(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["RegulærMangekant", "RegularPolygon"],
        &[f(A, &["Punkt", "Punkt", "Antall hjørner"])],
        [
            "En regulær mangekant med en gitt side.",
            "Ein regulær mangekant med ei gitt side.",
            "A regular polygon with a given side.",
        ],
        &[with(AB, "RegulærMangekant(A, B, 6)")],
    ),
    command(
        Category::Geometry,
        &["Hjørne", "Vertex"],
        &[f(A, &["Mangekant", "Nummer"])],
        [
            "Hjørne nummer n i en mangekant. Vertex virker også på kjeglesnitt, som KjeglesnittToppunkt.",
            "Hjørne nummer n i ein mangekant. Vertex verkar òg på kjeglesnitt, som KjeglesnittToppunkt.",
            "Vertex number n of a polygon, or the vertices of a conic.",
        ],
        &[with(TRIANGLE, "Hjørne(poly, 2)")],
    ),
    command(
        Category::Geometry,
        &["Ellipse"],
        &[
            f(A, &["Brennpunkt", "Brennpunkt", "Stor halvakse"]),
            f(A, &["Brennpunkt", "Brennpunkt", "Punkt"]),
        ],
        [
            "Ellipsen med to brennpunkter og en stor halvakse, eller gjennom et punkt.",
            "Ellipsen med to brennpunkt og ei stor halvakse, eller gjennom eit punkt.",
            "The ellipse with two foci and a semi-major axis, or through a point.",
        ],
        &[with(FOCI, "Ellipse(F, G, P)"), with(FOCI, "Ellipse(F, G, 5)")],
    ),
    command(
        Category::Geometry,
        &["Hyperbel", "Hyperbola"],
        &[
            f(A, &["Brennpunkt", "Brennpunkt", "Halv hovedakse"]),
            f(A, &["Brennpunkt", "Brennpunkt", "Punkt"]),
        ],
        [
            "Hyperbelen med to brennpunkter og en halv hovedakse, eller gjennom et punkt.",
            "Hyperbelen med to brennpunkt og ei halv hovudakse, eller gjennom eit punkt.",
            "The hyperbola with two foci and a semi-transverse axis, or through a point.",
        ],
        &[with(FOCI_RIGHT, "Hyperbel(F, G, P)"), with(FOCI, "Hyperbel(F, G, 2)")],
    ),
    command(
        Category::Geometry,
        &["Parabel", "Parabola"],
        &[f(A, &["Brennpunkt", "Styrelinje"])],
        [
            "Parabelen med gitt brennpunkt og styrelinje.",
            "Parabelen med gitt brennpunkt og styrelinje.",
            "The parabola with a given focus and directrix.",
        ],
        &[with(FOCUS_LINE, "Parabel(F, d)"), with(&[], "Parabel((1, 4), y = 2)")],
    ),
    command(
        Category::Geometry,
        &["Kjeglesnitt", "Conic"],
        &[f(A, &["Punkt", "Punkt", "Punkt", "Punkt", "Punkt"])],
        [
            "Kjeglesnittet gjennom fem punkter.",
            "Kjeglesnittet gjennom fem punkt.",
            "The conic through five points.",
        ],
        &[with(FIVE, "Kjeglesnitt(A, B, C, D, P)")],
    ),
    command(
        Category::Geometry,
        &["Brennpunkt", "Focus"],
        &[f(A, &["Kjeglesnitt"]), f(A, &["Kjeglesnitt", "Nummer"])],
        [
            "Brennpunktene til et kjeglesnitt.",
            "Brennpunkta til eit kjeglesnitt.",
            "The foci of a conic.",
        ],
        &[with(ELLIPSE, "Brennpunkt(k)")],
    ),
    command(
        Category::Geometry,
        &["KjeglesnittToppunkt", "Vertex"],
        &[f(A, &["Kjeglesnitt"]), f(A, &["Kjeglesnitt", "Nummer"])],
        [
            "Toppunktene til et kjeglesnitt. På engelsk heter kommandoen Vertex. Den gamle skrivemåten Toppunkt(k) virker fortsatt, men Toppunkt av en funksjon finner funksjonens toppunkt.",
            "Toppunkta til eit kjeglesnitt. På engelsk heiter kommandoen Vertex. Den gamle skrivemåten Toppunkt(k) verkar framleis, men Toppunkt av ein funksjon finn toppunktet til funksjonen.",
            "The vertices of a conic.",
        ],
        &[with(ELLIPSE, "KjeglesnittToppunkt(k)")],
    ),
    command(
        Category::Geometry,
        &["Asymptote"],
        &[f(A, &["Hyperbel"]), f(A, &["Hyperbel", "Nummer"])],
        [
            "Asymptotene til en hyperbel.",
            "Asymptotane til ein hyperbel.",
            "The asymptotes of a hyperbola.",
        ],
        &[with(HYPERBOLA, "Asymptote(h)")],
    ),
    command(
        Category::Geometry,
        &["Styrelinje", "Directrix"],
        &[f(A, &["Kjeglesnitt"]), f(A, &["Kjeglesnitt", "Nummer"])],
        [
            "Styrelinjene til en ellipse, hyperbel eller parabel.",
            "Styrelinjene til ein ellipse, hyperbel eller parabel.",
            "The directrices of an ellipse, hyperbola or parabola.",
        ],
        &[with(ELLIPSE, "Styrelinje(k)")],
    ),
    command(
        Category::Geometry,
        &["Akse", "Axes", "Axis"],
        &[f(A, &["Kjeglesnitt"]), f(A, &["Kjeglesnitt", "Nummer"])],
        [
            "Symmetriaksene til et kjeglesnitt, hovedaksen først.",
            "Symmetriaksane til eit kjeglesnitt, hovudaksen først.",
            "The axes of symmetry of a conic, the major axis first.",
        ],
        &[with(ELLIPSE, "Akse(k)")],
    ),
    command(
        Category::Geometry,
        &["Eksentrisitet", "Eccentricity"],
        &[f(A, &["Kjeglesnitt"])],
        [
            "Eksentrisiteten til et kjeglesnitt.",
            "Eksentrisiteten til eit kjeglesnitt.",
            "The eccentricity of a conic.",
        ],
        &[with(ELLIPSE, "Eksentrisitet(k)")],
    ),
    command(
        Category::Geometry,
        &["Polarlinje", "Polar"],
        &[f(A, &["Punkt", "Kjeglesnitt"])],
        [
            "Polarlinjen til et punkt med hensyn på et kjeglesnitt.",
            "Polarlinja til eit punkt med omsyn på eit kjeglesnitt.",
            "The polar line of a point with respect to a conic.",
        ],
        &[with(POLE, "Polarlinje(P, k)")],
    ),
    command(
        Category::Geometry,
        &["PunktPå", "PointOn"],
        &[f(A, &["Objekt", "Parameter"])],
        [
            "Et punkt som ligger på en linje, sirkel eller graf og kan dras langs den.",
            "Eit punkt som ligg på ei linje, sirkel eller graf og kan dragast langs henne.",
            "A point on a line, circle or graph that can be dragged along it.",
        ],
        &[with(CIRCLE, "PunktPå(c, 0.5)")],
    ),
    command(
        Category::Geometry,
        &["PunktIAvstand", "PointAtDistance"],
        &[f(A, &["Punkt", "Avstand", "Retning i radianer"])],
        [
            "Et punkt i en gitt avstand og retning fra et annet punkt.",
            "Eit punkt i ein gitt avstand og retning frå eit anna punkt.",
            "A point at a given distance and direction from another point.",
        ],
        &[with(AB, "PunktIAvstand(A, 3, 1.57)")],
    ),
    command(
        Category::Geometry,
        &["Skjæring", "Intersect"],
        &[f(A, &["Objekt", "Objekt"]), f(A, &["Objekt", "Objekt", "Nummer"])],
        [
            "Skjæringspunktene eller skjæringslinjen mellom to objekter, i planet eller rommet. Argumentene kan skrives rett inn, som likninger eller andre kommandoer.",
            "Skjeringspunkta eller skjeringslinja mellom to objekt, i planet eller rommet. Argumenta kan skrivast rett inn, som likningar eller andre kommandoar.",
            "The intersection points or line of two objects, in the plane or in space. The arguments may be written in place, as equations or other commands.",
        ],
        &[
            with(TWO_GRAPHS, "Skjæring(f, g)"),
            with(&["k: x^2/16 + y^2/4 = 1"], "Skjæring(k, Linje((0, 1), (2, 2)))"),
            with(SPACE3, "Skjæring(Plan(B, C, D), Linje(A, (1, 1, 1)))"),
        ],
    ),
    command(
        Category::Geometry,
        &["Speil", "Reflect"],
        &[f(A, &["Objekt", "Speil"])],
        [
            "Speiler et objekt om en linje eller et punkt.",
            "Speglar eit objekt om ei linje eller eit punkt.",
            "Reflects an object in a line or a point.",
        ],
        &[with(LINE_P, "Speil(P, g)")],
    ),
    command(
        Category::Geometry,
        &["Roter", "Rotate"],
        &[f(A, &["Objekt", "Sentrum", "Vinkel"])],
        [
            "Dreier et objekt en vinkel om et punkt.",
            "Dreier eit objekt ein vinkel om eit punkt.",
            "Rotates an object by an angle about a point.",
        ],
        &[with(AB, "Roter(B, A, 90°)")],
    ),
    command(
        Category::Geometry,
        &["Forskyv", "Translate"],
        &[f(A, &["Objekt", "Vektor"])],
        [
            "Parallellforskyver et objekt med en vektor.",
            "Parallellforskyver eit objekt med ein vektor.",
            "Translates an object by a vector.",
        ],
        &[with(&["A = (0, 0)", "B = (2, 1)", "u = Vektor(A, B)", "P = (1, 3)"], "Forskyv(P, u)")],
    ),
    command(
        Category::Geometry,
        &["Skaler", "Dilate"],
        &[f(A, &["Objekt", "Sentrum", "Faktor"])],
        [
            "Forstørrer eller forminsker et objekt ut fra et punkt.",
            "Forstørrar eller forminskar eit objekt ut frå eit punkt.",
            "Enlarges or shrinks an object from a point.",
        ],
        &[with(AB, "Skaler(B, A, 2)")],
    ),
    command(
        Category::Geometry,
        &["Avstand", "Distance"],
        &[f(M, &["Objekt", "Objekt"])],
        [
            "Avstanden mellom to punkter, eller fra et punkt til en linje eller et plan.",
            "Avstanden mellom to punkt, eller frå eit punkt til ei linje eller eit plan.",
            "The distance between two points, or from a point to a line or plane.",
        ],
        &[measure(AB, "Avstand(A, B)")],
    ),
    command(
        Category::Geometry,
        &["Vinkel", "Angle"],
        &[
            f(M, &["Punkt", "Toppunkt", "Punkt"]),
            f(A, &["Vektor", "Vektor"]),
        ],
        [
            "Vinkelen med toppunkt i det midterste punktet, eller vinkelen mellom to vektorer.",
            "Vinkelen med toppunkt i det midtarste punktet, eller vinkelen mellom to vektorar.",
            "The angle with its vertex at the middle point, or the angle between two vectors.",
        ],
        &[measure(ABC, "Vinkel(B, A, C)"), with(&["u = Vektor((1, 0))", "v = Vektor((1, 1))"], "Vinkel(u, v)")],
    ),
    command(
        Category::Geometry,
        &["Areal", "Area"],
        &[f(M, &["Figur"])],
        [
            "Arealet til en mangekant eller sirkel.",
            "Arealet til ein mangekant eller sirkel.",
            "The area of a polygon or circle.",
        ],
        &[measure(TRIANGLE, "Areal(poly)")],
    ),
    command(
        Category::Geometry,
        &["Omkrets", "Perimeter"],
        &[f(M, &["Figur"])],
        [
            "Omkretsen til en mangekant eller sirkel.",
            "Omkrinsen til ein mangekant eller sirkel.",
            "The perimeter of a polygon or circle.",
        ],
        &[measure(TRIANGLE, "Omkrets(poly)")],
    ),
    command(
        Category::Geometry,
        &["Lengde", "Length"],
        &[f(M, &["Linjestykke"])],
        [
            "Lengden av et linjestykke eller en vektor. Antall ledd i en liste heter Antall.",
            "Lengda av eit linjestykke eller ein vektor. Talet på ledd i ei liste heiter Antall.",
            "The length of a segment or vector. The number of items in a list is Count.",
        ],
        &[measure(&["A = (0, 0)", "B = (3, 4)", "s = Linjestykke(A, B)"], "Lengde(s)")],
    ),
    command(
        Category::Geometry,
        &["Radius"],
        &[f(M, &["Sirkel"])],
        ["Radien i en sirkel.", "Radien i ein sirkel.", "The radius of a circle."],
        &[measure(CIRCLE, "Radius(c)")],
    ),
    command(
        Category::Geometry,
        &["Stigning", "Slope"],
        &[f(M, &["Linje"])],
        ["Stigningstallet til en linje.", "Stigningstalet til ei linje.", "The slope of a line."],
        &[measure(LINE_P, "Stigning(g)")],
    ),
    function(
        Category::Geometry,
        &["x"],
        &[f(M, &["Punkt"])],
        [
            "x-koordinaten til et punkt eller en vektor.",
            "x-koordinaten til eit punkt eller ein vektor.",
            "The x coordinate of a point or vector.",
        ],
        &[measure(AB, "x(B)")],
    ),
    function(
        Category::Geometry,
        &["y"],
        &[f(M, &["Punkt"])],
        [
            "y-koordinaten til et punkt eller en vektor.",
            "y-koordinaten til eit punkt eller ein vektor.",
            "The y coordinate of a point or vector.",
        ],
        &[measure(AB, "y(B)")],
    ),
    // 3D.
    function(
        Category::Space,
        &["z"],
        &[f(M, &["Punkt"])],
        [
            "z-koordinaten til et punkt eller en vektor i rommet.",
            "z-koordinaten til eit punkt eller ein vektor i rommet.",
            "The z coordinate of a point or vector in space.",
        ],
        &[measure(&["P = (1, 2, 3)"], "z(P)")],
    ),
    command(
        Category::Space,
        &["Plan", "Plane"],
        &[f(A, &["Punkt", "Punkt", "Punkt"]), f(A, &["Punkt", "Normal eller retning"])],
        [
            "Planet gjennom tre punkter, eller gjennom et punkt med en gitt normalvektor, linje eller parallelt plan.",
            "Planet gjennom tre punkt, eller gjennom eit punkt med ein gitt normalvektor, linje eller parallelt plan.",
            "The plane through three points, or through a point with a given normal vector, line or parallel plane.",
        ],
        &[with(SPACE3, "Plan(B, C, D)")],
    ),
    command(
        Category::Space,
        &["Kule", "Sphere"],
        &[f(A, &["Sentrum", "Radius"]), f(A, &["Sentrum", "Punkt"])],
        [
            "Kuleflaten med gitt sentrum og radius eller punkt.",
            "Kuleflata med gitt sentrum og radius eller punkt.",
            "The sphere with a given centre and radius or point.",
        ],
        &[with(&["M = (0, 0, 1)"], "Kule(M, 2)")],
    ),
    command(
        Category::Space,
        &["Prisme", "Prism"],
        &[f(A, &["Grunnflate", "Høyde"]), f(A, &["Grunnflate", "Toppunkt"])],
        [
            "Et prisme med en mangekant som grunnflate.",
            "Eit prisme med ein mangekant som grunnflate.",
            "A prism with a polygon as its base.",
        ],
        &[with(BASE3, "Prisme(grunnflate, 4)")],
    ),
    command(
        Category::Space,
        &["Pyramide", "Pyramid"],
        &[f(A, &["Grunnflate", "Høyde"]), f(A, &["Grunnflate", "Toppunkt"])],
        [
            "En pyramide med en mangekant som grunnflate.",
            "Ein pyramide med ein mangekant som grunnflate.",
            "A pyramid with a polygon as its base.",
        ],
        &[with(BASE3, "Pyramide(grunnflate, 4)")],
    ),
    command(
        Category::Space,
        &["Kube", "Cube"],
        &[f(A, &["Sentrum", "Sidekant"]), f(A, &["Punkt", "Punkt"])],
        [
            "En terning gitt ved sentrum og sidekant, eller ved en sidekant.",
            "Ein terning gitt ved sentrum og sidekant, eller ved ein sidekant.",
            "A cube given by its centre and edge length, or by one edge.",
        ],
        &[with(&["M = (0, 0, 0)"], "Kube(M, 2)")],
    ),
    command(
        Category::Space,
        &["Tetraeder", "Tetrahedron"],
        &[f(A, &["Sentrum", "Sidekant"]), f(A, &["Punkt", "Punkt"])],
        [
            "Et regulært tetraeder med fire trekantede sideflater.",
            "Eit regulært tetraeder med fire trekanta sideflater.",
            "A regular tetrahedron with four triangular faces.",
        ],
        &[with(&["M = (0, 0, 0)"], "Tetraeder(M, 2)")],
    ),
    command(
        Category::Space,
        &["Oktaeder", "Octahedron"],
        &[f(A, &["Sentrum", "Sidekant"]), f(A, &["Punkt", "Punkt"])],
        [
            "Et regulært oktaeder med åtte trekantede sideflater.",
            "Eit regulært oktaeder med åtte trekanta sideflater.",
            "A regular octahedron with eight triangular faces.",
        ],
        &[with(&["M = (0, 0, 0)"], "Oktaeder(M, 2)")],
    ),
    command(
        Category::Space,
        &["Dodekaeder", "Dodecahedron"],
        &[f(A, &["Sentrum", "Sidekant"]), f(A, &["Punkt", "Punkt"])],
        [
            "Et regulært dodekaeder med tolv femkantede sideflater.",
            "Eit regulært dodekaeder med tolv femkanta sideflater.",
            "A regular dodecahedron with twelve pentagonal faces.",
        ],
        &[with(&["M = (0, 0, 0)"], "Dodekaeder(M, 2)")],
    ),
    command(
        Category::Space,
        &["Ikosaeder", "Icosahedron"],
        &[f(A, &["Sentrum", "Sidekant"]), f(A, &["Punkt", "Punkt"])],
        [
            "Et regulært ikosaeder med tjue trekantede sideflater.",
            "Eit regulært ikosaeder med tjue trekanta sideflater.",
            "A regular icosahedron with twenty triangular faces.",
        ],
        &[with(&["M = (0, 0, 0)"], "Ikosaeder(M, 2)")],
    ),
    command(
        Category::Space,
        &["Sylinder", "Cylinder"],
        &[f(A, &["Punkt", "Punkt", "Radius"]), f(A, &["Sirkel", "Høyde"])],
        [
            "En sylinder mellom to punkter, eller reist opp fra en sirkel.",
            "Ein sylinder mellom to punkt, eller reist opp frå ein sirkel.",
            "A cylinder between two points, or raised from a circle.",
        ],
        &[with(&["A = (0, 0, 0)", "B = (0, 0, 3)"], "Sylinder(A, B, 1)")],
    ),
    command(
        Category::Space,
        &["Kjegle", "Cone"],
        &[f(A, &["Punkt", "Toppunkt", "Radius"]), f(A, &["Sirkel", "Høyde"])],
        [
            "En kjegle med grunnflate og toppunkt, eller reist opp fra en sirkel.",
            "Ei kjegle med grunnflate og toppunkt, eller reist opp frå ein sirkel.",
            "A cone with a base and an apex, or raised from a circle.",
        ],
        &[with(&["A = (0, 0, 0)", "B = (0, 0, 3)"], "Kjegle(A, B, 1)")],
    ),
    command(
        Category::Space,
        &["Flate", "Surface"],
        &[f(A, &["x(u,v)", "y(u,v)", "z(u,v)", "u", "Fra", "Til", "v", "Fra", "Til"])],
        [
            "En parameterflate i rommet med to parametre.",
            "Ei parameterflate i rommet med to parametrar.",
            "A parametric surface in space with two parameters.",
        ],
        &[ex(A, "Flate(u cos(v), u sin(v), u, u, 0, 2, v, 0, 2pi)")],
    ),
    command(
        Category::Space,
        &["Volum", "Volume"],
        &[f(M, &["Legeme"])],
        [
            "Volumet til et romlegeme eller en kule.",
            "Volumet til ein romlekam eller ei kule.",
            "The volume of a solid or sphere.",
        ],
        &[measure(SOLID, "Volum(terning)")],
    ),
    command(
        Category::Space,
        &["Overflate", "SurfaceArea"],
        &[f(M, &["Legeme"])],
        [
            "Arealet av overflaten til et romlegeme eller en kule.",
            "Arealet av overflata til ein romlekam eller ei kule.",
            "The surface area of a solid or sphere.",
        ],
        &[measure(SOLID, "Overflate(terning)")],
    ),
    command(
        Category::Geometry,
        &["GeometriskSted", "Locus"],
        &[f(A, &["Avhengig punkt", "Punkt på objekt eller glider"])],
        [
            "Banen til et avhengig punkt mens et punkt på et objekt går langs objektet, eller en glider går mellom grensene.",
            "Bana til eit avhengig punkt medan eit punkt på eit objekt går langs objektet, eller ein glidar går mellom grensene.",
            "The path of a dependent point while a point on an object moves along it, or a slider moves between its bounds.",
        ],
        &[
            with(LOCUS_CIRCLE, "GeometriskSted(M, A)"),
            with(&["a = 1", "P = (a, a^2)"], "GeometriskSted(P, a)"),
        ],
    ),
    command(
        Category::Geometry,
        &["Farge", "SetColor"],
        &[
            f(A, &["Objekt", "\"Farge\""]),
            f(A, &["Objekt", "Fargetone"]),
            f(A, &["Objekt", "Rødt", "Grønt", "Blått"]),
        ],
        [
            "Farger et objekt med et fargenavn eller #rrggbb. Tall fra 0 til 1 gir en dynamisk farge som følger objektene de bygger på.",
            "Fargar eit objekt med eit fargenamn eller #rrggbb. Tal frå 0 til 1 gjev ein dynamisk farge som følgjer objekta dei byggjer på.",
            "Colours an object with a colour name or #rrggbb. Numbers from 0 to 1 give a dynamic colour that follows the objects they use.",
        ],
        &[with(AB, "Farge(A, \"rød\")"), with(&["a = 0.5", "A = (0, 0)"], "Farge(A, a, 0, 1 - a)")],
    ),
    command(
        Category::Geometry,
        &["Vis", "Show"],
        &[f(A, &["Objekt"]), f(A, &["Objekt", "Objekt", MORE])],
        ["Viser skjulte objekter.", "Viser skjulte objekt.", "Shows hidden objects."],
        &[with(AB, "Vis(A, B)")],
    ),
    command(
        Category::Geometry,
        &["Skjul", "Hide"],
        &[f(A, &["Objekt"]), f(A, &["Objekt", "Objekt", MORE])],
        [
            "Skjuler objekter uten å slette dem.",
            "Skjuler objekt utan å slette dei.",
            "Hides objects without deleting them.",
        ],
        &[with(AB, "Skjul(A)")],
    ),
    command(
        Category::Geometry,
        &["SettVerdi", "SetValue"],
        &[f(A, &["Glider eller fritt punkt", "Verdi"])],
        [
            "Setter verdien til en glider, eller flytter et fritt punkt.",
            "Set verdien til ein glidar, eller flyttar eit fritt punkt.",
            "Sets the value of a slider, or moves a free point.",
        ],
        &[with(&["a = 1"], "SettVerdi(a, 3)"), with(AB, "SettVerdi(A, (1, 1))")],
    ),
    // Trekanten, buer og passer.
    command(
        Category::Geometry,
        &["Tyngdepunkt", "Centroid"],
        &[f(A, &["Punkt", "Punkt", "Punkt"]), f(A, &["Mangekant"])],
        ["Tyngdepunktet i en trekant eller mangekant.", "Tyngdepunktet i ein trekant eller mangekant.", "The centroid of a triangle or polygon."],
        &[with(ABC, "Tyngdepunkt(A, B, C)"), with(TRIANGLE, "Tyngdepunkt(poly)")],
    ),
    command(
        Category::Geometry,
        &["Medianlinje", "TriangleMedian"],
        &[f(A, &["Hjørne", "Punkt", "Punkt"])],
        ["Medianen i en trekant: linjestykket fra det første hjørnet til midten av motstående side.", "Medianen i ein trekant: linjestykket frå det første hjørnet til midten av motståande side.", "The median of a triangle: the segment from the first corner to the middle of the opposite side."],
        &[with(ABC, "Medianlinje(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["Omsenter", "Circumcenter"],
        &[f(A, &["Punkt", "Punkt", "Punkt"])],
        ["Sentrum i den omskrevne sirkelen til trekanten.", "Sentrum i den omskrivne sirkelen til trekanten.", "The centre of the circumscribed circle of the triangle."],
        &[with(ABC, "Omsenter(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["Innsenter", "Incenter"],
        &[f(A, &["Punkt", "Punkt", "Punkt"])],
        ["Sentrum i den innskrevne sirkelen til trekanten.", "Sentrum i den innskrivne sirkelen til trekanten.", "The centre of the inscribed circle of the triangle."],
        &[with(ABC, "Innsenter(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["InnskrevetSirkel", "Incircle"],
        &[f(A, &["Punkt", "Punkt", "Punkt"])],
        ["Den innskrevne sirkelen i trekanten.", "Den innskrivne sirkelen i trekanten.", "The inscribed circle of the triangle."],
        &[with(ABC, "InnskrevetSirkel(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["OmskrevetSirkel", "Circumcircle"],
        &[f(A, &["Punkt", "Punkt", "Punkt"])],
        ["Den omskrevne sirkelen gjennom hjørnene i trekanten.", "Den omskrivne sirkelen gjennom hjørna i trekanten.", "The circle through the corners of the triangle."],
        &[with(ABC, "OmskrevetSirkel(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["Sirkelbue", "CircularArc"],
        &[f(A, &["Sentrum", "Startpunkt", "Retning"])],
        ["Buen med sentrum i det første punktet, fra det andre mot klokka til retningen mot det tredje.", "Bogen med sentrum i det første punktet, frå det andre mot klokka til retninga mot det tredje.", "The arc centred at the first point, from the second counterclockwise to the direction of the third."],
        &[with(ABC, "Sirkelbue(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["Sektor", "CircularSector"],
        &[f(A, &["Sentrum", "Startpunkt", "Retning"])],
        ["Sirkelsektoren med sentrum i det første punktet, fra det andre mot klokka til retningen mot det tredje.", "Sirkelsektoren med sentrum i det første punktet, frå det andre mot klokka til retninga mot det tredje.", "The circular sector centred at the first point, from the second counterclockwise to the direction of the third."],
        &[with(ABC, "Sektor(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["BueGjennom", "CircumcircularArc"],
        &[f(A, &["Punkt", "Punkt", "Punkt"])],
        ["Sirkelbuen fra det første punktet gjennom det andre til det tredje.", "Sirkelbogen frå det første punktet gjennom det andre til det tredje.", "The circular arc from the first point through the second to the third."],
        &[with(ABC, "BueGjennom(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["SektorGjennom", "CircumcircularSector"],
        &[f(A, &["Punkt", "Punkt", "Punkt"])],
        ["Sektoren med buen fra det første punktet gjennom det andre til det tredje.", "Sektoren med bogen frå det første punktet gjennom det andre til det tredje.", "The sector whose arc runs from the first point through the second to the third."],
        &[with(ABC, "SektorGjennom(A, B, C)")],
    ),
    command(
        Category::Geometry,
        &["Halvsirkel", "Semicircle"],
        &[f(A, &["Punkt", "Punkt"])],
        ["Halvsirkelen over linjestykket mellom to punkter.", "Halvsirkelen over linjestykket mellom to punkt.", "The semicircle on the segment between two points."],
        &[with(AB, "Halvsirkel(A, B)")],
    ),
    command(
        Category::Geometry,
        &["Passer", "Compass"],
        &[f(A, &["Linjestykke", "Sentrum"]), f(A, &["Punkt", "Punkt", "Sentrum"])],
        ["Sirkelen om et sentrum med lengden til et linjestykke, eller avstanden mellom to punkter, som radius.", "Sirkelen om eit sentrum med lengda til eit linjestykke, eller avstanden mellom to punkt, som radius.", "The circle about a centre whose radius is the length of a segment, or the distance between two points."],
        &[with(ABC, "Passer(A, B, C)"), with(&["A = (0, 0)", "B = (3, 0)", "s = Linjestykke(A, B)", "M = (1, 2)"], "Passer(s, M)")],
    ),
    // Tekst.
    command(
        Category::Text,
        &["Tekst", "Text"],
        &[f(A, &["\"Tekst\"", "Punkt"])],
        [
            "En tekst i grafikkfeltet, plassert i et punkt. %navn eller %Areal(t) i teksten viser verdien.",
            "Ein tekst i grafikkfeltet, plassert i eit punkt. %namn eller %Areal(t) i teksten viser verdien.",
            "A text in the graphics view, placed at a point. %name or %Area(t) in the text shows the value.",
        ],
        &[
            ex(A, "Tekst(\"Toppunkt\", (1, 2))"),
            with(TRIANGLE, "Tekst(\"Areal = %Areal(poly)\", (1, 2))"),
        ],
    ),
    command(
        Category::Text,
        &["LaTeX"],
        &[f(A, &["\"Formel\"", "Punkt"])],
        [
            "En formel skrevet med LaTeX i grafikkfeltet.",
            "Ein formel skriven med LaTeX i grafikkfeltet.",
            "A formula written in LaTeX in the graphics view.",
        ],
        &[ex(A, "LaTeX(\"x^2 + y^2\", (1, 2))")],
    ),
    command(
        Category::Algebra,
        &["Determinant"],
        &[f(C | K, signature::MATRIX)],
        [
            "Determinanten til en kvadratisk matrise, skrevet [[1, 2], [3, 4]].",
            "Determinanten til ei kvadratisk matrise, skriven [[1, 2], [3, 4]].",
            "The determinant of a square matrix, written [[1, 2], [3, 4]].",
        ],
        &[ex(C | K, "Determinant([[1, 2], [3, 4]])")],
    ),
    command(
        Category::Algebra,
        &["Invers", "Inverse"],
        &[f(C | K, signature::MATRIX)],
        [
            "Den inverse matrisen. Singulære matriser har ingen invers.",
            "Den inverse matrisa. Singulære matriser har ingen invers.",
            "The inverse matrix. Singular matrices have none.",
        ],
        &[ex(C | K, "Invers([[1, 2], [3, 4]])")],
    ),
    command(
        Category::Algebra,
        &["Transponer", "Transpose"],
        &[f(C | K, signature::MATRIX)],
        [
            "Bytter rader og kolonner i en matrise.",
            "Byter rader og kolonnar i ei matrise.",
            "Swaps the rows and columns of a matrix.",
        ],
        &[ex(C | K, "Transponer([[1, 2, 3], [4, 5, 6]])")],
    ),
    command(
        Category::Algebra,
        &["Rang", "Rank"],
        &[f(C | K, signature::MATRIX)],
        [
            "Rangen til en matrise: antall lineært uavhengige rader.",
            "Rangen til ei matrise: talet på lineært uavhengige rader.",
            "The rank of a matrix: the number of linearly independent rows.",
        ],
        &[ex(C | K, "Rang([[1, 2], [2, 4]])")],
    ),
    command(
        Category::Algebra,
        &["Trappeform", "ReducedRowEchelon"],
        &[f(C | K, signature::MATRIX)],
        [
            "Redusert trappeform med Gauss–Jordan. Løs(matrise) løser systemet med denne totalmatrisen.",
            "Redusert trappeform med Gauss–Jordan. Løs(matrise) løyser systemet med denne totalmatrisa.",
            "Reduced row echelon form by Gauss–Jordan. Solve(matrix) solves the system with this augmented matrix.",
        ],
        &[ex(C | K, "Trappeform([[1, 1, 3], [1, -1, 1]])"), ex(C | K, "Løs([[1, 2], [3, 4]] x = [[5], [11]]; x)")],
    )
    .hidden(&["RREF", "ReducedRowEchelonForm"]),
    command(
        Category::Algebra,
        &["Identitet", "Identity"],
        &[f(C | K, signature::NUMBER)],
        [
            "Identitetsmatrisen med n rader og kolonner.",
            "Identitetsmatrisa med n rader og kolonnar.",
            "The identity matrix with n rows and columns.",
        ],
        &[ex(C | K, "Identitet(3)")],
    ),
    command(
        Category::Functions,
        &["LøsODE", "SolveODE"],
        &[
            f(C | K, &["Differensiallikning"]),
            f(SYM, signature::ODE),
            f(SYM, &["Differensiallikning", "Betingelse", "Betingelse"]),
        ],
        [
            "Løser en differensiallikning eksakt: separabel eller lineær av første orden, eller lineær av andre orden med konstante koeffisienter. Skriv den deriverte y', y'' eller dy/dx, og gi startverdier som y(0) = 3.",
            "Løyser ei differensiallikning eksakt: separabel eller lineær av første orden, eller lineær av andre orden med konstante koeffisientar. Skriv den deriverte y', y'' eller dy/dx, og gi startverdiar som y(0) = 3.",
            "Solves a differential equation exactly: separable or linear of first order, or linear of second order with constant coefficients. Write the derivative as y', y'' or dy/dx, and give initial values such as y(0) = 3.",
        ],
        &[
            ex(SYM, "LøsODE(y' = 2y, y(0) = 3)"),
            ex(SYM, "LøsODE(y'' + y = 0, y(0) = 0, y'(0) = 1)"),
            ex(C | K, "LøsODE(y' = 0.2 y (1 - y/100))"),
        ],
    )
    .hidden(&["Losode"]),
    command(
        Category::Functions,
        &["NLøsODE", "NSolveODE"],
        &[
            f(A, &["f(x, y)", "x0", "y0"]),
            f(A, &["f(x, y)", "x0", "y0", "Slutt"]),
            f(A, &["f(x, y)", "Punkt"]),
        ],
        [
            "Tegner løsningen av y' = f(x, y) gjennom et startpunkt, regnet ut numerisk (Runge–Kutta). Uten sluttverdi følges kurven begge veier over hele utsnittet. Med sluttverdi blir løsningen en kurve (et sted) som du kan sette punkter på og skjære med andre objekter; punktene er ujevnt fordelt, tettest der kurven krummer.",
            "Teiknar løysinga av y' = f(x, y) gjennom eit startpunkt, rekna ut numerisk (Runge–Kutta). Utan sluttverdi blir kurva følgd begge vegar over heile utsnittet. Med sluttverdi blir løysinga ei kurve (eit stad) du kan setje punkt på og skjere med andre objekt; punkta er ujamt fordelte, tettast der kurva krummar.",
            "Draws the solution of y' = f(x, y) through a starting point, computed numerically (Runge–Kutta). Without an end value the curve is followed both ways across the view. With an end value the solution becomes a curve (a locus) you can put points on and intersect with other objects; its points are unevenly spaced, densest where the curve bends.",
        ],
        &[
            ex(A, "NLøsODE(y' = x - y; 0, 1)"),
            ex(A, "NLøsODE(y' = y (1 - y/5); 0, 1, 10)"),
            with(&["A = (0, 1)"], "NLøsODE(y' = x - y; A)"),
        ],
    ),
    command(
        Category::Functions,
        &["Retningsfelt", "SlopeField"],
        &[f(A, &["f(x, y)"]), f(A, &["f(x, y)", "Antall"])],
        [
            "Tegner retningsfeltet til y' = f(x, y): en kort strek med stigningen f i hvert punkt i et rutenett.",
            "Teiknar retningsfeltet til y' = f(x, y): ein kort strek med stigninga f i kvart punkt i eit rutenett.",
            "Draws the slope field of y' = f(x, y): a short dash with slope f at each point of a grid.",
        ],
        &[ex(A, "Retningsfelt(y' = x - y)"), ex(A, "Retningsfelt(x/y, 15)")],
    ),
    command(
        Category::Functions,
        &["Taylor", "TaylorPolynomial", "Taylorpolynom"],
        &[f(SYM, signature::TAYLOR), f(SYM, &["Funksjon", "Punkt", "Orden"])],
        [
            "Taylorpolynomet til en funksjon om et punkt, eksakt, opp til oppgitt orden.",
            "Taylorpolynomet til ein funksjon om eit punkt, eksakt, opp til oppgjeven orden.",
            "The exact Taylor polynomial of a function about a point, up to the given order.",
        ],
        &[ex(SYM, "Taylor(sin(x); x, 0, 5)"), ex(SYM, "Taylor(ln(x); 1, 3)")],
    ),
    command(
        Category::Lists,
        &["Rekke", "Series"],
        &[f(SYM, signature::SERIES)],
        [
            "Summen av en rekke, også uendelig. En geometrisk rekke med bokstav som kvotient får konvergensvilkåret med.",
            "Summen av ei rekkje, òg uendeleg. Ei geometrisk rekkje med bokstav som kvotient får konvergensvilkåret med.",
            "The sum of a series, also infinite. A geometric series with a symbolic ratio states when it converges.",
        ],
        &[ex(SYM, "Rekke(1/2^k; k, 1, ∞)"), ex(C | K, "Rekke(r^k; k, 0, ∞)")],
    ),
    command(
        Category::Lists,
        &["AritmetiskLedd", "ArithmeticTerm"],
        &[f(SYM, signature::ARITHMETIC)],
        [
            "Ledd nummer n i en aritmetisk følge med første ledd a1 og differanse d.",
            "Ledd nummer n i ei aritmetisk følgje med første ledd a1 og differanse d.",
            "Term number n of an arithmetic sequence with first term a1 and difference d.",
        ],
        &[ex(SYM, "AritmetiskLedd(2, 3, 10)")],
    ),
    command(
        Category::Lists,
        &["AritmetiskSum", "ArithmeticSum"],
        &[f(SYM, signature::ARITHMETIC)],
        [
            "Summen av de n første leddene i en aritmetisk rekke.",
            "Summen av dei n første ledda i ei aritmetisk rekkje.",
            "The sum of the first n terms of an arithmetic series.",
        ],
        &[ex(SYM, "AritmetiskSum(2, 3, 10)"), ex(C | K, "AritmetiskSum(1, 1, n)")],
    ),
    command(
        Category::Lists,
        &["GeometriskLedd", "GeometricTerm"],
        &[f(SYM, signature::GEOMETRIC)],
        [
            "Ledd nummer n i en geometrisk følge med første ledd a1 og kvotient k.",
            "Ledd nummer n i ei geometrisk følgje med første ledd a1 og kvotient k.",
            "Term number n of a geometric sequence with first term a1 and ratio k.",
        ],
        &[ex(SYM, "GeometriskLedd(3, 2, 5)")],
    ),
    command(
        Category::Lists,
        &["GeometriskSum", "GeometricSum"],
        &[f(SYM, signature::GEOMETRIC)],
        [
            "Summen av de n første leddene i en geometrisk rekke; med n = ∞ summen når |k| < 1.",
            "Summen av dei n første ledda i ei geometrisk rekkje; med n = ∞ summen når |k| < 1.",
            "The sum of the first n terms of a geometric series; with n = ∞ the sum when |k| < 1.",
        ],
        &[ex(SYM, "GeometriskSum(1, 2, 10)"), ex(SYM, "GeometriskSum(1, 1/2, ∞)"), ex(C | K, "GeometriskSum(a, k, n)")],
    ),
    command(
        Category::Algebra,
        &["Prosent", "Percent"],
        &[f(SYM, signature::PERCENT)],
        [
            "Så mange prosent av en helhet: Prosent(20, 500) er 100.",
            "Så mange prosent av ein heilskap: Prosent(20, 500) er 100.",
            "That percentage of a whole: Percent(20, 500) is 100.",
        ],
        &[ex(SYM, "Prosent(20, 500)")],
    ),
    command(
        Category::Algebra,
        &["Vekstfaktor", "GrowthFactor"],
        &[f(SYM, signature::GROWTH_FACTOR)],
        [
            "Vekstfaktoren for en endring i prosent; negativ prosent er en nedgang.",
            "Vekstfaktoren for ei endring i prosent; negativ prosent er ein nedgang.",
            "The growth factor of a percentage change; a negative percentage is a decrease.",
        ],
        &[ex(SYM, "Vekstfaktor(-15)")],
    ),
    command(
        Category::Algebra,
        &["ProsentFraVekstfaktor", "PercentFromFactor"],
        &[f(SYM, signature::PERCENT_FROM_FACTOR)],
        [
            "Endringen i prosent som svarer til en vekstfaktor.",
            "Endringa i prosent som svarer til ein vekstfaktor.",
            "The percentage change that matches a growth factor.",
        ],
        &[ex(SYM, "ProsentFraVekstfaktor(0.85)")],
    ),
    command(
        Category::Algebra,
        &["Prosentendring", "PercentChange"],
        &[f(SYM, signature::PERCENT_CHANGE)],
        [
            "Endringen i prosent fra en gammel til en ny verdi.",
            "Endringa i prosent frå ein gammal til ein ny verdi.",
            "The change in percent from an old value to a new one.",
        ],
        &[ex(SYM, "Prosentendring(80, 100)")],
    ),
];
