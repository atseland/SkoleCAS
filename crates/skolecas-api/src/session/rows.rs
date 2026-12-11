//! CAS-radene i økten: utregning, visning i grafikken og sletting.

use super::*;
use crate::DeleteReport;

impl Session {
    /// CAS-radene på den valgte flaten.
    pub fn cas_rows(&self) -> Vec<CasRowDto> {
        self.rows_of(&self.surface)
    }

    /// CAS-radene på flaten `kind`, den valgte eller den parkerte.
    pub fn cas_rows_of(&self, kind: SurfaceKind) -> Vec<CasRowDto> {
        self.rows_of(self.surface_of(kind))
    }

    fn rows_of(&self, surface: &Surface) -> Vec<CasRowDto> {
        let settings = &self.frame.settings;
        let construction = &surface.construction;
        let stamp = cas_rows::Stamp {
            generation: surface.generation,
            revision: construction.revision(),
            frame: self.frame_revision,
            degrees: construction.degrees(),
            rounding: settings.rounding,
            answer_form: settings.answer_form,
            angle_unit: settings.angle_unit,
            language: self.language,
        };
        let _format = self.format_scope();
        let rows = document::rows(construction);
        let form = settings.answer_form;
        let mut memo = surface.row_memo.borrow_mut();
        let mut answers = memo.get(stamp, &rows, construction, &self.cas, form);
        // Navnene grafikken viser, legges på etter det husket: punktene en CAS-kommando tegner
        // følger visningen, og den endrer ikke nøkkelen over (`cas_names`).
        cas_names::name_rows(&mut answers, &rows, construction, &self.cas, form, memo.names());
        answers
    }

    /// Endre radene og objektene de viser, som ett angresteg.
    pub(super) fn change_rows(
        &mut self,
        mut rows: Vec<Row>,
        f: impl FnOnce(&mut Construction, &mut Vec<Row>) -> Result<(), GeoError>,
    ) -> Result<(), GeoError> {
        self.surface.construction.transaction(|c| {
            // Radene lagres først, så objektene bygges mot den nye teksten.
            f(c, &mut rows)?;
            c.set_rows(rows.iter().map(document::text_row).collect());
            Ok(())
        })
    }

    fn check_row(&self, saved: &Row, row: usize, rows: &[Row]) -> Result<(), Box<CasResult>> {
        // Et deloppgavemerke (`b)`) lagres som det er, uten å tolkes.
        if crate::subtasks::marker(&saved.input).is_some() {
            return Ok(());
        }
        let locals = cas_rows::locals_before(rows, row, &self.surface.construction);
        cas_rows::parse_row(saved, row, &self.surface.construction, &locals)
            .map(drop)
            .map_err(|e| row_failure(&saved.input, e))
    }

    fn row_result(&self, row: usize) -> CasResult {
        CasResult::Ok { row: Box::new(self.cas_rows().swap_remove(row - 1)) }
    }

    /// Skriv rad `row` (fra 1) og regn den ut. Et nummer etter siste rad legger til en ny.
    pub fn cas_eval(&mut self, row: usize, text: &str, mode: CasMode) -> CasResult {
        self.cas_eval_including(row, text, mode, None)
    }

    /// Som [`Self::cas_eval`]; en ny rad får ●/○-valget `included` (en rad som flyttes, tar
    /// valget med seg). En rad som finnes, beholder sitt.
    fn cas_eval_including(
        &mut self,
        row: usize,
        text: &str,
        mode: CasMode,
        included: Option<bool>,
    ) -> CasResult {
        // Et eget verktøy skrevet som tekst (`Normalen(A, B)`) lager objekter, og de får rader
        // (M14). Raden som ble skrevet, blir ikke stående som tekst.
        let mut made = None;
        let result = self.with_rows(|s| {
            let new_row = row > document::rows(&s.surface.construction).len();
            let custom = if new_row { s.eval_custom(text) } else { s.reject_custom(text) };
            match custom {
                Some(InputResult::Ok { object }) => {
                    made = Some(ObjectId(object.id));
                    None
                }
                Some(InputResult::Error { error, start, end }) => {
                    Some(CasResult::Error { error, start, end })
                }
                None => Some(s.write_row(row, text, mode, included)),
            }
        });
        if let (None, Some(id)) = (&result, made) {
            let rows = document::rows(&self.surface.construction);
            // Raden til første utdata; ellers den siste, siden nye rader kommer på slutten.
            let at = rows.iter().position(|r| r.graphics == Some(id)).or(rows.len().checked_sub(1));
            return match at {
                Some(at) => self.row_result(at + 1),
                None => input_failure(msg!("notFound"), text),
            };
        }
        result.unwrap_or_else(|| input_failure(msg!("notFound"), text))
    }

