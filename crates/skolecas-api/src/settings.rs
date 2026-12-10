//! Innstillinger: dokumentets valg (avrunding, vinkelenhet, etiketter, grafikk), utsnitt og
//! paneloppsett som lagres i `.skcas`, og appens egne valg i datamappen.

use crate::errors::Reason;
use skolecas_expr::Message;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use skolecas_doc::{
    AngleUnit, AnswerForm, GraphicsView, Labeling, Language, Panel, Rounding, RoundingMode, SubApp,
    Task, ViewportBounds,
};
use skolecas_geo::Construction;

use crate::appdata::AppData;
use crate::format::{self, FormatScope};
use crate::{Host, Session, SurfaceKind};

const SETTINGS_FILE: &str = "settings.json";
const MAX_DIGITS: u8 = 15;
const MAX_PANELS: usize = 16;

/// Avrundingen en fersk installasjon bruker: ti gjeldende siffer.
pub(crate) const DEFAULT_ROUNDING: Rounding =
    Rounding { mode: RoundingMode::SignificantFigures, digits: 10 };

/// Valgene som lagres sammen med dokumentet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DocSettings {
    pub rounding: Rounding,
    /// Om tallsvar i CAS-radene står eksakt eller som desimaltall.
    pub answer_form: AnswerForm,
    pub angle_unit: AngleUnit,
    pub labeling: Labeling,
    pub graphics: GraphicsView,
    pub graphics2: GraphicsView,
}

impl Default for DocSettings {
    fn default() -> Self {
        DocSettings {
            rounding: DEFAULT_ROUNDING,
            answer_form: AnswerForm::Exact,
            angle_unit: AngleUnit::Standard,
            labeling: Labeling::Automatic,
            graphics: GraphicsView::default(),
            graphics2: GraphicsView::default(),
        }
    }
}

/// Forholdet mellom målestokken loddrett og vannrett. Måledata kan ha helt ulike størrelser på de
/// to aksene (årstall mot millioner), så grensene er vide.
const RATIOS: std::ops::RangeInclusive<f64> = 1e-9..=1e9;

fn clean_view(view: &mut GraphicsView) {
    if !(view.ratio.is_finite() && RATIOS.contains(&view.ratio)) {
        view.ratio = 1.0;
    }
    // Tom tekst er ingen egen bakgrunn, og det blir også alt annet enn en farge.
    view.background = skolecas_geo::long_hex(&view.background).unwrap_or_default();
    for label in [&mut view.x_label, &mut view.y_label] {
        *label = label.chars().filter(|c| !c.is_control()).take(40).collect();
    }
    view.unknown.clear();
}

/// Visningen uten feltene appen ikke kjenner. De hører til filen og følger ikke valgene.
fn known(view: &GraphicsView) -> GraphicsView {
    GraphicsView { unknown: Default::default(), ..view.clone() }
}

impl DocSettings {
    /// Rett opp verdier utenfor gyldig område.
    fn cleaned(mut self) -> Self {
        let least = u8::from(self.rounding.mode == RoundingMode::SignificantFigures);
        self.rounding.digits = self.rounding.digits.clamp(least, MAX_DIGITS);
        clean_view(&mut self.graphics);
        clean_view(&mut self.graphics2);
        self
    }

    pub(crate) fn of(document: &Task) -> Self {
        DocSettings {
            rounding: document.settings.rounding,
            answer_form: document.settings.answer_form,
            angle_unit: document.settings.angle_unit,
            labeling: document.settings.labeling,
            graphics: known(&document.views.graphics),
            graphics2: known(&document.views.graphics2),
        }
    }

    /// Skriv valgene inn i dokumentet. Utsnittene beholdes.
    pub(crate) fn write(&self, document: &mut Task) {
        document.settings.rounding = self.rounding;
        document.settings.answer_form = self.answer_form;
        document.settings.angle_unit = self.angle_unit;
        document.settings.labeling = self.labeling;
        document.settings.chosen = true;
        for (target, source) in [
            (&mut document.views.graphics, &self.graphics),
            (&mut document.views.graphics2, &self.graphics2),
        ] {
            let (viewport, viewport_saved) = (target.viewport, target.viewport_saved);
            let unknown = std::mem::take(&mut target.unknown);
            *target = GraphicsView { viewport, viewport_saved, unknown, ..source.clone() };
        }
    }

