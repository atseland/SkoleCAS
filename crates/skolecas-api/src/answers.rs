//! Besvarelsen til en oppgave (docs/besvarelse.md, B9 fase 3): CAS-radene ordnet per deloppgave
//! med ●/○ (K8), elevens tekstsvar per bokstav (P4), hvilke deloppgaver som mangler svar (K9) og
//! figuren per deloppgave med utsnittet eleven har valgt (Q6, A3, P5).
//!
//! Svarene og utsnittene ligger i oppgaven (`Task::answers`, `Task::figures`), utenfor
//! angreloggen, som Python-programmet. ●/○ står på CAS-raden (`Row::included`) og angres som en
//! endring av raden. Regneark og Python vises ikke i besvarelsen (åpent punkt i besvarelse.md).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_doc::{MAX_ANSWER_CHARS, ViewportBounds, is_subtask_letter};
use skolecas_expr::{Message, msg};
use skolecas_geo::{ConicShape, Construction, ObjectId, Shape};

use crate::perf::DrawCache;
use crate::wire::{arguments, reply};
use crate::{
    CasRowDto, CasStatus, Host, Session, SurfaceKind, Viewport, document, draw, grid, svg,
};

/// Største figur som tegnes, i piksler per side.
const MAX_FIGURE_PX: f64 = 4096.0;
/// Minste bredde og høyde et tilpasset utsnitt får, i enheter; ett punkt alene gir ellers et
/// tomt utsnitt.
const MIN_SPAN: f64 = 4.0;
/// Luft rundt objektene i et tilpasset utsnitt, som andel av bredden og høyden på hver side.
const MARGIN: f64 = 0.15;

/// Er raden med i besvarelsen når eleven ikke har valgt (P5)? Rader med feil er ute, resten inne.
pub(crate) fn included_by_rule(row: &CasRowDto) -> bool {
    row.status != CasStatus::Error
}

/// En rad i besvarelsen.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerRow {
    pub surface: SurfaceKind,
    /// Raden er med (●) eller ute (○): elevens valg, ellers regelen.
    pub included: bool,
    /// Raden slik CAS-loggen viser den.
    pub row: CasRowDto,
}

/// En deloppgave i besvarelsen.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerSection {
    /// `None` for radene før første merke; de står først, uten overskrift og uten svarfelt.
    pub letter: Option<String>,
    /// 2D-radene først, så 3D-radene.
    pub rows: Vec<AnswerRow>,
    /// Elevens tekstsvar; tomt når det ikke er skrevet. `None` for radene uten bokstav.
    pub answer: Option<String>,
    /// Deloppgaven har bokstav og mangler tekstsvar (K9).
    pub missing: bool,
    /// Radene som er med, lager noe som kan tegnes i 2D, så deloppgaven har en figur.
    pub figure: bool,
}

/// Et svar til en bokstav som ikke har noe merke lenger: «Svar uten deloppgave (b)» (P4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanAnswer {
    pub letter: String,
    pub text: String,
}

/// Besvarelsen til den valgte oppgaven.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerView {
    pub sections: Vec<AnswerSection>,
    /// Svar uten merke, etter bokstav.
    pub orphans: Vec<OrphanAnswer>,
    /// Bokstavene som mangler tekstsvar, i rekkefølgen deloppgavene står.
    pub missing: Vec<String>,
}

/// Figuren til en deloppgave.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureDto {
    /// Bildet; `None` når deloppgaven ikke har noe å tegne.
    pub svg: Option<String>,
    /// Utsnittet som er tegnet, tilpasset bildets sideforhold.
    pub bounds: ViewportBounds,
    /// Eleven har valgt utsnittet; ellers er det tilpasset objektene.
    pub adjusted: bool,
}

/// Nøkkelen til utsnittet for `letter`: bokstaven, eller `""` for radene før første merke.
fn figure_key(letter: Option<&str>) -> &str {
    letter.unwrap_or("")
}

/// Er `letter` en bokstav et merke kan ha (`a`–`z`, liten)?
fn check_letter(letter: &str) -> Result<(), Message> {
    if is_subtask_letter(letter) { Ok(()) } else { Err(msg!("answer.badLetter", letter = letter)) }
}

/// Har eleven skrevet et svar? Bare mellomrom teller ikke.
fn written(text: Option<&String>) -> bool {
    text.is_some_and(|t| !t.trim().is_empty())
}

impl Session {
    /// Bokstavene til deloppgavene som mangler tekstsvar (K9), i rekkefølgen de står. Leser bare
    /// inndataene, så den er billig nok til prikken på hver fane.
    pub(crate) fn missing_answers(&self) -> Vec<String> {
        self.subtasks()
            .groups
            .into_iter()
            .filter_map(|g| g.letter)
            .filter(|l| !written(self.frame.answers.get(l)))
            .collect()
    }

