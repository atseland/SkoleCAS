//! Likningssystemer: Gauss-eliminasjon og innsettingsmetoden.

use super::*;

pub(super) fn system_variables(equations: &[Expr]) -> Vec<String> {
    let all: BTreeSet<String> = equations.iter().flat_map(Expr::free_symbols).collect();
    if all.len() > equations.len() {
        let usual: Vec<String> =
            ["x", "y", "z"].iter().filter(|v| all.contains(**v)).map(|v| (*v).to_owned()).collect();
        if !usual.is_empty() && usual.len() <= equations.len() {
            return usual;
        }
    }
    all.into_iter().collect()
}

/// Utfallet av eliminasjonen av et lineært system, regnet som om pivotene ikke er null.
pub(crate) struct Eliminated {
    /// Løsningen: pivotvariablene uttrykt ved de frie. Tom når systemet ikke har løsning.
    pub answer: Vec<(String, Node)>,
    /// Pivotene som ikke er tall: svaret gjelder bare der ingen av dem er null.
    pub guards: Vec<Node>,
    /// Nullrader `0 = c` der `c` har parametre: systemet har løsning bare når alle er null.
    pub nulls: Vec<Node>,
    /// En nullrad `0 = 1` (tall som ikke er null): ingen løsning uansett parametre.
    pub impossible: bool,
}

impl Eliminated {
    /// Har systemet løsning under antakelsene om pivotene?
    pub(crate) fn solvable(&self) -> bool {
        self.nulls.is_empty() && !self.impossible
    }
}

/// Løs et lineært system gitt som rader `koeffisienter, konstant` (`Σ aᵢxᵢ + c = 0`). Pivotene er
/// valgt fra venstre, så de frie ukjente er de siste i `vars`: de uttrykkes ikke ved nye
/// parametre, og pivotvariablene skrives ved dem (`x = 2 − y`).
pub(crate) fn linear_system(mut rows: Vec<Vec<Node>>, vars: &[String]) -> Result<Eliminated> {
    let columns = vars.len();
    let (pivots, guards) = linear::reduce_symbolic(&mut rows, columns)?;
    let mut nulls = Vec::new();
    let mut impossible = false;
    for row in rows.iter().skip(pivots.len()) {
        let rest = &row[columns];
        if simplify::is_zero(rest) {
            continue;
        }
        if rest.as_num().is_none() {
            // Konsistens avhenger av parametrene (`0 = a − 1`).
            nulls.push(rest.clone());
        } else {
            impossible = true;
        }
    }
    let mut answer = Vec::new();
    if nulls.is_empty() && !impossible {
        for (row, col) in pivots.into_iter().enumerate() {
            let mut terms = vec![node::neg(rows[row][columns].clone())];
            for k in col + 1..columns {
                if !rows[row][k].is_zero() {
                    terms.push(node::neg(node::mul(vec![
                        rows[row][k].clone(),
                        node::sym(&vars[k]),
                    ])));
                }
            }
            answer.push((vars[col].clone(), simplify(&node::add(terms))?));
        }
    }
    Ok(Eliminated { answer, guards, nulls, impossible })
}

pub(super) fn numerator(f: &Node) -> Result<Node> {
    let (rat, gens) = mpoly::rational_form(f, true)?;
    Ok(rat.n.to_node(&gens))
}

pub(super) type Assignment = Vec<(String, Node)>;

pub(super) fn near_zero(f: &Node, exact: bool) -> bool {
    if exact {
        return simplify::is_zero(f);
    }
    !f.has_symbols() && numeric::value(f).is_some_and(|v| v.abs() < 1e-6)
}

