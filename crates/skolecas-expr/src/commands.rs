//! Kommandoregisteret: den ENE tabellen over kommandonavn.
//!
//! Hver rad sier hva kommandoen er ([`Op`], og dermed hvilken motor som eier den), skrivemåtene
//! med språk, og hvor mange argumenter den tar. Leksikalanalysen, motorene (CAS, konstruksjonen,
//! rommet, fordelingene, regnearket), navnereglene og opplesningen leser herfra uten egne
//! navnelister. Kommandohjelpen skriver navnene selv, og testene der holder den i takt. En motor
//! kobler [`Op`] til sin egen utregning med en uttømmende `match`, så en ny rad ikke kan glemmes.
//!
//! Slik legges en kommando til: en rad i [`COMMANDS`] (og en variant i operasjonen), grenen i
//! motoren, og en oppføring med hjelpetekst i `skolecas-api/src/commands_help/registry.rs`.
//!
//! Rekkefølgen i tabellen betyr noe på to måter: konstruksjonsvarianter som deler navn prøves i
//! den rekkefølgen, og den første skrivemåten av en konstruksjonskommando er den som lagres og
//! vises. Hvem som spørres før konstruksjonen om et delt navn, står i [`PRECEDENCE`].

use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use crate::{Message, msg};

/// Språket en skrivemåte hører til.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// Norsk (bokmål; nynorsk bruker de samme).
    Norwegian,
    English,
    /// Likt på begge språk.
    Both,
    /// En ekstra skrivemåte som godtas, men ikke foreslås: uten norske bokstaver, eller en
    /// forkortelse.
    Alternative,
}

/// En skrivemåte av en kommando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name {
    pub text: &'static str,
    pub language: Language,
}

/// Hvor mange argumenter en kommando tar. Motoren kan stille strengere krav til hvilke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arity {
    pub min: u8,
    /// [`Arity::ANY`] når det ikke er noen øvre grense.
    pub max: u8,
}

impl Arity {
    pub const ANY: u8 = u8::MAX;

    pub fn accepts(self, count: usize) -> bool {
        count >= usize::from(self.min) && (self.max == Self::ANY || count <= usize::from(self.max))
    }
}

/// Den symbolske motorens kommandoer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CasOp {
    Ode,
    Simplify,
    Expand,
    Factor,
    Solve,
    ComplexSolve,
    NumericSolve,
    Derivative,
    Integral,
    Substitute,
    Roots,
    Extremum,
    LocalMaximum,
    LocalMinimum,
    StationaryInflection,
    Inflection,
    Tangent,
    Limit,
    Numeric,
    PartialFractions,
    Sum,
    Product,
    Factorial,
    Determinant,
    Inverse,
    Transpose,
    Rank,
    Echelon,
    Identity,
    Taylor,
    Percent,
    GrowthFactor,
    PercentFromFactor,
    PercentChange,
    ArithmeticTerm,
    ArithmeticSum,
    GeometricTerm,
    GeometricSum,
}

/// Slaget argument en konstruksjonskommando tar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Param {
    Object,
    /// Nummer på en løsning, fra 1 i tekstform.
    Index,
    Count,
    Number,
    Expr,
    /// Resten av argumentene er objekter (minst tre).
    Objects,
}

/// Kommandoene i rommet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceOp {
    Line,
    Segment,
    Vector,
    Midpoint,
    Polygon,
    Normal,
    Intersect,
    Plane,
    Sphere,
    Prism,
    Pyramid,
    Cube,
    Tetrahedron,
    Octahedron,
    Dodecahedron,
    Icosahedron,
    Cylinder,
    Cone,
}

/// Tekst i grafikkfeltet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOp {
    Plain,
    Latex,
}

/// De numeriske differensiallikningskommandoene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OdeOp {
    Solve,
    SlopeField,
}

/// Kommandoene som lager eller leser et sted (`GeoValue::Locus`) i et vanlig uttrykk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathOp {
    /// `Polylinje(liste)`: et sted gjennom punktene i en liste.
    Polyline,
    /// `Verdi(sted, x)`: y-verdien til et sted som er en graf.
    ValueAt,
}

/// Målefunksjonene, som kan brukes inne i uttrykk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureOp {
    X,
    Y,
    Z,
    Volume,
    SurfaceArea,
    Distance,
    Angle,
    Area,
    Slope,
    Length,
    Radius,
    Perimeter,
    Dot,
    IsParallel,
    IsPerpendicular,
}

/// Summer, produkter og følger med løpevariabel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesOp {
    Sum,
    Product,
    Sequence,
}

/// Listekommandoene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListOp {
    /// `Liste(1, 2, 3)`: parseren gjør den om til en liste.
    Make,
    /// `Matrise(1, 2; 3, 4)`: parseren gjør den om til en matrise.
    MatrixOf,
    Element,
    Sort,
    Reverse,
    Unique,
    Filter,
    Take,
    Join,
    Points,
    // Oppsummeringer: ett tall (eller ett ledd) av en hel liste.
    Count,
    Sum,
    Product,
    Min,
    Max,
    Mean,
    Median,
    Deviation,
    DeviationP,
    Variance,
    VarianceP,
    Quartile1,
    Quartile3,
}

impl ListOp {
    /// Gir operasjonen ett tall (eller ett ledd) av en hel liste? Slike kommandoer tar enten én
    /// liste eller flere ledd (`Maks(4, 2, 9)` er `Maks({4, 2, 9})`).
    pub const fn summarizes(self) -> bool {
        !matches!(
            self,
            ListOp::Make
                | ListOp::MatrixOf
                | ListOp::Element
                | ListOp::Sort
                | ListOp::Reverse
                | ListOp::Unique
                | ListOp::Filter
                | ListOp::Take
                | ListOp::Join
                | ListOp::Points
        )
    }
}

/// Vektorfunksjonene i planet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorOp {
    Projection,
    Unit,
    /// `Vektor(P)`: stedsvektoren til et punkt.
    Position,
}

/// Regresjonskommandoene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegressionOp {
    /// `y = k·x`
    Proportional,
    Linear,
    /// `y = k/x`
    InverseProportional,
    Polynomial,
    Exponential,
    /// `y = a·e^(k·x)`
    NaturalExponential,
    Power,
    Logarithmic,
    Logistic,
    /// `y = a·sin(b·x + c) + d`
    Sine,
    /// Elevens egen modell, lineær i konstantene.
    Custom,
    RSquared,
}

/// Kommandoene som endrer objekter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionOp {
    Color,
    Show,
    Hide,
    SetValue,
}

/// Sannsynlighetsfordelingene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distribution {
    Binomial,
    Hypergeometric,
    Poisson,
    Normal,
    Uniform,
    Exponential,
    StudentT,
    ChiSquared,
}

impl Distribution {
    /// Alle fordelingene, i den rekkefølgen de vises.
    pub const ALL: [Distribution; 8] = [
        Distribution::Binomial,
        Distribution::Hypergeometric,
        Distribution::Poisson,
        Distribution::Normal,
        Distribution::Uniform,
        Distribution::Exponential,
        Distribution::StudentT,
        Distribution::ChiSquared,
    ];

