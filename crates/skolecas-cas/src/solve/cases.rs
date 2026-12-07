//! Casedrøfting for likningssett med parametre: svaret gjelder generelt bare der pivotene
//! (determinanten) ikke er null og, når det finnes nullrader `0 = c(a)`, `c(a)` ikke er null. For
//! hver eksakte parameterverdi der en pivot blir null eller en nullrad blir oppfylt, settes verdien
//! inn og settet løses på nytt (rekursivt; hver verdi fjerner én parameter, så det er endelig).
//!
//! Tilfellene danner en oppdeling: etter tilfellet for `a = 2` kommer `a ≠ 2 og b = 1`, så ingen
//! parameterverdier dekkes to ganger og betingelsene bare trenger `og`. Frie ukjente er de siste
//! i rekkefølgen eleven ga (se [`linear_system`]) og uttrykkes aldri ved nye parametre.

use super::*;

/// Flest tilfeller et sett får før vi gir opp med en melding; aldri stille utelatelse.
pub(super) const MAX_CASES: usize = 24;

/// Et likningssett der noen parametre er satt til verdier.
pub(super) struct Level {
    pub numerators: Vec<Node>,
    pub differences: Vec<Node>,
    /// Parameterverdiene tilfellet er fastlagt ved (`a = 2`), i den rekkefølgen de ble valgt.
    pub fixed: Vec<(String, Node)>,
    /// Betingelser i parametrene: fra likningene slik de er skrevet, og tilfellene som er skilt ut.
    pub constraints: Vec<Constraint>,
    /// Betingelser fra likningene som gjelder de ukjente (`ln(x)` krever `x > 0`).
    pub unknown_conditions: Vec<Constraint>,
}

impl Level {
    /// Tilfellet der `p = v`; `excluded` er verdier som allerede er behandlet for seg. `None`
    /// når likningene ikke er definert.
    fn fix(&self, p: &str, v: &Node, excluded: &[Constraint]) -> Result<Option<Level>> {
        let mut numerators = Vec::new();
        for f in &self.numerators {
            let g = f.subs(p, v);
            if g == Node::Undefined {
                return Ok(None);
            }
            numerators.push(numerator(&g)?);
        }
        let mut fixed = Vec::new();
        for (q, w) in &self.fixed {
            fixed.push((q.clone(), simplify(&w.subs(p, v))?));
        }
        fixed.push((p.to_owned(), v.clone()));
        Ok(Some(Level {
            numerators,
            differences: self.differences.iter().map(|d| d.subs(p, v)).collect(),
            fixed,
            constraints: self.constraints.iter().chain(excluded).map(|c| c.subs(p, v)).collect(),
            unknown_conditions: self.unknown_conditions.iter().map(|c| c.subs(p, v)).collect(),
        }))
    }

    /// `a = 2` for hver fastlagte parameter.
    fn equalities(&self) -> Result<Vec<Expr>> {
        self.fixed
            .iter()
            .map(|(p, v)| Ok(Expr::equation(Expr::symbol(p.clone()), convert::to_expr(v)?)))
            .collect()
    }
}

/// Faktorene med parametre i tellerne.
fn symbolic_factors(nodes: &[Node]) -> Result<Vec<Node>> {
    let mut out: Vec<Node> = Vec::new();
    for n in nodes {
        for f in factor::numerator_factors(n)?.0 {
            if f.has_symbols() && !out.contains(&f) {
                out.push(f);
            }
        }
    }
    Ok(out)
}

