//! Kopiering, fylling og innsetting/sletting av rader og kolonner.

use std::collections::BTreeMap;

use skolecas_expr::Env;

use crate::error::SheetError;
use skolecas_expr::format::round_significant;

use crate::format::CellFormat;
use crate::refs::{CellRange, CellRef, MAX_COLS, MAX_ROWS};
use crate::scan::{self, Shift};
use crate::sheet::{Cell, Content, Sheet};

/// Innholdet og formatet en celle får når `cell` kopieres `dc` kolonner og `dr` rader.
fn copied(cell: Option<&Cell>, dc: i32, dr: i32) -> (String, CellFormat) {
    let Some(cell) = cell else {
        return Default::default();
    };
    let input = match &cell.content {
        Content::Formula(f) => format!("={}", scan::source(&scan::offset(&f.pieces, dc, dr))),
        _ => cell.input.to_string(),
    };
    (input, cell.format)
}

/// Et øyeblikksbilde av et utklipp: cellene med innhold og format slik de var da det ble tatt.
#[derive(Debug, Clone)]
pub struct Clip {
    source: CellRange,
    cells: BTreeMap<CellRef, Cell>,
}

impl Sheet {
    /// Ta et øyeblikksbilde av `source`.
    pub fn clip(&self, source: CellRange) -> Clip {
        let cells = self
            .cells
            .iter()
            .filter(|(c, _)| source.contains(**c))
            .map(|(c, cell)| (*c, cell.clone()))
            .collect();
        Clip { source, cells }
    }

    /// Lim inn `source` med øverste venstre hjørne i `destination`. Relative referanser flyttes
    /// med, `$`-låste står. Er målområdet et helt multiplum av kilden, gjentas kilden utover det.
    pub fn copy_paste(
        &mut self,
        source: CellRange,
        destination: impl Into<CellRange>,
        external: &dyn Env,
    ) -> Result<Vec<CellRef>, SheetError> {
        let clip = self.clip(source);
        self.paste_clip(&clip, destination, external)
    }

    /// Som [`Sheet::copy_paste`], men fra et øyeblikksbilde, så det som limes inn er det som ble
    /// kopiert, også om kilden er endret siden.
    pub fn paste_clip(
        &mut self,
        clip: &Clip,
        destination: impl Into<CellRange>,
        external: &dyn Env,
    ) -> Result<Vec<CellRef>, SheetError> {
        let source = clip.source;
        let destination = destination.into();
        let times = |d: u16, s: u16| if d.is_multiple_of(s) { d / s } else { 1 };
        let across = times(destination.width(), source.width());
        let down = times(destination.height(), source.height());
        let corner = destination.start();
        let width = u32::from(source.width()) * u32::from(across);
        let height = u32::from(source.height()) * u32::from(down);
        if u32::from(corner.col()) + width > u32::from(MAX_COLS)
            || u32::from(corner.row()) + height > u32::from(MAX_ROWS)
        {
            return Err(SheetError::OutOfBounds);
        }
        let mut writes = Vec::new();
        for tile_row in 0..down {
            for tile_col in 0..across {
                let dc = i32::from(corner.col()) - i32::from(source.start().col())
                    + i32::from(tile_col * source.width());
                let dr = i32::from(corner.row()) - i32::from(source.start().row())
                    + i32::from(tile_row * source.height());
                for from in source.cells() {
                    let to = from.offset(dc, dr).ok_or(SheetError::OutOfBounds)?;
                    writes.push((to, copied(clip.cells.get(&from), dc, dr)));
                }
            }
        }
        Ok(self.write(writes, external))
    }

    /// Flytt et utklipp til `corner`: formlene står uendret, og formatene følger med.
    pub fn paste_moved(
        &mut self,
        clip: &Clip,
        corner: CellRef,
        external: &dyn Env,
    ) -> Result<Vec<CellRef>, SheetError> {
        let dc = i32::from(corner.col()) - i32::from(clip.source.start().col());
        let dr = i32::from(corner.row()) - i32::from(clip.source.start().row());
        let mut writes = Vec::new();
        for from in clip.source.cells() {
            let to = from.offset(dc, dr).ok_or(SheetError::OutOfBounds)?;
            writes.push((to, copied(clip.cells.get(&from), 0, 0)));
        }
        Ok(self.write(writes, external))
    }

    /// Fyll `count` rader nedover fra `source`, som å dra i fyllhåndtaket. Formler kopieres med
    /// flyttede referanser. En kolonne med minst to tall i jevn følge fortsetter følgen.
    pub fn fill_down(
        &mut self,
        source: CellRange,
        count: u16,
        external: &dyn Env,
    ) -> Result<Vec<CellRef>, SheetError> {
        self.fill(source, count, true, external)
    }

    /// Som [`Sheet::fill_down`], men `count` kolonner mot høyre.
    pub fn fill_right(
        &mut self,
        source: CellRange,
        count: u16,
        external: &dyn Env,
    ) -> Result<Vec<CellRef>, SheetError> {
        self.fill(source, count, false, external)
    }