    /// Legg neste ledige deloppgavemerke (`d)`) til nederst på den valgte flaten, i ett angresteg.
    /// Motoren velger bokstaven og raden, så grensesnittet aldri sender et radnummer som kan peke
    /// på en rad som er kommet tilbake med gjør om (review F1).
    pub fn cas_add_subtask(&mut self) -> CasResult {
        let Some(letter) = self.subtasks().next else {
            return input_failure(msg!("cas.subtasksUsedUp"), "");
        };
        let row = document::rows(&self.surface.construction).len() + 1;
        self.cas_eval(row, &format!("{letter})"), CasMode::Exact)
    }

    fn write_row(
        &mut self,
        row: usize,
        text: &str,
        mode: CasMode,
        new_included: Option<bool>,
    ) -> CasResult {
        let mut rows = document::rows(&self.surface.construction);
        let row = row.clamp(1, rows.len() + 1);
        let text = match cas_rows::copy_outputs(
            text,
            row,
            &rows,
            &self.surface.construction,
            self.cas(),
        ) {
            Ok(text) => text,
            Err(e) => return *row_failure(text, e),
        };
        let graphics = rows.get(row - 1).and_then(|r| r.graphics);
        // Valget gjelder inntastingen det ble gjort for.
        let interpretation = rows
            .get(row - 1)
            .filter(|r| r.input == text && r.mode == mode)
            .and_then(|r| r.interpretation);
        let flipped =
            rows.get(row - 1).is_some_and(|r| r.input == text && r.mode == mode && r.flipped);
        // ●/○ hører til raden, ikke til teksten: valget står når raden skrives om.
        let included = rows.get(row - 1).map_or(new_included, |r| r.included);
        let saved = Row { input: text.clone(), mode, graphics, interpretation, flipped, included };
        if let Err(result) = self.check_row(&saved, row, &rows) {
            return *result;
        }
        let before = rows.get(row - 1).cloned();
        let old_rows = rows.clone();
        let to_marker = saved.is_marker();
        match rows.get_mut(row - 1) {
            Some(existing) => *existing = saved,
            None => rows.push(saved),
        }
        let stored = self.change_rows(rows, |c, rows| {
            if let Some(id) = rows[row - 1].graphics {
                if to_marker {
                    // Objektet går med raden, men følgesvennene (de andre løsningene, sidene)
                    // finnes ut fra den gamle teksten (review F3). Bygger andre på det, står det
                    // skjult, og merket holder på det (`Row::parked`, review F2).
                    if before.as_ref().is_some_and(|b| !b.is_marker()) {
                        cas_rows::withdraw(c, &old_rows, id)?;
                    }
                    rows[row - 1].graphics = c.get(id).map(|_| id);
                } else if before.as_ref().is_some_and(Row::is_marker) {
                    // Et merke skrevet tilbake til samme navn tar det skjulte objektet igjen;
                    // ellers slippes det, og raden lages som ny.
                    let same_name = cas_rows::graphics_source(rows, row, c).is_ok_and(|e| {
                        matches!(&e, Expr::Assign { name, .. }
                            if c.get(id).is_some_and(|o| o.name == *name))
                    });
                    if !same_name {
                        rows[row - 1].graphics = None;
                    }
                }
            }
            // Radene under ser bare det raden gir (R-b), så de regnes ut på nytt (R-c).
            cas_rows::sync(c, rows, row);
            // Objektet merket holdt skjult, vises igjen med følgesvennene.
            if let Some(id) = before.as_ref().and_then(Row::parked)
                && rows[row - 1].shown_id() == Some(id)
            {
                for o in std::iter::once(id).chain(cas_rows::companions(c, rows, id)) {
                    c.set_visible(o, true)?;
                }
            }
            // Det som kan tegnes, vises med en gang, som del av samme angresteg.
            cas_rows::show_on_enter(c, rows, row, before.as_ref());
            Ok(())
        });
        match stored {
            Ok(()) => self.row_result(row),
            Err(e) => input_failure(geo_error(&e, None), &text),
        }
    }