    /// Besvarelsen slik panelet viser den.
    pub fn answer_view(&self) -> AnswerView {
        let groups = self.subtasks().groups;
        let shown = SurfaceKind::ALL.map(|kind| self.cas_rows_of(kind));
        let saved = SurfaceKind::ALL.map(|kind| document::rows(self.construction_of(kind)));
        let at = |kind: SurfaceKind| usize::from(kind == SurfaceKind::Space);
        let mut missing = Vec::new();
        let sections = groups
            .iter()
            .map(|group| {
                let rows: Vec<AnswerRow> = group
                    .rows
                    .iter()
                    .filter_map(|r| {
                        let row = shown[at(r.surface)].get(r.row - 1)?.clone();
                        let choice = saved[at(r.surface)].get(r.row - 1).and_then(|s| s.included);
                        let included = choice.unwrap_or_else(|| included_by_rule(&row));
                        Some(AnswerRow { surface: r.surface, included, row })
                    })
                    .collect();
                let answer = group
                    .letter
                    .as_ref()
                    .map(|l| self.frame.answers.get(l).cloned().unwrap_or_default());
                let lacking = group.letter.is_some() && !written(answer.as_ref());
                if lacking {
                    missing.extend(group.letter.clone());
                }
                let figure = !self.figure_objects(&rows).is_empty();
                AnswerSection {
                    letter: group.letter.clone(),
                    rows,
                    answer,
                    missing: lacking,
                    figure,
                }
            })
            .collect();
        let letters: BTreeSet<&str> = groups.iter().filter_map(|g| g.letter.as_deref()).collect();
        let orphans = self
            .frame
            .answers
            .iter()
            .filter(|(letter, text)| !letters.contains(letter.as_str()) && !text.is_empty())
            .map(|(letter, text)| OrphanAnswer { letter: letter.clone(), text: text.clone() })
            .collect();
        AnswerView { sections, orphans, missing }
    }

    /// Objektene figuren til en deloppgave viser: det radene som er med lager i 2D, og det de
    /// bygger på fra radene over. Bare det som vises i grafikken og kan tegnes (ikke tall,
    /// glidere eller skjulte hjelpeobjekter). 3D-radene får ingen figur ennå.
    fn figure_objects(&self, rows: &[AnswerRow]) -> BTreeSet<ObjectId> {
        let c = self.construction_of(SurfaceKind::Plane);
        let seeds: Vec<ObjectId> = rows
            .iter()
            .filter(|r| r.included && r.surface == SurfaceKind::Plane)
            .flat_map(|r| r.row.object.into_iter().chain(r.row.owns.iter().copied()))
            .map(ObjectId)
            .collect();
        c.lineage(&seeds).into_iter().filter(|id| drawable(c, *id)).collect()
    }

    /// Radene i deloppgaven `letter` (`None`: radene før første merke), som i [`Self::answer_view`].
    /// Tom når deloppgaven ikke finnes (merket er slettet mens bildet ble bedt om).
    fn section_rows(&self, letter: Option<&str>) -> Vec<AnswerRow> {
        self.answer_view()
            .sections
            .into_iter()
            .find(|s| s.letter.as_deref() == letter)
            .map(|s| s.rows)
            .unwrap_or_default()
    }

