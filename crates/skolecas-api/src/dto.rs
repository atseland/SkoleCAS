//! Typene som sendes mellom Rust og brukergrensesnittet.

use crate::format::pixel_decimals;
use crate::toolbox::ValueQuestion;
use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use skolecas_expr::{Message, Param};

/// Utsnitt av verdensplanet og størrelsen det tegnes i (CSS-piksler).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub xmin: f64,
    pub xmax: f64,
    pub ymin: f64,
    pub ymax: f64,
    pub width_px: f64,
    pub height_px: f64,
}

/// Utseendet til et tegneelement. Mål er i skjermpiksler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    /// CSS-farge, eller navnet på en CSS-variabel (`--grid`) slik at temaet bestemmer fargen.
    pub color: String,
    /// Strektykkelse.
    pub width: f32,
    /// Vekselvis strek og mellomrom; `None` er heltrukken linje.
    pub dash: Option<Vec<f32>>,
    pub fill_opacity: f32,
    /// Diameter for punkter, skriftstørrelse for tekst.
    pub point_size: f32,
}

/// Hvilken akse et aksenavn hører til.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AxisId {
    X,
    Y,
}

/// Ett primitivt tegneelement i verdenskoordinater.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DrawItem {
    Polyline {
        points: Vec<[f64; 2]>,
        style: Style,
        /// Objektet linjen viser; `None` for rutenett og akser.
        object: Option<u64>,
    },
    Point {
        pos: [f64; 2],
        style: Style,
        label: Option<String>,
        object: Option<u64>,
        /// Kan punktet dras med pekeren?
        draggable: bool,
    },
    /// `pos` er venstre ende av grunnlinjen. `axis` er satt for navnet på en akse; grensesnittet
    /// tegner det som en boks eleven kan redigere (eksporter tegner det som vanlig tekst).
    Text {
        pos: [f64; 2],
        text: String,
        style: Style,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        axis: Option<AxisId>,
    },
    /// Lukket flate; fylles med `style.fill_opacity`.
    Polygon { points: Vec<[f64; 2]>, style: Style, object: Option<u64> },
    /// `radius` er i verdensenheter.
    Circle { center: [f64; 2], radius: f64, style: Style, object: Option<u64> },
    /// Punkt med et annet merke enn en fylt sirkel.
    Marker {
        pos: [f64; 2],
        shape: skolecas_geo::PointStyle,
        style: Style,
        label: Option<String>,
        object: Option<u64>,
        draggable: bool,
    },
    /// Tekstobjekt; `pos` er venstre ende av grunnlinjen. `plain` brukes der LaTeX ikke kan
    /// settes.
    TextBox {
        pos: [f64; 2],
        text: String,
        latex: bool,
        plain: String,
        style: Style,
        object: u64,
        draggable: bool,
    },
    /// Flate satt sammen av ringer som ikke overlapper.
    Region { rings: Vec<Vec<[f64; 2]>>, style: Style, object: Option<u64> },
    /// Glider i grafikkfeltet; `pos` er venstre ende av sporet.
    Slider {
        pos: [f64; 2],
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        text: String,
        style: Style,
        object: u64,
        fixed: bool,
    },
    /// Valgt bakgrunnsfarge; fyller hele visningen.
    Background { color: String },
    /// Sporet etter et punkt: prikker med samme farge.
    Dots { points: Vec<[f64; 2]>, style: Style, object: u64 },
    /// Sporet etter andre former; tegnes svakt.
    Ghost { items: Vec<DrawItem>, object: u64 },
}

/// Svaret på `draw_list`: tegnelisten og det visningen trenger til utsnittet den gjelder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsFrame {
    #[serde(flatten)]
    pub list: DrawList,
    /// Desimalene koordinaten under pekeren vises med.
    pub pointer_decimals: u8,
}

impl GraphicsFrame {
    pub(crate) fn new(list: DrawList, vp: &Viewport) -> Self {
        // Det lille tillegget gjør at avrundingsfeil i utsnittet ikke gir en desimal ekstra.
        let units_per_px = (vp.xmax - vp.xmin) / vp.width_px * (1.0 + 1e-9);
        GraphicsFrame { list, pointer_decimals: pixel_decimals(units_per_px) }
    }
}

/// Tegneliste; elementene tegnes i rekkefølge.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DrawList {
    pub items: Vec<DrawItem>,
}