    /// Navnet fordelingen har i lagrede dokumenter og mot grensesnittet.
    pub const fn id(self) -> &'static str {
        match self {
            Distribution::Binomial => "binomial",
            Distribution::Hypergeometric => "hypergeometric",
            Distribution::Poisson => "poisson",
            Distribution::Normal => "normal",
            Distribution::Uniform => "uniform",
            Distribution::Exponential => "exponential",
            Distribution::StudentT => "studentT",
            Distribution::ChiSquared => "chiSquared",
        }
    }

    /// Kommandoen som regner med fordelingen, slik den skrives først i registeret.
    pub fn command(self) -> &'static str {
        let forward = Op::Distribution { family: self, inverse: false };
        COMMANDS.iter().find(|c| c.op == forward).map_or("", Command::name)
    }

    /// Har fordelingen bare heltallsverdier?
    pub const fn discrete(self) -> bool {
        matches!(
            self,
            Distribution::Binomial | Distribution::Hypergeometric | Distribution::Poisson
        )
    }

    /// Antall parametre i fordelingen.
    pub const fn parameters(self) -> u8 {
        match self {
            Distribution::Hypergeometric => 3,
            Distribution::Binomial | Distribution::Normal | Distribution::Uniform => 2,
            Distribution::Poisson
            | Distribution::Exponential
            | Distribution::StudentT
            | Distribution::ChiSquared => 1,
        }
    }
}

/// Regnearkfunksjonene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetOp {
    Sum,
    Mean,
    Median,
    Min,
    Max,
    Count,
    Stdev,
    Stdevp,
    Variance,
    Variancep,
    Quartile1,
    Quartile3,
    CountIf,
    /// Evaluatorens egen `If`, som bare regner ut grenen som velges.
    If,
}

impl SheetOp {
    /// Navnet funksjonen har i uttrykket (må leses som ett ord av parseren).
    pub const fn expression_name(self) -> &'static str {
        match self {
            SheetOp::Sum => "Sum",
            SheetOp::Mean => "Mean",
            SheetOp::Median => "Median",
            SheetOp::Min => "Min",
            SheetOp::Max => "Max",
            SheetOp::Count => "Count",
            SheetOp::Stdev => "Stdev",
            SheetOp::Stdevp => "Stdevp",
            SheetOp::Variance => "Variance",
            SheetOp::Variancep => "Variancep",
            SheetOp::Quartile1 => "Quartile1",
            SheetOp::Quartile3 => "Quartile3",
            SheetOp::CountIf => "CountIf",
            SheetOp::If => "If",
        }
    }
}

/// Hva en kommando er.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Cas(CasOp),
    /// En konstruksjon i planet; `tag` er variantnavnet i lagrede filer.
    Construction {
        tag: &'static str,
        params: &'static [Param],
    },
    Space(SpaceOp),
    /// Parameterflaten.
    Surface,
    /// Parameterkurven.
    Curve,
    NumericOde(OdeOp),
    Text(TextOp),
    Measure(MeasureOp),
    Path(PathOp),
    Series(SeriesOp),
    List(ListOp),
    Vector(VectorOp),
    Regression(RegressionOp),
    Action(ActionOp),
    Distribution {
        family: Distribution,
        inverse: bool,
    },
    Sheet(SheetOp),
}

/// Motoren, eller delen av en motor, som tolker en kommando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Cas,
    Construction,
    Space,
    Surface,
    Curve,
    NumericOde,
    Text,
    Measure,
    Path,
    Series,
    List,
    Vector,
    Regression,
    Action,
    Distribution,
    Sheet,
}

impl Op {
    pub const fn owner(self) -> Owner {
        match self {
            Op::Cas(_) => Owner::Cas,
            Op::Construction { .. } => Owner::Construction,
            Op::Space(_) => Owner::Space,
            Op::Surface => Owner::Surface,
            Op::Curve => Owner::Curve,
            Op::NumericOde(_) => Owner::NumericOde,
            Op::Text(_) => Owner::Text,
            Op::Measure(_) => Owner::Measure,
            Op::Path(_) => Owner::Path,
            Op::Series(_) => Owner::Series,
            Op::List(_) => Owner::List,
            Op::Vector(_) => Owner::Vector,
            Op::Regression(_) => Owner::Regression,
            Op::Action(_) => Owner::Action,
            Op::Distribution { .. } => Owner::Distribution,
            Op::Sheet(_) => Owner::Sheet,
        }
    }
}

/// En rad i registeret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub op: Op,
    /// Skrivemåtene, slik motoren registrerer dem.
    pub names: &'static [Name],
    pub arity: Arity,
    /// Parameternavnene i brukshjelpen, for kommandoene som melder feil bruk med dem.
    pub signature: &'static [&'static str],
}

/// Hvor en kommando har semikolonet som skiller «hva» fra «hvordan» (U1 i docs/inntasting.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Ingen valg: alle argumentene er likeverdige.
    Flat,
    /// De første `n` argumentene er «hva», resten er valgene: `Deriver(f; x, 2)`. Kallet lagres
    /// flatt, og semikolonet settes inn igjen ved utskrift.
    After(u8),
    /// Antallet «hva» varierer (`Løs(ligninger; variabler)`, `Sum(1, 2, 3)` mot `Sum(k²; k, 1, 10)`).
    /// Valgene lagres som et siste argument, se [`crate::Expr::options`].
    Grouped,
}

impl Command {
    pub const fn owner(&self) -> Owner {
        self.op.owner()
    }

    /// Hvor mange av parameterne i signaturen som står foran semikolonet; `None` når kommandoen
    /// ikke har valg.
    pub fn main_parameters(&self) -> Option<usize> {
        match self.layout() {
            Layout::Flat => None,
            Layout::After(n) => Some(usize::from(n)),
            Layout::Grouped => Some(1),
        }
    }

    /// Hvor semikolonet står i kallet.
    pub const fn layout(&self) -> Layout {
        match self.op {
            Op::Cas(op) => match op {
                CasOp::Derivative
                | CasOp::Integral
                | CasOp::Limit
                | CasOp::Taylor
                | CasOp::Numeric
                | CasOp::PartialFractions
                // Funksjonen er «hva», variabelen og verdiene er valg.
                | CasOp::Roots
                | CasOp::Extremum
                | CasOp::LocalMaximum
                | CasOp::LocalMinimum
                | CasOp::StationaryInflection
                | CasOp::Inflection
                | CasOp::Substitute => Layout::After(1),
                CasOp::Solve
                | CasOp::ComplexSolve
                | CasOp::NumericSolve
                | CasOp::Sum
                | CasOp::Product => Layout::Grouped,
                _ => Layout::Flat,
            },
            // `NLøsODE(y' = x - y; 0, 1, 3)`: likningen er «hva», startverdiene og sluttverdien valg.
            Op::NumericOde(OdeOp::Solve) => Layout::After(1),
            Op::Series(_) | Op::Regression(_) => Layout::Grouped,
            Op::List(ListOp::Sum | ListOp::Product) => Layout::Grouped,
            _ => Layout::Flat,
        }
    }

