//! Én likning: forberedelse, numerisk reservesøk og kontroll av kandidatene.

use super::*;

/// Stemmer kandidaten i likningen `f = 0`?
pub(crate) fn satisfies(f: &Node, var: &str, root: &Root) -> bool {
    let g = f.subs(var, &root.sample());
    if g == Node::Undefined {
        return false;
    }
    if g.has_symbols() || g.any(&|x| *x == Node::Const(Cn::I)) {
        return true;
    }
    vanishes(&g)
}

/// Er det konstante uttrykket null, målt mot størrelsen på leddene?
pub(super) fn vanishes(g: &Node) -> bool {
    if g.is_zero() {
        return true;
    }
    let terms: Vec<&Node> = match g {
        Node::Add(t) => t.iter().collect(),
        other => vec![other],
    };
    let mut total = 0.0;
    let mut scale: f64 = 1.0;
    for t in terms {
        let Some(v) = numeric::value(t) else { return false };
        total += v;
        scale = scale.max(v.abs());
    }
    total.abs() <= 1e-6 * scale
}

/// Poler og kanter av definisjonsmengden: nullpunktene til betingelsene.
pub(crate) fn boundaries(conditions: &[Constraint], var: &str) -> Vec<f64> {
    let mut out = Vec::new();
    for c in conditions {
        if crate::budget::exhausted() {
            break;
        }
        if let Ok(fun) = Fun::new(c.argument(), var) {
            out.extend(numeric::roots_global(&|x| fun.at(x)));
        }
    }
    out
}

/// Røtter akkurat på kanten av definisjonsmengden (`√x − x` i 0) gir ikke fortegnsskifte og
/// treffes bare tilfeldig av prøvepunktene.
pub(crate) fn add_edge_roots(
    found: &mut Vec<f64>,
    f: &dyn Fn(f64) -> f64,
    conditions: &[Constraint],
    var: &str,
    (low, high): (f64, f64),
) {
    for x in boundaries(conditions, var) {
        let near = |r: &f64| (r - x).abs() <= 1e-6 * x.abs().max(1.0);
        if x >= low && x <= high && f(x).abs() <= 1e-12 && !found.iter().any(near) {
            found.push(x);
        }
    }
    found.sort_by(f64::total_cmp);
}

/// Søk etter løsninger numerisk når de symbolske metodene ikke strekker til.
///
/// Søket gir bare svar det kan stå for: finner det ingenting, flere røtter enn grensen, eller
/// tegn til røtter utenfor søkeområdet, meldes likningen som uløst.
pub(super) fn search(f: &Node, var: &str, conditions: &[Constraint]) -> Result<Roots> {
    // Trappefunksjoner har hele intervaller av løsninger, som et søk ikke finner.
    if numeric::has_steps(f) || wild_oscillation(f, var) || f.symbols().iter().any(|s| s != var) {
        return Err(CasError::CannotSolve);
    }
    let fun = Fun::new(f, var).map_err(|_| CasError::CannotSolve)?;
    let at = |x: f64| fun.at(x);
    let (found, truncated) = numeric::roots_global_around(&at, &boundaries(conditions, var));
    if truncated {
        return unsupported(
            "Likningen har svært mange (kanskje uendelig mange) løsninger. \
             Bruk NLøs med et intervall.",
        );
    }
    let (Some(first), Some(last)) = (found.first(), found.last()) else {
        return Err(CasError::CannotSolve);
    };
    // Med trigonometriske ledd og røtter langt ute fortsetter det som regel i det uendelige,
    // og der er prøvepunktene for spredte.
    if numeric::has_trig(f, var) && first.abs().max(last.abs()) > 40.0 {
        return Err(CasError::CannotSolve);
    }
    if numeric::changes_far_out(&at, *first, -1.0) || numeric::changes_far_out(&at, *last, 1.0) {
        return Err(CasError::CannotSolve);
    }
    Ok(Roots::of(found.into_iter().filter_map(Root::approximate).collect()))
}

/// Er alle forekomster av `var` inne i trigonometriske funksjoner med lineært argument?
pub(super) fn periodic_in(f: &Node, var: &str) -> bool {
    match f {
        Node::Sym(s) => s != var,
        Node::Func(name, args) if funcs::is_trig(name) && args.len() == 1 => {
            calculus::differentiate(&args[0], var)
                .and_then(|d| simplify(&d))
                .is_ok_and(|d| !d.depends_on(var))
        }
        _ => f.children().iter().all(|c| periodic_in(c, var)),
    }
}

/// Trigonometriske funksjoner med ikke-lineært argument kan svinge vilkårlig tett.
pub(super) fn wild_oscillation(f: &Node, var: &str) -> bool {
    f.any(&|x| {
        matches!(x, Node::Func(name, _) if funcs::is_trig(name))
            && x.depends_on(var)
            && !periodic_in(x, var)
    })
}

