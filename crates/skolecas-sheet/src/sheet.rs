//! Regnearkmodellen, avhengighetsgrafen og omregningen.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use skolecas_expr::format::Precision;
use skolecas_expr::{Env, ParseContext};

use crate::aggregate::Aggregates;
use crate::error::CellError;
use crate::format::{CellFormat, exchange_number, format_number};
use crate::formula::{Formula, compile};
use crate::functions::Scope;
use crate::refs::{CellRange, CellRef, MAX_ROWS};

/// Den utregnede verdien i en celle.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Value {
    #[default]
    Empty,
    /// Alltid et endelig tall.
    Number(f64),
    Text(String),
    Error(CellError),
}

impl Value {
    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Number(v) => Some(*v),
            _ => None,
        }
    }
}

/// Innholdet deles mellom kopier av arket, så en kopi (angreloggen, omregning) er billig.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum Content {
    #[default]
    Blank,
    Number(f64),
    Text(Arc<str>),
    Formula(Arc<Formula>),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Cell {
    pub input: Arc<str>,
    pub format: CellFormat,
    pub content: Content,
    pub value: Value,
}

/// Les et tall skrevet med desimalpunktum. `nan` og `inf` er ikke tall.
pub fn parse_number(s: &str) -> Option<f64> {
    let s = s.trim().replace('−', "-");
    let allowed = |c: char| c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | 'e' | 'E');
    if !s.chars().all(allowed) || !s.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Tallet skrevet med punktum, når teksten er ett tall med komma som desimaltegn. Slik tekst leses
/// ikke som et tall.
pub fn comma_number(s: &str) -> Option<String> {
    let s = s.trim();
    if s.matches(',').count() != 1 || s.contains('.') {
        return None;
    }
    let corrected = s.replace(',', ".");
    parse_number(&corrected).map(|_| corrected)
}

/// Et regneark. Hver endring regner om cellene som berøres og returnerer dem.
#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub(crate) cells: BTreeMap<CellRef, Cell>,
    pub(crate) context: Arc<ParseContext>,
    /// Celle → formler som viser til den enkeltvis.
    dependents: Arc<HashMap<CellRef, BTreeSet<CellRef>>>,
    /// Radsegment i en kolonne → formler med et område som dekker segmentet.
    range_dependents: Arc<RangeDependents>,
    /// Eksternt navn → formler som bruker det.
    external_dependents: Arc<HashMap<String, BTreeSet<CellRef>>>,
}

/// Kolonne → radsegment → formler med et område som dekker segmentet.
///
/// Segmentene er nodene i et binærtre over radene (rota er 1, barna til `n` er `2n` og `2n+1`,
/// raden `r` er bladet `LEAVES + r`). Et område deles i høyst et titalls segmenter, og i grafen
/// er segmentene egne noder: en celle peker på nærmeste segment over seg, segmentet på det neste
/// og på formlene sine. Med en kant for hver celle i hvert område ville en kolonne med løpende
/// summer gitt kvadratisk mange kanter.
type RangeDependents = HashMap<u16, HashMap<u32, BTreeSet<CellRef>>>;

pub(crate) const LEAVES: u32 = (MAX_ROWS as u32).next_power_of_two();

/// Segmentene som sammen dekker radene `first..=last`.
pub(crate) fn segments(first: u16, last: u16) -> impl Iterator<Item = u32> {
    let (mut low, mut high) = (LEAVES + u32::from(first), LEAVES + u32::from(last) + 1);
    let mut out = Vec::new();
    while low < high {
        if low & 1 == 1 {
            out.push(low);
            low += 1;
        }
        if high & 1 == 1 {
            high -= 1;
            out.push(high);
        }
        low >>= 1;
        high >>= 1;
    }
    out.into_iter()
}

/// En node i avhengighetsgrafen, se [`Sheet::for_each_dependent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GraphNode {
    Cell(CellRef),
    /// En samling formler med områder over de samme radene. Den har ingen verdi selv.
    Segment(Segment),
}