    /// Den første skrivemåten.
    pub fn name(&self) -> &'static str {
        self.names[0].text
    }

    pub fn spellings(&self) -> impl Iterator<Item = &'static str> {
        self.names.iter().map(|n| n.text)
    }

    /// Parameterne i signaturen, til brukshjelpen `Navn(parameter, …)`.
    pub fn parameters(&self) -> Vec<Message> {
        self.signature.iter().map(|word| parameter(word)).collect()
    }
}

/// Et parameterord fra en signatur, som en melding grensesnittet oversetter. Bokstaver (`a1`,
/// `n`) er de samme på alle språk.
fn parameter(word: &str) -> Message {
    match word {
        "Differensiallikning" => msg!("word.differentialEquation"),
        "Betingelse" => msg!("word.condition"),
        "Uttrykk" => msg!("word.expression"),
        "Likning" => msg!("word.equation"),
        "Variabel" => msg!("word.variable"),
        "Antakelse" => msg!("word.assumption"),
        "Fra" => msg!("word.from"),
        "Til" => msg!("word.to"),
        "Funksjon" => msg!("word.function"),
        "Orden" => msg!("word.order"),
        "Variabel = verdi" => msg!("word.substitution"),
        "x-verdi" => msg!("word.xValue"),
        "Verdi" => msg!("word.value"),
        "Antall siffer" => msg!("word.digits"),
        "Brøk" => msg!("word.fraction"),
        "Heltall" => msg!("word.integer"),
        "Matrise" => msg!("word.matrix"),
        "Tall" => msg!("word.number"),
        "Punkt" => msg!("word.point"),
        "Prosent" => msg!("word.percent"),
        "Helhet" => msg!("word.whole"),
        "Vekstfaktor" => msg!("word.growthFactor"),
        "Gammel" => msg!("word.old"),
        "Ny" => msg!("word.new"),
        other => msg!("raw", text = other),
    }
}

/// Eierne, i den rekkefølgen de går foran hverandre når de deler et navn. En eier som står foran
/// [`Owner::Construction`] og kjenner igjen argumentene, tar kallet fra konstruksjonskommandoen
/// med samme navn (`Normal` med tall er fordelingen, `Vektor(P)` er en stedsvektor).
pub const PRECEDENCE: [Owner; 16] = [
    Owner::Action,
    Owner::Space,
    Owner::Distribution,
    Owner::Vector,
    Owner::List,
    Owner::Path,
    Owner::Construction,
    Owner::Surface,
    Owner::Curve,
    Owner::NumericOde,
    Owner::Text,
    Owner::Regression,
    Owner::Series,
    Owner::Cas,
    Owner::Measure,
    Owner::Sheet,
];

/// Rekken `Sum(k^2; k, 1, 10)` og `Produkt(k; k, 1, 5)`: leddet, løpevariabelen og grensene som
/// flate argumenter. `None` når kallet ikke har valgene etter semikolon; `Sum(1, 2, 3)` summerer
/// leddene.
pub fn series_arguments(args: &[crate::Expr]) -> Option<Vec<crate::Expr>> {
    let (main, options) = crate::Expr::call_groups("", args);
    match (main, options) {
        ([term], Some(options)) if options.len() == 3 => {
            Some(std::iter::once(term).chain(options).cloned().collect())
        }
        _ => None,
    }
}

/// Er `Sum(k^2, k, 1, 10)` skrevet med komma, slik at det ligner en rekke? Da er det fire ledd
/// for motoren, og kallet skal gi en melding om `;` i stedet for et stille svar.
pub fn series_with_commas(op: ListOp, args: &[crate::Expr]) -> bool {
    use crate::Expr;
    matches!(op, ListOp::Sum | ListOp::Product)
        && args.len() == 4
        && matches!(&args[1], Expr::Symbol(var) if args[0].free_symbols().contains(var))
}

/// Har en oppsummering (`Maks`, `Snitt`, …) fått formen til en funksjon over en variabel,
/// `Maks(x^2, x, 0, 2)` eller `Maks(x^2; x, 0, 2)`? Det er ikke funksjonsmaksimum; kallet gir en
/// feilmelding om skrivemåten.
pub fn looks_like_function_form(op: ListOp, args: &[crate::Expr]) -> bool {
    use crate::Expr;
    if !op.summarizes() {
        return false;
    }
    if matches!(op, ListOp::Sum | ListOp::Product) {
        return false;
    }
    args.last().and_then(Expr::as_options).is_some()
        || args.len() >= 3
            && matches!(&args[1], Expr::Symbol(var) if args[0].free_symbols().contains(var))
}

/// Signaturene den symbolske motoren viser ved feil bruk; kommandohjelpen bruker de samme.
pub mod signature {
    pub const ODE: &[&str] = &["Differensiallikning", "Betingelse"];
    pub const EXPRESSION: &[&str] = &["Uttrykk"];
    pub const SOLVE: &[&str] = &["Likning", "Variabel"];
    pub const COMPLEX_SOLVE: &[&str] = &["Likning", "Variabel"];
    pub const NUMERIC_SOLVE: &[&str] = &["Likning", "Variabel"];
    pub const DERIVATIVE: &[&str] = &["Funksjon", "Variabel", "Orden"];
    pub const INTEGRAL: &[&str] = &["Funksjon", "Variabel", "Fra", "Til"];
    pub const SUBSTITUTE: &[&str] = &["Uttrykk", "Variabel = verdi"];
    pub const FUNCTION: &[&str] = &["Funksjon"];
    pub const TANGENT: &[&str] = &["x-verdi", "Funksjon"];
    pub const LIMIT: &[&str] = &["Funksjon", "Variabel", "Verdi", "Side"];
    pub const NUMERIC: &[&str] = &["Uttrykk", "Antall siffer"];
    pub const PARTIAL_FRACTIONS: &[&str] = &["Brøk", "Variabel"];
    pub const SERIES: &[&str] = &["Uttrykk", "Variabel", "Fra", "Til"];
    pub const FACTORIAL: &[&str] = &["Heltall"];
    pub const MATRIX: &[&str] = &["Matrise"];
    pub const NUMBER: &[&str] = &["Tall"];
    pub const TAYLOR: &[&str] = &["Funksjon", "Variabel", "Punkt", "Orden"];
    pub const PERCENT: &[&str] = &["Prosent", "Helhet"];
    pub const GROWTH_FACTOR: &[&str] = &["Prosent"];
    pub const PERCENT_FROM_FACTOR: &[&str] = &["Vekstfaktor"];
    pub const PERCENT_CHANGE: &[&str] = &["Gammel", "Ny"];
    pub const ARITHMETIC: &[&str] = &["a1", "d", "n"];
    pub const GEOMETRIC: &[&str] = &["a1", "k", "n"];
}

const fn nb(text: &'static str) -> Name {
    Name { text, language: Language::Norwegian }
}