    /// Gi konstruksjonen valgene den regner med.
    pub(crate) fn configure(&self, construction: &mut Construction) {
        construction.set_degrees(self.angle_unit == AngleUnit::Degrees);
        construction.set_labeling(match self.labeling {
            Labeling::Automatic => skolecas_geo::Labeling::Automatic,
            Labeling::PointsOnly => skolecas_geo::Labeling::PointsOnly,
            Labeling::Off => skolecas_geo::Labeling::Off,
        });
    }
}

/// Et nummer ingen tidligere innhold i denne kjøringen har hatt.
pub(crate) fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// En tom oppgave med appens standardvalg.
pub(crate) fn fresh_document(defaults: &DocSettings) -> Task {
    let mut document = Task::default();
    defaults.write(&mut document);
    document
}

/// Et språk appen ikke har, er det samme som at ingenting er valgt; resten av filen gjelder.
fn known_language<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Language>, D::Error> {
    let code = Option::<String>::deserialize(d)?;
    Ok(code.as_deref().and_then(Language::from_code))
}

/// Appens egne valg, felles for alle dokumenter. Felt som ikke er valgt, bestemmes av
/// grensesnittet.
/// Temaene grensesnittet har.
pub const THEMES: [&str; 3] = ["system", "light", "dark"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(deserialize_with = "known_language")]
    pub language: Option<Language>,
    pub theme: Option<String>,
    /// Skriftstørrelsen i grensesnittet, i piksler.
    pub font_size: Option<u16>,
    /// Valgene nye dokumenter får.
    pub defaults: DocSettings,
    /// Visningsvalgene i Python-delappen.
    pub python: PythonSettings,
    /// Id-er (se [`app_ids`]) på arbeidsområder som er skjult i toppfeltet. Minst ett er alltid
    /// synlig.
    #[serde(deserialize_with = "lenient")]
    pub hidden_apps: Vec<String>,
    /// Lesemodus for dysleksi.
    #[serde(deserialize_with = "lenient")]
    pub dyslexia: bool,
    /// Storskjerm: stor tekst og tykke streker for tavle og prosjektor. Gjelder hele appen og er
    /// eneste kilde; Python-delappen leser den også.
    #[serde(deserialize_with = "lenient")]
    pub large_screen: bool,
    /// Hvordan figurer fra Python vises.
    #[serde(deserialize_with = "lenient")]
    pub python_figures: PythonFigures,
}

/// Hvordan figurer fra Python (matplotlib) vises.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PythonFigures {
    /// Slik Python tegner dem.
    #[default]
    AsPython,
    /// Tegnet om med større tekst og tykkere streker.
    Readable,
}

/// Skriftstørrelsene i Python-editoren.
pub const PYTHON_FONT_SIZES: [u8; 11] = [12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32];
/// Kodefeltets andel av bredden når editor og utskrift står side ved side, i prosent.
pub const PYTHON_SPLIT: std::ops::RangeInclusive<u8> = 25..=75;

/// Hvordan editoren og utskriften ligger i forhold til hverandre.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PythonLayout {
    /// Side ved side når det er plass, ellers over hverandre.
    #[default]
    Auto,
    Side,
    Stacked,
}

/// Hvor mye av kjøringen som leses opp.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PythonVerbosity {
    All,
    #[default]
    Summary,
    Status,
}

/// En verdi med feil type eller et ukjent valg blir til standardvalget, så resten av filen gjelder.
fn lenient<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    lenient_or(d, T::default())
}

fn lenient_or<'de, D, T>(d: D, fallback: T) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value = serde_json::Value::deserialize(d)?;
    Ok(T::deserialize(value).unwrap_or(fallback))
}

fn lenient_true<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    lenient_or(d, true)
}

fn lenient_size<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    lenient_or(d, 15)
}

