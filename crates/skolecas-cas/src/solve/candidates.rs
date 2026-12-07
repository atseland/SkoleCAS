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

/// Er `f` ikke definert i kandidaten bare fordi omformingen (en antiderivert som `(12m − cos 6m + 1)/m`)
/// satte en parameter i nevneren, og går `f` mot null der? Betingelsene fra likningen slik den
/// står skrevet er allerede sjekket, så et slikt hull er hevbart og kandidaten er en løsning
/// (`m = 0` i `∫₀⁶ (sin(m x) + 2) dx = 12`). Poler og hopp godtas ikke.
fn removable_zero(f: &Node, var: &str, root: &Root) -> bool {
    if f.subs(var, &root.sample()) != Node::Undefined
        || f.any(&|x| matches!(x, Node::Func(n, _) if n == "abs"))
    {
        return false;
    }
    let Some(x0) = numeric::value(&root.sample()) else { return false };
    let Ok(fun) = Fun::new(f, var) else { return false };
    let scale = x0.abs().max(1.0);
    [1e-3, 1e-4, 1e-5].iter().all(|h| {
        let h = h * scale;
        let (a, b) = (fun.at(x0 - h), fun.at(x0 + h));
        a.is_finite() && b.is_finite() && a.abs() < 100.0 * h && b.abs() < 100.0 * h
    })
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
    boundary_sets(conditions, var).into_iter().flat_map(|set| set.points).collect()
}

/// Nullpunktene til én betingelse.
struct Boundaries {
    /// Stigende. Bare de nærmest origo når `endless`.
    points: Vec<f64>,
    /// Betingelsen er streng (`≠ 0` eller `> 0`), så funksjonen kan gå mot uendelig i punktene.
    pole: bool,
    /// Det finnes flere enn søket lister opp, som regel uendelig mange (`sin x ≠ 0`).
    endless: bool,
}

fn boundary_sets(conditions: &[Constraint], var: &str) -> Vec<Boundaries> {
    let mut out = Vec::new();
    for c in conditions {
        if crate::budget::exhausted() {
            break;
        }
        if let Ok(fun) = Fun::new(c.argument(), var) {
            let (points, endless) = numeric::roots_global_counted(&|x| fun.at(x));
            let pole = !matches!(c, Constraint::NonNegative(_));
            out.push(Boundaries { points, pole, endless });
        }
    }
    out
}

/// Følger røttene en uendelig rekke poler (`x^2 = cot(x)`)? Slik er det når søket har funnet en
/// rot helt ute ved de ytterste polene som ble listet opp, eller en rot klistret til en av dem
/// (`x = ln(sin x)`). Lenger ute ligger røttene tettere inntil polene enn prøvepunktene kan se.
fn follows_poles(found: &[f64], sets: &[Boundaries]) -> bool {
    sets.iter().filter(|set| set.pole && set.endless).any(|set| {
        // To mellomrom i hver ende: ved `> 0` er annethvert utenfor definisjonsmengden.
        let p = &set.points;
        let outermost = [p.get(..3), p.len().checked_sub(3).and_then(|i| p.get(i..))];
        let glued = |x: &f64| p.iter().any(|q| (x - q).abs() <= 1e-6 * q.abs().max(1.0));
        outermost.into_iter().flatten().any(|w| found.iter().any(|x| *x >= w[0] && *x <= w[2]))
            || found.iter().any(glued)
    })
}

/// Går `f` mot null i kanten `x` av definisjonsmengden, målt mot verdiene like innenfor? En
/// liten verdi alene sier ingenting: `√(x − 1)/10^13 + 10^−14` er aldri null.
fn zero_at_edge(f: &dyn Fn(f64) -> f64, x: f64) -> bool {
    let y = f(x).abs();
    if y == 0.0 {
        return true;
    }
    let h = 1e-6 * x.abs().max(1.0);
    y <= 1e-12 && [x - h, x + h].into_iter().map(f).any(|v| v.is_finite() && y <= 1e-2 * v.abs())
}

/// Røtter akkurat på kanten av definisjonsmengden (`√x − x` i 0) gir ikke fortegnsskifte og
/// treffes bare tilfeldig av prøvepunktene. Bare ikke-strenge betingelser har slike kanter; i
/// nullpunktet til `≠ 0` eller `> 0` finnes ikke funksjonen.
pub(crate) fn add_edge_roots(
    found: &mut Vec<f64>,
    f: &dyn Fn(f64) -> f64,
    conditions: &[Constraint],
    var: &str,
    (low, high): (f64, f64),
) {
    let closed: Vec<Constraint> =
        conditions.iter().filter(|c| matches!(c, Constraint::NonNegative(_))).cloned().collect();
    for x in boundaries(&closed, var) {
        let near = |r: &f64| (r - x).abs() <= 1e-6 * x.abs().max(1.0);
        let excluded = in_hole(conditions, var, x);
        if x >= low && x <= high && !excluded && zero_at_edge(f, x) && !found.iter().any(near) {
            found.push(x);
        }
    }
    found.sort_by(f64::total_cmp);
}

