//! Koblingspunktene mot motorcratene.
//!
//! [`Session`](crate::Session) bruker bare disse trait-ene. Hver har en enkel standard her, og
//! byttes ut med [`Engines`] når cas, num, geo og doc kobles på.

use std::collections::BTreeMap;
use std::path::Path;

use skolecas_expr::Expr;

use crate::{CasMode, DrawItem, ObjectKind, SuggestionDto, ToolClick, Viewport};

/// En brukerdefinisjon: parametre (for funksjoner) og høyreside.
#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub params: Option<Vec<String>>,
    pub value: Expr,
}

/// Definisjonene i dokumentet, etter navn.
pub type Definitions = BTreeMap<String, Definition>;

/// Symbolsk motor (`skolecas-cas`).
pub trait Cas: Send {
    /// Eksakt forenklet form, eller `None` når motoren ikke kan forenkle uttrykket.
    fn simplify(&self, expr: &Expr) -> Option<Expr>;

    /// Utfør operasjonen til en CAS-rad. `None` betyr at operasjonen ikke støttes; `Err` er en
    /// feilmelding til brukeren. `Numeric` regnes ut av `Session` selv og kommer aldri hit.
    fn eval_command(
        &self,
        mode: CasMode,
        expr: &Expr,
        definitions: &Definitions,
    ) -> Option<Result<Expr, String>>;
}

/// Ingen symbolsk motor.
pub struct NoCas;

impl Cas for NoCas {
    fn simplify(&self, _expr: &Expr) -> Option<Expr> {
        None
    }

    fn eval_command(
        &self,
        _mode: CasMode,
        _expr: &Expr,
        _definitions: &Definitions,
    ) -> Option<Result<Expr, String>> {
        None
    }
}

/// Sampling av funksjonsgrafer (`skolecas-num`).
pub trait Sampler: Send {
    /// Grafen til `f` i utsnittet som sammenhengende linjestykker i verdenskoordinater.
    /// `f` gir NaN eller uendelig der funksjonen ikke er definert.
    fn sample(&self, f: &dyn Fn(f64) -> f64, viewport: &Viewport) -> Vec<Vec<[f64; 2]>>;
}

/// Ett punkt per skjermpiksel. Bryter linjen der verdien ikke er endelig, og der den hopper fra
/// over utsnittet til under (eller omvendt).
pub struct UniformSampler;

impl Sampler for UniformSampler {
    fn sample(&self, f: &dyn Fn(f64) -> f64, vp: &Viewport) -> Vec<Vec<[f64; 2]>> {
        let height = vp.ymax - vp.ymin;
        let width = vp.xmax - vp.xmin;
        if !(width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0) {
            return Vec::new();
        }
        let steps = if vp.width_px.is_finite() { vp.width_px.clamp(2.0, 4096.0) as u32 } else { 2 };
        // Verdier langt utenfor utsnittet klippes, så lerretet slipper enorme koordinater.
        let (low, high) = (vp.ymin - 2.0 * height, vp.ymax + 2.0 * height);
        let mut lines = Vec::new();
        let mut line: Vec<[f64; 2]> = Vec::new();
        let mut previous: Option<f64> = None;
        let mut flush = |line: &mut Vec<[f64; 2]>| {
            if line.len() > 1 {
                lines.push(std::mem::take(line));
            } else {
                line.clear();
            }
        };
        for i in 0..=steps {
            let x = vp.xmin + width * (f64::from(i) / f64::from(steps));
            let y = f(x);
            if !y.is_finite() {
                flush(&mut line);
                previous = None;
                continue;
            }
            if let Some(last) = previous
                && ((last > vp.ymax && y < vp.ymin) || (last < vp.ymin && y > vp.ymax))
            {
                flush(&mut line);
            }
            line.push([x, y.clamp(low, high)]);
            previous = Some(y);
        }
        flush(&mut line);
        lines
    }
}

/// Analyse av objekter: nullpunkter og lignende (`skolecas-num`).
pub trait Analyzer: Send {
    fn suggestions(&self, kind: ObjectKind) -> Vec<SuggestionDto>;
}