const fn en(text: &'static str) -> Name {
    Name { text, language: Language::English }
}

const fn both(text: &'static str) -> Name {
    Name { text, language: Language::Both }
}

const fn alt(text: &'static str) -> Name {
    Name { text, language: Language::Alternative }
}

const ANY: u8 = Arity::ANY;

const fn row(op: Op, (min, max): (u8, u8), names: &'static [Name]) -> Command {
    Command { op, names, arity: Arity { min, max }, signature: &[] }
}

const fn cas(
    op: CasOp,
    arity: (u8, u8),
    signature: &'static [&'static str],
    names: &'static [Name],
) -> Command {
    Command { signature, ..row(Op::Cas(op), arity, names) }
}

/// En konstruksjonskommando. `least` er færrest argumenter den kan skrives med: løsningsnummeret
/// og intervallet kan utelates.
const fn build(
    tag: &'static str,
    params: &'static [Param],
    least: u8,
    names: &'static [Name],
) -> Command {
    let most = match params {
        [Param::Objects] => ANY,
        _ => params.len() as u8,
    };
    row(Op::Construction { tag, params }, (least, most), names)
}

const fn distribution(family: Distribution, inverse: bool, names: &'static [Name]) -> Command {
    let least = family.parameters() + 1;
    // Fordelingene (ikke de inverse) tar i tillegg «kumulativ».
    let most = if inverse { least } else { least + 1 };
    row(Op::Distribution { family, inverse }, (least, most), names)
}

const fn sheet(op: SheetOp, arity: (u8, u8), names: &'static [Name]) -> Command {
    row(Op::Sheet(op), arity, names)
}

use ActionOp as A;
use CasOp as C;
use ListOp as L;
use MeasureOp as M;
use Param::{Count, Expr, Index, Number, Object as O, Objects};
use RegressionOp as R;
use SpaceOp as S;