/// Hva slags objekt en rad i algebrafeltet er.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObjectKind {
    Number,
    Function,
    Equation,
    Point,
    List,
    Text,
    Angle,
    Line,
    Segment,
    Ray,
    Circle,
    Polygon,
    Vector,
    Curve,
    Inequality,
    Point3,
    Vector3,
    Line3,
    Segment3,
    Plane,
    Sphere,
    Circle3,
    Polygon3,
    Solid,
    Surface,
    Curve3,
    Conic,
    Matrix,
    Locus,
    Arc,
    Sector,
}

/// En utregnet verdi, klar til visning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueDto {
    pub text: String,
    pub latex: String,
}

/// Tegnet foran en resultatlinje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResultSign {
    Equals,
    Approx,
    /// Pil: likninger, løsninger og svar på kommandoer.
    Gives,
    /// Inndataene er beholdt uregnet.
    Check,
}

/// Én linje i et svar, klar til visning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultLine {
    pub sign: ResultSign,
    pub value: ValueDto,
    /// Betingelsen som gjelder alle løsningene i `value`, når den er tatt ut av svaret og står
    /// under det («gjelder når a ≥ 0»). `text` begynner med «når»; `latex` er bare betingelsene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<ValueDto>,
}

/// Hva slags ekstremalpunkt et punkt er.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Extremum {
    /// Toppunkt.
    Max,
    /// Bunnpunkt.
    Min,
}

/// Innstillingene til en glider.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SliderDto {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// En feil fra motoren, i samme form overalt: koden og parametrene grensesnittet oversetter ut
/// fra (`error.<code>` i feilkatalogen), og teksten på bokmål som reserve for ukjente koder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorDto {
    pub code: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<Cow<'static, str>, Param>,
    pub message: String,
}

impl From<Message> for ErrorDto {
    fn from(m: Message) -> Self {
        let message = m.to_string();
        ErrorDto { code: m.code.into_owned(), params: m.params, message }
    }
}

/// Meldingen på bokmål.
impl std::fmt::Display for ErrorDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<ErrorDto> for Message {
    fn from(e: ErrorDto) -> Self {
        Message { code: e.code.into(), params: e.params }
    }
}

impl ErrorDto {
    /// Parameteren `name`, når den er ren tekst.
    pub fn text_param(&self, name: &str) -> Option<&str> {
        match self.params.get(name)? {
            Param::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// Et objekt i algebrafeltet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectDto {
    pub id: u64,
    pub name: Option<String>,
    pub kind: ObjectKind,
    /// Kanonisk tekstform.
    pub text: String,
    pub latex: String,
    pub visible: bool,
    /// Navnet på CSS-variabelen med objektets farge.
    pub color: String,
    /// Strektykkelse i grafikkvisningen.
    pub line_width: f32,
    /// Vises eksakt (`true`) eller som desimaltall.
    pub exact: bool,
    /// Eksakt forenklet form fra CAS, når den finnes og skiller seg fra definisjonen.
    pub exact_value: Option<ValueDto>,
    /// Desimalverdien, for objekter som har en tallverdi som ikke står i definisjonen.
    pub decimal_value: Option<ValueDto>,
    /// Linjene som vises under definisjonen, i formen raden er satt til.
    #[serde(default)]
    pub result: Vec<ResultLine>,
    /// For ekstremalpunkter på en graf: topp- eller bunnpunkt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extremum: Option<Extremum>,
    pub slider: Option<SliderDto>,
    pub error: Option<ErrorDto>,
    /// Verdien venter på at en dra- eller gliderbevegelse skal slippes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pending: bool,
    /// Undertype og likningsform for kjeglesnitt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conic: Option<crate::ConicDto>,
    /// For objekter som kan være punkt eller vektor: `true` når det er vektoren.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector_form: Option<bool>,
    /// For ja/nei-svar (`ErParallell`): svaret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boolean: Option<bool>,
    /// Objektet etterlater et spor.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trace: bool,
    /// Punktet er funnet ved et numerisk søk i dette intervallet; det kan finnes flere utenfor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub searched: Option<(f64, f64)>,
    /// Det numeriske søket bak punktet kunne ikke se alle løsningene, så det kan mangle noen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub incomplete: bool,
    /// Punktet er funnet numerisk, ikke eksakt: verdiene er avrundet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub approximate: bool,
    /// En funksjon det ikke ble funnet noen verdier for, så den har ingen graf.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_values: bool,
    /// En funksjon som nådde taket for dybde eller antall kall, så grafen ikke tegnes. Aldri
    /// sann samtidig med `no_values`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub too_heavy: bool,
    /// Forklaringen under en tom løsningsmengde.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<ErrorDto>,
}

/// Svaret på en inntasting eller redigering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum InputResult {
    Ok {
        object: Box<ObjectDto>,
    },
    /// `start` og `end` er posisjoner i UTF-16-enheter, slik JavaScript teller.
    Error {
        #[serde(flatten)]
        error: ErrorDto,
        start: usize,
        end: usize,
    },
}

/// Knappen som ble brukt på en CAS-rad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CasMode {
    Exact,
    Numeric,
    Solve,
    Factor,
    Expand,
    Derivative,
    Integral,
    /// Løs numerisk.
    NSolve,
    /// Behold inntastingen uregnet.
    Keep,
}

