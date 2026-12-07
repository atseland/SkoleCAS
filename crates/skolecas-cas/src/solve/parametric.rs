//! Likninger med parametre og antakelser: løsninger med betingelser.

use super::*;

/// Betingelsene roten gjelder under, forenklet. `None` når den aldri gjelder.
pub(super) fn root_conditions(
    root: &Root,
    p: &Prepared,
    var: &str,
    assumptions: &Assumptions,
) -> Result<Option<Vec<Constraint>>> {
    let mut raw = root.conditions.clone();
    raw.extend(p.conditions.iter().map(|c| c.subs(var, &root.value)));
    raw.extend(p.guards.iter().cloned());
    for (name, sign) in assumptions.iter() {
        if name == var {
            raw.push(assumption_constraint(sign, root.value.clone()));
        }
    }
    let mut sources = vec![&root.value];
    sources.extend(&root.inputs);
    for source in sources {
        constraint::domain(source, &mut raw)?;
    }
    let mut reduced = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        if raw.len() > 60 {
            return Err(CasError::TooLarge);
        }
        if *raw[i].argument() == Node::Undefined {
            return Ok(None);
        }
        // Betingelsens egne ledd må også være definert.
        let mut inner = Vec::new();
        constraint::domain(raw[i].argument(), &mut inner)?;
        for c in inner {
            if !raw.contains(&c) {
                raw.push(c);
            }
        }
        if !condition::reduce(&raw[i], assumptions, &mut reduced)? {
            return Ok(None);
        }
        i += 1;
    }
    let reduced = condition::tidy(reduced);
    // En betingelse som inneholder den ukjente eller heltallsparameteren, kan ikke vises.
    let loose = reduced.iter().any(|c| {
        c.argument().depends_on(var)
            || root.param.as_ref().is_some_and(|n| c.argument().depends_on(n))
    });
    if loose {
        return Err(CasError::CannotSolve);
    }
    Ok(Some(reduced))
}

pub(super) fn assumption_constraint(sign: Sign, value: Node) -> Constraint {
    match sign {
        Sign::Positive => Constraint::Positive(value),
        Sign::NonNegative => Constraint::NonNegative(value),
        Sign::Negative => Constraint::Positive(node::neg(value)),
        Sign::NonPositive => Constraint::NonNegative(node::neg(value)),
        Sign::NonZero => Constraint::NonZero(value),
    }
}

/// Antall stikkprøver av parametrene når betingelsene kontrolleres.
pub(super) const SAMPLES: u64 = 160;

