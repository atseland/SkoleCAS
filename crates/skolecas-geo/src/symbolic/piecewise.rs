//! Delt forskrift i kommandoene (docs/inntasting.md, «Kommandoene deler opp per bit»).
//!
//! Et uttrykk der en delt funksjon kalles med en ukjent (`f(x) + 1`, `Grense(f(x); x, 2, -)`)
//! løftes til biter: hver bit har en verdi og en betingelse (ulikheter om variabelen). Kommandoen
//! kjøres så per bit med bitens betingelse, på samme vei som en funksjon med definisjonsmengde
//! (P1), og svarene slås sammen. Det som ikke kan deles slik, gir `fn.piecewiseUnsupported`.

use super::*;
use skolecas_expr::domain::{self, Bound, Bounds};
use skolecas_expr::{BindVar, RelOp};

/// Navnet på stedfortrederne som står der en delt funksjon kalles, mens uttrykket regnes ut.
const PLACEHOLDER: &str = "§";

/// Et uttrykk delt i biter.
pub(super) struct Lifted {
    pub(super) var: String,
    pub(super) pieces: Vec<Piece>,
}

/// Et kall av en delt funksjon: bitene skrevet om variabelen i kallet.
struct Site {
    name: String,
    var: String,
    pieces: Vec<Piece>,
}

fn unsupported(name: &str) -> Message {
    msg!("fn.piecewiseUnsupported", name = name)
}

fn number(e: &Expr) -> Option<f64> {
    eval_f64(e, &EmptyEnv).ok().filter(|v| !v.is_nan())
}

/// Er de to grensene samme tall?
#[expect(clippy::float_cmp, reason = "nøyaktig likhet først, så toleranse")]
fn same(a: &Expr, b: &Expr) -> bool {
    a == b
        || number(a)
            .zip(number(b))
            .is_some_and(|(x, y)| x == y || (x - y).abs() <= 1e-12 * (1.0 + x.abs()))
}

fn read(piece: &Piece, var: &str, name: &str) -> Result<Bounds, Message> {
    let Some(condition) = &piece.condition else { return Err(unsupported(name)) };
    domain::bounds(condition, var).map_err(|_| unsupported(name))
}

/// Bitene med endene som støter mot en annen bit gjort åpne: knekkpunktet er ikke med i den
/// deriverte.
fn open_breakpoints(pieces: &[Piece], var: &str, name: &str) -> Result<Vec<Piece>, Message> {
    let all: Vec<Bounds> =
        pieces.iter().map(|p| read(p, var, name)).collect::<Result<_, Message>>()?;
    let touches = |i: usize, end: &Expr| {
        all.iter().enumerate().any(|(j, b)| {
            j != i
                && [&b.lower, &b.upper].into_iter().flatten().any(|other| same(&other.value, end))
        })
    };
    let mut out = Vec::with_capacity(pieces.len());
    for (i, piece) in pieces.iter().enumerate() {
        let mut bounds = all[i].clone();
        for end in [&mut bounds.lower, &mut bounds.upper].into_iter().flatten() {
            if end.closed && touches(i, &end.value) {
                end.closed = false;
            }
        }
        out.push(Piece::new(piece.value.clone(), bounds.to_expr(var)));
    }
    Ok(out)
}

/// Snittet av to mengder. `None` når en grense ikke er et tall; `Some(None)` når snittet er tomt.
#[expect(
    clippy::float_cmp,
    reason = "like grenser; et snitt med like endepunkter er tomt når ikke begge er lukket"
)]
fn intersect(a: &Bounds, b: &Bounds) -> Option<Option<Bounds>> {
    fn pick(a: &Option<Bound>, b: &Option<Bound>, lower: bool) -> Option<Option<Bound>> {
        match (a, b) {
            (None, other) | (other, None) => Some(other.clone()),
            (Some(x), Some(y)) => {
                let (vx, vy) = (number(&x.value)?, number(&y.value)?);
                Some(Some(if vx == vy {
                    Bound { value: x.value.clone(), closed: x.closed && y.closed }
                } else if (vx > vy) == lower {
                    x.clone()
                } else {
                    y.clone()
                }))
            }
        }
    }
    let lower = pick(&a.lower, &b.lower, true)?;
    let upper = pick(&a.upper, &b.upper, false)?;
    if let (Some(l), Some(u)) = (&lower, &upper) {
        let (lv, uv) = (number(&l.value)?, number(&u.value)?);
        if lv > uv || (lv == uv && !(l.closed && u.closed)) {
            return Some(None);
        }
    }
    Some(Some(Bounds { lower, upper }))
}