/// Hvor godt utfallet av en CAS-rad er.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CasStatus {
    /// Utdata er et svar.
    Ok,
    Error,
}

/// En nummerert rad i CAS-visningen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CasRowDto {
    /// Radnummeret, fra 1. Brukes i `$n`.
    pub row: usize,
    pub input: String,
    pub mode: CasMode,
    pub input_latex: String,
    /// Inndataen skrevet som formel over svaret, for et likningssett (klamme med én likning per
    /// linje) og for en sjekk (`a == 3`, vist med ≟; Q13). Andre rader viser bare tekstfeltet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_display: Option<String>,
    pub output: Option<ValueDto>,
    /// Linjene som viser svaret.
    #[serde(default)]
    pub result: Vec<ResultLine>,
    /// Svaret kan skrives både eksakt og som desimaltall, og de to formene er ulike. Bare da viser
    /// grensesnittet knappen som bytter form (`cas_flip`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alternate: bool,
    pub status: CasStatus,
    pub error: Option<ErrorDto>,
    /// Raden er en sammenligning av tall som er avgjort: sann eller usann. Grensesnittet skriver
    /// svaret med ord på valgt språk; `result` har en nøytral tekst («true»/«false»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boolean: Option<bool>,
    /// Raden vises som et objekt i grafikken.
    pub shown: bool,
    /// Svaret er bare et tall, raden definerer ikke et navn og vises ikke i grafikken: det er
    /// ingenting å vise, så grensesnittet skjuler øyet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub number_only: bool,
    /// Navnet raden definerer for senere rader. En rad uten navn som viser et objekt med synlig
    /// navnelapp i grafikken (`(1, 2)` blir `A`), definerer også navnet, og svaret står som
    /// `A = (1, 2)` (`cas_names`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defines: Option<String>,
    /// Raden er en likning som er regnet ut uten å bli løst; grensesnittet merker den «Likning».
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub equation: bool,
    /// Raden kan leses både som definisjon og som likning (`a = 3`); `None` for alle andre rader.
    /// Grensesnittet viser lappen med et valg, og «Mente du:» når lesingen er uklar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpretation: Option<InterpretationDto>,
    /// Forklaringen under svaret: hva en tom løsningsmengde betyr (brukes i utskriften).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<ErrorDto>,
    /// «Fra figuren: a = 1, b = 1»: navnene raden bruker som er hentet fra objektene i dokumentet,
    /// med verdiene de har nå. Radlokale definisjoner og objekter raden selv har vist i grafikken,
    /// er ikke med. En rad som viser til svaret på en annen med `$n`, arver merket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_figure: Option<ErrorDto>,
    /// «Nye punkter: A = (0, 0), B = (4, 0)»: de frie punktene objektet raden viser er laget av,
    /// når ingen rad viser dem selv. Et punkt står under den første raden som bruker det.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_points: Option<ErrorDto>,
    /// Raden er et objekt laget med verktøy eller en konstruksjonskommando (`c = Sirkel(A, B)`).
    /// Grensesnittet viser inndataen med en fargeprikk og aldri merkelappen «Definisjon» eller
    /// «Likning». Svarlinjene (`result`) er tomme, bortsett fra en sirkel: den svarer med
    /// likningen sin, og de linjene vises.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub figure: bool,
    /// Id-en til objektet raden eier og viser i grafikken; `None` når raden ikke vises. Alle
    /// radfunksjonene (glider, egenskaper, nytt navn, meny) finner objektet med den, også når
    /// raden ikke har noe navn (`x^2 + y^2 = 9`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<u64>,
    /// Alt raden eier: `object` og det som hører med (sidene i en mangekant, frie punkter den
    /// bygger på). Utskriften lister ikke disse objektene en gang til.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owns: Vec<u64>,
    /// Gliderne raden bruker uten å eie dem (`a` i `f(x) := a x^2` etter «Lag glidere»). Hver
    /// glider eies av sin egen rad, der den vises.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sliders: Vec<u64>,
    /// Navnene som må bli glidere før raden kan vises (`a` i `f(x) := a x^2` uten `a`). Raden
    /// spør eleven med «Lag glidere» i stedet for å lage dem ved Enter (brukerens valg S1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undefined_names: Vec<String>,
    /// Raden som definerer navnet denne raden gjelder: ett navn har én definisjon (R-a, brukerens
    /// valg 2026-12-09, Q10). Satt når raden definerer et navn som alt er definert i en rad over
    /// (`f(x) := …` etter `f(x) := …`; feilen «f er alt definert i rad n»), når `a = 5` er nektet
    /// fordi `a` er definert over (feilen «a er definert i rad n …», Q13), og når `f(x) = 2` leses
    /// som likning med den definerte f (merknaden «f er definert i rad n», H2). Grensesnittet viser
    /// knappen som går til raden. Utledes hver gang, så det lagres ikke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defined_in: Option<usize>,
    /// Raden er nektet fordi `=` ikke svarer sann eller usann (Q13, brukerens valg 2026-12-09):
    /// grensesnittet viser knappen «Sjekk i stedet om …», som gjør raden om til `lhs == rhs`
    /// (`cas_check`). Utledes hver gang, så det lagres ikke.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_check: bool,
    /// Raden hører til den andre flaten (2D eller 3D), og dette er det raden kan gjøres om til.
    /// Utledes hver gang av feilen raden har, så det lagres ikke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<RowOfferDto>,
    /// Raden er et deloppgavemerke (`b)`, `docs/besvarelse.md` P3), og dette er bokstaven. Raden
    /// vises som overskrift og har ikke svar; `note` sier fra når bokstaven alt står over i
    /// loggen. Utledes av inndataen, så det lagres ikke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtask: Option<String>,
}