/// Alle kommandoene.
pub static COMMANDS: &[Command] = &[
    // Den symbolske motoren. Navnene godtas uansett store og små bokstaver.
    cas(C::Ode, (1, ANY), signature::ODE, &[nb("LøsODE"), alt("Losode"), en("SolveODE")]),
    cas(C::Simplify, (1, 1), signature::EXPRESSION, &[nb("Forenkle"), en("Simplify")]),
    cas(C::Expand, (1, 1), signature::EXPRESSION, &[nb("Utvid"), en("Expand")]),
    cas(C::Factor, (1, 1), signature::EXPRESSION, &[nb("Faktoriser"), en("Factor")]),
    cas(C::Solve, (1, ANY), signature::SOLVE, &[nb("Løs"), alt("Los"), en("Solve")]),
    cas(
        C::ComplexSolve,
        (1, ANY),
        signature::COMPLEX_SOLVE,
        &[nb("KLøs"), alt("KLos"), en("CSolve")],
    ),
    cas(
        C::NumericSolve,
        (1, ANY),
        signature::NUMERIC_SOLVE,
        &[nb("NLøs"), alt("NLos"), en("NSolve")],
    ),
    cas(
        C::Derivative,
        (1, 3),
        signature::DERIVATIVE,
        &[nb("Deriver"), nb("Derivert"), en("Derivative")],
    ),
    cas(
        C::Integral,
        (1, 4),
        signature::INTEGRAL,
        &[both("Integral"), nb("Integrer"), en("Integrate")],
    ),
    cas(C::Substitute, (2, 3), signature::SUBSTITUTE, &[nb("Substituer"), en("Substitute")]),
    cas(C::Roots, (1, 3), signature::FUNCTION, &[nb("Nullpunkt"), en("Root")]),
    cas(C::Extremum, (1, 3), signature::FUNCTION, &[nb("Ekstremalpunkt"), en("Extremum")]),
    cas(C::LocalMaximum, (1, 3), signature::FUNCTION, &[nb("Toppunkt"), en("LocalMaximum")]),
    cas(C::LocalMinimum, (1, 3), signature::FUNCTION, &[nb("Bunnpunkt"), en("LocalMinimum")]),
    cas(
        C::StationaryInflection,
        (1, 3),
        signature::FUNCTION,
        &[nb("Terrassepunkt"), en("StationaryInflection")],
    ),
    cas(C::Inflection, (1, 3), signature::FUNCTION, &[nb("Vendepunkt"), en("InflectionPoint")]),
    cas(C::Tangent, (2, 2), signature::TANGENT, &[both("Tangent")]),
    cas(C::Limit, (2, 4), signature::LIMIT, &[nb("Grense"), nb("Grenseverdi"), en("Limit")]),
    cas(C::Numeric, (1, 2), signature::NUMERIC, &[nb("Numerisk"), en("Numeric"), nb("Tilnærm")]),
    cas(
        C::PartialFractions,
        (1, 2),
        signature::PARTIAL_FRACTIONS,
        &[nb("Delbrøk"), en("PartialFractions")],
    ),
    cas(C::Sum, (4, 4), signature::SERIES, &[both("Sum"), nb("Summer"), nb("Rekke"), en("Series")]),
    cas(C::Product, (4, 4), signature::SERIES, &[nb("Produkt"), en("Product")]),
    cas(C::Factorial, (1, 1), signature::FACTORIAL, &[nb("Fakultet"), en("Factorial")]),
    cas(C::Determinant, (1, 1), signature::MATRIX, &[both("Determinant")]),
    cas(C::Inverse, (1, 1), signature::MATRIX, &[nb("Invers"), en("Inverse")]),
    cas(C::Transpose, (1, 1), signature::MATRIX, &[nb("Transponer"), en("Transpose")]),
    cas(C::Rank, (1, 1), signature::MATRIX, &[nb("Rang"), en("Rank")]),
    cas(
        C::Echelon,
        (1, 1),
        signature::MATRIX,
        &[nb("Trappeform"), en("ReducedRowEchelon"), alt("ReducedRowEchelonForm"), alt("RREF")],
    ),
    cas(C::Identity, (1, 1), signature::NUMBER, &[nb("Identitet"), en("Identity")]),
    cas(
        C::Taylor,
        (3, 4),
        signature::TAYLOR,
        &[both("Taylor"), nb("Taylorpolynom"), en("TaylorPolynomial")],
    ),
    cas(C::Percent, (2, 2), signature::PERCENT, &[nb("Prosent"), en("Percent")]),
    cas(
        C::GrowthFactor,
        (1, 1),
        signature::GROWTH_FACTOR,
        &[nb("Vekstfaktor"), en("GrowthFactor")],
    ),
    cas(
        C::PercentFromFactor,
        (1, 1),
        signature::PERCENT_FROM_FACTOR,
        &[nb("ProsentFraVekstfaktor"), en("PercentFromFactor")],
    ),
    cas(
        C::PercentChange,
        (2, 2),
        signature::PERCENT_CHANGE,
        &[nb("Prosentendring"), en("PercentChange")],
    ),
    cas(
        C::ArithmeticTerm,
        (3, 3),
        signature::ARITHMETIC,
        &[nb("AritmetiskLedd"), en("ArithmeticTerm")],
    ),
    cas(
        C::ArithmeticSum,
        (3, 3),
        signature::ARITHMETIC,
        &[nb("AritmetiskSum"), en("ArithmeticSum")],
    ),
    cas(
        C::GeometricTerm,
        (3, 3),
        signature::GEOMETRIC,
        &[nb("GeometriskLedd"), en("GeometricTerm")],
    ),
    cas(C::GeometricSum, (3, 3), signature::GEOMETRIC, &[nb("GeometriskSum"), en("GeometricSum")]),
    // Konstruksjoner i planet. Varianter som deler navn prøves i denne rekkefølgen.
    build("PointOnObject", &[O, Number], 2, &[nb("PunktPå"), en("PointOn")]),
    build("Intersection", &[O, O, Index], 2, &[nb("Skjæring"), en("Intersect")]),
    build(
        "GraphIntersection",
        &[O, O, Index, Number, Number],
        2,
        &[nb("GrafSkjæring"), en("GraphIntersect")],
    ),
    build("Midpoint", &[O, O], 2, &[nb("Midtpunkt"), en("Midpoint")]),
    build("Center", &[O], 1, &[nb("Sentrum"), en("Center"), nb("Midtpunkt"), en("Midpoint")]),
    build("PointAtDistance", &[O, Expr, Number], 3, &[nb("PunktIAvstand"), en("PointAtDistance")]),
    build("LineThrough", &[O, O], 2, &[nb("Linje"), en("Line")]),
    build("Segment", &[O, O], 2, &[nb("Linjestykke"), en("Segment")]),
    build("Ray", &[O, O], 2, &[nb("Stråle"), en("Ray")]),
    build("Vector", &[O, O], 2, &[nb("Vektor"), en("Vector")]),
    build("Parallel", &[O, O], 2, &[nb("Parallell"), en("Parallel")]),
    build("Perpendicular", &[O, O], 2, &[nb("Vinkelrett"), nb("Normal"), en("Perpendicular")]),
    build("PerpendicularBisector", &[O, O], 2, &[nb("Midtnormal"), en("PerpendicularBisector")]),
    build("SegmentBisector", &[O], 1, &[nb("Midtnormal"), en("PerpendicularBisector")]),
    build("AngleBisector", &[O, O, O], 3, &[nb("Halveringslinje"), en("AngleBisector")]),
    build("LineBisector", &[O, O, Index], 2, &[nb("Halveringslinje"), en("AngleBisector")]),
    build("CircleCenterPoint", &[O, O], 2, &[nb("Sirkel"), en("Circle")]),
    build("CircleCenterRadius", &[O, Expr], 2, &[nb("Sirkel"), en("Circle")]),
    build(
        "CircleThreePoints",
        &[O, O, O],
        3,
        &[nb("Sirkel"), en("Circle"), nb("OmskrevetSirkel"), en("Circumcircle")],
    ),
    build("Polygon", &[Objects], 3, &[nb("Mangekant"), en("Polygon")]),
    build("RegularPolygon", &[O, O, Count], 3, &[nb("RegulærMangekant"), en("RegularPolygon")]),
    build("PolygonVertex", &[O, Index], 1, &[nb("Hjørne"), en("Vertex")]),
    build("Tangent", &[O, O, Index], 2, &[both("Tangent")]),
    build("Reflect", &[O, O], 2, &[nb("Speil"), en("Reflect")]),
    build("Rotate", &[O, O, Expr], 3, &[nb("Roter"), en("Rotate")]),
    build("Translate", &[O, O], 2, &[nb("Forskyv"), en("Translate")]),
    build("Dilate", &[O, O, Expr], 3, &[nb("Skaler"), en("Dilate")]),
    build("Distance", &[O, O], 2, &[nb("Avstand"), en("Distance")]),
    build("Angle", &[O, O, O], 3, &[nb("Vinkel"), en("Angle")]),
    build("Area", &[O], 1, &[nb("Areal"), en("Area")]),
    build("Slope", &[O], 1, &[nb("Stigning"), en("Slope")]),
    build("Root", &[O, Index, Number, Number], 1, &[nb("Nullpunkt"), en("Root")]),
    build("Extremum", &[O, Index, Number, Number], 1, &[nb("Ekstremalpunkt"), en("Extremum")]),
    build("YIntercept", &[O], 1, &[nb("SkjæringYAkse"), en("YIntercept")]),
    build("EllipsePoint", &[O, O, O], 3, &[both("Ellipse")]),
    build("EllipseRadius", &[O, O, Expr], 3, &[both("Ellipse")]),
    build("HyperbolaPoint", &[O, O, O], 3, &[nb("Hyperbel"), en("Hyperbola")]),
    build("HyperbolaRadius", &[O, O, Expr], 3, &[nb("Hyperbel"), en("Hyperbola")]),
    build("ParabolaFocus", &[O, O], 2, &[nb("Parabel"), en("Parabola")]),
    build("ConicFivePoints", &[O, O, O, O, O], 5, &[nb("Kjeglesnitt"), en("Conic")]),
    build("ConicFocus", &[O, Index], 1, &[nb("Brennpunkt"), en("Focus")]),
    build(
        "ConicVertex",
        &[O, Index],
        1,
        &[nb("KjeglesnittToppunkt"), en("Vertex"), alt("Toppunkt")],
    ),
    build("ConicAsymptote", &[O, Index], 1, &[both("Asymptote")]),
    build("ConicDirectrix", &[O, Index], 1, &[nb("Styrelinje"), en("Directrix")]),
    build("ConicAxis", &[O, Index], 1, &[nb("Akse"), en("Axes"), en("Axis")]),
    build("ConicEccentricity", &[O], 1, &[nb("Eksentrisitet"), en("Eccentricity")]),
    build("ConicPolar", &[O, O], 2, &[nb("Polarlinje"), en("Polar")]),
    build("Locus", &[O, O], 2, &[nb("GeometriskSted"), en("Locus")]),
    build("Centroid", &[O, O, O], 3, &[nb("Tyngdepunkt"), en("Centroid")]),
    build("CentroidPolygon", &[O], 1, &[nb("Tyngdepunkt"), en("Centroid")]),
    build("TriangleMedian", &[O, O, O], 3, &[nb("Medianlinje"), en("TriangleMedian")]),
    build("Circumcenter", &[O, O, O], 3, &[nb("Omsenter"), en("Circumcenter")]),
    build("Incenter", &[O, O, O], 3, &[nb("Innsenter"), en("Incenter")]),
    build("Incircle", &[O, O, O], 3, &[nb("InnskrevetSirkel"), en("Incircle")]),
    build("Arc", &[O, O, O], 3, &[nb("Sirkelbue"), en("CircularArc")]),
    build("Sector", &[O, O, O], 3, &[nb("Sektor"), en("CircularSector")]),
    build("ArcThrough", &[O, O, O], 3, &[nb("BueGjennom"), en("CircumcircularArc")]),
    build("SectorThrough", &[O, O, O], 3, &[nb("SektorGjennom"), en("CircumcircularSector")]),
    build("Semicircle", &[O, O], 2, &[nb("Halvsirkel"), en("Semicircle")]),
    build("CompassSegment", &[O, O], 2, &[nb("Passer"), en("Compass")]),
    build("Compass", &[O, O, O], 3, &[nb("Passer"), en("Compass")]),
    // Rommet. Navn planet også har, hører til rommet bare når et argument gjør det.
    row(Op::Space(S::Line), (2, 2), &[nb("Linje"), en("Line")]),
    row(Op::Space(S::Segment), (2, 2), &[nb("Linjestykke"), en("Segment")]),
    row(Op::Space(S::Vector), (1, 3), &[nb("Vektor"), en("Vector")]),
    row(Op::Space(S::Midpoint), (1, 2), &[nb("Midtpunkt"), en("Midpoint")]),
    row(Op::Space(S::Polygon), (3, ANY), &[nb("Mangekant"), en("Polygon")]),
    row(Op::Space(S::Normal), (2, 2), &[nb("Normal"), nb("Vinkelrett"), en("Perpendicular")]),
    row(Op::Space(S::Intersect), (2, 3), &[nb("Skjæring"), en("Intersect")]),
    row(Op::Space(S::Plane), (2, 3), &[nb("Plan"), en("Plane")]),
    row(Op::Space(S::Sphere), (2, 2), &[nb("Kule"), en("Sphere")]),
    row(Op::Space(S::Prism), (2, ANY), &[nb("Prisme"), en("Prism")]),
    row(Op::Space(S::Pyramid), (2, ANY), &[nb("Pyramide"), en("Pyramid")]),
    row(Op::Space(S::Cube), (2, 3), &[nb("Kube"), en("Cube")]),
    row(Op::Space(S::Tetrahedron), (2, 3), &[nb("Tetraeder"), en("Tetrahedron")]),
    row(Op::Space(S::Octahedron), (2, 3), &[nb("Oktaeder"), en("Octahedron")]),
    row(Op::Space(S::Dodecahedron), (2, 3), &[nb("Dodekaeder"), en("Dodecahedron")]),
    row(Op::Space(S::Icosahedron), (2, 3), &[nb("Ikosaeder"), en("Icosahedron")]),
    row(Op::Space(S::Cylinder), (2, 3), &[nb("Sylinder"), en("Cylinder")]),
    row(Op::Space(S::Cone), (2, 3), &[nb("Kjegle"), en("Cone")]),
    row(Op::Surface, (7, 9), &[nb("Flate"), en("Surface")]),
    // Kurver og tekster.
    row(Op::Curve, (4, 6), &[nb("Kurve"), en("Curve")]),
    row(Op::NumericOde(OdeOp::Solve), (2, 4), &[nb("NLøsODE"), en("NSolveODE")]),
    row(Op::NumericOde(OdeOp::SlopeField), (1, 2), &[nb("Retningsfelt"), en("SlopeField")]),
    row(Op::Text(TextOp::Plain), (1, 2), &[nb("Tekst"), en("Text")]),
    row(Op::Text(TextOp::Latex), (1, 2), &[both("LaTeX")]),
    // Steder fra uttrykk.
    row(Op::Path(PathOp::Polyline), (1, 1), &[nb("Polylinje"), en("Polyline")]),
    row(Op::Path(PathOp::ValueAt), (2, 2), &[nb("Verdi"), en("ValueAt")]),
    // Målefunksjoner.
    row(Op::Measure(M::X), (1, 1), &[both("x")]),
    row(Op::Measure(M::Y), (1, 1), &[both("y")]),
    row(Op::Measure(M::Distance), (2, 2), &[en("Distance"), nb("Avstand")]),
    row(Op::Measure(M::Angle), (2, 3), &[en("Angle"), nb("Vinkel")]),
    row(Op::Measure(M::Area), (1, 1), &[en("Area"), nb("Areal")]),
    row(Op::Measure(M::Slope), (1, 1), &[en("Slope"), nb("Stigning")]),
    row(Op::Measure(M::Length), (1, 1), &[en("Length"), nb("Lengde")]),
    row(Op::Measure(M::Radius), (1, 1), &[both("Radius")]),
    row(Op::Measure(M::Perimeter), (1, 1), &[en("Perimeter"), nb("Omkrets")]),
    row(Op::Measure(M::Z), (1, 1), &[both("z")]),
    row(Op::Measure(M::Volume), (1, 1), &[en("Volume"), nb("Volum")]),
    row(Op::Measure(M::SurfaceArea), (1, 1), &[en("SurfaceArea"), nb("Overflate")]),
    row(Op::Measure(M::Dot), (2, 2), &[nb("Skalarprodukt"), en("ScalarProduct")]),
    row(Op::Measure(M::IsParallel), (2, 2), &[nb("ErParallell"), en("IsParallel")]),
    row(Op::Measure(M::IsPerpendicular), (2, 2), &[nb("ErVinkelrett"), en("IsPerpendicular")]),
    // Summer, produkter og følger.
    row(
        Op::Series(SeriesOp::Sum),
        (2, 2),
        &[alt("sum"), both("Sum"), nb("Summer"), nb("Rekke"), en("Series")],
    ),
    row(Op::Series(SeriesOp::Product), (2, 2), &[alt("product"), en("Product"), nb("Produkt")]),
    row(Op::Series(SeriesOp::Sequence), (1, ANY), &[nb("Følge"), en("Sequence")]),
    // Lister.
    row(Op::List(L::Make), (0, ANY), &[nb("Liste"), en("List")]),
    row(Op::List(L::MatrixOf), (1, ANY), &[nb("Matrise"), en("Matrix")]),
    row(Op::List(L::Element), (2, 2), &[both("Element")]),
    row(Op::List(L::Sort), (1, 1), &[nb("Sorter"), en("Sort")]),
    row(Op::List(L::Reverse), (1, 1), &[nb("Snu"), en("Reverse")]),
    row(Op::List(L::Unique), (1, 1), &[nb("Unik"), en("Unique")]),
    row(Op::List(L::Filter), (2, 3), &[nb("Filtrer"), en("Filter")]),
    row(Op::List(L::Take), (2, 3), &[nb("Del"), en("Take")]),
    row(Op::List(L::Join), (2, ANY), &[nb("Kombiner"), en("Join")]),
    // `Punkter(sted)` gir punktene til et sted; `Punkter(xer, yer)` setter dem sammen av to lister.
    row(Op::List(L::Points), (1, 2), &[nb("Punkter"), en("Points")]),
    // Oppsummeringene tar én liste eller flere ledd (A8).
    row(Op::List(L::Count), (1, ANY), &[nb("Antall"), en("Count")]),
    row(Op::List(L::Sum), (1, ANY), &[both("Sum"), alt("sum"), nb("Summer")]),
    row(Op::List(L::Product), (1, ANY), &[nb("Produkt"), en("Product"), alt("product")]),
    row(Op::List(L::Min), (1, ANY), &[both("Min"), alt("min")]),
    row(Op::List(L::Max), (1, ANY), &[nb("Maks"), en("Max"), alt("max")]),
    row(Op::List(L::Mean), (1, ANY), &[nb("Snitt"), en("Mean"), nb("Gjennomsnitt"), en("Average")]),
    row(Op::List(L::Median), (1, ANY), &[both("Median")]),
    row(Op::List(L::Deviation), (1, ANY), &[nb("Standardavvik"), en("Stdev"), nb("Stdav")]),
    row(Op::List(L::DeviationP), (1, ANY), &[nb("StandardavvikP"), en("Stdevp"), nb("Stdavp")]),
    row(Op::List(L::Variance), (1, ANY), &[nb("Varians"), en("Variance")]),
    row(Op::List(L::VarianceP), (1, ANY), &[nb("VariansP"), en("Variancep")]),
    row(Op::List(L::Quartile1), (1, ANY), &[nb("Kvartil1"), en("Quartile1")]),
    row(Op::List(L::Quartile3), (1, ANY), &[nb("Kvartil3"), en("Quartile3")]),
    // Vektorregning i planet.
    row(Op::Vector(VectorOp::Projection), (2, 2), &[nb("Projeksjon"), en("Projection")]),
    row(Op::Vector(VectorOp::Unit), (1, 1), &[nb("Enhetsvektor"), en("UnitVector")]),
    row(Op::Vector(VectorOp::Position), (1, 1), &[nb("Vektor"), en("Vector")]),
    // Regresjon.
    row(Op::Regression(R::Proportional), (1, ANY), &[nb("RegProp"), en("FitProp")]),
    row(Op::Regression(R::Linear), (1, ANY), &[nb("RegLin"), en("FitLine")]),
    row(Op::Regression(R::InverseProportional), (1, ANY), &[nb("RegOmvProp"), en("FitInvProp")]),
    row(Op::Regression(R::Polynomial), (1, ANY), &[nb("RegPoly"), en("FitPoly")]),
    row(Op::Regression(R::Exponential), (1, ANY), &[nb("RegEksp"), en("FitExp")]),
    row(Op::Regression(R::NaturalExponential), (1, ANY), &[nb("RegEkspE"), en("FitExpE")]),
    row(Op::Regression(R::Power), (1, ANY), &[nb("RegPot"), en("FitPow")]),
    row(Op::Regression(R::Logarithmic), (1, ANY), &[nb("RegLog"), en("FitLog")]),
    row(Op::Regression(R::Logistic), (1, ANY), &[nb("RegLogistisk"), en("FitLogistic")]),
    row(Op::Regression(R::Sine), (1, ANY), &[nb("RegSin"), en("FitSin")]),
    row(Op::Regression(R::Custom), (2, ANY), &[nb("RegModell"), en("FitModel")]),
    row(Op::Regression(R::RSquared), (1, 2), &[nb("Forklaringsgrad"), both("R2"), en("RSquared")]),
    // Kommandoer som endrer objekter.
    row(Op::Action(A::Color), (2, 4), &[nb("Farge"), en("SetColor")]),
    row(Op::Action(A::Show), (1, ANY), &[nb("Vis"), en("Show")]),
    row(Op::Action(A::Hide), (1, ANY), &[nb("Skjul"), en("Hide")]),
    row(Op::Action(A::SetValue), (2, 2), &[nb("SettVerdi"), en("SetValue")]),
    // Sannsynlighetsfordelinger.
    distribution(Distribution::Binomial, false, &[nb("Binomisk"), en("Binomial")]),
    distribution(Distribution::Binomial, true, &[nb("InversBinomisk"), en("InverseBinomial")]),
    distribution(
        Distribution::Hypergeometric,
        false,
        &[nb("Hypergeometrisk"), en("Hypergeometric"), alt("HyperGeometric")],
    ),
    distribution(
        Distribution::Hypergeometric,
        true,
        &[nb("InversHypergeometrisk"), en("InverseHypergeometric")],
    ),
    distribution(Distribution::Poisson, false, &[both("Poisson")]),
    distribution(Distribution::Poisson, true, &[nb("InversPoisson"), en("InversePoisson")]),
    distribution(Distribution::Normal, false, &[both("Normal"), nb("Normalfordeling")]),
    distribution(Distribution::Normal, true, &[nb("InversNormal"), en("InverseNormal")]),
    distribution(Distribution::Uniform, false, &[both("Uniform")]),
    distribution(Distribution::Uniform, true, &[nb("InversUniform"), en("InverseUniform")]),
    distribution(Distribution::Exponential, false, &[nb("Eksponential"), en("Exponential")]),
    distribution(
        Distribution::Exponential,
        true,
        &[nb("InversEksponential"), en("InverseExponential")],
    ),
    distribution(Distribution::StudentT, false, &[nb("TFordeling"), en("StudentT")]),
    distribution(Distribution::StudentT, true, &[nb("InversT"), en("InverseT")]),
    distribution(Distribution::ChiSquared, false, &[nb("Kjikvadrat"), en("ChiSquared")]),
    distribution(
        Distribution::ChiSquared,
        true,
        &[nb("InversKjikvadrat"), en("InverseChiSquared")],
    ),
    // Regnearket. Navnene godtas uansett store og små bokstaver.
    sheet(SheetOp::Sum, (1, ANY), &[en("sum"), nb("summer")]),
    sheet(SheetOp::Mean, (1, ANY), &[en("mean"), nb("snitt"), nb("gjennomsnitt"), en("average")]),
    sheet(SheetOp::Median, (1, ANY), &[both("median")]),
    sheet(SheetOp::Min, (1, ANY), &[both("min"), both("minimum")]),
    sheet(SheetOp::Max, (1, ANY), &[en("max"), nb("maks"), both("maksimum")]),
    sheet(SheetOp::Count, (1, ANY), &[en("count"), nb("antall")]),
    sheet(
        SheetOp::Stdev,
        (1, ANY),
        &[en("stdev"), nb("stdav"), en("stddev"), alt("stdavs"), nb("standardavvik")],
    ),
    sheet(
        SheetOp::Stdevp,
        (1, ANY),
        &[en("stdevp"), nb("stdavp"), en("stddevp"), nb("standardavvikp")],
    ),
    sheet(SheetOp::Variance, (1, ANY), &[en("variance"), nb("varians"), alt("var")]),
    sheet(SheetOp::Variancep, (1, ANY), &[en("variancep"), nb("variansp"), alt("varp")]),
    sheet(SheetOp::Quartile1, (1, ANY), &[alt("q1"), en("quartile1"), nb("kvartil1")]),
    sheet(SheetOp::Quartile3, (1, ANY), &[alt("q3"), en("quartile3"), nb("kvartil3")]),
    sheet(SheetOp::CountIf, (2, 2), &[en("countif"), nb("antallhvis")]),
    sheet(SheetOp::If, (2, ANY), &[en("if"), nb("hvis")]),
];