    /// Figuren til deloppgaven `letter` i et bilde på `width_px` × `height_px`. Utsnittet er
    /// `bounds` når det er gitt (mens eleven justerer), ellers det eleven har valgt (med mindre
    /// `fitted`, som i «Tilpass»), ellers tilpasset objektene. Utsnittet utvides til bildets
    /// sideforhold, så sirkler er runde.
    pub fn answer_figure(
        &self,
        letter: Option<&str>,
        bounds: Option<ViewportBounds>,
        fitted_view: bool,
        width_px: f64,
        height_px: f64,
    ) -> Result<FigureDto, Message> {
        if let Some(letter) = letter {
            check_letter(letter)?;
        }
        let size = |px: f64| px.is_finite() && (1.0..=MAX_FIGURE_PX).contains(&px);
        if !(size(width_px) && size(height_px)) {
            return Err(msg!("export.badSize"));
        }
        let ids = self.figure_objects(&self.section_rows(letter));
        let c = self.construction_of(SurfaceKind::Plane);
        // Et utsnitt som ikke kan tegnes (f.eks. så stort at bredden blir uendelig), gir plass
        // til det tilpassede.
        let usable = |b: ViewportBounds| {
            Some(with_aspect(b, width_px, height_px)).filter(|vp| b.is_area() && grid::drawable(vp))
        };
        let chosen = self.frame.figures.get(figure_key(letter)).copied().filter(|_| !fitted_view);
        let chosen = chosen.and_then(usable);
        let adjusted = bounds.is_none() && chosen.is_some();
        let vp = bounds.and_then(usable).or(chosen).unwrap_or_else(|| {
            let fallback = self.frame.views.graphics.viewport;
            with_aspect(fitted(c, &ids, fallback, width_px / height_px), width_px, height_px)
        });
        let bounds = ViewportBounds { xmin: vp.xmin, xmax: vp.xmax, ymin: vp.ymin, ymax: vp.ymax };
        if ids.is_empty() || !grid::drawable(&vp) {
            return Ok(FigureDto { svg: None, bounds, adjusted });
        }
        let _format = self.format_scope();
        let mut list = grid::grid_with(&vp, &self.frame.views.graphics);
        // Et eget buffer: figurene har andre utsnitt enn grafikken, og skal ikke fortrenge den.
        let mut cache = DrawCache::default();
        let mut cache = cache.view(c, "graphics");
        list.items.extend(draw::objects(c, &vp, &mut cache, |id| ids.contains(&id)));
        Ok(FigureDto { svg: Some(svg::render(&list, &vp, 1.0, false)), bounds, adjusted })
    }

    /// Skriv svaret til deloppgaven `letter`. Tom tekst fjerner svaret; det er elevens eget
    /// valg, aldri noe appen gjør av seg selv (P4).
    pub fn answer_set(&mut self, letter: &str, text: String) -> Result<(), Message> {
        check_letter(letter)?;
        if text.chars().count() > MAX_ANSWER_CHARS {
            return Err(msg!("answer.tooLong", max = MAX_ANSWER_CHARS));
        }
        let changed = if text.is_empty() {
            self.frame.answers.remove(letter).is_some()
        } else {
            self.frame.answers.insert(letter.to_owned(), text.clone()).as_ref() != Some(&text)
        };
        if changed {
            self.frame_revision += 1;
        }
        Ok(())
    }

    /// Lagre utsnittet eleven har valgt for figuren til `letter`; `None` gir tilbake det
    /// tilpassede (P5).
    pub fn answer_set_figure(
        &mut self,
        letter: Option<&str>,
        bounds: Option<ViewportBounds>,
    ) -> Result<(), Message> {
        if let Some(letter) = letter {
            check_letter(letter)?;
        }
        let key = figure_key(letter).to_owned();
        let changed = match bounds {
            Some(b) if !b.is_area() => return Err(msg!("anim.badViewport")),
            Some(b) => self.frame.figures.insert(key, b) != Some(b),
            None => self.frame.figures.remove(&key).is_some(),
        };
        if changed {
            self.frame_revision += 1;
        }
        Ok(())
    }
}

/// Kan objektet tegnes i figuren: vises det, og er det noe som kan tegnes (ikke tall og glidere)?
fn drawable(c: &Construction, id: ObjectId) -> bool {
    c.get(id).is_some_and(|o| c.is_shown(id) && crate::cas_rows::drawable(o))
}

/// Punktene som avgrenser en form. Linjer og stråler har ingen ende, og kurver regnes ut av
/// utsnittet; de gir bare punktet de går gjennom. Ellipser og buer gir ytterpunktene sine,
/// hyperbler og parabler toppunktene.
fn anchors(shape: &Shape, out: &mut Vec<(f64, f64)>) {
    let mut add = |p: skolecas_geo::Point2| out.push((p.x, p.y));
    match shape {
        Shape::Point { position } => add(*position),
        Shape::Line { .. } => {}
        Shape::Ray { origin, .. } => add(*origin),
        Shape::Segment { from, to } | Shape::Vector { from, to } => {
            add(*from);
            add(*to);
        }
        Shape::Circle { center, radius } => {
            add(skolecas_geo::Point2 { x: center.x - radius, y: center.y - radius });
            add(skolecas_geo::Point2 { x: center.x + radius, y: center.y + radius });
        }
        Shape::Polygon { points } => points.iter().copied().for_each(add),
        Shape::Angle { vertex, .. } => add(*vertex),
        Shape::Conic { conic } => match &conic.shape {
            ConicShape::Ellipse { center, axis, a, b } => {
                // Rammen om en dreid ellipse: halvbredden er √((a·uₓ)² + (b·u_y)²), og omvendt.
                let length = axis.x.hypot(axis.y);
                let (ux, uy) = (axis.x / length, axis.y / length);
                let half_x = (a * ux).hypot(b * uy);
                let half_y = (a * uy).hypot(b * ux);
                out.push((center.x - half_x, center.y - half_y));
                out.push((center.x + half_x, center.y + half_y));
            }
            ConicShape::Hyperbola { center, axis, a, .. } => {
                let length = axis.x.hypot(axis.y);
                let (dx, dy) = (axis.x / length * a, axis.y / length * a);
                out.push((center.x - dx, center.y - dy));
                out.push((center.x + dx, center.y + dy));
            }
            ConicShape::Parabola { vertex, .. } | ConicShape::Point(vertex) => add(*vertex),
            ConicShape::Lines(_) | ConicShape::Empty => {}
        },
        Shape::Path { lines } => lines.iter().flatten().copied().for_each(add),
        Shape::Arc { arc } => {
            // Nok punkter langs buen til at rammen bommer med under en promille av radien.
            const STEPS: u32 = 64;
            (0..=STEPS).for_each(|i| add(arc.at(f64::from(i) / f64::from(STEPS))));
            if arc.sector {
                add(arc.center);
            }
        }
    }
}