fn lenient_size_large<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    lenient_or(d, 24)
}

fn lenient_split<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    lenient_or(d, 50)
}

/// Visningsvalgene i Python-delappen. De gjelder appen, ikke dokumentet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PythonSettings {
    /// Forslag mens man skriver.
    #[serde(deserialize_with = "lenient_true")]
    pub completion: bool,
    /// Også nøkkelord blant forslagene.
    #[serde(deserialize_with = "lenient_true")]
    pub completion_keywords: bool,
    /// Feilsjekk mens man skriver.
    #[serde(deserialize_with = "lenient_true")]
    pub live_check: bool,
    /// Bryt lange linjer.
    #[serde(deserialize_with = "lenient")]
    pub wrap: bool,
    #[serde(deserialize_with = "lenient")]
    pub layout: PythonLayout,
    #[serde(deserialize_with = "lenient")]
    pub verbosity: PythonVerbosity,
    /// En av [`PYTHON_FONT_SIZES`].
    #[serde(deserialize_with = "lenient_size")]
    pub font_size: u8,
    /// Skriftstørrelsen i storskjerm, en av [`PYTHON_FONT_SIZES`].
    #[serde(deserialize_with = "lenient_size_large")]
    pub font_size_large: u8,
    /// Mellom 25 og 75.
    #[serde(deserialize_with = "lenient_split")]
    pub split: u8,
}

impl Default for PythonSettings {
    fn default() -> Self {
        PythonSettings {
            completion: true,
            completion_keywords: true,
            live_check: true,
            wrap: false,
            layout: PythonLayout::Auto,
            verbosity: PythonVerbosity::Summary,
            font_size: 15,
            font_size_large: 24,
            split: 50,
        }
    }
}

impl PythonSettings {
    /// Rett opp verdier utenfor gyldig område: størrelser som ikke finnes, blir standard, og
    /// delingen holdes mellom 25 og 75.
    fn cleaned(mut self) -> Self {
        let standard = PythonSettings::default();
        if !PYTHON_FONT_SIZES.contains(&self.font_size) {
            self.font_size = standard.font_size;
        }
        if !PYTHON_FONT_SIZES.contains(&self.font_size_large) {
            self.font_size_large = standard.font_size_large;
        }
        self.split = self.split.clamp(*PYTHON_SPLIT.start(), *PYTHON_SPLIT.end());
        self
    }
}

impl AppSettings {
    fn cleaned(mut self) -> Self {
        self.python = self.python.cleaned();
        self.hidden_apps.retain(|id| app_ids().contains(&id.as_str()));
        self.hidden_apps.sort_by_key(|id| app_ids().iter().position(|a| a == id));
        self.hidden_apps.dedup();
        if self.hidden_apps.len() == APPS.len() {
            // Minst ett arbeidsområde må være synlig: det første i raden.
            self.hidden_apps.remove(0);
        }
        self.theme = self.theme.filter(|t| THEMES.contains(&t.as_str()));
        self.font_size = self.font_size.map(|s| s.clamp(10, 28));
        self.defaults = self.defaults.cleaned();
        self
    }