/// Innsettingsmetoden. Hver løsning er en tilordning og om den er eksakt.
pub(super) fn substitution(
    equations: Vec<Node>,
    vars: &[String],
    exact: bool,
    depth: u32,
    guards: &mut Vec<Node>,
) -> Result<Vec<(Assignment, bool)>> {
    if depth > MAX_DEPTH {
        return Err(CasError::CannotSolve);
    }
    let mut remaining = Vec::new();
    for f in equations {
        if f == Node::Undefined {
            return Ok(Vec::new());
        }
        if vars.iter().any(|v| f.depends_on(v)) {
            remaining.push(f);
        } else if !near_zero(&f, exact) {
            return Ok(Vec::new());
        }
    }
    if remaining.is_empty() {
        return Ok(vec![(Vec::new(), exact)]);
    }
    // Et produkt er null når en av faktorene er det: grenene løses hver for seg.
    for i in 0..remaining.len() {
        let (mut factors, _) = factor::numerator_factors(&remaining[i])?;
        factors.retain(|g| vars.iter().any(|v| g.depends_on(v)));
        if factors.len() < 2 {
            // Multiplisiteten spiller ingen rolle for løsningene.
            if let Some(g) = factors.pop() {
                remaining[i] = g;
            }
            continue;
        }
        let mut out: Vec<(Assignment, bool)> = Vec::new();
        for g in factors {
            let mut branch = remaining.clone();
            branch[i] = g;
            for solution in substitution(branch, vars, exact, depth + 1, guards)? {
                if !out.contains(&solution) {
                    out.push(solution);
                }
            }
        }
        return Ok(out);
    }
    let count = |f: &Node| vars.iter().filter(|v| f.depends_on(v)).count();
    remaining.sort_by_key(|f| (count(f), f.size()));
    let others = |skip: usize, name: &str, value: &Node| -> Result<Vec<Node>> {
        remaining
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != skip)
            .map(|(_, f)| {
                let g = f.subs(name, value);
                if g == Node::Undefined { Ok(g) } else { numerator(&g) }
            })
            .collect()
    };
    let without =
        |name: &str| -> Vec<String> { vars.iter().filter(|v| *v != name).cloned().collect() };
    // Først likninger med lineær variabel med tallkoeffisient, deretter én-variabel-likninger.
    let mut linear: Option<(usize, String, Node, Node, Node)> = None;
    'search: for numeric_only in [true, false] {
        if !numeric_only && let Some(i) = remaining.iter().position(|f| count(f) == 1) {
            let f = &remaining[i];
            let name = vars.iter().find(|v| f.depends_on(v)).cloned().unwrap_or_default();
            let roots = zeros(&prepare(f, &name), &name, Domain::Real, 0)?;
            if roots.all {
                return substitution(
                    others(i, &name, &node::n(0))?,
                    vars,
                    exact,
                    depth + 1,
                    guards,
                );
            }
            let mut out = Vec::new();
            for root in roots.list {
                if root.param.is_some() {
                    return Err(CasError::CannotSolve);
                }
                let rest = without(&name);
                let next = others(i, &name, &root.value)?;
                for (mut a, e) in substitution(next, &rest, exact && root.exact, depth + 1, guards)?
                {
                    a.push((name.clone(), root.value.clone()));
                    out.push((a, e));
                }
            }
            return Ok(out);
        }
        for (i, f) in remaining.iter().enumerate() {
            for v in vars.iter().filter(|v| f.depends_on(v)) {
                let Ok(d) = calculus::differentiate(f, v) else { continue };
                let d = simplify(&d)?;
                if d.depends_on(v) || d.is_zero() || (numeric_only && d.has_symbols()) {
                    continue;
                }
                let rest = f.subs(v, &node::n(0));
                if rest == Node::Undefined {
                    continue;
                }
                let value = simplify(&node::neg(node::div(rest.clone(), d.clone())))?;
                linear = Some((i, v.clone(), value, d, rest));
                break 'search;
            }
        }
    }
    let Some((i, name, value, divisor, remainder)) = linear else {
        return Err(CasError::CannotSolve);
    };
    let rest = without(&name);
    let mut out = Vec::new();
    // Deler vi på et uttrykk med parametre, gjelder svaret bare der det er forskjellig fra null.
    if divisor.has_symbols() && !vars.iter().any(|v| divisor.depends_on(v)) {
        guards.push(divisor.clone());
    }
    // Deler vi på et uttrykk med ukjente, må tilfellet der det er null løses for seg.
    if vars.iter().any(|v| divisor.depends_on(v)) {
        let mut branch = remaining.clone();
        branch[i] = divisor;
        branch.push(remainder);
        out = substitution(branch, vars, exact, depth + 1, guards)?;
    }
    for (mut a, e) in substitution(others(i, &name, &value)?, &rest, exact, depth + 1, guards)? {
        let mut v = value.clone();
        for (w, x) in &a {
            v = v.subs(w, x);
        }
        if v == Node::Undefined {
            continue;
        }
        a.push((name.clone(), simplify(&v)?));
        if !out.contains(&(a.clone(), e)) {
            out.push((a, e));
        }
    }
    Ok(out)
}

