//! Parameterord og eksempler på grensesnittets språk. Registeret skrives på bokmål; her står
//! det som er annerledes på nynorsk og engelsk.

use std::borrow::Cow;

use super::{Kind, Language, registry};

/// Parameterordene: bokmål, nynorsk og engelsk. Ord som ikke står her, er symboler (`x`, `n`,
/// `f(x, y)`) og er like overalt.
pub(super) const WORDS: &[[&str; 3]] = &[
    ["Antakelse", "Føresetnad", "Assumption"],
    ["Antall", "Antal", "Count"],
    ["Antall forsøk", "Antal forsøk", "Number of trials"],
    ["Antall hjørner", "Antal hjørne", "Number of vertices"],
    ["Antall merkede", "Antal merkte", "Number marked"],
    ["Antall siffer", "Talet på siffer", "Number of digits"],
    ["Avhengig punkt", "Avhengig punkt", "Dependent point"],
    ["Avstand", "Avstand", "Distance"],
    ["Betingelse", "Vilkår", "Condition"],
    ["Blått", "Blått", "Blue"],
    ["Brennpunkt", "Brennpunkt", "Focus"],
    ["Brøk", "Brøk", "Fraction"],
    ["Differensiallikning", "Differensiallikning", "Differential equation"],
    ["Divisor", "Divisor", "Divisor"],
    ["Endepunkt", "Endepunkt", "End point"],
    ["Faktor", "Faktor", "Factor"],
    ["Fargetone", "Fargetone", "Hue"],
    ["Figur", "Figur", "Figure"],
    ["Forventning", "Forventing", "Mean"],
    ["Fra", "Frå", "From"],
    ["Frihetsgrader", "Fridomsgrader", "Degrees of freedom"],
    ["Funksjon", "Funksjon", "Function"],
    ["Gammel", "Gammal", "Old"],
    ["Glider eller fritt punkt", "Glidar eller fritt punkt", "Slider or free point"],
    ["Grad", "Grad", "Degree"],
    ["Modell", "Modell", "Model"],
    ["Grunnflate", "Grunnflate", "Base"],
    ["Grunntall", "Grunntal", "Base"],
    ["Grønt", "Grønt", "Green"],
    ["Halv hovedakse", "Halv hovudakse", "Semi-major axis"],
    ["Helhet", "Heilskap", "Whole"],
    ["Heltall", "Heiltal", "Integer"],
    ["Hjørne", "Hjørne", "Vertex"],
    ["Hvis sant", "Viss sant", "If true"],
    ["Hvis usant", "Viss usant", "If false"],
    ["Hyperbel", "Hyperbel", "Hyperbola"],
    ["Høyde", "Høgd", "Height"],
    ["Kjeglesnitt", "Kjeglesnitt", "Conic"],
    ["Kumulativ", "Kumulativ", "Cumulative"],
    ["Legeme", "Lekam", "Solid"],
    ["Likning", "Likning", "Equation"],
    ["Linje", "Linje", "Line"],
    ["Linjestykke", "Linjestykke", "Segment"],
    ["Liste", "Liste", "List"],
    ["Mangekant", "Mangekant", "Polygon"],
    ["Matrise", "Matrise", "Matrix"],
    ["Normal eller retning", "Normal eller retning", "Normal or direction"],
    ["Nummer", "Nummer", "Number"],
    ["Ny", "Ny", "New"],
    ["Objekt", "Objekt", "Object"],
    ["Område", "Område", "Range"],
    ["Orden", "Orden", "Order"],
    ["Parameter", "Parameter", "Parameter"],
    ["Plan", "Plan", "Plane"],
    ["Populasjon", "Populasjon", "Population"],
    ["Prosent", "Prosent", "Percentage"],
    ["Punkt", "Punkt", "Point"],
    ["Punkt på objekt eller glider", "Punkt på objekt eller glidar", "Point on object or slider"],
    ["Punktliste", "Punktliste", "List of points"],
    ["Radius", "Radius", "Radius"],
    ["Rate", "Rate", "Rate"],
    ["Regresjon", "Regresjon", "Regression"],
    ["Retning", "Retning", "Direction"],
    ["Retning i radianer", "Retning i radianar", "Direction in radians"],
    ["Rødt", "Raudt", "Red"],
    ["Sannsynlighet", "Sannsyn", "Probability"],
    ["Sentrum", "Sentrum", "Center"],
    ["Sidekant", "Sidekant", "Edge"],
    ["Sirkel", "Sirkel", "Circle"],
    ["Sted", "Stad", "Locus"],
    ["Slutt", "Slutt", "End"],
    ["Speil", "Spegel", "Mirror"],
    ["Standardavvik", "Standardavvik", "Standard deviation"],
    ["Startpunkt", "Startpunkt", "Start point"],
    ["Steg", "Steg", "Step"],
    ["Stor halvakse", "Stor halvakse", "Semi-major axis"],
    ["Styrelinje", "Styrelinje", "Directrix"],
    ["Tall", "Tal", "Number"],
    ["Til", "Til", "To"],
    ["Toppunkt", "Toppunkt", "Vertex"],
    ["Uttrykk", "Uttrykk", "Expression"],
    ["Utvalg", "Utval", "Sample"],
    ["Variabel", "Variabel", "Variable"],
    ["Variabel = start", "Variabel = start", "Variable = start"],
    ["Variabel = verdi", "Variabel = verdi", "Variable = value"],
    ["Vekstfaktor", "Vekstfaktor", "Growth factor"],
    ["Vektor", "Vektor", "Vector"],
    ["Vektor eller linje", "Vektor eller linje", "Vector or line"],
    ["Verdi", "Verdi", "Value"],
    ["Side", "Side", "Side"],
    ["Vilkår", "Vilkår", "Condition"],
    ["Vinkel", "Vinkel", "Angle"],
    ["\"Farge\"", "\"Farge\"", "\"Color\""],
    ["\"Formel\"", "\"Formel\"", "\"Formula\""],
    ["\"Tekst\"", "\"Tekst\"", "\"Text\""],
    ["x-liste", "x-liste", "x-list"],
    ["x-verdi", "x-verdi", "x value"],
    ["y-liste", "y-liste", "y-list"],
];