    /// Vis en CAS-rad i grafikken, eller fjern den derfra. Navn raden bruker uten at de er
    /// definert, avvises og navngis.
    pub fn cas_show(&mut self, row: usize, shown: bool) -> CasResult {
        self.cas_show_with(row, shown, Sliders::Reject)
    }

    /// Som [`Self::cas_show`], men navn som ikke er definert, blir glidere hvis `sliders` sier
    /// det.
    pub fn cas_show_with(&mut self, row: usize, shown: bool, sliders: Sliders) -> CasResult {
        // Gliderne som lages, får egne rader.
        self.with_rows(|s| s.show_row(row, shown, sliders))
    }

    fn show_row(&mut self, row: usize, shown: bool, sliders: Sliders) -> CasResult {
        let rows = document::rows(&self.surface.construction);
        if row == 0 || row > rows.len() {
            return input_failure(msg!("cas.unknownRowUnnamed"), "");
        }
        let text = rows[row - 1].input.clone();
        let known: std::collections::BTreeSet<ObjectId> =
            self.surface.construction.objects().map(|o| o.id).collect();
        let mut added = 0;
        let done = self.change_rows(rows, |c, rows| {
            cas_rows::set_shown(c, rows, row, shown, sliders)?;
            // Gliderne som ble laget, får rader rett over raden som spurte (Q10, H1).
            let made: Vec<ObjectId> =
                c.objects().map(|o| o.id).filter(|id| !known.contains(id)).collect();
            let own = rows[row - 1].graphics;
            let made: Vec<ObjectId> = made.into_iter().filter(|id| Some(*id) != own).collect();
            added = cas_rows::give_rows_above(c, rows, row, &made);
            // Gliderne og det som nå vises, endrer hva grafene under binder (M2).
            cas_rows::sync(c, rows, row + added + 1);
            Ok(())
        });
        match done {
            Ok(()) => self.row_result(row + added),
            Err(e) => input_failure(geo_error(&e, None), &text),
        }
    }

    /// Velg om rad `row` (fra 1) er en definisjon eller en likning, eller fjern valget (`None`) så
    /// reglene gjelder igjen. Inntastingen er uendret; valget er ett angresteg.
    pub fn cas_interpret(&mut self, row: usize, choice: Option<Interpretation>) -> CasResult {
        self.end_gesture();
        let mut rows = document::rows(&self.surface.construction);
        if row == 0 || row > rows.len() {
            return input_failure(msg!("cas.unknownRowUnnamed"), "");
        }
        let text = rows[row - 1].input.clone();
        rows[row - 1].interpretation = choice;
        match self.change_rows(rows, |c, rows| {
            cas_rows::sync(c, rows, row);
            Ok(())
        }) {
            Ok(()) => self.row_result(row),
            Err(e) => input_failure(geo_error(&e, None), &text),
        }
    }

    /// Gjør den nektede raden `row` (fra 1) om til en sjekk (`a = 3` blir `a == 3`). `input` er
    /// teksten eleven så på knappen: er raden ikke lenger akkurat den (en rad over er slettet, eller
    /// raden er skrevet om) eller ikke nektet lenger, endres ingenting, og svaret er raden som den
    /// står nå. Omskrivingen er en vanlig redigering av raden (`cas_eval`), så den er ett angresteg.
    /// Sjekken svarer sann eller usann uansett hvilken modus den nektede raden ble skrevet i.
    pub fn cas_check(&mut self, row: usize, input: &str) -> CasResult {
        let rows = document::rows(&self.surface.construction);
        let Some(saved) = row.checked_sub(1).and_then(|i| rows.get(i)) else {
            return input_failure(msg!("cas.unknownRowUnnamed"), "");
        };
        if saved.input != input || !self.cas_rows()[row - 1].can_check {
            return self.row_result(row);
        }
        match skolecas_expr::as_check(&saved.input) {
            Some(text) => self.cas_eval(row, &text, CasMode::Exact),
            None => self.row_result(row),
        }
    }