/// Tilbudet en rad får når den står på feil flate (to flater, `docs/to-flater.md`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RowOfferDto {
    /// Raden er et romuttrykk skrevet i 2D («Flytt til 3D»): `cas_move_to_space` flytter den.
    MoveToSpace,
    /// Raden er skrevet om til den virker i 3D («Mente du: …», et punkt med to koordinater):
    /// grensesnittet bytter inndataen til `text` med `cas_eval`, som for alle andre redigeringer.
    Rewrite { text: String },
}

/// Hvordan en rad som både kan være en definisjon og en likning, leses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CasReading {
    Definition,
    Equation,
    /// Reglene avgjør ikke; grensesnittet spør eleven.
    Ask,
}

/// Lesingen av en rad som kan være både definisjon og likning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterpretationDto {
    pub reading: CasReading,
    /// Variabelen en likning løses i: navnet, eller parameteren til en funksjon.
    pub variable: String,
}

/// Svaret fra `cas_eval`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum CasResult {
    Ok {
        row: Box<CasRowDto>,
    },
    /// `start` og `end` er posisjoner i UTF-16-enheter.
    Error {
        #[serde(flatten)]
        error: ErrorDto,
        start: usize,
        end: usize,
    },
}

/// Et forslag til noe man kan gjøre med et objekt. Grensesnittet oversetter `key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionDto {
    pub key: String,
    /// `false` så lenge ingen motor kan utføre forslaget.
    pub available: bool,
}

/// Utfallet av et forslag på en graf.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionResult {
    /// Antall nye punkter.
    pub created: usize,
    /// Antall løsninger, også dem som fantes som punkter fra før.
    pub found: usize,
    /// Intervallet det er søkt numerisk i, når det kan finnes flere løsninger utenfor.
    pub searched: Option<(f64, f64)>,
    /// Det numeriske søket kunne ikke se alle løsningene i intervallet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub incomplete: bool,
}