/// Et radsegment i en kolonne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Segment {
    column: u16,
    index: u32,
}

static EMPTY: Value = Value::Empty;

impl Sheet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Råteksten i cellen (tom for tomme celler).
    pub fn input(&self, c: CellRef) -> &str {
        self.cells.get(&c).map_or("", |cell| &*cell.input)
    }

    pub fn value(&self, c: CellRef) -> &Value {
        self.cells.get(&c).map_or(&EMPTY, |cell| &cell.value)
    }

    pub fn format(&self, c: CellRef) -> CellFormat {
        self.cells.get(&c).map_or_else(CellFormat::default, |cell| cell.format)
    }

    /// Cellen som et tall for resten av appen: tomme celler og feil er udefinerte (NaN), og
    /// tekst er ikke et tall (`None`). Inne i en formel regnes en tom celle derimot som 0.
    pub fn reference_value(&self, c: CellRef) -> Option<f64> {
        match self.value(c) {
            Value::Number(v) => Some(*v),
            Value::Empty | Value::Error(_) => Some(f64::NAN),
            Value::Text(_) => None,
        }
    }

    /// Teksten cellen viser med standard nøyaktighet.
    pub fn display_text(&self, c: CellRef) -> String {
        self.display_with(c, Precision::Standard)
    }

    /// Teksten cellen viser når dokumentet har valgt `precision`.
    pub fn display_with(&self, c: CellRef, precision: Precision) -> String {
        self.text_of(c, |v, decimals| format_number(v, decimals, precision))
    }

    /// Verdien som tekst til utklippstavlen: kan limes inn og leses igjen, uavhengig av avrundingen i
    /// dokumentet.
    pub fn exchange_text(&self, c: CellRef) -> String {
        self.text_of(c, exchange_number)
    }

    fn text_of(&self, c: CellRef, number: impl Fn(f64, Option<u8>) -> String) -> String {
        match self.value(c) {
            Value::Empty => String::new(),
            Value::Number(v) => number(*v, self.format(c).decimals),
            Value::Text(t) => t.clone(),
            Value::Error(e) => e.code().to_owned(),
        }
    }

    /// Alle celler med innhold eller formatering, radvis.
    pub fn cells(&self) -> impl Iterator<Item = CellRef> {
        self.cells.keys().copied()
    }

    /// Minste område fra `A1` som dekker alt innhold.
    pub fn used_range(&self) -> Option<CellRange> {
        let filled = || self.cells.iter().filter(|(_, c)| !c.input.is_empty()).map(|(r, _)| *r);
        let col = filled().map(CellRef::col).max()?;
        let row = filled().map(CellRef::row).max()?;
        Some(CellRange::new(CellRef::new(0, 0)?, CellRef::new(col, row)?))
    }

    /// Sett råteksten i en celle. Tom tekst tømmer cellen (formateringen beholdes).
    pub fn set(&mut self, c: CellRef, input: &str, external: &dyn Env) -> Vec<CellRef> {
        self.set_many([(c, input)], external)
    }

    /// Sett mange celler med én felles omregning.
    pub fn set_many<S: AsRef<str>>(
        &mut self,
        inputs: impl IntoIterator<Item = (CellRef, S)>,
        external: &dyn Env,
    ) -> Vec<CellRef> {
        let mut changed = Vec::new();
        for (c, input) in inputs {
            self.store(c, input.as_ref());
            changed.push(c);
        }
        self.recalculate_from(changed, external)
    }

    /// Tøm innholdet i et område.
    pub fn clear(&mut self, range: CellRange, external: &dyn Env) -> Vec<CellRef> {
        let cells: Vec<CellRef> =
            self.cells.keys().copied().filter(|c| range.contains(*c)).collect();
        self.set_many(cells.into_iter().map(|c| (c, "")), external)
    }

    /// Endre formateringen i alle cellene i et område.
    pub fn update_format(&mut self, range: CellRange, change: impl Fn(&mut CellFormat)) {
        for c in range.cells() {
            let mut format = self.format(c);
            change(&mut format);
            self.set_format(c, format);
        }
    }

    pub fn set_format(&mut self, c: CellRef, format: CellFormat) {
        if format.is_default() && !self.cells.contains_key(&c) {
            return;
        }
        self.cells.entry(c).or_default().format = format;
        self.prune(c);
    }

    /// Navnene appen har definert, så formler tolker f.eks. `x(A)` og brukerfunksjoner riktig.
    pub fn set_parse_context(&mut self, context: ParseContext, external: &dyn Env) -> Vec<CellRef> {
        self.context = Arc::new(context);
        self.rebuild(external)
    }

    /// Regn om alle celler.
    pub fn recalculate(&mut self, external: &dyn Env) -> Vec<CellRef> {
        let all: Vec<CellRef> = self.cells.keys().copied().collect();
        self.recalculate_from(all, external)
    }

    /// Regn om formlene som bruker noen av de eksterne navnene, og alt som bygger på dem.
    pub fn recalculate_external<'n>(
        &mut self,
        names: impl IntoIterator<Item = &'n str>,
        external: &dyn Env,
    ) -> Vec<CellRef> {
        let seeds: Vec<CellRef> = names.into_iter().flat_map(|n| self.users_of(n)).collect();
        self.recalculate_from(seeds, external)
    }

    /// Formlene som bruker navnet utenfor regnearket.
    pub fn users_of(&self, name: &str) -> impl Iterator<Item = CellRef> {
        self.external_dependents.get(name).into_iter().flatten().copied()
    }

    /// Navnene utenfor regnearket som formlene bruker.
    pub fn external_names(&self) -> BTreeSet<&str> {
        self.external_dependents.keys().map(String::as_str).collect()
    }

    /// Har arkene samme råtekst og formatering? Verdiene sammenlignes ikke.
    pub fn same_content(&self, other: &Sheet) -> bool {
        self.cells.len() == other.cells.len()
            && self
                .cells
                .iter()
                .zip(&other.cells)
                .all(|((a, x), (b, y))| a == b && x.input == y.input && x.format == y.format)
    }

    /// Tallene i et område, radvis. Annet innhold hoppes over.
    pub fn column_values(&self, range: CellRange) -> Vec<f64> {
        let mut out = Vec::new();
        self.for_each_value(range, |v| out.extend(v.number()));
        out
    }

    /// Verdiene i de utfylte cellene i et område, radvis.
    pub(crate) fn for_each_value(&self, range: CellRange, mut f: impl FnMut(&Value)) {
        self.for_each_cell(range, |_, v| f(v));
    }

    /// Den siste raden med en lagret celle.
    pub(crate) fn last_row(&self) -> Option<u16> {
        self.cells.last_key_value().map(|(at, _)| at.row())
    }

    /// De utfylte cellene i et område med verdiene sine, radvis.
    pub(crate) fn for_each_cell(&self, range: CellRange, mut f: impl FnMut(CellRef, &Value)) {
        let Some((last, _)) = self.cells.last_key_value() else {
            return;
        };
        let (start, end) = (range.start(), range.end());
        let bottom = end.row().min(last.row());
        let Some(last) = CellRef::new(end.col(), bottom) else {
            return;
        };
        // Cellene ligger radvis. Ett gjennomløp er mye billigere enn ett oppslag per rad, men
        // lange strekk utenfor kolonnene hoppes over med et nytt oppslag.
        let mut from = start;
        'seek: while start.row() <= bottom && from <= last {
            let mut outside = 0;
            for (at, cell) in self.cells.range(from..=last) {
                if (start.col()..=end.col()).contains(&at.col()) {
                    outside = 0;
                    f(*at, &cell.value);
                    continue;
                }
                outside += 1;
                if outside > 8 {
                    let row = at.row() + u16::from(at.col() > end.col());
                    let Some(next) = CellRef::new(start.col(), row) else { break };
                    from = next;
                    continue 'seek;
                }
            }
            break;
        }
    }

    /// Lagre råteksten og oppdater grafen, uten å regne om.
    pub(crate) fn store(&mut self, c: CellRef, input: &str) {
        let content = self.classify(input);
        self.unlink(c);
        let cell = self.cells.entry(c).or_default();
        cell.input = match content {
            Content::Blank => Arc::default(),
            _ => input.into(),
        };
        cell.content = content;
        self.link(c);
        self.prune(c);
    }

    fn prune(&mut self, c: CellRef) {
        if self.cells.get(&c).is_some_and(|x| x.input.is_empty() && x.format.is_default()) {
            self.cells.remove(&c);
        }
    }

    fn classify(&self, input: &str) -> Content {
        if input.trim().is_empty() {
            Content::Blank
        } else if let Some(body) = input.trim_start().strip_prefix('=') {
            Content::Formula(Arc::new(compile(body, &self.context)))
        } else if let Some(text) = input.strip_prefix('\'') {
            Content::Text(text.into())
        } else if let Some(v) = parse_number(input) {
            Content::Number(v)
        } else {
            Content::Text(input.into())
        }
    }

    pub(crate) fn link(&mut self, c: CellRef) {
        let Some(Content::Formula(f)) = self.cells.get(&c).map(|x| &x.content) else {
            return;
        };
        // Grafen deles med kopier til den faktisk endres.
        if !f.cells.is_empty() {
            let dependents = Arc::make_mut(&mut self.dependents);
            for p in &f.cells {
                dependents.entry(*p).or_default().insert(c);
            }
        }
        if !f.ranges.is_empty() {
            let ranges = Arc::make_mut(&mut self.range_dependents);
            for r in &f.ranges {
                for col in r.start().col()..=r.end().col() {
                    let column = ranges.entry(col).or_default();
                    for segment in segments(r.start().row(), r.end().row()) {
                        column.entry(segment).or_default().insert(c);
                    }
                }
            }
        }
        if !f.external.is_empty() {
            let external = Arc::make_mut(&mut self.external_dependents);
            for name in &f.external {
                external.entry(name.clone()).or_default().insert(c);
            }
        }
    }

    pub(crate) fn unlink(&mut self, c: CellRef) {
        let Some(Content::Formula(f)) = self.cells.get(&c).map(|x| &x.content) else {
            return;
        };
        if !f.cells.is_empty() {
            let dependents = Arc::make_mut(&mut self.dependents);
            for p in &f.cells {
                if let Some(set) = dependents.get_mut(p) {
                    set.remove(&c);
                    if set.is_empty() {
                        dependents.remove(p);
                    }
                }
            }
        }
        if !f.ranges.is_empty() {
            let ranges = Arc::make_mut(&mut self.range_dependents);
            for r in &f.ranges {
                for col in r.start().col()..=r.end().col() {
                    let Some(column) = ranges.get_mut(&col) else { continue };
                    for segment in segments(r.start().row(), r.end().row()) {
                        if let Some(set) = column.get_mut(&segment) {
                            set.remove(&c);
                            if set.is_empty() {
                                column.remove(&segment);
                            }
                        }
                    }
                    if column.is_empty() {
                        ranges.remove(&col);
                    }
                }
            }
        }
        if !f.external.is_empty() {
            let external = Arc::make_mut(&mut self.external_dependents);
            for name in &f.external {
                if let Some(set) = external.get_mut(name) {
                    set.remove(&c);
                    if set.is_empty() {
                        external.remove(name);
                    }
                }
            }
        }
    }

    /// Det som bygger direkte på noden, innad i arket. Veien fra en celle til formlene som bruker
    /// den i et område, går gjennom segmentnoder, så grafen vokser lineært med formlene.
    pub fn for_each_dependent(&self, node: GraphNode, mut f: impl FnMut(GraphNode)) {
        // Nærmeste segment med formler, fra `segment` og oppover.
        let covering = |col: u16, mut segment: u32| {
            let column = self.range_dependents.get(&col)?;
            while segment > 0 {
                if column.contains_key(&segment) {
                    return Some(GraphNode::Segment(Segment { column: col, index: segment }));
                }
                segment >>= 1;
            }
            None
        };
        match node {
            GraphNode::Cell(c) => {
                if let Some(set) = self.dependents.get(&c) {
                    set.iter().for_each(|&d| f(GraphNode::Cell(d)));
                }
                covering(c.col(), LEAVES + u32::from(c.row())).into_iter().for_each(f);
            }
            GraphNode::Segment(Segment { column, index }) => {
                let set = self.range_dependents.get(&column).and_then(|c| c.get(&index));
                set.into_iter().flatten().for_each(|&d| f(GraphNode::Cell(d)));
                covering(column, index >> 1).into_iter().for_each(f);
            }
        }
    }

    /// Bygg grafen på nytt (etter endringer i oppsettet) og regn om alt.
    pub(crate) fn rebuild(&mut self, external: &dyn Env) -> Vec<CellRef> {
        self.dependents = Arc::default();
        self.range_dependents = Arc::default();
        self.external_dependents = Arc::default();
        let all: Vec<CellRef> = self.cells.keys().copied().collect();
        for &c in &all {
            let input = self.cells[&c].input.clone();
            let content = self.classify(&input);
            // En formel som tolkes likt, beholder den delte utgaven, så angreloggen ikke får en
            // kopi av den.
            if let Some(cell) = self.cells.get_mut(&c)
                && cell.content != content
            {
                cell.content = content;
            }
            self.link(c);
        }
        self.recalculate_from(all, external)
    }

    /// Regn om `seeds` og alt som avhenger av dem, i avhengighetsrekkefølge. Celler i en sirkel
    /// får [`CellError::Cycle`]; celler som bygger på dem arver feilen.
    pub(crate) fn recalculate_from(
        &mut self,
        seeds: Vec<CellRef>,
        external: &dyn Env,
    ) -> Vec<CellRef> {
        let (nodes, edges) = self.affected(seeds);

        // Det formlene har lest av områder, deles resten av omregningen.
        let shared = RefCell::default();
        // Komponentene kommer med de avhengige først, så vi går baklengs.
        for component in strongly_connected(&edges).iter().rev() {
            let cyclic = component.len() > 1 || edges[component[0]].contains(&component[0]);
            for &n in component {
                let GraphNode::Cell(c) = nodes[n] else { continue };
                let value = if cyclic {
                    Value::Error(CellError::Cycle)
                } else {
                    self.compute(c, external, &shared)
                };
                if let Some(cell) = self.cells.get_mut(&c) {
                    cell.value = value;
                }
            }
        }
        let mut cells: Vec<CellRef> = nodes
            .into_iter()
            .filter_map(|n| match n {
                GraphNode::Cell(c) => Some(c),
                GraphNode::Segment(_) => None,
            })
            .collect();
        cells.sort_unstable();
        cells
    }

    /// Grafen over `seeds` og alt som avhenger av dem: nodene, og kantene fra hver av dem.
    fn affected(&self, seeds: Vec<CellRef>) -> (Vec<GraphNode>, Vec<Vec<usize>>) {
        let mut nodes = Vec::new();
        let mut index = HashMap::new();
        for c in seeds.into_iter().map(GraphNode::Cell) {
            index.entry(c).or_insert_with(|| {
                nodes.push(c);
                nodes.len() - 1
            });
        }
        let mut edges: Vec<Vec<usize>> = Vec::new();
        while edges.len() < nodes.len() {
            let mut out = Vec::new();
            self.for_each_dependent(nodes[edges.len()], |d| {
                out.push(*index.entry(d).or_insert_with(|| {
                    nodes.push(d);
                    nodes.len() - 1
                }));
            });
            edges.push(out);
        }
        (nodes, edges)
    }

    fn compute(&self, c: CellRef, external: &dyn Env, shared: &RefCell<Aggregates>) -> Value {
        match self.cells.get(&c).map(|x| &x.content) {
            None | Some(Content::Blank) => Value::Empty,
            Some(Content::Number(v)) => Value::Number(*v),
            Some(Content::Text(t)) => Value::Text(t.to_string()),
            Some(Content::Formula(f)) => match &f.expr {
                Ok(expr) => Scope::new(self, external).sharing(shared).value(expr),
                Err(e) => Value::Error(e.clone()),
            },
        }
    }
}