/// Parameterverdiene i stikkprøve `round`, i samsvar med antakelsene.
pub(super) fn sample_values(
    parameters: &[String],
    assumptions: &Assumptions,
    round: u64,
) -> Option<Vec<(String, Node)>> {
    parameters
        .iter()
        .enumerate()
        .map(|(k, name)| {
            let mut z = (round * 31 + k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let mut v = PARAMETER_VALUES[((z >> 32) % PARAMETER_VALUES.len() as u64) as usize];
            for (other, sign) in assumptions.iter() {
                if other == name {
                    v = match sign {
                        Sign::Positive | Sign::NonNegative => v.abs(),
                        Sign::Negative | Sign::NonPositive => -v.abs(),
                        Sign::NonZero => v,
                    };
                }
            }
            Some((name.clone(), node::ratio((v * 100.0).round() as i64, 100)))
        })
        .collect()
}

/// En eksponent nær null i `w^n = c` gir `c^(1/n)` så store eller små at flyttall ikke kan
/// etterprøve dem; slike stikkprøver flyttes ut fra null (fortegnet beholdes).
pub(super) fn tame_exponent(f: &Node, var: &str, name: &str, v: &mut Node) {
    let exponent = f.any(&|x| {
        matches!(x, Node::Pow(b, e) if b.depends_on(var) && e.depends_on(name) && !e.depends_on(var))
    });
    if exponent
        && let Some(r) = v.as_num()
        && r.abs() < BigRational::from_integer(1.into())
    {
        let step = BigRational::new(7.into(), 5.into());
        *v = node::num(if r.is_negative() { r - step } else { r + step });
    }
}

/// Stemmer betingelsene med det som skjer når parametrene får tallverdier? I hver stikkprøve må
/// betingelsene holde nøyaktig når roten faktisk løser likningen.
pub(super) fn confirmed(
    root: &Root,
    claimed: Option<&[Constraint]>,
    p: &Prepared,
    var: &str,
    parameters: &[String],
    assumptions: &Assumptions,
) -> bool {
    for round in 0..SAMPLES {
        if crate::budget::charge(2_000) {
            return false;
        }
        let Some(mut values) = sample_values(parameters, assumptions, round) else { return false };
        for (name, v) in &mut values {
            tame_exponent(&p.f, var, name, v);
        }
        let distinct =
            (1..values.len()).all(|i| values[..i].iter().all(|(_, v)| *v != values[i].1));
        let at = |n: &Node| values.iter().fold(n.clone(), |acc, (s, v)| acc.subs(s, v));
        let all = |list: &[Constraint]| -> Vec<Constraint> {
            list.iter()
                .map(|c| values.iter().fold(c.clone(), |acc, (s, v)| acc.subs(s, v)))
                .collect()
        };
        let f = at(&p.f);
        let conditions = all(&p.conditions);
        let guards = all(&p.guards);
        let claims = claimed.map(all);
        let test = Test { conditions: &conditions, guards: &[], f: &f, var };
        let sampled = Root { value: at(&root.value), check: true, ..root.clone() };
        for member in sampled.samples(2) {
            let real = member.value != Node::Undefined
                && !is_unreal(&member.value)
                && numeric::value(&member.value).is_some();
            let holds = real
                && guards.iter().all(|c| c.holds(var, &member))
                && test.passes(&member)
                && assumptions.iter().filter(|(n, _)| *n == var).all(|(_, sign)| {
                    assumption_constraint(sign, node::sym(var)).holds(var, &member)
                });
            let said = claims.as_ref().is_some_and(|list| {
                list.iter().all(|c| *c.argument() != Node::Undefined && c.holds(var, &member))
            });
            // En påstand må alltid holde. At roten også kan gjelde utenfor betingelsene, godtas
            // bare i enkeltpunkter der to parametre er like (`a^1 = b` for negativ `a = b`).
            if said && !holds || holds && !said && distinct {
                return false;
            }
        }
    }
    true
}

pub(super) enum Conditional {
    Solved(Roots),
    /// Definisjonsmengden kan ikke skrives som ulikheter (ukjente funksjoner o.l.).
    Unexpressible,
    /// Betingelsene besto ikke kontrollen, eller kunne ikke vises.
    Doubtful,
}

/// Løsningene av en likning med parametre, hver med betingelsene den gjelder under.
pub(super) fn conditional(
    expr: &Expr,
    p: &Prepared,
    var: &str,
    assumptions: &Assumptions,
) -> Result<Conditional> {
    let everything = |roots: Roots| {
        if assumptions.is_empty() { Conditional::Solved(roots) } else { Conditional::Unexpressible }
    };
    if p.is_identity(var) {
        return Ok(everything(Roots { list: Vec::new(), all: true }));
    }
    let (roots, searched) = p.candidates(var, Domain::Real)?;
    if searched {
        return Ok(Conditional::Doubtful);
    }
    if roots.all {
        return Ok(everything(roots));
    }
    let parameters = parameters_of(expr, var);
    let mut out = Vec::new();
    for mut root in roots.list {
        if root.value == Node::Undefined {
            continue;
        }
        if is_unreal(&root.sample()) {
            return Ok(Conditional::Doubtful);
        }
        let claimed = match root_conditions(&root, p, var, assumptions) {
            Ok(c) => c,
            Err(CasError::TooLarge) => return Err(CasError::TooLarge),
            Err(CasError::Unsupported(_)) => return Ok(Conditional::Unexpressible),
            Err(_) => return Ok(Conditional::Doubtful),
        };
        if !confirmed(&root, claimed.as_deref(), p, var, &parameters, assumptions) {
            return Ok(Conditional::Doubtful);
        }
        if let Some(conditions) = claimed {
            root.conditions = conditions;
            out.push(root);
        }
    }
    Ok(Conditional::Solved(finish(Roots::of(out), Domain::Real)?))
}

pub(super) fn parameters_of(expr: &Expr, var: &str) -> Vec<String> {
    let mut all = expr.free_symbols();
    all.remove(var);
    all.into_iter().collect()
}

/// Løs en likning med parametre. Når betingelsene ikke kan stilles opp, gis bare svar uten
/// betingelser, og var det tvil, må de holde i alle stikkprøvene.
pub(super) fn with_parameters(expr: &Expr, var: &str, assumptions: &Assumptions) -> Result<Roots> {
    let p = Prepared::new(expr, var, Domain::Real)?;
    let doubtful = match conditional(expr, &p, var, assumptions)? {
        Conditional::Solved(roots) => return Ok(roots),
        Conditional::Unexpressible => false,
        Conditional::Doubtful => true,
    };
    let roots = equation(expr, var, Domain::Real)?;
    let parameters = parameters_of(expr, var);
    let on_unknown = assumptions.iter().any(|(name, _)| name == var);
    if on_unknown
        || (doubtful
            && !roots
                .list
                .iter()
                .all(|r| confirmed(r, Some(&[]), &p, var, &parameters, assumptions)))
    {
        return Err(undecided());
    }
    Ok(roots)
}

pub(super) fn undecided() -> CasError {
    CasError::Unsupported(msg!("cas.parameterDependent"))
}

/// Behold løsningene uten parametre som oppfyller antakelsene om den ukjente.
pub(super) fn assumed(mut roots: Roots, var: &str, assumptions: &Assumptions) -> Result<Roots> {
    for (name, sign) in assumptions.iter() {
        if name != var {
            continue;
        }
        if roots.all || roots.list.iter().any(|r| r.param.is_some()) {
            return unsupported(msg!("cas.assumptionInfinite"));
        }
        let wanted = assumption_constraint(sign, node::sym(var));
        roots.list.retain(|r| wanted.holds(var, r));
    }
    Ok(roots)
}

pub(crate) fn single(
    expr: &Expr,
    var: &str,
    domain: Domain,
    assumptions: &Assumptions,
) -> Result<Vec<Solution>> {
    if !assumptions.is_empty() {
        if domain == Domain::Complex {
            return unsupported(msg!("cas.complexAssumptions"));
        }
        let mut symbols = expr.free_symbols();
        symbols.insert(var.to_owned());
        assumptions.check(&symbols)?;
        // Med bokstaver i eksponenten forutsettes positivt grunntall; en negativ ukjent kunne da
        // gitt «ingen løsning» for en likning som har en.
        if assumptions
            .iter()
            .any(|(n, s)| n == var && matches!(s, Sign::Negative | Sign::NonPositive))
            && symbolic_power(expr, var)
        {
            return unsupported(msg!("cas.assumptionExponent"));
        }
    }
    let parameters = expr.free_symbols().iter().any(|s| s != var);
    let roots = if parameters && domain == Domain::Real {
        with_parameters(expr, var, assumptions)?
    } else {
        assumed(equation(expr, var, domain)?, var, assumptions)?
    };
    if roots.all {
        return Ok(vec![Solution::All { vars: vec![var.to_owned()] }]);
    }
    if roots.list.is_empty() && symbolic_power(expr, var) {
        return unsupported(msg!("cas.positiveBase"));
    }
    roots
        .list
        .iter()
        .map(|r| {
            Ok(Solution::Values {
                values: vec![(var.to_owned(), r.to_expr()?)],
                exact: r.exact,
                conditions: r.conditions.iter().map(condition::relation).collect::<Result<_>>()?,
            })
        })
        .collect()
}

/// En likning med én parameter som er lineær i den ukjente, og uten
/// definisjonsbetingelser på den ukjente: samme casedrøfting som et likningssett (`cases.rs`).
/// `None` når likningen ikke har den formen eller drøftingen ikke lar seg gjøre; kalleren løser
/// den da som en vanlig likning med parametre.
pub(crate) fn linear_cases(
    expr: &Expr,
    var: &str,
    domain: Domain,
    assumptions: &Assumptions,
) -> Result<Option<Vec<Solution>>> {
    // Regelen for hvor langt drøftingen går (brukerens valg): full drøfting for én likning bare med
    // nøyaktig én parameter (`a x = a`). Med flere (`p V = n R T`) blir det mange tilfeller som
    // skjuler formelen; da gis det generelle svaret med betingelser, som `single`. Likningssett
    // drøftes alltid fullt (`system`).
    let parameters = expr.free_symbols().iter().filter(|s| *s != var).count();
    if parameters != 1 || domain != Domain::Real || !assumptions.is_empty() {
        return Ok(None);
    }
    let numerator = numerator(&convert::difference(expr)?)?;
    let mut domain_conditions = Vec::new();
    constraint::as_written(expr, var, &mut domain_conditions);
    if !domain_conditions.is_empty() || linear::linear_row(&numerator, &[var.to_owned()])?.is_none()
    {
        return Ok(None);
    }
    match system(std::slice::from_ref(expr), &[var.to_owned()]) {
        Err(CasError::CannotSolve | CasError::Unsupported(_)) => Ok(None),
        other => other.map(Some),
    }
}

/// Står den ukjente i grunntallet til en potens med bokstaver i eksponenten?
pub(super) fn symbolic_power(e: &Expr, var: &str) -> bool {
    matches!(e, Expr::Binary { op: BinaryOp::Pow, lhs, rhs }
        if lhs.free_symbols().contains(var)
            && !rhs.free_symbols().is_empty()
            && !rhs.free_symbols().contains(var))
        || e.children().into_iter().any(|c| symbolic_power(c, var))
}