/// Verdi og betingelse for hver kombinasjon av bitene i kallene, med snittet av betingelsene.
/// Én kombinasjon av delene (en indeks per sted) med felles betingelse.
type Combination = (Vec<usize>, Option<Expr>);

fn combine(sites: &[Site], var: &str) -> Result<Vec<Combination>, Message> {
    if let [only] = sites {
        return Ok(only
            .pieces
            .iter()
            .enumerate()
            .map(|(k, p)| (vec![k], p.condition.clone()))
            .collect());
    }
    let mut combos: Vec<(Vec<usize>, Bounds)> = vec![(Vec::new(), Bounds::default())];
    for site in sites {
        let mut next = Vec::new();
        for (picks, bounds) in &combos {
            for (k, piece) in site.pieces.iter().enumerate() {
                let own = read(piece, var, &site.name)?;
                match intersect(bounds, &own) {
                    Some(Some(both)) => {
                        let mut picks = picks.clone();
                        picks.push(k);
                        next.push((picks, both));
                    }
                    Some(None) => {}
                    None => return Err(unsupported(&site.name)),
                }
            }
        }
        combos = next;
    }
    // En nedre grense som står alene, er ikke sjekket som tall i `intersect`.
    let low = |b: &Bounds| b.lower.as_ref().map_or(Some(f64::NEG_INFINITY), |l| number(&l.value));
    let mut keyed = combos
        .into_iter()
        .map(|(picks, bounds)| Some((low(&bounds)?, picks, bounds)))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| unsupported(sites.first().map_or("", |s| s.name.as_str())))?;
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(keyed.into_iter().map(|(_, picks, bounds)| (picks, bounds.to_expr(var))).collect())
}