/// De sterkt sammenhengende komponentene i en graf gitt ved kantene fra hver node, med dem det
/// går kanter til, før dem det går kanter fra. Tarjans algoritme uten rekursjon (formelkjeder kan
/// være tusenvis av celler lange).
pub fn strongly_connected(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const UNSEEN: usize = usize::MAX;
    let n = edges.len();
    let mut order = vec![UNSEEN; n];
    let mut low = vec![0; n];
    let mut on_stack = vec![false; n];
    let mut stack = Vec::new();
    let mut components = Vec::new();
    let mut next = 0;
    for root in 0..n {
        if order[root] != UNSEEN {
            continue;
        }
        // (node, neste kant)
        let mut path = vec![(root, 0)];
        while let Some(&mut (v, ref mut edge)) = path.last_mut() {
            if *edge == 0 && order[v] == UNSEEN {
                order[v] = next;
                low[v] = next;
                next += 1;
                stack.push(v);
                on_stack[v] = true;
            }
            if let Some(&w) = edges[v].get(*edge) {
                *edge += 1;
                if order[w] == UNSEEN {
                    path.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(order[w]);
                }
                continue;
            }
            path.pop();
            if let Some(&(parent, _)) = path.last() {
                low[parent] = low[parent].min(low[v]);
            }
            if low[v] == order[v] {
                let mut component = Vec::new();
                while let Some(w) = stack.pop() {
                    on_stack[w] = false;
                    component.push(w);
                    if w == v {
                        break;
                    }
                }
                components.push(component);
            }
        }
    }
    components
}