/// Alt som skal til for å etterprøve en kandidat.
pub(super) struct Test<'a> {
    pub(super) conditions: &'a [Constraint],
    /// Betingelser som bare gjelder parametrene, f.eks. `a > 0` fra `ln(a)`.
    pub(super) guards: &'a [Constraint],
    pub(super) f: &'a Node,
    pub(super) var: &'a str,
}

pub(super) const PARAMETER_VALUES: [f64; 14] =
    [-11.3, -3.7, -1.9, -0.8, -0.3, -0.05, 0.07, 0.4, 0.9, 1.6, 2.8, 5.5, 13.0, 40.0];

impl Test<'_> {
    pub(super) fn passes(&self, root: &Root) -> bool {
        self.conditions.iter().all(|c| c.holds(self.var, root))
            && (!root.check || satisfies(self.f, self.var, root))
    }

    /// `None` når svaret avhenger av verdien til en parameter.
    pub(super) fn verdict(&self, root: &Root) -> Option<bool> {
        let mut parameters = self.f.symbols();
        parameters.extend(root.sample().symbols());
        parameters.remove(self.var);
        if parameters.is_empty() || (self.conditions.is_empty() && !root.check) {
            return Some(self.passes(root));
        }
        if !self.passes(root) {
            return Some(false);
        }
        let (mut yes, mut no) = (false, false);
        for round in 0..PARAMETER_VALUES.len() * 2 {
            let mut f = self.f.clone();
            let mut value = root.sample();
            let mut conditions = self.conditions.to_vec();
            let mut guards = self.guards.to_vec();
            for (k, p) in parameters.iter().enumerate() {
                let i = (round * (2 * k + 1) + 5 * k + round / PARAMETER_VALUES.len())
                    % PARAMETER_VALUES.len();
                let v = node::num(BigRational::from_float(PARAMETER_VALUES[i])?);
                f = f.subs(p, &v);
                value = value.subs(p, &v);
                for c in conditions.iter_mut().chain(guards.iter_mut()) {
                    *c = c.subs(p, &v);
                }
            }
            let sampled = Root { value, param: None, ..root.clone() };
            if numeric::value(&sampled.value).is_none()
                || !guards.iter().all(|c| c.holds(self.var, &sampled))
            {
                continue;
            }
            let test = Test { conditions: &conditions, guards: &[], f: &f, var: self.var };
            if test.passes(&sampled) { yes = true } else { no = true }
        }
        match (yes, no) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }
}

/// Behold kandidatene som ligger i definisjonsmengden og oppfyller likningen. Gir `None` når
/// det ikke kan avgjøres, f.eks. når bare noen medlemmer av en periodisk familie gjør det.
pub(super) fn admissible(list: Vec<Root>, test: &Test<'_>) -> Option<Vec<Root>> {
    let mut out = Vec::new();
    for root in list {
        if root.value == Node::Undefined {
            continue;
        }
        if root.param.is_some() {
            let must_check: Vec<&Node> = test
                .conditions
                .iter()
                .map(Constraint::argument)
                .chain(root.check.then_some(test.f))
                .collect();
            // Et endelig utvalg av familien sier bare noe når betingelsene er periodiske.
            if !must_check.iter().all(|g| periodic_in(g, test.var)) {
                return None;
            }
        }
        let wide = root.param.is_some() && (root.check || !test.conditions.is_empty());
        let results: Vec<bool> = root
            .samples(if wide { 60 } else { 2 })
            .iter()
            .map(|r| test.verdict(r))
            .collect::<Option<_>>()?;
        if results.iter().all(|ok| *ok) {
            out.push(root);
        } else if results.iter().any(|ok| *ok) {
            return None;
        }
    }
    Some(out)
}

/// Har inndata konstante deler uten reell verdi, som `√(ln ½)`? Forenklingen kan ellers
/// regne seg tilbake til reelle tall og skjule det.
pub(crate) fn has_unreal_constant(expr: &Expr) -> bool {
    let constant = !matches!(expr, Expr::Equation { .. } | Expr::Relation { .. } | Expr::List(_))
        && expr.free_symbols().is_empty();
    if constant && eval_f64(expr, &EmptyEnv).is_ok_and(f64::is_nan) {
        return true;
    }
    expr.children().iter().any(|c| has_unreal_constant(c))
}

/// Er `var` bare brukt i summer, produkter og heltallspotenser?
pub(super) fn rational_in(f: &Node, var: &str) -> bool {
    match f {
        _ if !f.depends_on(var) => true,
        Node::Sym(_) => true,
        Node::Add(a) | Node::Mul(a) => a.iter().all(|c| rational_in(c, var)),
        Node::Pow(b, e) => e.as_num().is_some_and(BigRational::is_integer) && rational_in(b, var),
        _ => false,
    }
}