/// Ord i eksemplene som ikke er kommandonavn: navn på objekter og konstanter, og tekster.
const EXAMPLE_WORDS: &[(&str, &str)] = &[
    ("grunnflate", "base"),
    ("sann", "true"),
    ("terning", "cube"),
    ("uendelig", "infinity"),
    ("usann", "false"),
];
const EXAMPLE_TEXTS: &[(&str, &str)] =
    &[("Areal = %Areal(poly)", "Area = %Area(poly)"), ("Toppunkt", "Vertex"), ("rød", "red")];

/// Parameterordet `word` på språket.
pub(super) fn param(word: &'static str, language: Language) -> &'static str {
    WORDS.iter().find(|row| row[0] == word).map_or(word, |row| row[language as usize])
}

/// En eksempellinje på språket. Nynorsk bruker de samme kommandonavnene som bokmål.
pub(super) fn example(line: &str, language: Language) -> Cow<'_, str> {
    if language != Language::En {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len());
    // Annenhver del står i anførselstegn.
    for (i, part) in line.split('"').enumerate() {
        if i > 0 {
            out.push('"');
        }
        if i % 2 == 1 {
            let known = EXAMPLE_TEXTS.iter().find(|(nb, _)| *nb == part);
            out.push_str(known.map_or(part, |(_, en)| en));
            continue;
        }
        let mut rest = part;
        while let Some(start) = rest.find(char::is_alphabetic) {
            let end = rest[start..]
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .map_or(rest.len(), |n| start + n);
            let word = &rest[start..end];
            out.push_str(&rest[..start]);
            out.push_str(english(word, rest[end..].starts_with('(')));
            rest = &rest[end..];
        }
        out.push_str(rest);
    }
    Cow::Owned(out)
}

/// Ordet i et engelsk eksempel; `called` når det står foran en parentes.
fn english(word: &str, called: bool) -> &str {
    if called {
        return registry::ENTRIES
            .iter()
            .find(|e| e.kind == Kind::Command && e.name() == word)
            .map_or(word, |e| e.preferred(Language::En));
    }
    EXAMPLE_WORDS.iter().find(|(nb, _)| *nb == word).map_or(word, |(_, en)| en)
}