#[cfg(test)]
mod tests {
    use skolecas_expr::EmptyEnv;

    use super::*;

    /// KJ-13: løpende summer skal ikke gi én kant for hvert par av celle og område.
    #[test]
    fn range_dependencies_grow_linearly() {
        const ROWS: u16 = 3000;
        let cell = |col, row| CellRef::new(col, row).unwrap();
        let mut sheet = Sheet::new();
        // Kolonne A: A(n) = Sum(A1:A(n−1)). Kolonne B: B(n) = Sum(A1:A(n)).
        let mut inputs = vec![(cell(0, 0), "1".to_owned())];
        for row in 1..ROWS {
            inputs.push((cell(0, row), format!("=Sum(A$1:A{row})")));
        }
        for row in 0..ROWS {
            inputs.push((cell(1, row), format!("=Sum(A$1:A{})", row + 1)));
        }
        sheet.set_many(inputs.iter().map(|(c, s)| (*c, s.as_str())), &EmptyEnv);
        assert_eq!(sheet.value(cell(0, 11)), &Value::Number(1024.0));
        assert_eq!(sheet.value(cell(1, 11)), &Value::Number(2048.0));
        let (nodes, edges) = sheet.affected(vec![cell(0, 0)]);
        let total: usize = edges.iter().map(Vec::len).sum();
        assert!(nodes.len() >= 2 * usize::from(ROWS));
        assert!(total < 40 * usize::from(ROWS), "{total} kanter for {} noder", nodes.len());
        // Endringen når helt fram.
        sheet.set(cell(0, 0), "2", &EmptyEnv);
        assert_eq!(sheet.value(cell(1, 11)), &Value::Number(4096.0));
    }
}