impl Evaluator<'_> {
    /// Er `name` en delt funksjon av én variabel, eller den deriverte av en?
    pub(super) fn is_piecewise(&self, name: &str) -> bool {
        if is_builtin_function(name) {
            return false;
        }
        let base = match primed(name) {
            Some((base, _)) if self.lookup.binding(name).is_none() => base,
            _ => name,
        };
        matches!(self.lookup.binding(base),
            Some(Binding::Function { params, pieces }) if params.len() == 1 && pieces.len() > 1)
    }

    /// Parameteren til den delte funksjonen `name` (`f` eller `f'`).
    pub(super) fn piecewise_parameter(
        &mut self,
        name: &str,
        depth: u32,
    ) -> Result<String, Message> {
        let base = match primed(name) {
            Some((base, _)) if self.lookup.binding(name).is_none() => base,
            _ => name,
        };
        match self.binding(base, depth)? {
            Some(Binding::Function { params, .. }) if params.len() == 1 => Ok(params[0].clone()),
            _ => Err(unsupported(name)),
        }
    }

    /// Bitene til den delte funksjonen `name` (`f` eller `f'`), skrevet om variabelen `var`.
    /// Betingelsene og formlene har definisjonene satt inn. Den deriverte har knekkpunktene utelatt.
    pub(super) fn function_pieces(
        &mut self,
        name: &str,
        var: &str,
        keep: &Names,
        depth: u32,
    ) -> Result<Vec<Piece>, Message> {
        let (base, order) = match primed(name) {
            Some((base, order)) if self.lookup.binding(name).is_none() => (base, order),
            _ => (name, 0),
        };
        let Some(Binding::Function { params, pieces }) = self.binding(base, depth)? else {
            return Err(unsupported(name));
        };
        let param = &params[0];
        let inner: Names = Names::from([param.clone()]);
        let mut walked = Vec::with_capacity(pieces.len());
        for piece in &pieces {
            let Some(condition) = &piece.condition else { return Err(unsupported(base)) };
            let body = self.walk(&piece.value, &inner, keep, depth + 1)?;
            let condition = self.walk(condition, &inner, keep, depth + 1)?;
            let body = if order > 0 {
                cas::derivative(&body, param, order).map_err(|e| e.message())?
            } else {
                body
            };
            walked.push(Piece::new(body, Some(condition)));
        }
        if order > 0 {
            walked = open_breakpoints(&walked, param, base)?;
        }
        let values = [(param.clone(), Expr::symbol(var))];
        Ok(walked
            .into_iter()
            .map(|p| {
                Piece::new(
                    substitute(&p.value, &values),
                    p.condition.map(|c| substitute(&c, &values)),
                )
            })
            .collect())
    }

    /// Uttrykket der kallene av delte funksjoner med en ukjent som argument er byttet ut med
    /// stedfortredere. Kommandoer og følger har sine egne variabler og regnes ut for seg.
    fn lift_sites(
        &mut self,
        expr: &Expr,
        bound: &Names,
        keep: &Names,
        depth: u32,
        sites: &mut Vec<Site>,
    ) -> Result<Expr, Message> {
        match expr {
            Expr::Call { name, args } => {
                if self.lookup.binding(name).is_none() && reading(name, args, self.lookup).is_some()
                {
                    return Ok(expr.clone());
                }
                if let [argument] = args.as_slice()
                    && !bound.contains(name)
                    && !keep.contains(name)
                    && self.is_piecewise(name)
                {
                    match self.walk(argument, bound, keep, depth)? {
                        Expr::Symbol(var) => {
                            let pieces = self.function_pieces(name, &var, keep, depth)?;
                            sites.push(Site { name: name.clone(), var, pieces });
                            return Ok(Expr::symbol(format!("{PLACEHOLDER}{}", sites.len() - 1)));
                        }
                        // Et tall velger bit på vanlig måte.
                        walked if walked.free_symbols().is_empty() => {}
                        _ => return Err(unsupported(name)),
                    }
                }
                expr.try_map_children(|e| self.lift_sites(e, bound, keep, depth, sites))
            }
            Expr::Assign { .. } => Ok(expr.clone()),
            other => other.try_map_children(|e| self.lift_sites(e, bound, keep, depth, sites)),
        }
    }

    /// `expr` delt i biter etter kallene av delte funksjoner i det. `None` når det ikke er noen.
    pub(super) fn lift(
        &mut self,
        expr: &Expr,
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Option<Lifted>, Message> {
        let mut sites = Vec::new();
        let skeleton = self.lift_sites(expr, bound, keep, depth, &mut sites)?;
        let Some(first) = sites.first() else { return Ok(None) };
        let var = first.var.clone();
        if let Some(other) = sites.iter().find(|s| s.var != var) {
            return Err(unsupported(&other.name));
        }
        let walked = self.walk(&skeleton, bound, keep, depth)?;
        let pieces = combine(&sites, &var)?
            .into_iter()
            .map(|(picks, condition)| {
                let values: Vec<(String, Expr)> = picks
                    .iter()
                    .enumerate()
                    .map(|(i, &k)| (format!("{PLACEHOLDER}{i}"), sites[i].pieces[k].value.clone()))
                    .collect();
                Piece::new(substitute(&walked, &values), condition)
            })
            .collect();
        Ok(Some(Lifted { var, pieces }))
    }

    /// Kommandoen `name` kjørt på hver bit av `ready[0]` (en delt forskrift), svarene slått sammen.
    pub(super) fn piecewise_command(
        &mut self,
        name: &str,
        ready: &[Expr],
    ) -> Result<Expr, Message> {
        let Some(Expr::Assign { name: written, params: Some(params), pieces }) = ready.first()
        else {
            return Err(unsupported(name));
        };
        // Navnet i meldinger: funksjonen når den er gitt ved navn.
        let label = if written.is_empty() { name } else { written };
        let var = params[0].clone();
        let rest = &ready[1..];
        let Some(op) = cas::command_op(name) else { return Err(unsupported(name)) };
        let reads =
            pieces.iter().map(|p| read(p, &var, name)).collect::<Result<Vec<_>, Message>>()?;
        let ctx = Split { name, label, written, var: &var, params, pieces, bounds: &reads, rest };
        match op {
            CasOp::Solve | CasOp::ComplexSolve | CasOp::NumericSolve => ctx.solve(op),
            CasOp::Roots
            | CasOp::Extremum
            | CasOp::LocalMaximum
            | CasOp::LocalMinimum
            | CasOp::StationaryInflection
            | CasOp::Inflection => ctx.points(op),
            CasOp::Derivative => ctx.derivative(),
            CasOp::Integral => ctx.integral(),
            CasOp::Limit => ctx.limit(),
            CasOp::Simplify
            | CasOp::Expand
            | CasOp::Factor
            | CasOp::Numeric
            | CasOp::PartialFractions => ctx.map(),
            _ => Err(unsupported(name)),
        }
    }
}

