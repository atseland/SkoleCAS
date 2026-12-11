//! Regresjonsvisningen i CAS-panelet (docs/regresjon.md): måledata skrevet i en x/y-tabell blir
//! raden `data := {…}`, modellene regnes ut med forklaringsgrad, modellen eleven peker på tegnes
//! stiplet uten å bli et objekt, og «Bruk modellen» skriver raden `g(x) := RegLin(data)`.
//!
//! Alt regnes med de samme kommandoene som raden eleven får, i en kopi av konstruksjonen, så
//! forklaringsgraden og streken i forhåndsvisningen er de samme som etter «Bruk modellen».

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::commands::{self, Op, RegressionOp};
use skolecas_expr::{Expr, Message, find_decimal_comma, msg, to_text};
use skolecas_geo::{Construction, Definition, ObjectId};

use crate::cas_rows::defined_names;
use crate::document;
use crate::errors::geo_error;
use crate::table::{ManualTable, field, literal};
use crate::wire::{arguments, reply};
use crate::{CasMode, CasResult, DrawItem, DrawList, ErrorDto, Host, Session, Viewport};

/// Flest punkter i et datasett.
const MAX_POINTS: usize = 1000;
/// Gradene velgeren for polynom tilbyr.
const DEGREES: std::ops::RangeInclusive<u32> = 2..=7;

/// Modellene, i rekkefølgen visningen viser dem (docs/regresjon.md, Q10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelKind {
    Proportional,
    Linear,
    InverseProportional,
    Polynomial,
    Power,
    Exponential,
    Logarithmic,
    Logistic,
    Sine,
    Custom,
}

pub const MODEL_KINDS: [ModelKind; 10] = [
    ModelKind::Proportional,
    ModelKind::Linear,
    ModelKind::InverseProportional,
    ModelKind::Polynomial,
    ModelKind::Power,
    ModelKind::Exponential,
    ModelKind::Logarithmic,
    ModelKind::Logistic,
    ModelKind::Sine,
    ModelKind::Custom,
];

/// Valgene som gjelder modellene: graden til polynomet, formen på eksponentialmodellen og den
/// egne modellen slik eleven skrev den.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelOptions {
    pub degree: u32,
    /// `a·e^(kx)` i stedet for `a·b^x`.
    pub natural: bool,
    pub custom: String,
}

/// Én modell tilpasset dataene.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFit {
    pub kind: ModelKind,
    /// Kommandoen raden får, på språket i grensesnittet: `RegLin(data)`.
    pub command: String,
    /// Modellen er tilpasset dataene, så den kan forhåndsvises og brukes.
    pub fitted: bool,
    /// Forklaringsgraden; `None` når modellen ikke er tilpasset, og når den er det, men R² ikke er
    /// definert (alle y-verdiene er like og modellen treffer dem ikke).
    pub r_squared: Option<f64>,
    /// Hvorfor modellen ikke passer dataene. `None` sammen med `fitted: false` betyr at den egne
    /// modellen ikke er skrevet ennå.
    pub error: Option<ErrorDto>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataReply {
    /// Listen dataene ligger i; `None` når tabellen ennå er tom.
    pub id: Option<u64>,
    pub error: Option<ErrorDto>,
}

/// Navnet på kommandoen for `op` på språket i grensesnittet.
fn command_name(op: RegressionOp, language: skolecas_doc::Language) -> &'static str {
    let op = Op::Regression(op);
    let english = commands::get(op).and_then(|c| {
        c.names.iter().find(|n| n.language == commands::Language::English).map(|n| n.text)
    });
    match (language, english) {
        (skolecas_doc::Language::En, Some(name)) => name,
        _ => commands::norwegian(op),
    }
}

/// Kommandoen som tilpasser modellen `kind` til listen `data`; `None` for en tom egen modell.
fn command(
    kind: ModelKind,
    data: &str,
    options: &ModelOptions,
    language: skolecas_doc::Language,
) -> Option<String> {
    use RegressionOp as R;
    let op = match kind {
        ModelKind::Proportional => R::Proportional,
        ModelKind::Linear => R::Linear,
        ModelKind::InverseProportional => R::InverseProportional,
        ModelKind::Polynomial => R::Polynomial,
        ModelKind::Power => R::Power,
        ModelKind::Exponential if options.natural => R::NaturalExponential,
        ModelKind::Exponential => R::Exponential,
        ModelKind::Logarithmic => R::Logarithmic,
        ModelKind::Logistic => R::Logistic,
        ModelKind::Sine => R::Sine,
        ModelKind::Custom => R::Custom,
    };
    let name = command_name(op, language);
    match kind {
        ModelKind::Polynomial => {
            let degree = options.degree.clamp(*DEGREES.start(), *DEGREES.end());
            Some(format!("{name}({data}; {degree})"))
        }
        ModelKind::Custom => {
            let model = options.custom.trim();
            (!model.is_empty()).then(|| format!("{name}({data}; {model})"))
        }
        _ => Some(format!("{name}({data})")),
    }
}

