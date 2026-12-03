//! Regnearkmodellen, avhengighetsgrafen og omregningen.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use skolecas_expr::format::Precision;
use skolecas_expr::{Env, ParseContext};

use crate::error::CellError;
use crate::format::{CellFormat, exchange_number, format_number};
use crate::formula::{Formula, compile};
use crate::functions::Scope;
use crate::refs::{CellRange, CellRef};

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

/// Enkeltceller, områder og eksterne navn en formel viser til.
pub type Precedents<'a> = (&'a BTreeSet<CellRef>, &'a BTreeSet<CellRange>, &'a BTreeSet<String>);

/// Et regneark. Hver endring regner om cellene som berøres og returnerer dem.
#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub(crate) cells: BTreeMap<CellRef, Cell>,
    pub(crate) context: Arc<ParseContext>,
    /// Celle → formler som viser til den enkeltvis.
    dependents: Arc<HashMap<CellRef, BTreeSet<CellRef>>>,
    /// Kolonne → områder `(første rad, siste rad, formel)` som dekker den.
    range_dependents: Arc<RangeDependents>,
    /// Eksternt navn → formler som bruker det.
    external_dependents: Arc<HashMap<String, BTreeSet<CellRef>>>,
}

/// Kolonne → områder `(første rad, siste rad, formel)` som dekker den.
type RangeDependents = HashMap<u16, BTreeSet<(u16, u16, CellRef)>>;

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

    /// Teksten cellen viser med standard nøyaktighet.
    pub fn display_text(&self, c: CellRef) -> String {
        self.display_with(c, Precision::Standard)
    }

    /// Teksten cellen viser når dokumentet har valgt `precision`.
    pub fn display_with(&self, c: CellRef, precision: Precision) -> String {
        self.text_of(c, |v, decimals| format_number(v, decimals, precision))
    }

    /// Verdien som tekst til utklippstavlen, se [`exchange_number`].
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

    /// Registrer cellene med innhold som variabler, for tolking av uttrykk utenfor arket.
    pub fn define_names(&self, context: &mut ParseContext) {
        for (c, cell) in &self.cells {
            if !cell.input.is_empty() {
                context.define_variable(c.to_string());
            }
        }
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
        let seeds: Vec<CellRef> = names
            .into_iter()
            .filter_map(|n| self.external_dependents.get(n))
            .flatten()
            .copied()
            .collect();
        self.recalculate_from(seeds, external)
    }

    /// Navnene utenfor regnearket som formlene bruker.
    pub fn external_names(&self) -> BTreeSet<&str> {
        self.external_dependents.keys().map(String::as_str).collect()
    }

    /// Det formelen i cellen viser til direkte: enkeltceller, områder og navn utenfor arket.
    pub fn precedents(&self, c: CellRef) -> Option<Precedents<'_>> {
        match &self.cells.get(&c)?.content {
            Content::Formula(f) => Some((&f.cells, &f.ranges, &f.external)),
            _ => None,
        }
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

    /// Punkter fra to områder: celle nummer `i` i `xs` hører sammen med celle nummer `i` i `ys`.
    /// Par der en av dem ikke er et tall hoppes over.
    pub fn points_from_ranges(&self, xs: CellRange, ys: CellRange) -> Vec<(f64, f64)> {
        xs.cells()
            .zip(ys.cells())
            .filter_map(|(x, y)| Some((self.value(x).number()?, self.value(y).number()?)))
            .collect()
    }

    /// Verdiene i de utfylte cellene i et område, radvis.
    pub(crate) fn for_each_value(&self, range: CellRange, mut f: impl FnMut(&Value)) {
        let Some((last, _)) = self.cells.last_key_value() else {
            return;
        };
        let (start, end) = (range.start(), range.end());
        for row in start.row()..=end.row().min(last.row()) {
            let (Some(a), Some(b)) = (CellRef::new(start.col(), row), CellRef::new(end.col(), row))
            else {
                continue;
            };
            for cell in self.cells.range(a..=b) {
                f(&cell.1.value);
            }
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
                    ranges.entry(col).or_default().insert((r.start().row(), r.end().row(), c));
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
                    if let Some(set) = ranges.get_mut(&col) {
                        set.remove(&(r.start().row(), r.end().row(), c));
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

    fn dependents_of(&self, c: CellRef, mut f: impl FnMut(CellRef)) {
        if let Some(set) = self.dependents.get(&c) {
            set.iter().copied().for_each(&mut f);
        }
        if let Some(set) = self.range_dependents.get(&c.col()) {
            for &(_, last, dependent) in set.iter().take_while(|(first, ..)| *first <= c.row()) {
                if last >= c.row() {
                    f(dependent);
                }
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
        let mut nodes = Vec::new();
        let mut index = HashMap::new();
        for c in seeds {
            index.entry(c).or_insert_with(|| {
                nodes.push(c);
                nodes.len() - 1
            });
        }
        let mut edges: Vec<Vec<usize>> = Vec::new();
        while edges.len() < nodes.len() {
            let mut out = Vec::new();
            self.dependents_of(nodes[edges.len()], |d| {
                out.push(*index.entry(d).or_insert_with(|| {
                    nodes.push(d);
                    nodes.len() - 1
                }));
            });
            edges.push(out);
        }

        // Komponentene kommer med de avhengige først, så vi går baklengs.
        for component in strongly_connected(&edges).iter().rev() {
            let cyclic = component.len() > 1 || edges[component[0]].contains(&component[0]);
            for &n in component {
                let c = nodes[n];
                let value =
                    if cyclic { Value::Error(CellError::Cycle) } else { self.compute(c, external) };
                if let Some(cell) = self.cells.get_mut(&c) {
                    cell.value = value;
                }
            }
        }
        nodes.sort_unstable();
        nodes
    }

    fn compute(&self, c: CellRef, external: &dyn Env) -> Value {
        match self.cells.get(&c).map(|x| &x.content) {
            None | Some(Content::Blank) => Value::Empty,
            Some(Content::Number(v)) => Value::Number(*v),
            Some(Content::Text(t)) => Value::Text(t.to_string()),
            Some(Content::Formula(f)) => match &f.expr {
                Ok(expr) => Scope::new(self, external).value(expr),
                Err(e) => Value::Error(e.clone()),
            },
        }
    }
}

/// Tarjans algoritme uten rekursjon (formelkjeder kan være tusenvis av celler lange).
fn strongly_connected(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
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