/// Radene til én eier, i tabellens rekkefølge.
pub fn of(owner: Owner) -> impl Iterator<Item = &'static Command> {
    COMMANDS.iter().filter(move |c| c.owner() == owner)
}

/// Skrivemåtene til én eier, i tabellens rekkefølge.
pub fn names(owner: Owner) -> impl Iterator<Item = &'static str> {
    of(owner).flat_map(Command::spellings)
}

/// Radene ordnet etter skrivemåte, i tabellens rekkefølge. Motorene slår opp under utregning.
struct Lookup {
    exact: HashMap<&'static str, Vec<&'static Command>>,
    folded: HashMap<String, Vec<&'static Command>>,
}

static LOOKUP: LazyLock<Lookup> = LazyLock::new(|| {
    let mut index = Lookup { exact: HashMap::new(), folded: HashMap::new() };
    for command in COMMANDS {
        for name in command.spellings() {
            index.exact.entry(name).or_default().push(command);
            let folded = index.folded.entry(name.to_lowercase()).or_default();
            if folded.last().is_none_or(|last| last.op != command.op) {
                folded.push(command);
            }
        }
    }
    index
});

/// Alle radene med skrivemåten `written`, akkurat slik.
pub fn named(written: &str) -> impl Iterator<Item = &'static Command> {
    LOOKUP.exact.get(written).into_iter().flatten().copied()
}