/// Viser forslagene uten å kunne utføre dem.
pub struct StubAnalyzer;

impl Analyzer for StubAnalyzer {
    fn suggestions(&self, kind: ObjectKind) -> Vec<SuggestionDto> {
        match kind {
            ObjectKind::Function | ObjectKind::Equation => ["roots", "extrema", "yIntercept"]
                .into_iter()
                .map(|key| SuggestionDto { key: key.to_owned(), available: false })
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// Konstruksjonsverktøy (`skolecas-geo`).
pub trait Geometry: Send {
    /// Et klikk med et verktøy valgt.
    fn tool_click(&mut self, click: &ToolClick);

    /// Geometriobjektene i utsnittet; legges oppå algebraobjektene.
    fn draw(&self, _viewport: &Viewport) -> Vec<DrawItem> {
        Vec::new()
    }
}

/// Ingen geometrikjerne.
pub struct NoGeometry;

impl Geometry for NoGeometry {
    fn tool_click(&mut self, _click: &ToolClick) {}
}

/// Et objekt slik det lagres: kanonisk tekst pluss stil og metadata.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedObject {
    pub text: String,
    pub visible: bool,
    pub exact: bool,
    pub color: String,
    pub line_width: f32,
    /// `(min, max, steg)` for glidere.
    pub slider: Option<(f64, f64, f64)>,
}

/// En CAS-rad slik den lagres.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedCasRow {
    pub input: String,
    pub mode: CasMode,
}

/// Alt innholdet i et dokument.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedDocument {
    pub objects: Vec<SavedObject>,
    pub cas: Vec<SavedCasRow>,
}

/// Lagring av dokumenter (`skolecas-doc`).
pub trait Storage: Send {
    fn save(&self, path: &Path, document: &SavedDocument) -> Result<(), String>;
    fn load(&self, path: &Path) -> Result<SavedDocument, String>;
}

/// Ingen lagring ennå.
pub struct NoStorage;

const NO_STORAGE: &str = "Lagring er ikke koblet til ennå.";

impl Storage for NoStorage {
    fn save(&self, _path: &Path, _document: &SavedDocument) -> Result<(), String> {
        Err(NO_STORAGE.to_owned())
    }

    fn load(&self, _path: &Path) -> Result<SavedDocument, String> {
        Err(NO_STORAGE.to_owned())
    }
}

/// Motorene en økt bruker.
pub struct Engines {
    pub cas: Box<dyn Cas>,
    pub sampler: Box<dyn Sampler>,
    pub analyzer: Box<dyn Analyzer>,
    pub geometry: Box<dyn Geometry>,
    pub storage: Box<dyn Storage>,
}

impl Default for Engines {
    fn default() -> Self {
        Engines {
            cas: Box::new(NoCas),
            sampler: Box::new(UniformSampler),
            analyzer: Box::new(StubAnalyzer),
            geometry: Box::new(NoGeometry),
            storage: Box::new(NoStorage),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport() -> Viewport {
        Viewport { xmin: -2.0, xmax: 2.0, ymin: -2.0, ymax: 2.0, width_px: 400.0, height_px: 400.0 }
    }

    #[test]
    fn sampler_breaks_at_poles_and_gaps() {
        assert_eq!(UniformSampler.sample(&|x| x, &viewport()).len(), 1);
        // 1/x er udefinert i 0.
        assert_eq!(UniformSampler.sample(&|x| 1.0 / x, &viewport()).len(), 2);
        // Polen ligger mellom to prøver.
        assert_eq!(UniformSampler.sample(&|x| 1.0 / (x - 0.005_3), &viewport()).len(), 2);
        let half = UniformSampler.sample(&|x| x.sqrt(), &viewport());
        assert!(half.len() == 1 && half[0][0][0] >= 0.0);
        assert!(UniformSampler.sample(&|_| f64::NAN, &viewport()).is_empty());
    }

    #[test]
    fn sampler_clamps_huge_values() {
        let lines = UniformSampler.sample(&|x| 1e30 * x * x, &viewport());
        assert!(lines.iter().flatten().all(|p| p[1].abs() <= 10.0));
    }
}