    pub(crate) fn load(dir: &Path, files: &mut AppData) -> Self {
        let Some(mut raw) = files.read::<serde_json::Value>(dir, SETTINGS_FILE) else {
            return AppSettings::default();
        };
        // Eldre filer har Storskjerm under `python.large`. Den globale bryteren overtar, med
        // mindre filen allerede har valgt den.
        if let Some(object) = raw.as_object_mut()
            && !object.contains_key("largeScreen")
            && object.get("python").and_then(|p| p.get("large")) == Some(&true.into())
        {
            object.insert("largeScreen".into(), true.into());
        }
        // Gyldig JSON med feil felttype er like ødelagt som ugyldig JSON: sett filen til side og
        // varsle, så neste lagring ikke overskriver originalen.
        match serde_json::from_value::<AppSettings>(raw) {
            Ok(settings) => settings.cleaned(),
            Err(_) => {
                files.set_aside(dir, SETTINGS_FILE);
                AppSettings::default()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelSize {
    pub id: String,
    pub size: f64,
}

/// Delappen og panelene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutState {
    pub app: String,
    pub perspective: bool,
    pub panels: Vec<PanelSize>,
}

/// Rekkefølgen er den i delapp-raden: CAS først, siden det er den eleven leverer fra. Graf og
/// Geometri er fjernet; det de kunne, gjøres i CAS (docs/en-flate.md).
const APPS: [(&str, SubApp); 6] = [
    ("cas", SubApp::Cas),
    ("threeD", SubApp::TreD),
    ("sheet", SubApp::Regneark),
    ("python", SubApp::Python),
    ("probability", SubApp::Sannsynlighet),
    ("calculator", SubApp::Kalkulator),
];

/// Delappene, med navnet grensesnittet bruker.
pub fn app_ids() -> [&'static str; 6] {
    APPS.map(|(name, _)| name)
}

/// Det grensesnittet trenger for å vise et dokument slik det ble lagret.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewState {
    /// Øker når innholdet byttes ut. Oppdateringer fra et tidligere dokument forkastes.
    pub generation: u64,
    pub settings: DocSettings,
    /// `None` for et dokument uten lagret oppsett.
    pub layout: Option<LayoutState>,
    pub graphics: Option<ViewportBounds>,
    pub graphics2: Option<ViewportBounds>,
    pub camera: Option<crate::OrbitState>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ViewUpdate {
    pub generation: u64,
    pub layout: Option<LayoutState>,
    pub graphics: Option<ViewportBounds>,
    pub graphics2: Option<ViewportBounds>,
    pub camera: Option<crate::OrbitState>,
}

/// Svaret på [`Session::set_view_state`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewAck {
    /// Utsnittet gjaldt dokumentet som er åpent; `false` når motoren har byttet innhold.
    pub accepted: bool,
    /// Utsnittet fikk punkter på grafer til å vise noe annet: innholdet må hentes på nytt.
    pub refresh: bool,
}

fn valid_bounds(b: &ViewportBounds) -> bool {
    [b.xmin, b.xmax, b.ymin, b.ymax].iter().all(|v| v.is_finite())
        && b.xmin < b.xmax
        && b.ymin < b.ymax
}

impl Session {
    pub fn settings(&self) -> DocSettings {
        DocSettings::of(&self.frame)
    }

    /// Endre dokumentets valg. Dokumentet regnes som endret.
    pub fn set_settings(&mut self, settings: DocSettings) {
        let settings = settings.cleaned();
        if settings == self.settings() && self.frame.settings.chosen {
            return;
        }
        self.end_gesture();
        settings.write(&mut self.frame);
        for surface in self.surfaces_mut() {
            settings.configure(&mut surface.construction);
        }
        self.frame_revision += 1;
    }

    /// Valgene nye dokumenter får. Et urørt, tomt dokument får dem straks.
    pub(crate) fn set_defaults(&mut self, defaults: DocSettings) {
        let untouched = self.untouched();
        self.store_defaults(defaults, untouched);
    }

    /// Er oppgaven tom, uendret og uten fil, så nye standardvalg kan gjelde den straks?
    pub(crate) fn untouched(&self) -> bool {
        SurfaceKind::ALL.iter().all(|kind| {
            let c = self.construction_of(*kind);
            c.is_empty() && c.rows().is_empty()
        }) && !self.dirty()
            && self.path().is_none()
    }

    /// Husk `defaults` for nye dokumenter, og gjør dem gjeldende her når `apply`.
    pub(crate) fn store_defaults(&mut self, defaults: DocSettings, apply: bool) {
        self.defaults = defaults;
        if apply {
            // Valgene byttes på stedet: dokumentet er det samme, så utsnitt og paneler beholdes
            // og grensesnittets oppdateringer av dem gjelder fortsatt.
            self.defaults.write(&mut self.frame);
            let defaults = self.defaults.clone();
            for surface in self.surfaces_mut() {
                defaults.configure(&mut surface.construction);
            }
        }
    }

    /// Gjør avrunding, vinkelvisning og språk gjeldende så lenge verdien lever.
    pub(crate) fn format_scope(&self) -> FormatScope {
        let settings = &self.frame.settings;
        let rounding = Some(settings.rounding).filter(|r| *r != DEFAULT_ROUNDING);
        format::scope(rounding, settings.angle_unit == AngleUnit::Radians)
            .in_language(self.language)
    }

    pub fn view_state(&self) -> ViewState {
        let saved = |v: &GraphicsView| v.viewport_saved.then_some(v.viewport);
        let layout = &self.frame.layout;
        let app = APPS.iter().find(|(_, a)| *a == layout.sub_app).map_or("cas", |(n, _)| n);
        ViewState {
            generation: self.document_generation,
            settings: self.settings(),
            layout: (!layout.panels.is_empty()).then(|| LayoutState {
                app: app.to_owned(),
                perspective: layout.perspective,
                panels: layout
                    .panels
                    .iter()
                    .filter(|p| p.visible)
                    .map(|p| PanelSize { id: p.id.clone(), size: p.size })
                    .collect(),
            }),
            graphics: saved(&self.frame.views.graphics),
            graphics2: saved(&self.frame.views.graphics2),
            camera: crate::camera::saved(&self.frame),
        }
    }

    /// Husk utsnitt og paneler, så de lagres med dokumentet. Å flytte på utsnittet gjør ikke
    /// dokumentet ulagret.
    pub fn set_view_state(&mut self, update: ViewUpdate) -> ViewAck {
        if update.generation != self.document_generation {
            return ViewAck::default();
        }
        for (target, bounds) in [
            (&mut self.frame.views.graphics, update.graphics),
            (&mut self.frame.views.graphics2, update.graphics2),
        ] {
            if let Some(bounds) = bounds.filter(valid_bounds) {
                target.viewport = bounds;
                target.viewport_saved = true;
            }
        }
        if let Some(camera) = update.camera {
            crate::camera::store(&mut self.frame, camera);
        }
        if let Some(layout) = update.layout
            && let Some((_, app)) = APPS.iter().find(|(n, _)| *n == layout.app)
            && layout.panels.len() <= MAX_PANELS
        {
            self.frame.layout.sub_app = *app;
            self.frame.layout.perspective = layout.perspective;
            let before = std::mem::take(&mut self.frame.layout.panels);
            self.frame.layout.panels = layout
                .panels
                .into_iter()
                .filter(|p| p.size.is_finite() && p.size > 0.0)
                .map(|p| {
                    let kept = before.iter().find(|old| old.id == p.id);
                    let unknown = kept.map(|old| old.unknown.clone()).unwrap_or_default();
                    Panel { id: p.id, visible: true, size: p.size, unknown }
                })
                .collect();
        }
        ViewAck { accepted: true, refresh: self.sync_search_view() }
    }

    /// Gi konstruksjonen utsnittet grafikkvisningen har: der punkter på grafer uten
    /// definisjonsmengde letes. Før grensesnittet har sendt et utsnitt er det det lagrede, eller
    /// standardutsnittet. `true` når noe objekt viser noe annet etterpå.
    pub(crate) fn sync_search_view(&mut self) -> bool {
        let view = &self.frame.views.graphics.viewport;
        let range = Some((view.xmin, view.xmax));
        let mut changed = false;
        for surface in self.surfaces_mut() {
            changed |= surface.construction.set_search_view(range);
        }
        changed
    }
}

impl Host {
    pub fn app_settings(&self) -> AppSettings {
        self.visible_settings()
    }

    /// Husk appens valg og skriv dem til datamappen.
    pub fn set_app_settings(&mut self, settings: AppSettings) -> Result<AppSettings, Message> {
        let next = self.keeping_hidden_text(settings.cleaned());
        // Skrives først: kan det ikke lagres, gjelder de gamle valgene.
        if let Some(dir) = &self.dir {
            let json = serde_json::to_vec_pretty(&next).map_err(Reason::reason)?;
            self.files.store(dir, SETTINGS_FILE, &json)?;
        }
        self.app = next;
        self.apply_defaults();
        Ok(self.app_settings())
    }
}