    fn fill(
        &mut self,
        source: CellRange,
        count: u16,
        down: bool,
        external: &dyn Env,
    ) -> Result<Vec<CellRef>, SheetError> {
        let (length, lanes) = if down {
            (source.height(), source.width())
        } else {
            (source.width(), source.height())
        };
        let (end, limit) =
            if down { (source.end().row(), MAX_ROWS) } else { (source.end().col(), MAX_COLS) };
        if u32::from(end) + u32::from(count) >= u32::from(limit) {
            return Err(SheetError::OutOfBounds);
        }
        let at = |lane: u16, i: u16| {
            let (c, r) = if down { (lane, i) } else { (i, lane) };
            source.start().offset(i32::from(c), i32::from(r)).ok_or(SheetError::OutOfBounds)
        };
        let mut writes = Vec::new();
        for lane in 0..lanes {
            let cells: Vec<CellRef> = (0..length).map(|i| at(lane, i)).collect::<Result<_, _>>()?;
            let series = self.series(&cells);
            for i in length..length + count {
                let from = cells[usize::from(i % length)];
                let step = i32::from(i - i % length);
                let (dc, dr) = if down { (0, step) } else { (step, 0) };
                let (mut input, format) = copied(self.cells.get(&from), dc, dr);
                if let Some((first, difference)) = series {
                    let next = first + difference * f64::from(i);
                    input = round_significant(next, 12).to_string();
                }
                writes.push((at(lane, i)?, (input, format)));
            }
        }
        Ok(self.write(writes, external))
    }

    /// Startverdi og differanse hvis cellene er minst to tall med fast avstand.
    fn series(&self, cells: &[CellRef]) -> Option<(f64, f64)> {
        let values: Vec<f64> = cells
            .iter()
            .map(|c| match self.cells.get(c)?.content {
                Content::Number(v) => Some(v),
                _ => None,
            })
            .collect::<Option<_>>()?;
        let (first, second) = (*values.first()?, *values.get(1)?);
        let difference = second - first;
        let even = values.windows(2).all(|w| {
            (w[1] - w[0] - difference).abs() <= 1e-9 * difference.abs().max(w[1].abs()).max(1e-300)
        });
        even.then_some((first, difference))
    }

    fn write(
        &mut self,
        writes: Vec<(CellRef, (String, CellFormat))>,
        external: &dyn Env,
    ) -> Vec<CellRef> {
        let mut changed = Vec::new();
        for (c, (input, format)) in writes {
            self.store(c, &input);
            self.set_format(c, format);
            changed.push(c);
        }
        self.recalculate_from(changed, external)
    }

    /// Sett inn `count` tomme rader foran raden med 0-basert indeks `at`.
    pub fn insert_rows(
        &mut self,
        at: u16,
        count: u16,
        external: &dyn Env,
    ) -> Result<(), SheetError> {
        self.shift(Shift { rows: true, delete: false, at, count }, external)
    }

    /// Slett `count` rader fra og med 0-basert indeks `at`. Referanser til slettede celler blir
    /// `#REF`; områder krymper.
    pub fn delete_rows(
        &mut self,
        at: u16,
        count: u16,
        external: &dyn Env,
    ) -> Result<(), SheetError> {
        self.shift(Shift { rows: true, delete: true, at, count }, external)
    }

    /// Sett inn `count` tomme kolonner foran kolonnen med 0-basert indeks `at`.
    pub fn insert_cols(
        &mut self,
        at: u16,
        count: u16,
        external: &dyn Env,
    ) -> Result<(), SheetError> {
        self.shift(Shift { rows: false, delete: false, at, count }, external)
    }

    /// Slett `count` kolonner fra og med 0-basert indeks `at`.
    pub fn delete_cols(
        &mut self,
        at: u16,
        count: u16,
        external: &dyn Env,
    ) -> Result<(), SheetError> {
        self.shift(Shift { rows: false, delete: true, at, count }, external)
    }

    fn shift(&mut self, shift: Shift, external: &dyn Env) -> Result<(), SheetError> {
        let limit = if shift.rows { MAX_ROWS } else { MAX_COLS };
        if shift.at >= limit {
            return Err(SheetError::OutOfBounds);
        }
        if shift.count == 0 {
            return Ok(());
        }
        let shift = Shift {
            count: if shift.delete { shift.count.min(limit - shift.at) } else { shift.count },
            ..shift
        };
        if !shift.delete && self.cells.keys().any(|&c| shift.cell(c).is_none()) {
            return Err(SheetError::OutOfBounds);
        }
        let mut moved = BTreeMap::new();
        for (c, mut cell) in std::mem::take(&mut self.cells) {
            let Some(to) = shift.cell(c) else {
                continue;
            };
            if let Content::Formula(f) = &cell.content {
                let pieces = shift.pieces(&f.pieces);
                if pieces != f.pieces {
                    cell.input = format!("={}", scan::source(&pieces)).into();
                }
            }
            moved.insert(to, cell);
        }
        self.cells = moved;
        self.rebuild(external);
        Ok(())
    }
}