/// Et klikk i en visning med et verktøy valgt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolClick {
    pub app: String,
    pub tool: String,
    pub view: String,
    /// Klikket i verdenskoordinater.
    pub x: f64,
    pub y: f64,
    /// Verdensenheter per skjermpiksel, til treffsøking.
    pub units_per_px: f64,
    /// Objektet under pekeren, hvis noe. Treffsøket gjøres uansett i Rust.
    pub object: Option<u64>,
    /// Synlig `x`-intervall; skjæringer med grafer søkes der.
    #[serde(default)]
    pub x_range: Option<[f64; 2]>,
}

/// Hva et klikk med et verktøy førte til.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolStatus {
    /// Klikket kunne ikke brukes.
    Ignored,
    /// Verktøyet venter på flere klikk.
    Pending,
    /// Verktøyet venter på et tall (lengde, radius, vinkel, faktor eller antall).
    NeedsValue,
    Created,
    Error,
}

/// Hva neste valg i et verktøy bør være.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NextPickDto {
    Point,
    Object,
    /// Et objekt eller et punkt.
    Either,
}

/// Svaret på et klikk med et verktøy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolResult {
    pub status: ToolStatus,
    /// Eksisterende objekter som er valgt så langt.
    pub selected: Vec<u64>,
    /// Navnene på `selected`, i samme rekkefølge, til hjelpepillen.
    pub selected_names: Vec<String>,
    /// Antall valg så langt, også punkter som først lages når verktøyet fullføres.
    pub picks: usize,
    /// Hva neste valg bør være, når verktøyet venter på mer og vet det.
    pub next: Option<NextPickDto>,
    pub created: Vec<u64>,
    pub error: Option<ErrorDto>,
    /// Spørsmålet når `status` er [`ToolStatus::NeedsValue`].
    pub asks: Option<ValueQuestion>,
}

/// Objektet under pekeren.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickDto {
    pub id: u64,
    pub point: bool,
    /// Kan objektet dras?
    pub draggable: bool,
}

/// En fil i listen over nylig brukte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentDto {
    pub path: String,
    pub name: String,
}

/// Tilstanden til dokumentet, til vindustittel og knapper.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentState {
    /// `None` for et dokument som aldri er lagret.
    pub name: Option<String>,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Skiller innholdet på flaten fra det forrige; hver flate har sitt eget nummer, nytt etter
    /// «Ny», «Åpne» og gjenoppretting.
    pub generation: u64,
    /// Skiller dokumentet fra det forrige; nytt bare etter «Ny», «Åpne» og gjenoppretting, ikke
    /// ved flatebytte. Grensesnittet nullstiller dokumenttilstanden når den endres.
    pub document_generation: u64,
    /// Nummeret på innholdet slik det er nå, på flaten som er valgt.
    pub revision: u64,
    /// Flaten som er valgt (`set_surface`). `generation`, `revision`, `can_undo` og `can_redo`
    /// gjelder den.
    pub surface: crate::SurfaceKind,
}

/// Svaret fra kalkulatoren: eksakt form og desimaltall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalcDto {
    pub input_latex: String,
    pub exact: ValueDto,
    pub decimal: ValueDto,
    /// Svaret slik motoren kan lese det igjen, likt på alle språk. Sendes tilbake blant de
    /// tidligere svarene; visningstekstene (`… når …`) kan ikke tolkes.
    pub reuse: String,
    /// Linjene når eksakte svar vises, og når desimaltall vises.
    pub result: Vec<ResultLine>,
    pub decimal_result: Vec<ResultLine>,
    /// Forklaringen under en tom løsningsmengde.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<ErrorDto>,
    /// Svaret på de andre språkene når ordlyden er en annen der, så historikken i grensesnittet
    /// følger språkvalget.
    pub translations: Vec<CalcTranslation>,
}

/// Et svar fra kalkulatoren skrevet på språket `language`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalcTranslation {
    pub language: skolecas_doc::Language,
    pub input_latex: String,
    pub exact: ValueDto,
    pub decimal: ValueDto,
    pub result: Vec<ResultLine>,
    pub decimal_result: Vec<ResultLine>,
}

/// Svaret fra `calculate`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum CalcResult {
    Ok {
        answer: Box<CalcDto>,
    },
    /// `start` og `end` er posisjoner i UTF-16-enheter.
    Error {
        #[serde(flatten)]
        error: ErrorDto,
        start: usize,
        end: usize,
    },
}