/// Den første raden til `owner` med skrivemåten `written`, akkurat slik.
pub fn find(owner: Owner, written: &str) -> Option<&'static Command> {
    named(written).find(|c| c.owner() == owner)
}

/// Som [`find`], uten forskjell på store og små bokstaver.
pub fn find_any_case(owner: Owner, written: &str) -> Option<&'static Command> {
    let found = LOOKUP.folded.get(&written.to_lowercase())?;
    found.iter().copied().find(|c| c.owner() == owner)
}

/// Den første norske (eller felles) skrivemåten av operasjonen: den motorene selv skriver når de
/// bygger et kall.
pub fn norwegian(op: Op) -> &'static str {
    let names = get(op).map_or(&[] as &[Name], |c| c.names);
    names
        .iter()
        .find(|n| matches!(n.language, Language::Norwegian | Language::Both))
        .map_or_else(|| name(op), |n| n.text)
}

/// Operasjonen `written` står for hos `owner` når den skrives fullt ut; tilleggsskrivemåtene
/// ([`Language::Alternative`]) teller ikke.
pub fn proper(owner: Owner, written: &str) -> Option<Op> {
    let row = find(owner, written)?;
    row.names
        .iter()
        .any(|n| n.text == written && n.language != Language::Alternative)
        .then_some(row.op)
}

