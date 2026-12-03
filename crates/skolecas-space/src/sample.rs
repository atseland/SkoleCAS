//! Parametriske kurver som polylinjer, og gjenkjenning av sprang.

use skolecas_expr::{Env, Expr};

use crate::env::{Bound, Errors};
use crate::{Point3, Segment3, SpaceError, Vec3, ViewBox};

/// Antall halveringer for å finne kanten av definisjonsområdet.
pub(crate) const BOUNDARY_STEPS: u32 = 24;
const JUMP_STEPS: u32 = 12;
const BASE_SEGMENTS: usize = 256;
const MAX_DEPTH: u32 = 10;
/// Øvre grense for antall evalueringer i én kurve.
const BUDGET: usize = 100_000;

/// Er det et sprang mellom `f(0) = a` og `f(1) = b`? Halverer mot den lengste delen: for en
/// kontinuerlig funksjon krymper avstanden (vanligvis etter ett–to steg), ved sprang og poler blir
/// den stående.
pub(crate) fn is_jump(mut f: impl FnMut(f64) -> Point3, a: Point3, b: Point3) -> bool {
    // Litt over halvparten, så en rett strekning godtas etter første halvering.
    let small = 0.501 * a.distance(b);
    let (mut t0, mut p0, mut t1, mut p1) = (0.0, a, 1.0, b);
    for _ in 0..JUMP_STEPS {
        let t = 0.5 * (t0 + t1);
        let p = f(t);
        if !p.is_finite() {
            return true;
        }
        if p0.distance(p) >= p.distance(p1) {
            (t1, p1) = (t, p);
        } else {
            (t0, p0) = (t, p);
        }
        if p0.distance(p1) <= small {
            return false;
        }
    }
    true
}

/// Kurven `(x(t), y(t), z(t))` for `t` i `range`, klippet mot boksen. Samplingen forfines der
/// kurven bøyer, og kurven deles ved udefinerte punkter og sprang.
pub fn parametric_curve(
    components: &[Expr; 3],
    param: &str,
    range: (f64, f64),
    env: &dyn Env,
    view: &ViewBox,
) -> Result<Vec<Vec<Point3>>, SpaceError> {
    view.validate()?;
    if !(range.0.is_finite() && range.1.is_finite() && range.0 < range.1) {
        return Err(SpaceError::Degenerate(
            "parameterområdet må gå fra en mindre til en større verdi",
        ));
    }
    let errors = Errors::default();
    let lines = {
        let mut bound = Bound { names: [param], values: [0.0], parent: env };
        let eval = |t: f64| {
            bound.values = [t];
            let [x, y, z] = errors.eval_all(components.each_ref(), &bound);
            Vec3::new(x, y, z)
        };
        let mut curve = Curve { eval, view, lines: Vec::new(), open: false, budget: BUDGET };
        let mut previous = (range.0, (curve.eval)(range.0));
        for i in 1..=BASE_SEGMENTS {
            let t = range.0 + (range.1 - range.0) * i as f64 / BASE_SEGMENTS as f64;
            let next = (t, (curve.eval)(t));
            curve.span(previous, next, 0);
            previous = next;
        }
        curve.lines
    };
    Ok(errors.finish(lines)?)
}

struct Curve<'a, F> {
    eval: F,
    view: &'a ViewBox,
    lines: Vec<Vec<Point3>>,
    /// Kan den siste polylinjen forlenges?
    open: bool,
    budget: usize,
}

impl<F: FnMut(f64) -> Point3> Curve<'_, F> {
    fn span(&mut self, a: (f64, Point3), b: (f64, Point3), depth: u32) {
        let t = 0.5 * (a.0 + b.0);
        let mid = (t, (self.eval)(t));
        self.budget = self.budget.saturating_sub(1);
        let finite = [a.1, mid.1, b.1].map(Vec3::is_finite);
        if !finite.contains(&true) {
            self.open = false;
            return;
        }
        let diagonal = self.view.diagonal();
        let refine = if finite.contains(&false) {
            true
        } else {
            let codes = [a.1, mid.1, b.1].map(|p| self.view.outcode(p));
            let hidden = codes[0] & codes[1] & codes[2] != 0;
            let bend = mid.1.distance(a.1.midpoint(b.1));
            !hidden && (bend > 5e-4 * diagonal || a.1.distance(b.1) > 0.05 * diagonal)
        };
        if refine && depth < MAX_DEPTH && self.budget > 0 {
            self.span(a, mid, depth + 1);
            self.span(mid, b, depth + 1);
            return;
        }
        self.piece(a, mid);
        self.piece(mid, b);
    }

    fn piece(&mut self, a: (f64, Point3), b: (f64, Point3)) {
        let eval = &mut self.eval;
        let broken = !a.1.is_finite()
            || !b.1.is_finite()
            || (a.1.distance(b.1) > 0.02 * self.view.diagonal()
                && is_jump(|s| eval(a.0 + (b.0 - a.0) * s), a.1, b.1));
        let clipped =
            if broken { None } else { self.view.clip_segment(&Segment3 { a: a.1, b: b.1 }) };
        let Some(s) = clipped else {
            self.open = false;
            return;
        };
        match self.lines.last_mut() {
            Some(line) if self.open && line.last() == Some(&s.a) => line.push(s.b),
            _ => self.lines.push(vec![s.a, s.b]),
        }
        // Ble enden klippet bort, begynner neste bit på en ny linje.
        self.open = s.b == b.1;
    }
}