    /// Bytt svaret i rad `row` (fra 1) til den andre formen enn dokumentets svarform, eller
    /// tilbake. Valget lagres på raden og er ett angresteg.
    pub fn cas_flip(&mut self, row: usize) -> CasResult {
        self.end_gesture();
        let mut rows = document::rows(&self.surface.construction);
        if row == 0 || row > rows.len() {
            return input_failure(msg!("cas.unknownRowUnnamed"), "");
        }
        let text = rows[row - 1].input.clone();
        rows[row - 1].flipped = !rows[row - 1].flipped;
        match self.change_rows(rows, |_, _| Ok(())) {
            Ok(()) => self.row_result(row),
            Err(e) => input_failure(geo_error(&e, None), &text),
        }
    }

    /// Ta rad `row` (fra 1) på den valgte flaten med i besvarelsen (●) eller ut av den (○). Er
    /// valget det regelen ville gitt (`answers::included_by_rule`), glemmes det, så regelen gjelder
    /// igjen. `input` er teksten eleven så: står raden ikke lenger slik, endres ingenting, og
    /// svaret er raden som den står nå. Ett angresteg.
    pub fn cas_include(&mut self, row: usize, input: &str, included: bool) -> CasResult {
        self.end_gesture();
        let mut rows = document::rows(&self.surface.construction);
        let Some(index) = row.checked_sub(1).filter(|&i| i < rows.len()) else {
            return input_failure(msg!("cas.unknownRowUnnamed"), "");
        };
        if rows[index].input != input || rows[index].is_marker() {
            return self.row_result(row);
        }
        let by_rule = crate::answers::included_by_rule(&self.cas_rows()[index]);
        let choice = (included != by_rule).then_some(included);
        if rows[index].included == choice {
            return self.row_result(row);
        }
        rows[index].included = choice;
        match self.change_rows(rows, |_, _| Ok(())) {
            Ok(()) => self.row_result(row),
            Err(e) => input_failure(geo_error(&e, None), input),
        }
    }

    /// Flytt rad `row` (fra 1) i 2D til sist i 3D, og velg 3D. Bare en rad som tilbyr det
    /// (`RowOfferDto::MoveToSpace`) kan flyttes; en annen gir `cas.cannotMove`. Raden leses på
    /// planet uansett hvilken flate som er valgt.
    ///
    /// Det er to angresteg, ett på hver flate: 3D får raden (og angres der), 2D mister den (og får
    /// den igjen ved å angre der). Raden regnes ut i 3D før noe skrives (rommet nekter den, navnet
    /// er tatt), så en rad som ikke passer der, blir stående i 2D med begge flater urørt. Raden
    /// tilbys bare når den ikke leser et navn fra 2D og ingen andre rader bygger på den (se
    /// `cas_rows::can_move`), så flyttingen endrer ikke hva noen rad betyr.
    pub fn cas_move_to_space(&mut self, row: usize) -> Result<(), Message> {
        let moving = self.on_plane(|s| {
            s.end_gesture();
            // Tilbudet sjekkes mot en ny utregning av alle radene, ikke mot de huskede: flyttingen
            // stoler bare på det (Codex F3).
            let _format = s.format_scope();
            let rows = cas_rows::evaluate(
                &document::rows(&s.surface.construction),
                &s.surface.construction,
                &s.cas,
                s.frame.settings.answer_form,
            );
            let found = row.checked_sub(1).and_then(|i| rows.get(i))?;
            (found.offer == Some(crate::RowOfferDto::MoveToSpace)).then(|| {
                let saved = document::rows(&s.surface.construction).swap_remove(row - 1);
                Row { graphics: None, interpretation: None, ..saved }
            })
        });
        let Some(moved) = moving else { return Err(msg!("cas.cannotMove")) };
        // Raden som den står i 3D: sist, uten objekt og uten valg som hørte til 2D. Den regnes ut
        // der før noe skrives (rommet nekter den, navnet er tatt), så en rad som ikke fungerer i
        // 3D, blir stående i 2D uten at noen av flatene er endret.
        let fitted = self.on_surface(SurfaceKind::Space, |s| {
            let _format = s.format_scope();
            let rows = document::rows(&s.surface.construction);
            let form = s.frame.settings.answer_form;
            cas_rows::fits_surface(&rows, &moved, &s.surface.construction, &s.cas, form)
        });
        fitted?;
        let appended = self.on_surface(SurfaceKind::Space, |s| {
            let next = document::rows(&s.surface.construction).len() + 1;
            // ●/○ går med raden, i samme angresteg som den legges til.
            s.cas_eval_including(next, &moved.input, moved.mode, moved.included)
        });
        match appended {
            CasResult::Error { error, .. } => return Err(error.into()),
            // Skulle raden likevel stå med feil, rulles 3D tilbake før 2D er rørt.
            CasResult::Ok { row: made } if made.error.is_some() => {
                self.on_surface(SurfaceKind::Space, Session::undo);
                return Err(made.error.map_or_else(|| msg!("cas.cannotMove"), Into::into));
            }
            CasResult::Ok { .. } => {}
        }
        // Raden står i 3D; nå fjernes den fra 2D, med alt den hadde laget der.
        if self.on_plane(|s| s.cas_delete_reporting(row)).is_none() {
            self.on_surface(SurfaceKind::Space, Session::undo);
            return Err(msg!("cas.cannotMove"));
        }
        self.set_surface(SurfaceKind::Space);
        Ok(())
    }