/// Parameterverdiene der faktoren er null, når de kan finnes eksakt: roten av en faktor med én
/// parameter, eller den første parameteren (alfabetisk) faktoren er lineær i med tallkoeffisient
/// (`a − b` gir `a = b`). Ellers `CannotSolve`.
fn exceptions(factors: &[Node]) -> Result<Vec<(String, Node)>> {
    let mut out: Vec<(String, Node)> = Vec::new();
    for f in factors {
        let symbols: Vec<String> = f.symbols().into_iter().collect();
        let found = if let [p] = symbols.as_slice() {
            let roots = zeros(&prepare(f, p), p, Domain::Real, 0)?;
            let mut list = Vec::new();
            for root in roots.list {
                if root.param.is_some() || !root.exact || !root.conditions.is_empty() {
                    return Err(CasError::CannotSolve);
                }
                list.push((p.clone(), root.value));
            }
            list
        } else {
            let mut found = None;
            for p in &symbols {
                let Ok(d) = calculus::differentiate(f, p) else { continue };
                let d = simplify(&d)?;
                if d.as_num().is_some_and(|k| !num_traits::Zero::is_zero(k)) {
                    let rest = simplify(&f.subs(p, &node::n(0)))?;
                    found = Some(vec![(p.clone(), simplify(&node::neg(node::div(rest, d)))?)]);
                    break;
                }
            }
            found.ok_or(CasError::CannotSolve)?
        };
        for e in found {
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    Ok(out)
}

/// Betingelsene forenklet og skrevet som relasjoner; `None` når de ikke kan oppfylles.
fn finish_conditions(raw: &[Constraint]) -> Result<Option<Vec<Expr>>> {
    let assumptions = Assumptions::new();
    let mut reduced = Vec::new();
    for c in raw {
        if reduced.contains(c) {
            continue;
        }
        if crate::budget::charge(50) {
            return Err(CasError::TooLarge);
        }
        if !condition::reduce(c, &assumptions, &mut reduced)? {
            return Ok(None);
        }
    }
    let mut unique = Vec::new();
    for c in condition::tidy(reduced) {
        if !unique.contains(&c) {
            unique.push(c);
        }
    }
    unique.iter().map(condition::relation).collect::<Result<Vec<_>>>().map(Some)
}

/// Løs `level` generelt og legg til tilfellene for unntaksverdiene. Tilfeller uten løsning står
/// som tomme `Values` (`{} når a = −1`); kalleren samler dem etter de andre.
pub(super) fn cases(vars: &[String], level: &Level, out: &mut Vec<Solution>) -> Result<()> {
    if out.len() > MAX_CASES {
        return unsupported(msg!("cas.tooManyCases", limit = MAX_CASES));
    }
    // Er likningene definert for parameterverdiene?
    if finish_conditions(&level.constraints)?.is_none() {
        return Ok(());
    }
    let equalities = level.equalities()?;
    let mut rows = Vec::new();
    for f in &level.numerators {
        match linear::linear_row(f, vars)? {
            Some(row) => rows.push(row),
            None => break,
        }
    }
    let linear_path = rows.len() == level.numerators.len();
    let mut guards = Vec::new();
    // Nullrader `0 = c(a)`: generelt ingen løsning, og unntak der `c(a)` er null.
    let mut nulls = Vec::new();
    let mut solutions: Vec<(Assignment, bool)> = if linear_path {
        let e = linear_system(rows, vars)?;
        guards = e.guards.clone();
        if !e.impossible {
            nulls = e.nulls.clone();
        }
        if e.solvable() { vec![(e.answer, true)] } else { Vec::new() }
    } else {
        substitution(level.numerators.clone(), vars, true, 0, &mut guards)?
    };
    // Sorter løsningene etter verdiene i variabelrekkefølge.
    let key = |a: &Assignment| -> Vec<f64> {
        vars.iter()
            .map(|v| {
                a.iter()
                    .find(|(w, _)| w == v)
                    .and_then(|(_, x)| numeric::value(x))
                    .unwrap_or(f64::INFINITY)
            })
            .collect()
    };
    solutions
        .sort_by(|a, b| key(&a.0).partial_cmp(&key(&b.0)).unwrap_or(std::cmp::Ordering::Equal));

    // Pivotene (produktet er determinanten) og første nullrad gir betingelsene og unntaksverdiene.
    let mut factors = if linear_path && !guards.is_empty() {
        symbolic_factors(&[simplify(&node::mul(guards))?])?
    } else {
        symbolic_factors(&guards)?
    };
    let strict = !nulls.is_empty();
    if strict {
        factors.extend(symbolic_factors(&nulls[..1])?);
    }
    let mut general = level.constraints.clone();
    general.extend(factors.iter().cloned().map(Constraint::NonZero));

    if linear_path
        && solutions.is_empty()
        && let Some(rest) = finish_conditions(&general)?
    {
        let conditions = equalities.iter().cloned().chain(rest).collect();
        out.push(Solution::Values { values: Vec::new(), exact: true, conditions });
    }
    for (assignment, exact) in solutions {
        if !level.unknown_conditions.iter().all(|c| c.allows(&assignment, exact)) {
            continue;
        }
        if assignment.iter().any(|(_, x)| is_unreal(x)) {
            return Err(CasError::CannotSolve);
        }
        // Kvadrering og lignende kan gi falske løsninger: sett inn i de opprinnelige likningene.
        if !fits(&level.differences, &assignment).ok_or(CasError::CannotSolve)? {
            continue;
        }
        let mut raw = general.clone();
        if assignment.is_empty() {
            let Some(rest) = finish_conditions(&raw)? else { continue };
            if equalities.is_empty() && rest.is_empty() {
                out.push(Solution::All { vars: vars.to_vec() });
            } else {
                // Alle verdier gjelder under betingelsene: hver ukjent er fri.
                let values = vars.iter().map(|v| (v.clone(), Expr::symbol(v.clone()))).collect();
                let conditions = equalities.iter().cloned().chain(rest).collect();
                out.push(Solution::Values { values, exact, conditions });
            }
            continue;
        }
        if !linear_path {
            for (_, x) in &assignment {
                constraint::domain(x, &mut raw)?;
            }
        }
        let mut values = Vec::new();
        for v in vars {
            if let Some((_, x)) = assignment.iter().find(|(w, _)| w == v) {
                values.push((v.clone(), Root::new(x.clone(), exact).to_expr()?));
            }
        }
        let Some(rest) = finish_conditions(&raw)? else { continue };
        let conditions = equalities.iter().cloned().chain(rest).collect();
        let solution = Solution::Values { values, exact, conditions };
        if !out.contains(&solution) {
            out.push(solution);
        }
    }

    // Unntaksverdiene: hver for seg, og de foregående utelatt, så tilfellene ikke overlapper.
    let found = match exceptions(&factors) {
        Ok(found) => found,
        // En nullrad uten eksakte unntaksverdier kan ikke drøftes: ikke et stille svar.
        Err(e) if strict => return Err(e),
        // Ellers står betingelsene (`a ≠ 0`) på svaret og viser hva som ikke er dekket.
        Err(_) => return Ok(()),
    };
    let start = out.len();
    for (i, (p, v)) in found.iter().enumerate() {
        let earlier = found[..i]
            .iter()
            .map(|(q, w)| Ok(Constraint::NonZero(simplify(&node::sub(node::sym(q), w.clone()))?)))
            .collect::<Result<Vec<_>>>()?;
        let Some(child) = level.fix(p, v, &earlier)? else { continue };
        match cases(vars, &child, out) {
            Err(CasError::CannotSolve) if !strict => {
                out.truncate(start);
                break;
            }
            other => other?,
        }
    }
    Ok(())
}