/// Kommandoen og bitene den skal kjøres på.
struct Split<'a> {
    name: &'a str,
    /// Funksjonen i meldinger.
    label: &'a str,
    /// Navnet funksjonen er gitt med (tomt for et uttrykk).
    written: &'a str,
    var: &'a str,
    params: &'a [String],
    pieces: &'a [Piece],
    bounds: &'a [Bounds],
    /// Argumentene etter den delte funksjonen.
    rest: &'a [Expr],
}

/// Svaret en kommando gir for én funksjon: formelen når det er en funksjon med én bit.
fn plain(result: Expr) -> Expr {
    match result {
        Expr::Assign { params: Some(_), mut pieces, .. } if pieces.len() == 1 => {
            pieces.remove(0).value
        }
        other => other,
    }
}

/// Sorteringsnøkkelen til et punkt eller en løsning: `x`-verdien.
fn key(e: &Expr) -> Option<f64> {
    match e {
        Expr::Equation { rhs, .. } => key(rhs),
        Expr::Tuple(v) => key(v.first()?),
        other => number(other),
    }
}

impl Split<'_> {
    fn run(&self, args: &[Expr]) -> Result<Expr, Message> {
        cas::eval_command(self.name, args, cas::Mode::Exact).map(plain).map_err(|e| e.message())
    }

    /// Argumentene med bit `i` som første argument, slik en funksjon med definisjonsmengde skrives.
    fn with_piece(&self, i: usize) -> Vec<Expr> {
        let wrapper = Expr::Assign {
            name: String::new(),
            params: Some(self.params.to_vec()),
            pieces: vec![self.pieces[i].clone()],
        };
        std::iter::once(wrapper).chain(self.rest.iter().cloned()).collect()
    }

    /// Argumentene med formelen til bit `i` og betingelsen som egen betingelse i kallet, slik
    /// `Løs(likning, betingelse; x)` skrives.
    fn with_condition(&self, i: usize) -> Vec<Expr> {
        let piece = &self.pieces[i];
        let mut args = vec![piece.value.clone()];
        let (before, options) = match self.rest.split_last() {
            Some((last, before)) if last.as_options().is_some() => (before, Some(last)),
            _ => (self.rest, None),
        };
        args.extend(before.iter().cloned());
        args.extend(piece.condition.clone());
        args.extend(options.cloned());
        args
    }

    fn items(result: Expr) -> Vec<Expr> {
        match result {
            Expr::List(items) => items,
            other => vec![other],
        }
    }

    /// Svarene fra alle bitene som én liste, uten dubletter og sortert etter `x`.
    fn merged(found: Vec<Expr>) -> Expr {
        let mut unique: Vec<Expr> = Vec::new();
        for item in found {
            if !unique.contains(&item) {
                unique.push(item);
            }
        }
        if unique.iter().all(|e| key(e).is_some()) {
            unique.sort_by(|a, b| key(a).unwrap_or(0.0).total_cmp(&key(b).unwrap_or(0.0)));
        }
        Expr::List(unique)
    }

    fn solve(&self, op: CasOp) -> Result<Expr, Message> {
        let mut found = Vec::new();
        for i in 0..self.pieces.len() {
            // Løsningen må ligge i bitens mengde, også der motoren ikke selv tar den med.
            let items = match self.run(&self.with_condition(i)) {
                Ok(result) => Self::items(result),
                // Betingelsen i kallet strider mot bitens mengde: ingen løsninger i den biten.
                Err(m) if m.code == "cas.assumptionContradiction" => continue,
                Err(m) => return Err(m),
            };
            for item in items {
                if op == CasOp::NumericSolve
                    && let Some(x) = key(&item)
                    && self.bounds[i].admits(x, &EmptyEnv) == Some(false)
                {
                    continue;
                }
                found.push(item);
            }
        }
        Ok(Self::merged(found))
    }

    fn points(&self, op: CasOp) -> Result<Expr, Message> {
        let mut found = Vec::new();
        for i in 0..self.pieces.len() {
            for item in Self::items(self.run(&self.with_piece(i))?) {
                if self.is_extremum_at_break(op, i, &item)? {
                    found.push(item);
                }
            }
        }
        Ok(Self::merged(found))
    }

    /// Topp- eller bunnpunktet `item` fra bit `i`. Ligger det i enden av biten mot en annen bit,
    /// er det bare et ekstremalpunkt for hele funksjonen når den andre biten ikke går høyere
    /// (lavere) like ved.
    fn is_extremum_at_break(&self, op: CasOp, i: usize, item: &Expr) -> Result<bool, Message> {
        let (label, point) = match item {
            Expr::Equation { lhs, rhs } => (Some(&**lhs), &**rhs),
            other => (None, other),
        };
        let maximum = match (op, label) {
            (CasOp::LocalMaximum, _) => true,
            (CasOp::LocalMinimum, _) => false,
            (CasOp::Extremum, Some(Expr::Symbol(l)))
                if l == commands::norwegian(Op::Cas(CasOp::LocalMaximum)) =>
            {
                true
            }
            (CasOp::Extremum, Some(Expr::Symbol(l)))
                if l == commands::norwegian(Op::Cas(CasOp::LocalMinimum)) =>
            {
                false
            }
            _ => return Ok(true),
        };
        let Expr::Tuple(coordinates) = point else { return Ok(true) };
        let [x, y] = coordinates.as_slice() else { return Ok(true) };
        let (Some(x0), Some(y0)) = (number(x), number(y)) else {
            return Err(unsupported(self.label));
        };
        let own = &self.bounds[i];
        for (is_upper, end) in [(false, &own.lower), (true, &own.upper)] {
            let Some(end) = end else { continue };
            if !end.closed || number(&end.value) != Some(x0) {
                continue;
            }
            // Biten på den andre siden av enden.
            let neighbour = (0..self.pieces.len()).find(|&j| {
                let other = &self.bounds[j];
                j != i
                    && match (is_upper, &other.lower, &other.upper) {
                        (true, Some(l), _) => same(&l.value, &end.value),
                        (false, _, Some(u)) => same(&u.value, &end.value),
                        _ => false,
                    }
            });
            let Some(j) = neighbour else { continue };
            let g = &self.pieces[j].value;
            let limit = cas::limit_side(g, self.var, &end.value, Some(is_upper))
                .ok()
                .and_then(|l| number(&l))
                .ok_or_else(|| unsupported(self.label))?;
            let eps = 1e-9 * (1.0 + y0.abs());
            let better = |a: f64, b: f64| if maximum { a < b } else { a > b };
            let ok = if (limit - y0).abs() > eps {
                better(limit, y0)
            } else {
                // Samme verdi fra begge sider: se på bitens verdi like ved.
                let h = 1e-6 * (1.0 + x0.abs());
                let at = if is_upper { x0 + h } else { x0 - h };
                let env = BindVar { name: self.var, value: at, parent: &EmptyEnv };
                let near = eval_f64(g, &env).map_err(|_| unsupported(self.label))?;
                // Bare en bit som går forbi verdien, gjør punktet til et ikke-ekstremalpunkt.
                let slack = 1e-9 * (1.0 + y0.abs());
                if maximum { near <= y0 + slack } else { near >= y0 - slack }
            };
            if !ok {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn derivative(&self) -> Result<Expr, Message> {
        let opened = open_breakpoints(self.pieces, self.var, self.name)?;
        let mut out = Vec::with_capacity(opened.len());
        for (i, piece) in opened.into_iter().enumerate() {
            out.push(Piece::new(self.run(&self.with_piece(i))?, piece.condition));
        }
        let mut derived = self.assembled(out);
        // `f'(x) := …`: den deriverte får navnet sitt når funksjonen er gitt ved navn.
        if let Expr::Assign { name, .. } = &mut derived
            && !self.written.is_empty()
            && self.rest.iter().all(|e| matches!(e, Expr::Symbol(_)))
        {
            *name = format!("{}'", self.written);
        }
        Ok(derived)
    }

    fn map(&self) -> Result<Expr, Message> {
        let mut out = Vec::with_capacity(self.pieces.len());
        for piece in self.pieces {
            let mut args = vec![piece.value.clone()];
            args.extend(self.rest.iter().cloned());
            out.push(Piece::new(self.run(&args)?, piece.condition.clone()));
        }
        Ok(self.assembled(out))
    }

    fn assembled(&self, pieces: Vec<Piece>) -> Expr {
        Expr::Assign { name: String::new(), params: Some(self.params.to_vec()), pieces }
    }

    /// `Integral(f; x, a, b)` regnet bit for bit over delen av `[a, b]` hver bit dekker.
    fn integral(&self) -> Result<Expr, Message> {
        let (a, b) = match self.rest {
            [a, b] => (a, b),
            [Expr::Symbol(v), a, b] if v == self.var => (a, b),
            [] | [_] => return Err(msg!("fn.piecewiseIndefinite", name = self.label)),
            _ => return Err(unsupported(self.label)),
        };
        let (Some(from), Some(to)) = (number(a), number(b)) else {
            return Err(unsupported(self.label));
        };
        let (lo, hi, sign) = if from <= to { (a, b, false) } else { (b, a, true) };
        let (lo_n, hi_n) = (from.min(to), from.max(to));
        let mut order: Vec<usize> = (0..self.pieces.len()).collect();
        let start = |i: usize| {
            self.bounds[i]
                .lower
                .as_ref()
                .map_or(f64::NEG_INFINITY, |l| number(&l.value).unwrap_or(0.0))
        };
        order.sort_by(|&x, &y| start(x).total_cmp(&start(y)));
        let mut covered = lo_n;
        let mut parts = Vec::new();
        for i in order {
            let own = &self.bounds[i];
            let (low, high) = (
                own.lower.as_ref().map(|l| (number(&l.value), &l.value)),
                own.upper.as_ref().map(|u| (number(&u.value), &u.value)),
            );
            let piece_lo = low.map_or(Some(f64::NEG_INFINITY), |(v, _)| v);
            let piece_hi = high.map_or(Some(f64::INFINITY), |(v, _)| v);
            let (Some(piece_lo), Some(piece_hi)) = (piece_lo, piece_hi) else {
                return Err(unsupported(self.label));
            };
            let from_n = piece_lo.max(lo_n);
            let to_n = piece_hi.min(hi_n);
            if from_n >= to_n {
                continue;
            }
            if from_n > covered {
                return Err(self.outside(covered));
            }
            let from_e = if piece_lo > lo_n { low.map(|(_, e)| e).unwrap_or(lo) } else { lo };
            let to_e = if piece_hi < hi_n { high.map(|(_, e)| e).unwrap_or(hi) } else { hi };
            let args = [
                self.pieces[i].value.clone(),
                Expr::symbol(self.var),
                from_e.clone(),
                to_e.clone(),
            ];
            parts.push(self.run(&args)?);
            covered = to_n;
        }
        if covered < hi_n {
            return Err(self.outside(covered));
        }
        let total = parts
            .into_iter()
            .reduce(|a, b| Expr::binary(BinaryOp::Add, a, b))
            .unwrap_or_else(|| Expr::int(0));
        let total = if sign { Expr::unary(UnaryOp::Neg, total) } else { total };
        cas::simplify(&total).map_err(|e| e.message())
    }

    fn outside(&self, at: f64) -> Message {
        let domain: Vec<String> = self
            .pieces
            .iter()
            .filter_map(|p| p.condition.as_ref().map(skolecas_expr::domain::text))
            .collect();
        msg!(
            "fn.outsideDomain",
            name = self.label,
            value = skolecas_expr::to_text(&number_expr(at)),
            domain = domain.join("; ")
        )
    }

    /// `Grense(f(x); x, a, side)`: biten som grenser til `a` fra siden, eller begge sidene.
    fn limit(&self) -> Result<Expr, Message> {
        let (rest, side) = match self.rest {
            [rest @ .., Expr::Text(t)] => (rest, Some(t.as_str())),
            rest => (rest, None),
        };
        let above = match side {
            Some("+") => Some(true),
            Some("-" | "−") => Some(false),
            Some(_) => return Err(msg!("cas.limitSide")),
            None => None,
        };
        let point = match rest {
            [a] => a,
            [Expr::Symbol(v), a] if v == self.var => a,
            _ => return Err(unsupported(self.label)),
        };
        let one_side = |upper: bool| -> Result<Option<Expr>, Message> {
            let Some(i) = self.towards(point, upper)? else { return Ok(None) };
            cas::limit_side(&self.pieces[i].value, self.var, point, Some(upper))
                .map(Some)
                .map_err(|e| e.message())
        };
        match above {
            Some(upper) => one_side(upper)?.ok_or_else(|| msg!("cas.limitNoDomain")),
            None => {
                let (below, over) = (self.towards(point, false)?, self.towards(point, true)?);
                match (below, over) {
                    (Some(i), Some(j)) if i == j => {
                        cas::limit_side(&self.pieces[i].value, self.var, point, None)
                            .map_err(|e| e.message())
                    }
                    (Some(_), Some(_)) => {
                        let left = one_side(false)?.ok_or_else(|| msg!("cas.limitNoDomain"))?;
                        let right = one_side(true)?.ok_or_else(|| msg!("cas.limitNoDomain"))?;
                        let difference = Expr::binary(BinaryOp::Sub, left.clone(), right.clone());
                        let equal = left == right
                            || cas::simplify(&difference)
                                .is_ok_and(|d| number(&d).is_some_and(|v| v == 0.0));
                        if equal { Ok(left) } else { Err(msg!("cas.noLimit")) }
                    }
                    _ => Err(msg!("cas.limitNoDomain")),
                }
            }
        }
    }

    /// Biten som har punkter like ved `point` på siden (`upper`: over punktet).
    fn towards(&self, point: &Expr, upper: bool) -> Result<Option<usize>, Message> {
        let before = |a: &Expr, b: &Expr, equal_ok: bool| -> Result<bool, Message> {
            // Er a < b (eller a <= b)?
            let op = if equal_ok { RelOp::Le } else { RelOp::Lt };
            if let (Some(x), Some(y)) = (number(a), number(b)) {
                return Ok(if equal_ok { x <= y } else { x < y });
            }
            if a == b {
                return Ok(equal_ok);
            }
            cas::decide(&Expr::relation(op, a.clone(), b.clone()))
                .ok_or_else(|| unsupported(self.label))
        };
        let mut found = None;
        for (i, own) in self.bounds.iter().enumerate() {
            // Under: nedre grense < a og a <= øvre grense. Over: nedre grense <= a og a < øvre.
            let low_ok = match &own.lower {
                None => true,
                Some(l) => before(&l.value, point, upper)?,
            };
            let high_ok = match &own.upper {
                None => true,
                Some(u) => before(point, &u.value, !upper)?,
            };
            if low_ok && high_ok {
                found = Some(i);
            }
        }
        Ok(found)
    }
}

fn number_expr(v: f64) -> Expr {
    super::number(v).unwrap_or_else(|_| Expr::int(0))
}