/// Et ledig navn i `c` og i CAS-radene: `stem`, ellers `stem_2`, `stem_3` …
#[expect(
    clippy::expect_used,
    reason = "søket går gjennom uendelig mange navn, og bare endelig mange er tatt"
)]
fn free_name(c: &Construction, stem: &str) -> String {
    let taken = defined_names(&document::rows(c));
    let free = |n: &String| !c.name_taken(n) && !taken.contains(n);
    std::iter::once(stem.to_owned())
        .chain((2..).map(|i| format!("{stem}_{i}")))
        .find(free)
        .expect("uendelig mange navn")
}

/// Et talluttrykk uten navn i, som `2`, `-1.5`, `1/2` eller `sqrt(2)`.
fn constant(e: &Expr) -> bool {
    e.free_symbols().is_empty()
        && skolecas_expr::eval_f64(e, &skolecas_expr::EmptyEnv).is_ok_and(f64::is_finite)
}

/// Punktene i en liste skrevet rett ut med punkter, som tekst til tabellen; en tom liste gir
/// ingen rader. Koordinatene er tall eller talluttrykk (`(1/2, 2)`), slik eleven skrev dem.
fn points_of(o: &skolecas_geo::GeoObject) -> Option<Vec<[String; 2]>> {
    let Definition::Expression(Expr::List(items)) = &o.definition else { return None };
    items
        .iter()
        .map(|item| match item {
            Expr::Tuple(pair) => match pair.as_slice() {
                [x, y] if constant(x) && constant(y) => Some([to_text(x), to_text(y)]),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Lister et deloppgavemerke holder skjult ([`crate::cas_rows::Row::parked`]): de vises ikke, og
/// raden er merket, så de er ikke datasett.
fn parked(c: &Construction) -> Vec<ObjectId> {
    document::rows(c).iter().filter_map(crate::cas_rows::Row::parked).collect()
}

/// Et datasett: en liste skrevet rett ut med punkter, eller tom, som ikke er holdt skjult.
fn dataset(c: &Construction, id: u64) -> Option<&skolecas_geo::GeoObject> {
    let hidden = parked(c);
    c.get(ObjectId(id)).filter(|o| !hidden.contains(&o.id) && points_of(o).is_some())
}

/// Tallet i et felt i tabellen. Et talluttrykk (`1/2`, `log(2, 8)`) står som eleven skrev det, så
/// det forblir eksakt. Desimaltegnet er punktum som ellers i appen (brukerens valg 2026-12-03):
/// `2,5` gir feilen «Bruk punktum som desimaltegn: 2.5». Grensesnittet gjør om komma i tall som
/// limes inn fra et regneark, og sier fra (brukerens valg 2026-12-10, docs/regresjon.md).
fn number(c: &Construction, text: &str) -> Result<Expr, ErrorDto> {
    let text = text.trim();
    match c.parse(text) {
        Ok(e) if constant(&e) && !literal(&e) => Ok(e),
        _ => match find_decimal_comma(text) {
            Some(comma) => Err(comma.message().into()),
            None => field(c, text),
        },
    }
}

impl Session {
    /// Datasettene: lister skrevet rett ut med punkter (de tabellen kan vise og rette), også en
    /// liste eleven har tømt i tabellen.
    pub fn regression_datasets(&self) -> Vec<ManualTable> {
        let c = self.construction();
        let hidden = parked(c);
        c.objects()
            .filter(|o| !hidden.contains(&o.id))
            .filter_map(|o| {
                let rows = points_of(o)?;
                Some(ManualTable { id: o.id.0, name: o.name.clone(), rows })
            })
            .collect()
    }

    /// Skriv punktene i tabellen til datasettet `id`, eller til en ny rad `data := {…}` nederst.
    /// Rader der begge feltene er tomme hoppes over. En tom tabell lager ingen rad, og tømmes et
    /// datasett, blir raden stående med en tom liste, så modellene som bygger på den, ikke
    /// forsvinner. Flere enn [`MAX_POINTS`] punkter avvises hele, før noe endres.
    pub fn regression_data_set(
        &mut self,
        id: Option<u64>,
        rows: &[[String; 2]],
    ) -> Result<Option<u64>, ErrorDto> {
        let c = self.construction();
        let existing = match id {
            None => None,
            Some(id) => Some(
                dataset(c, id)
                    .map(|o| (o.id, o.name.clone()))
                    .ok_or_else(|| ErrorDto::from(msg!("notFound")))?,
            ),
        };
        let filled: Vec<&[String; 2]> =
            rows.iter().filter(|[x, y]| !(x.trim().is_empty() && y.trim().is_empty())).collect();
        if filled.len() > MAX_POINTS {
            return Err(
                msg!("regression.tooManyPoints", max = MAX_POINTS, count = filled.len()).into()
            );
        }
        let points = filled
            .into_iter()
            .map(|[x, y]| Ok(Expr::Tuple(vec![number(c, x)?, number(c, y)?])))
            .collect::<Result<Vec<_>, ErrorDto>>()?;
        let list = Expr::List(points);
        let (row, name) = match &existing {
            None if matches!(&list, Expr::List(p) if p.is_empty()) => return Ok(None),
            None => (None, free_name(c, "data")),
            Some((id, name)) => {
                // Raden som eier listen; et deloppgavemerke som holder den skjult, gjør ikke det.
                let rows = document::rows(c);
                (rows.iter().position(|r| r.shown_id() == Some(*id)).map(|i| i + 1), name.clone())
            }
        };
        // Et datasett uten egen rad (laget i inntastingsfeltet) rettes der det står.
        if let (Some((id, _)), None) = (&existing, row) {
            let c = self.construction_mut();
            return c
                .edit_input(*id, list)
                .map(|()| Some(id.0))
                .map_err(|e| geo_error(&e, None).into());
        }
        let row = row.unwrap_or_else(|| document::rows(self.construction()).len() + 1);
        let text = format!("{name} := {}", to_text(&list));
        match self.cas_eval(row, &text, CasMode::Exact) {
            CasResult::Ok { row } => Ok(row.object.or(existing.map(|(id, _)| id.0))),
            CasResult::Error { error, .. } => Err(error),
        }
    }

    /// Navnet på datasettet `id`.
    fn data_name(&self, id: u64) -> Result<String, ErrorDto> {
        dataset(self.construction(), id)
            .map(|o| o.name.clone())
            .ok_or_else(|| msg!("notFound").into())
    }

    /// Modellen tilpasset i en kopi av konstruksjonen, som funksjonen `name(x)`.
    fn trial(c: &mut Construction, name: &str, command: &str) -> Result<ObjectId, ErrorDto> {
        let text = format!("{name}(x) = {command}");
        let expr = c.parse(&text).map_err(|e| ErrorDto::from(e.message))?;
        let ids = c.input(expr).map_err(|e| ErrorDto::from(geo_error(&e, None)))?;
        ids.first().copied().ok_or_else(|| msg!("fit.failed").into())
    }

    /// Alle modellene tilpasset datasettet `id`, med forklaringsgrad eller grunnen til at de ikke
    /// passer.
    pub fn regression_models(
        &self,
        id: u64,
        options: &ModelOptions,
    ) -> Result<Vec<ModelFit>, ErrorDto> {
        let data = self.data_name(id)?;
        let mut c = self.construction().clone();
        let fits = MODEL_KINDS
            .iter()
            .map(|&kind| {
                let Some(command) = command(kind, &data, options, self.language) else {
                    let command = String::new();
                    return ModelFit { kind, command, fitted: false, r_squared: None, error: None };
                };
                let name = free_name(&c, "regresjon");
                let fitted = Self::trial(&mut c, &name, &command).and_then(|f| {
                    let defined = c.get(f).is_some_and(|o| o.value.is_defined());
                    if defined {
                        Ok(c.regression_r_squared(f))
                    } else {
                        Err(msg!("fit.failed").into())
                    }
                });
                match fitted {
                    Ok(r_squared) => {
                        ModelFit { kind, command, fitted: true, r_squared, error: None }
                    }
                    Err(e) => {
                        ModelFit { kind, command, fitted: false, r_squared: None, error: Some(e) }
                    }
                }
            })
            .collect();
        Ok(fits)
    }

    /// Det visningen tegner over grafikken: modellen `model` stiplet, og punktet `selected` (raden
    /// som er valgt i tabellen) med en ring. Ingenting av det blir objekter.
    pub fn regression_overlay(
        &self,
        id: u64,
        model: Option<(ModelKind, &ModelOptions)>,
        selected: Option<usize>,
        vp: &Viewport,
    ) -> DrawList {
        let Ok(data) = self.data_name(id) else { return DrawList::default() };
        if !(vp.width_px >= 1.0 && vp.height_px >= 1.0) {
            return DrawList::default();
        }
        let _format = self.format_scope();
        let mut items = Vec::new();
        let command =
            model.and_then(|(kind, options)| command(kind, &data, options, self.language));
        if let Some(command) = command {
            let mut c = self.construction().clone();
            let name = free_name(&c, "regresjon");
            if let Ok(f) = Self::trial(&mut c, &name, &command) {
                let mut cache = crate::perf::DrawCache::default();
                let mut cache = cache.view(&c, "graphics");
                items.extend(crate::draw::objects(&c, vp, &mut cache, |o| o == f).into_iter().map(
                    |mut item| {
                        if let DrawItem::Polyline { style, object, .. } = &mut item {
                            style.dash = Some(crate::draw::DASH.to_vec());
                            *object = None;
                        }
                        item
                    },
                ));
                // Bare grafen: navnelappen og endemerkene hører til et objekt.
                items.retain(|item| matches!(item, DrawItem::Polyline { .. }));
            }
        }
        let point = selected.and_then(|i| {
            let o = self.construction().get(ObjectId(id))?;
            let Definition::Expression(Expr::List(points)) = &o.definition else { return None };
            let Expr::Tuple(xy) = points.get(i)? else { return None };
            let read = |e: &Expr| skolecas_expr::eval_f64(e, &skolecas_expr::EmptyEnv).ok();
            Some(([read(&xy[0])?, read(&xy[1])?], o.style.clone()))
        });
        if let Some((pos, style)) = point {
            items.push(crate::draw::selected_ring(pos, &style));
        }
        DrawList { items }
    }

    /// «Bruk modellen»: raden `g(x) := RegLin(data)` nederst, med neste ledige funksjonsnavn.
    pub fn regression_apply(
        &mut self,
        id: u64,
        kind: ModelKind,
        options: &ModelOptions,
    ) -> CasResult {
        let failure = |e: ErrorDto| CasResult::Error { error: e, start: 0, end: 0 };
        let data = match self.data_name(id) {
            Ok(data) => data,
            Err(e) => return failure(e),
        };
        let Some(command) = command(kind, &data, options, self.language) else {
            return failure(msg!("fit.customForm").into());
        };
        // Navnet CAS ville gitt funksjonen (`f`, `g`, `h` …).
        let mut c = self.construction().clone();
        let named = c.parse(&command).ok().and_then(|e| c.input(e).ok()).and_then(|ids| {
            let o = c.get(*ids.first()?)?;
            Some(o.name.clone())
        });
        let taken = defined_names(&document::rows(self.construction()));
        let name = named
            .filter(|n| !taken.contains(n))
            .unwrap_or_else(|| free_name(self.construction(), "f"));
        let row = document::rows(self.construction()).len() + 1;
        self.cas_eval(row, &format!("{name}(x) := {command}"), CasMode::Exact)
    }
}

#[derive(Deserialize)]
struct DataSet {
    id: Option<u64>,
    rows: Vec<[String; 2]>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Models {
    id: u64,
    options: ModelOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overlay {
    id: u64,
    model: Option<ModelKind>,
    options: ModelOptions,
    selected: Option<usize>,
    viewport: Viewport,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Apply {
    id: u64,
    model: ModelKind,
    options: ModelOptions,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum ModelsReply {
    Ok { models: Vec<ModelFit> },
    Error { error: ErrorDto },
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("regression_")
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    let s = &mut host.session;
    match command {
        "regression_datasets" => reply(s.regression_datasets()),
        "regression_data_set" => {
            let a: DataSet = arguments(args)?;
            reply(match s.regression_data_set(a.id, &a.rows) {
                Ok(id) => DataReply { id, error: None },
                Err(error) => DataReply { id: a.id, error: Some(error) },
            })
        }
        "regression_models" => {
            let a: Models = arguments(args)?;
            reply(match s.regression_models(a.id, &a.options) {
                Ok(models) => ModelsReply::Ok { models },
                Err(error) => ModelsReply::Error { error },
            })
        }
        "regression_overlay" => {
            let a: Overlay = arguments(args)?;
            let model = a.model.map(|kind| (kind, &a.options));
            reply(s.regression_overlay(a.id, model, a.selected, &a.viewport))
        }
        "regression_apply" => {
            let a: Apply = arguments(args)?;
            reply(s.regression_apply(a.id, a.model, &a.options))
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