/// Oppfyller tilordningen alle likningene? `None` når det avhenger av frie variabler.
pub(super) fn fits(differences: &[Node], assignment: &Assignment) -> Option<bool> {
    let mut all = true;
    for d in differences {
        let g = assignment.iter().fold(d.clone(), |acc, (v, x)| acc.subs(v, x));
        if g == Node::Undefined {
            return Some(false);
        }
        let symbols = g.symbols();
        if symbols.is_empty() {
            all &= vanishes(&g);
            continue;
        }
        if simplify::is_zero(&g) {
            continue;
        }
        let (mut yes, mut no) = (false, false);
        for round in 0..PARAMETER_VALUES.len() {
            let mut h = g.clone();
            for (k, p) in symbols.iter().enumerate() {
                let i = (round * (2 * k + 1) + 5 * k) % PARAMETER_VALUES.len();
                h = h.subs(p, &node::num(BigRational::from_float(PARAMETER_VALUES[i])?));
            }
            if numeric::value(&h).is_some() {
                if vanishes(&h) { yes = true } else { no = true }
            }
        }
        match (yes, no) {
            (true, false) => {}
            (false, true) => all = false,
            _ => return None,
        }
    }
    Some(all)
}

/// Løs et likningssystem.
pub(crate) fn system(equations: &[Expr], vars: &[String]) -> Result<Vec<Solution>> {
    if equations.is_empty() {
        return invalid(msg!("cas.emptySystem"));
    }
    if equations.iter().any(|e| matches!(e, Expr::Relation { .. })) {
        return unsupported(msg!("cas.inequalitySystem"));
    }
    let vars = if vars.is_empty() { system_variables(equations) } else { vars.to_vec() };
    let differences = equations.iter().map(convert::difference).collect::<Result<Vec<_>>>()?;
    if differences.iter().any(|d| d.any(&|x| *x == Node::Const(Cn::I)))
        || equations.iter().any(has_unreal_constant)
    {
        return complex_input();
    }
    let numerators = differences.iter().map(numerator).collect::<Result<Vec<_>>>()?;
    let mut conditions = Vec::new();
    for e in equations {
        for v in &vars {
            constraint::as_written(e, v, &mut conditions);
        }
    }
    // Det som må gjelde for parametrene for at likningene selv skal være definert (`x/a`).
    let mut written = Vec::new();
    for p in equations.iter().flat_map(Expr::free_symbols).filter(|p| !vars.contains(p)) {
        for e in equations {
            constraint::as_written(e, &p, &mut written);
        }
    }
    written.retain(|c| !vars.iter().any(|v| c.argument().depends_on(v)));
    let level = Level {
        numerators,
        differences,
        fixed: Vec::new(),
        constraints: written,
        unknown_conditions: conditions,
    };
    let mut all = Vec::new();
    cases(&vars, &level, &mut all)?;
    // Tilfellene uten løsning (`{} når a = −1`) står sist; er alle tomme, er svaret bare `{}`.
    let (mut out, empty): (Vec<Solution>, Vec<Solution>) = all
        .into_iter()
        .partition(|s| !matches!(s, Solution::Values { values, .. } if values.is_empty()));
    if out.is_empty() {
        return Ok(Vec::new());
    }
    out.extend(empty);
    Ok(out)
}