    /// Objektene et verktøy nettopp har laget, blir en ny CAS-rad som viser hovedobjektet. Gir
    /// objektene som står igjen.
    pub(crate) fn adopt(
        &mut self,
        created: &[ObjectId],
        decimals: u8,
        keep_all: bool,
    ) -> Result<Vec<ObjectId>, GeoError> {
        let mut kept = Vec::new();
        let rows = document::rows(&self.surface.construction);
        self.change_rows(rows, |c, rows| {
            kept = cas_rows::adopt(c, rows, created, decimals, keep_all)?;
            Ok(())
        })?;
        Ok(kept)
    }

    /// Etter at punkter er dratt: radene som viser et fritt punkt, får de nye koordinatene.
    pub(crate) fn follow_points(&mut self) {
        let mut rows = document::rows(&self.surface.construction);
        let Some(first) = cas_rows::follow_points(&self.surface.construction, &mut rows) else {
            return;
        };
        // Grafene som bruker svaret på den endrede raden (`$n`), er laget av teksten den ga
        // (R-c, M2). De andre binder seg til objektet og følger det selv.
        let _ = self.change_rows(rows, |c, rows| {
            cas_rows::sync_references(c, rows, first + 1);
            Ok(())
        });
    }

    /// Fjern en CAS-rad, se [`Self::cas_delete_reporting`]. `false` når raden ikke finnes.
    pub fn cas_delete(&mut self, row: usize) -> bool {
        self.cas_delete_reporting(row).is_some()
    }

    /// Fjern en CAS-rad med objektet den viser, alt som bygger på det, og radene som viser det
    /// (C5, som Utforsk slettet), som ett angresteg. Radene etter får nye numre. Rapporten sier hva
    /// som gikk med, til meldingen med angre. `None` når raden ikke finnes eller ikke kunne slettes.
    pub fn cas_delete_reporting(&mut self, row: usize) -> Option<DeleteReport> {
        self.end_gesture();
        let rows = document::rows(&self.surface.construction);
        if row == 0 || row > rows.len() {
            return None;
        }
        let removal = cas_rows::removal(&self.surface.construction, &rows, row);
        self.change_rows(rows, |c, rows| {
            cas_rows::remove_rows(c, rows, &removal)?;
            cas_rows::sync(c, rows, removal.rows[0]);
            Ok(())
        })
        .ok()?;
        let cas_rows::Removal { name, dependents, .. } = removal;
        Some(DeleteReport { name, dependents, revision: self.step() })
    }
}