/// Radene som deler skrivemåten `written`, uten forskjell på store og små bokstaver.
fn rows_named(written: &str) -> impl Iterator<Item = &'static Command> {
    LOOKUP.folded.get(&written.to_lowercase()).into_iter().flatten().copied()
}

/// Hvor mange av parameterne `params` i en form i brukshjelpen som står foran semikolonet i et
/// kall til `written`; `None` når formen ikke har valg. `Løs` har bare valg i formen som er
/// signaturen; betingelsene etter likningen skilles med komma.
pub fn options_after(written: &str, params: &[&str]) -> Option<usize> {
    rows_named(written).find_map(|row| {
        let main = row.main_parameters()?;
        let solving =
            matches!(row.op, Op::Cas(CasOp::Solve | CasOp::ComplexSolve | CasOp::NumericSolve));
        (main < params.len()
            && row.arity.accepts(params.len())
            && (!solving || row.signature == params))
            .then_some(main)
    })
}

/// Oppsettet av valg et kall til `written` kan ha: det første raden sier noe annet enn
/// [`Layout::Flat`], og [`Layout::Grouped`] går foran.
pub fn layout_of(written: &str) -> Layout {
    let mut found = Layout::Flat;
    for row in rows_named(written) {
        match (found, row.layout()) {
            (_, Layout::Grouped) => return Layout::Grouped,
            (Layout::Flat, layout) => found = layout,
            _ => {}
        }
    }
    found
}

/// Antall «hva»-argumenter når alle radene med navnet har valgene etter et fast antall.
/// Bare da er et komma foran valgene en feil; delte navn (`Nullpunkt` hos geometrien) kan tolke
/// kommaene annerledes.
pub fn strict_main(written: &str) -> Option<usize> {
    let mut rows = rows_named(written).peekable();
    rows.peek()?;
    let mut main = None;
    for row in rows {
        match (row.layout(), main) {
            (Layout::After(n), None) => main = Some(usize::from(n)),
            (Layout::After(n), Some(m)) if usize::from(n) == m => {}
            _ => return None,
        }
    }
    main
}

/// Raden for en operasjon.
pub fn get(op: Op) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.op == op)
}

/// Den første skrivemåten av operasjonen.
pub fn name(op: Op) -> &'static str {
    get(op).map_or("", Command::name)
}

/// Eierne av `written` som spørres før `owner`, etter [`PRECEDENCE`].
pub fn ahead_of(owner: Owner, written: &str) -> impl Iterator<Item = Owner> {
    PRECEDENCE.into_iter().take_while(move |o| *o != owner).filter(|o| find(*o, written).is_some())
}

/// Er `written` en CAS-kommando skrevet med bare små bokstaver, og ikke navnet på en innebygd
/// funksjon? Foran `(` leses den som et kall også uten en kontekst som kjenner kommandoene.
pub(crate) fn is_lowercase_command_word(written: &str) -> bool {
    static WORDS: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
        names(Owner::Cas)
            .map(str::to_lowercase)
            .filter(|n| !crate::is_builtin_function(n))
            .collect()
    });
    WORDS.contains(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_well_formed() {
        for c in COMMANDS {
            assert!(!c.names.is_empty());
            assert!(c.arity.min <= c.arity.max, "{}", c.name());
            let mut seen = std::collections::BTreeSet::new();
            assert!(c.spellings().all(|n| !n.is_empty() && seen.insert(n)), "{}", c.name());
            assert_eq!(c.owner() == Owner::Cas, !c.signature.is_empty(), "{}", c.name());
        }
    }

    /// En operasjon har én rad.
    #[test]
    fn each_operation_has_one_row() {
        for (i, c) in COMMANDS.iter().enumerate() {
            assert!(COMMANDS[..i].iter().all(|other| other.op != c.op), "{:?}", c.op);
        }
    }

    /// Innen én eier står et navn for én operasjon. Konstruksjonen er unntaket: der velger
    /// argumentene mellom variantene.
    #[test]
    fn a_name_means_one_thing_per_owner() {
        for c in COMMANDS.iter().filter(|c| c.owner() != Owner::Construction) {
            for name in c.spellings() {
                assert_eq!(find(c.owner(), name).map(|f| f.op), Some(c.op), "{name}");
            }
        }
    }

    #[test]
    fn precedence_lists_every_owner_once() {
        for c in COMMANDS {
            assert_eq!(PRECEDENCE.iter().filter(|o| **o == c.owner()).count(), 1);
        }
    }
}
