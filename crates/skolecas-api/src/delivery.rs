//! Besvarelsen slik den leveres som PDF (docs/besvarelse.md, fase 4: K6, K7, K9–K11, Q8): alle
//! oppgavene i rekkefølge, per deloppgave radene som er med (●), figuren og elevens svar, svar uten
//! deloppgave, toppteksten og CAS-loggen som valgfritt vedlegg.
//!
//! Forhåndsvisningen og PDF-en lages av grensesnittet fra [`DeliveryView`]; selve utskriften gjør
//! webviewen (`src-tauri/src/pdf.rs`), og filen skrives av filkommandoen `export_pdf`
//! (`files.rs`). Toppteksten og vedleggsvalget gjelder hele dokumentet og lagres i det
//! (`Document::header`, `Document::cas_log_attached`), utenfor angreloggen som svarene.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_doc::{Header, MAX_HEADER_CHARS, UnknownFields};
use skolecas_expr::{Message, msg};

use crate::answers::OrphanAnswer;
use crate::wire::{arguments, reply};
use crate::{CasRowDto, Host, Session, SurfaceKind};

/// Figuren per deloppgave i PDF-en, i CSS-piksler: dobbelt så stor som i panelet, med samme
/// sideforhold, så et utsnitt eleven har justert viser det samme.
pub const FIGURE_W: f64 = 264.0;
pub const FIGURE_H: f64 = 208.0;

/// Toppteksten på hver side (K11).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeaderDto {
    pub candidate: String,
    pub subject: String,
    pub date: String,
}

/// En CAS-rad i PDF-en.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryRow {
    pub surface: SurfaceKind,
    /// Raden slik CAS-loggen viser den.
    pub row: CasRowDto,
}

/// En deloppgave i PDF-en.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliverySection {
    /// `None` for radene før første merke.
    pub letter: Option<String>,
    /// Radene som er med (●), 2D før 3D.
    pub rows: Vec<DeliveryRow>,
    /// Elevens svar; `None` for radene uten bokstav. Tomt eller bare mellomrom gir «(ikke
    /// besvart)» (K9), se `missing`.
    pub answer: Option<String>,
    pub missing: bool,
    /// Figuren som SVG, [`FIGURE_W`] × [`FIGURE_H`]; `None` når deloppgaven ikke har noe å tegne.
    pub figure: Option<String>,
}

/// En oppgave i PDF-en.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryTask {
    pub name: String,
    pub sections: Vec<DeliverySection>,
    /// Svar uten merke (P4); de kommer med, merket.
    pub orphans: Vec<OrphanAnswer>,
    /// Hele CAS-loggen, også rader som er ute (○), 2D før 3D. Tom når loggen ikke legges ved.
    pub log: Vec<DeliveryRow>,
}

/// Alt PDF-en og forhåndsvisningen viser.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryView {
    /// Innholdet visningen er laget av (`Host::document_revision`). `export_pdf` avviser en
    /// utskrift av en eldre visning.
    pub revision: String,
    pub header: HeaderDto,
    pub cas_log_attached: bool,
    pub tasks: Vec<DeliveryTask>,
}

impl Session {
    /// Oppgaven slik den står i PDF-en. Loggen tas med når `log`.
    fn delivered(&self, name: &str, log: bool) -> Result<DeliveryTask, Message> {
        let view = self.answer_view();
        let mut sections = Vec::with_capacity(view.sections.len());
        for section in view.sections {
            let rows: Vec<DeliveryRow> = section
                .rows
                .into_iter()
                .filter(|r| r.included)
                .map(|r| DeliveryRow { surface: r.surface, row: r.row })
                .collect();
            // Radene før første merke står bare med når noe av dem er med.
            if section.letter.is_none() && rows.is_empty() {
                continue;
            }
            let figure = if section.figure {
                let letter = section.letter.as_deref();
                self.answer_figure(letter, None, false, FIGURE_W, FIGURE_H)?.svg
            } else {
                None
            };
            sections.push(DeliverySection {
                letter: section.letter,
                rows,
                answer: section.answer,
                missing: section.missing,
                figure,
            });
        }
        let log = if log {
            SurfaceKind::ALL
                .into_iter()
                .flat_map(|surface| {
                    self.cas_rows_of(surface)
                        .into_iter()
                        .map(move |row| DeliveryRow { surface, row })
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(DeliveryTask { name: name.to_owned(), sections, orphans: view.orphans, log })
    }
}

/// Et felt i toppteksten, uten mellomrom i endene.
fn header_field(text: &str) -> Result<String, Message> {
    let text = text.trim();
    if text.chars().count() > MAX_HEADER_CHARS {
        return Err(msg!("delivery.headerTooLong", max = MAX_HEADER_CHARS));
    }
    Ok(text.to_owned())
}

impl Host {
    /// Revisjonen [`DeliveryView::revision`] gir.
    pub(crate) fn delivery_revision(&self) -> String {
        format!("{:016x}", self.document_revision())
    }

    /// Hele besvarelsen, alle oppgavene i fanerekkefølge.
    pub fn delivery_view(&self) -> Result<DeliveryView, Message> {
        let log = self.tasks.cas_log_attached;
        let tasks = self
            .sessions()
            .map(|(name, session)| {
                let _format = session.format_scope();
                session.delivered(name, log)
            })
            .collect::<Result<_, _>>()?;
        let header = &self.tasks.header;
        Ok(DeliveryView {
            revision: self.delivery_revision(),
            header: HeaderDto {
                candidate: header.candidate.clone(),
                subject: header.subject.clone(),
                date: header.date.clone(),
            },
            cas_log_attached: log,
            tasks,
        })
    }

    /// Skriv toppteksten. Felt fra en nyere versjon står.
    pub fn delivery_set_header(&mut self, header: &HeaderDto) -> Result<(), Message> {
        let next = Header {
            candidate: header_field(&header.candidate)?,
            subject: header_field(&header.subject)?,
            date: header_field(&header.date)?,
            unknown: UnknownFields::new(),
        };
        let now = &mut self.tasks.header;
        if (&now.candidate, &now.subject, &now.date) != (&next.candidate, &next.subject, &next.date)
        {
            now.candidate = next.candidate;
            now.subject = next.subject;
            now.date = next.date;
            self.tasks.changed();
        }
        Ok(())
    }

    /// Legg CAS-loggen ved PDF-en, eller ta den bort (Q8).
    pub fn delivery_set_log(&mut self, attached: bool) {
        if self.tasks.cas_log_attached != attached {
            self.tasks.cas_log_attached = attached;
            self.tasks.changed();
        }
    }
}

#[derive(Deserialize)]
struct SetLog {
    attached: bool,
}

pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("delivery_")
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "delivery_view" => reply(host.delivery_view()?),
        "delivery_set_header" => {
            host.delivery_set_header(&arguments::<HeaderDto>(args)?)?;
            reply(serde_json::Map::new())
        }
        "delivery_set_log" => {
            host.delivery_set_log(arguments::<SetLog>(args)?.attached);
            reply(serde_json::Map::new())
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