/// Utsnittet tilpasset objektene `ids`: rammen rundt punktene, hjørnene og endene deres, med
/// luft rundt. Har ingen av dem en avgrenset form (bare grafer og linjer), brukes utsnittet i
/// grafikken, `fallback`, som eleven alt har rettet inn mot dem.
fn fitted(
    c: &Construction,
    ids: &BTreeSet<ObjectId>,
    fallback: ViewportBounds,
    aspect: f64,
) -> ViewportBounds {
    let mut points = Vec::new();
    for id in ids {
        for primitive in c.primitives_of(*id) {
            anchors(&primitive.shape, &mut points);
        }
    }
    points.retain(|(x, y)| x.is_finite() && y.is_finite());
    let Some(&(x, y)) = points.first() else { return fallback };
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (x, x, y, y);
    for &(x, y) in &points {
        (xmin, xmax, ymin, ymax) = (xmin.min(x), xmax.max(x), ymin.min(y), ymax.max(y));
    }
    let (cx, cy) = (f64::midpoint(xmin, xmax), f64::midpoint(ymin, ymax));
    let w = (xmax - xmin).max(MIN_SPAN) * (1.0 + 2.0 * MARGIN);
    let h = (ymax - ymin).max(MIN_SPAN) * (1.0 + 2.0 * MARGIN);
    let (w, h) = if w / h < aspect { (h * aspect, h) } else { (w, w / aspect) };
    let fit = ViewportBounds {
        xmin: cx - w / 2.0,
        xmax: cx + w / 2.0,
        ymin: cy - h / 2.0,
        ymax: cy + h / 2.0,
    };
    if fit.is_area() { fit } else { fallback }
}

/// `bounds` utvidet om midten til sideforholdet til et bilde på `width_px` × `height_px`, så en
/// enhet er like lang begge veier.
fn with_aspect(bounds: ViewportBounds, width_px: f64, height_px: f64) -> Viewport {
    let (cx, cy) =
        (f64::midpoint(bounds.xmin, bounds.xmax), f64::midpoint(bounds.ymin, bounds.ymax));
    let (mut w, mut h) = (bounds.xmax - bounds.xmin, bounds.ymax - bounds.ymin);
    let aspect = width_px / height_px;
    if w / h < aspect {
        w = h * aspect;
    } else {
        h = w / aspect;
    }
    Viewport {
        xmin: cx - w / 2.0,
        xmax: cx + w / 2.0,
        ymin: cy - h / 2.0,
        ymax: cy + h / 2.0,
        width_px,
        height_px,
    }
}

#[derive(Deserialize)]
struct SetAnswer {
    letter: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Figure {
    #[serde(default)]
    letter: Option<String>,
    #[serde(default)]
    bounds: Option<ViewportBounds>,
    #[serde(default)]
    fitted: bool,
    width_px: f64,
    height_px: f64,
}

#[derive(Deserialize)]
struct SetFigure {
    #[serde(default)]
    letter: Option<String>,
    #[serde(default)]
    bounds: Option<ViewportBounds>,
}

pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("answer_")
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "answer_view" => reply(host.session.answer_view()),
        "answer_set" => {
            let a: SetAnswer = arguments(args)?;
            host.session.answer_set(&a.letter, a.text)?;
            reply(host.task_list())
        }
        "answer_figure" => {
            let a: Figure = arguments(args)?;
            reply(host.session.answer_figure(
                a.letter.as_deref(),
                a.bounds,
                a.fitted,
                a.width_px,
                a.height_px,
            )?)
        }
        "answer_set_figure" => {
            let a: SetFigure = arguments(args)?;
            host.session.answer_set_figure(a.letter.as_deref(), a.bounds)?;
            reply(serde_json::Map::new())
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