/// Er den numeriske roten `x` bare et hull: et punkt der en streng betingelse (`≠ 0`, `> 0`)
/// er brutt innenfor flyttallsnøyaktigheten? Et søk kan komme så nær et hull at uttrykket har en
/// verdi der, og den kan være så liten eller skifte fortegn som om det var en rot.
pub(crate) fn in_hole(conditions: &[Constraint], var: &str, x: f64) -> bool {
    // Så nøyaktig er en numerisk rot; ekte røtter nærmere en pol enn dette skilles ikke fra den.
    let d = 1e-12 * x.abs() + 1e-13;
    conditions.iter().filter(|c| !matches!(c, Constraint::NonNegative(_))).any(|c| {
        let Ok(g) = Fun::new(c.argument(), var) else { return false };
        let (left, at, right) = (g.at(x - d), g.at(x), g.at(x + d));
        if !c.admits(at) || at == 0.0 || (left < 0.0) != (right < 0.0) {
            return true;
        }
        // Et nullpunkt av partall orden (`(x² − 2)²`) skifter ikke fortegn.
        let h = 1e-6 * x.abs().max(1.0);
        let (left, right) = (g.at(x - h), g.at(x + h));
        (left < 0.0) == (right < 0.0) && at.abs() <= 1e-9 * left.abs().min(right.abs())
    })
}

/// Delene av `f` som gjør `f` til null når de selv er null: argumentet til `abs` og røtter,
/// grunntallet i en potens med positiv eksponent og faktorene i et produkt.
fn vanishing_parts(f: &Node, out: &mut Vec<Node>) {
    match f {
        Node::Mul(factors) => factors.iter().for_each(|g| vanishing_parts(g, out)),
        Node::Pow(b, e) if e.as_num().is_some_and(Signed::is_positive) => vanishing_parts(b, out),
        // En negativ potens blir aldri null.
        Node::Pow(_, e) if e.as_num().is_some_and(Signed::is_negative) => {}
        Node::Func(n, a) if matches!(n.as_str(), "abs" | "sqrt" | "cbrt") && a.len() == 1 => {
            vanishing_parts(&a[0], out);
        }
        other => out.push(other.clone()),
    }
}

/// Går `f` mot null i `x` fra sidene der den er definert? Ved et hull (`(x^2 - 2)/(x - √2)`)
/// står verdiene stille.
fn tends_to_zero(f: &dyn Fn(f64) -> f64, x: f64) -> bool {
    let size = x.abs().max(1.0);
    let sides: Vec<(f64, f64)> = [-size, size]
        .iter()
        .map(|side| (f(x + side * 1e-12).abs(), f(x + side * 1e-6).abs()))
        .filter(|(near, far)| near.is_finite() && far.is_finite())
        .collect();
    f(x).is_finite() && !sides.is_empty() && sides.iter().all(|(near, far)| *near <= 0.5 * far)
}

/// En spiss rot (`abs(cbrt(x))`) gir verken fortegnsskifte eller en verdi nær null i flyttall.
/// Den finnes som rot i en del av uttrykket, når betingelsene holder der og hele uttrykket går
/// mot null.
pub(crate) fn add_factor_roots(
    found: &mut Vec<f64>,
    f: &Node,
    whole: &dyn Fn(f64) -> f64,
    conditions: &[Constraint],
    var: &str,
    (a, b): (f64, f64),
) -> Result<()> {
    let mut parts = Vec::new();
    vanishing_parts(f, &mut parts);
    if parts.len() == 1 && parts[0] == *f {
        return Ok(());
    }
    for g in parts.iter().filter(|g| g.depends_on(var)) {
        let fun = Fun::new(g, var)?;
        for x in numeric::all_roots_in(&|x| fun.at(x), a, b)? {
            let near = |r: &f64| (r - x).abs() <= 1e-6 * x.abs().max(1.0);
            let defined = Root::approximate(x)
                .is_some_and(|root| conditions.iter().all(|c| c.holds(var, &root)));
            if !found.iter().any(near) && defined && tends_to_zero(whole, x) {
                found.push(x);
            }
        }
    }
    found.sort_by(f64::total_cmp);
    Ok(())
}