/// Har uttrykket en verdi som ikke er et reelt tall?
pub(crate) fn is_unreal(value: &Node) -> bool {
    if value.any(&|x| *x == Node::Const(Cn::I)) {
        return true;
    }
    !value.has_symbols() && numeric::raw_value(value).is_some_and(f64::is_nan)
}

pub(super) fn complex_input<T>() -> Result<T> {
    unsupported("Uttrykket inneholder tall som ikke er reelle. Bruk KLøs.")
}

/// En potens med bokstaver i eksponenten forutsetter positivt grunntall, også når den ukjente
/// står der: `x^n = a` gir bare den positive løsningen.
pub(super) fn positive_bases(f: &Node, var: &str, out: &mut Vec<Constraint>) {
    if let Node::Pow(b, e) = f
        && b.depends_on(var)
        && !e.depends_on(var)
        && e.has_symbols()
    {
        out.push(Constraint::Positive((**b).clone()));
    }
    for c in f.children() {
        positive_bases(c, var, out);
    }
}

/// Alt om en likning før kandidatene er kontrollert.
pub(super) struct Prepared {
    pub(super) f: Node,
    /// Navnene som står i likningen, og den ukjente.
    pub(super) taken: BTreeSet<String>,
    pub(super) conditions: Vec<Constraint>,
    pub(super) guards: Vec<Constraint>,
}

impl Prepared {
    pub(super) fn new(expr: &Expr, var: &str, domain: Domain) -> Result<Self> {
        let f = convert::difference(expr)?;
        if domain == Domain::Real
            && (f.any(&|x| *x == Node::Const(Cn::I)) || has_unreal_constant(expr))
        {
            return complex_input();
        }
        if domain == Domain::Complex && !rational_in(&f, var) {
            return unsupported("KLøs støtter bare polynomlikninger og rasjonale likninger.");
        }
        let mut conditions = Vec::new();
        constraint::as_written(expr, var, &mut conditions);
        if domain == Domain::Real {
            positive_bases(&f, var, &mut conditions);
        }
        let mut guards = Vec::new();
        for p in expr.free_symbols().iter().filter(|p| *p != var) {
            constraint::as_written(expr, p, &mut guards);
        }
        guards.retain(|c| !c.argument().depends_on(var));
        let mut taken = expr.free_symbols();
        taken.insert(var.to_owned());
        Ok(Prepared { f, taken, conditions, guards })
    }

    pub(super) fn test<'a>(&'a self, var: &'a str) -> Test<'a> {
        Test { conditions: &self.conditions, guards: &self.guards, f: &self.f, var }
    }

    /// Identiteter som `sin² x + cos² x = 1` gjelder overalt hvor de er definert.
    pub(super) fn is_identity(&self, var: &str) -> bool {
        self.f.depends_on(var) && simplify::is_zero(&self.f)
    }

    /// Mulige løsninger, og om de måtte søkes numerisk.
    pub(super) fn candidates(&self, var: &str, domain: Domain) -> Result<(Roots, bool)> {
        let prepared = double_angles(&prepare(&self.f, var));
        match zeros(&prepared, var, domain, 0) {
            Ok(mut r) => {
                name_parameter(&mut r, &self.taken);
                Ok((r, false))
            }
            // Et numerisk søk finner bare reelle røtter.
            Err(CasError::CannotSolve | CasError::TooLarge)
                if domain == Domain::Real && !crate::budget::exhausted() =>
            {
                Ok((search(&self.f, var, &self.conditions)?, true))
            }
            Err(other) => Err(other),
        }
    }
}

/// Løs likningen `expr` (eller `expr = 0`) med hensyn på `var`. Med parametre gis bare svar som
/// gjelder uansett verdiene (bortsett fra enkeltverdier); se [`conditional`] for resten.
pub(crate) fn equation(expr: &Expr, var: &str, domain: Domain) -> Result<Roots> {
    let p = Prepared::new(expr, var, domain)?;
    if p.is_identity(var) {
        return Ok(Roots { list: Vec::new(), all: true });
    }
    let (mut roots, searched) = p.candidates(var, domain)?;
    let test = p.test(var);
    let parameters = p.f.symbols().iter().any(|s| s != var);
    let failed = || if parameters { undecided() } else { CasError::CannotSolve };
    roots.list = match admissible(roots.list, &test) {
        Some(list) => list,
        None if !searched && !parameters => {
            admissible(search(&p.f, var, &p.conditions)?.list, &test).ok_or_else(failed)?
        }
        None => return Err(failed()),
    };
    for root in &mut roots.list {
        root.conditions.clear();
    }
    finish(roots, domain)
}

pub(super) fn finish(mut roots: Roots, domain: Domain) -> Result<Roots> {
    if domain == Domain::Real && roots.list.iter().any(|r| is_unreal(&r.sample())) {
        return Err(CasError::CannotSolve);
    }
    sort_roots(&mut roots.list);
    Ok(roots)
}