/// Røttene til `f` på hele tallinja, med tette prøver ved poler og kanter. Det andre resultatet
/// er sant når det finnes flere enn søket kan liste opp.
pub(super) fn global_roots(
    f: &dyn Fn(f64) -> f64,
    conditions: &[Constraint],
    var: &str,
) -> (Vec<f64>, bool) {
    let sets = boundary_sets(conditions, var);
    let special: Vec<f64> = sets.iter().flat_map(|set| set.points.iter().copied()).collect();
    let (found, truncated) = numeric::roots_global_around(f, &special);
    let endless = truncated || follows_poles(&found, &sets);
    (found, endless)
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
    let (found, endless) = global_roots(&at, conditions, var);
    if endless {
        return unsupported(msg!("cas.veryManySolutions"));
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
pub(crate) struct Test<'a> {
    pub(crate) conditions: &'a [Constraint],
    /// Betingelser som bare gjelder parametrene, f.eks. `a > 0` fra `ln(a)`.
    pub(crate) guards: &'a [Constraint],
    pub(crate) f: &'a Node,
    pub(crate) var: &'a str,
}

pub(super) const PARAMETER_VALUES: [f64; 14] =
    [-11.3, -3.7, -1.9, -0.8, -0.3, -0.05, 0.07, 0.4, 0.9, 1.6, 2.8, 5.5, 13.0, 40.0];

impl Test<'_> {
    pub(super) fn passes(&self, root: &Root) -> bool {
        self.conditions.iter().all(|c| c.holds(self.var, root))
            && (!root.check
                || satisfies(self.f, self.var, root)
                || removable_zero(self.f, self.var, root))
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

/// Hvilke heltall `k` en periodisk familie gjelder for: `k ≥ low`, `k ≤ high` og unntatt `except`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KLimits {
    pub low: Option<i64>,
    pub high: Option<i64>,
    pub except: Vec<i64>,
}

impl KLimits {
    /// Grensene som betingelser på parameteren `k`.
    pub(crate) fn constraints(&self, k: &Node) -> Vec<Constraint> {
        let mut out = Vec::new();
        if let Some(l) = self.low {
            out.push(Constraint::NonNegative(node::sub(k.clone(), node::n(l))));
        }
        if let Some(h) = self.high {
            out.push(Constraint::NonNegative(node::sub(node::n(h), k.clone())));
        }
        for e in &self.except {
            out.push(Constraint::NonZero(node::sub(k.clone(), node::n(*e))));
        }
        out
    }
}

/// Hvor langt fra `center` parameteren prøves når grensene på den skal finnes.
const LIMIT_REACH: i64 = 60;

/// Grensene på heltallsparameteren til `root` slik at medlemmene oppfyller `test`: en nedre eller
/// øvre grense (`x ≥ 0` gir `k ≥ 0`) eller noen få unntak (`m ≠ 0` gir `k ≠ 0`). Medlemmene
/// prøves rundt `center`; `x(k)` er lineær i `k`, så en grense gir en halvlinje. `None` når
/// mønsteret er noe annet (periodiske betingelser, ingen medlemmer, grensen langt unna).
pub(crate) fn family_limits(root: &Root, test: &Test<'_>, center: i64) -> Option<KLimits> {
    let verdicts: Vec<(i64, bool)> = (center - LIMIT_REACH..=center + LIMIT_REACH)
        .map(|k| Some((k, test.verdict(&root.member(k))?)))
        .collect::<Option<_>>()?;
    let passes: Vec<i64> = verdicts.iter().filter(|(_, ok)| *ok).map(|(k, _)| *k).collect();
    let fails: Vec<i64> = verdicts.iter().filter(|(_, ok)| !*ok).map(|(k, _)| *k).collect();
    let (first, last) = (verdicts.first()?, verdicts.last()?);
    let (lo, hi) = (center - LIMIT_REACH, center + LIMIT_REACH);
    let near = |k: i64| (k - center).abs() <= LIMIT_REACH - 10;
    match (first.1, last.1) {
        _ if fails.is_empty() => Some(KLimits::default()),
        _ if passes.is_empty() => None,
        (false, true) => {
            let low = *passes.first()?;
            // Alt fra `low` og oppover oppfyller betingelsene, alt under gjør det ikke.
            (near(low) && passes.len() as i64 == hi - low + 1)
                .then_some(KLimits { low: Some(low), ..KLimits::default() })
        }
        (true, false) => {
            let high = *passes.last()?;
            (near(high) && passes.len() as i64 == high - lo + 1)
                .then_some(KLimits { high: Some(high), ..KLimits::default() })
        }
        (true, true) => (fails.len() <= 3 && fails.iter().all(|k| (k - center).abs() <= 8))
            .then(|| KLimits { except: fails, ..KLimits::default() }),
        (false, false) => None,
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
            // Et endelig utvalg av familien sier bare noe når betingelsene er periodiske. Ellers
            // må betingelsene vise seg som en grense på parameteren (`k ≥ 0`, `k ≠ 0`).
            if !must_check.iter().all(|g| periodic_in(g, test.var)) {
                let limits = family_limits(&root, test, 0)?;
                let mut root = root;
                root.conditions.extend(limits.constraints(&node::sym(root.param.as_deref()?)));
                out.push(root);
                continue;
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
    unsupported(msg!("cas.nonReal"))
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
            return unsupported(msg!("cas.complexPolynomials"));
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
        let prepared = double_angles(&tangent_as_ratio(&prepare(&self.f, var)));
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
    // Betingelsene fra omformingene er brukt opp; `admissible` legger til grenser på parameteren.
    for root in &mut roots.list {
        root.conditions.clear();
    }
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
    finish(roots, domain)
}

pub(super) fn finish(mut roots: Roots, domain: Domain) -> Result<Roots> {
    if domain == Domain::Real && roots.list.iter().any(|r| is_unreal(&r.sample())) {
        return Err(CasError::CannotSolve);
    }
    sort_roots(&mut roots.list);
    Ok(roots)
}
