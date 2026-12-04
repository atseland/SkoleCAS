//! Invertering av funksjoner, og heltallsparameteren i periodiske løsninger.

use super::*;

/// Løs `g(x) = c`.
pub(super) fn invert(g: &Node, c: &Node, var: &str, domain: Domain, depth: u32) -> Result<Roots> {
    if c.any(&|x| *x == Node::Const(Cn::I)) {
        return Err(CasError::CannotSolve);
    }
    let s = sign(c);
    let solve = |u: &Node, target: Node| -> Result<Roots> {
        let equation = node::sub(u.clone(), target);
        if equation == Node::Undefined {
            return Ok(Roots::default());
        }
        zeros(&equation, var, domain, depth + 1)
    };
    // Når fortegnet til en parameter avgjør om det finnes løsninger, må svaret etterprøves.
    let unknown_sign = s.is_none() && !sign::is_nonneg(c);
    let mut required = Vec::new();
    let mut roots = match g {
        Node::Pow(b, x) if !b.depends_on(var) => {
            // a^x med a ≤ 0 er ikke en reell eksponentialfunksjon.
            if sign(b).is_some_and(|s| s <= 0) {
                return Err(CasError::CannotSolve);
            }
            if s.is_some_and(|s| s <= 0) && sign::is_positive(b) {
                return Ok(Roots::default());
            }
            if s.is_none() && !sign::is_positive(c) {
                required.push(Constraint::Positive(c.clone()));
            }
            let target = if **b == node::e() {
                node::ln(c.clone())
            } else {
                match b.as_num().and_then(|b| exact_log(b, c)) {
                    Some(r) => node::num(r),
                    None => node::div(node::ln(c.clone()), node::ln((**b).clone())),
                }
            };
            solve(x, target)
        }
        // `w^n = c` med bokstaver i eksponenten forutsetter positivt grunntall: `w = c^(1/n)`.
        Node::Pow(w, x) if x.as_num().is_none() && !x.depends_on(var) => {
            // For `c ≤ 0` finnes det ingen positiv løsning, men for noen eksponenter en negativ
            // (eller null). Et tomt svar ville vært galt for dem.
            if s.is_some_and(|s| s <= 0) {
                return unsupported(msg!("cas.positiveBase"));
            }
            if s.is_none() && !sign::is_positive(c) {
                required.push(Constraint::Positive(c.clone()));
            }
            if !sign::nonzero(x, &Assumptions::default()) {
                required.push(Constraint::NonZero((**x).clone()));
            }
            let power = node::pow(c.clone(), node::pow((**x).clone(), node::n(-1)));
            Ok(marked(solve(w, simplify(&power)?)?))
        }
        Node::Pow(w, x) => {
            let Some(r) = x.as_num().filter(|r| r.numer().is_one()) else {
                return Err(CasError::CannotSolve);
            };
            if r.denom().is_even() && s == Some(-1) {
                return Ok(Roots::default());
            }
            let even = r.denom().is_even();
            let power = node::pow(c.clone(), node::num(r.recip()));
            let roots = solve(w, simplify::expand(&power)?)?;
            if even && unknown_sign {
                required.push(Constraint::NonNegative(c.clone()));
                Ok(marked(roots))
            } else {
                Ok(roots)
            }
        }
        Node::Func(name, args) => match (name.as_str(), args.as_slice()) {
            ("ln", [w]) => solve(w, node::pow(node::e(), c.clone())),
            ("lg", [w]) => solve(w, node::pow(node::n(10), c.clone())),
            ("log", [b, w]) if !b.depends_on(var) => solve(w, node::pow(b.clone(), c.clone())),
            ("log", [b, w]) if !w.depends_on(var) && s != Some(0) => {
                solve(b, node::pow(w.clone(), node::pow(c.clone(), node::n(-1))))
            }
            ("abs", [w]) => {
                if s == Some(-1) {
                    return Ok(Roots::default());
                }
                let mut r = solve(w, c.clone())?;
                if s != Some(0) {
                    r.list.extend(solve(w, node::neg(c.clone()))?.list);
                }
                if unknown_sign {
                    required.push(Constraint::NonNegative(c.clone()));
                    Ok(marked(r))
                } else {
                    Ok(r)
                }
            }
            ("cot", [w]) if s == Some(0) => solve(&node::func1("cos", w.clone()), node::n(0)),
            ("cot", [w]) if s.is_some() => {
                solve(&node::func1("tan", w.clone()), node::pow(c.clone(), node::n(-1)))
            }
            ("sin" | "cos" | "tan", [w]) => {
                if name != "tan"
                    && !c.has_symbols()
                    && numeric::value(c).is_some_and(|v| v.abs() > 1.0 + 1e-12)
                {
                    return Ok(Roots::default());
                }
                periodic(name, w, c, var, domain, depth)
            }
            ("asin" | "acos" | "atan", [w]) => {
                let inverse = match name.as_str() {
                    "asin" => "sin",
                    "acos" => "cos",
                    _ => "tan",
                };
                if c.has_symbols() {
                    required.extend(angle_range(name, c));
                }
                Ok(marked(solve(w, node::func1(inverse, c.clone()))?))
            }
            _ => Err(CasError::CannotSolve),
        },
        _ => Err(CasError::CannotSolve),
    }?;
    for root in &mut roots.list {
        root.conditions.extend(required.iter().cloned());
        if c.has_symbols() {
            root.inputs.push(c.clone());
        }
    }
    Ok(roots)
}

/// Verdimengden til `asin`, `acos` og `atan`.
pub(super) fn angle_range(name: &str, c: &Node) -> [Constraint; 2] {
    let half = node::mul(vec![node::ratio(1, 2), node::pi()]);
    let above = |low: Node| node::sub(c.clone(), low);
    let below = |high: Node| node::sub(high, c.clone());
    match name {
        "asin" => [
            Constraint::NonNegative(above(node::neg(half.clone()))),
            Constraint::NonNegative(below(half)),
        ],
        "acos" => [Constraint::NonNegative(c.clone()), Constraint::NonNegative(below(node::pi()))],
        _ => [
            Constraint::Positive(above(node::neg(half.clone()))),
            Constraint::Positive(below(half)),
        ],
    }
}

/// Navnene heltallsparameteren kan få, i prioritert rekkefølge.
pub(crate) const PARAMETER_NAMES: [&str; 8] = ["n", "k", "m", "j", "h", "p", "q", "r"];

/// Gi heltallsparameteren et navn som ikke står i likningen.
pub(super) fn name_parameter(roots: &mut Roots, taken: &BTreeSet<String>) {
    let free = PARAMETER_NAMES.iter().map(|n| (*n).to_owned());
    let numbered = (1..).map(|i| format!("n_{i}"));
    let Some(name) = free.chain(numbered).find(|n| !taken.contains(n)) else { return };
    for root in &mut roots.list {
        if root.param.as_deref() == Some(PARAMETER) {
            let to = node::sym(&name);
            root.value = root.value.subs(PARAMETER, &to);
            for c in &mut root.conditions {
                *c = c.subs(PARAMETER, &to);
            }
            for input in &mut root.inputs {
                *input = input.subs(PARAMETER, &to);
            }
            root.param = Some(name.clone());
        }
    }
}

/// Generell løsning av en trigonometrisk grunnlikning, med en heltallsparameter.
pub(super) fn periodic(
    name: &str,
    w: &Node,
    c: &Node,
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Roots> {
    // Et internt navn her; [`name_parameter`] velger et ledig navn når hele likningen er kjent.
    let param = PARAMETER;
    let n = node::sym(param);
    let turn = node::mul(vec![node::n(2), node::pi(), n.clone()]);
    let half = node::mul(vec![node::pi(), n]);
    let special = c.as_num().filter(|r| r.is_integer()).and_then(|r| r.numer().to_i64());
    let angles: Vec<Node> = match (name, special) {
        ("tan", _) => vec![node::add(vec![node::func1("atan", c.clone()), half])],
        ("sin", Some(0)) => vec![half],
        ("cos", Some(0)) => {
            vec![node::add(vec![node::mul(vec![node::ratio(1, 2), node::pi()]), half])]
        }
        ("sin", Some(1 | -1)) => vec![node::add(vec![node::func1("asin", c.clone()), turn])],
        ("cos", Some(1 | -1)) => vec![node::add(vec![node::func1("acos", c.clone()), turn])],
        ("sin", _) => {
            let a = node::func1("asin", c.clone());
            vec![
                node::add(vec![a.clone(), turn.clone()]),
                node::add(vec![node::pi(), node::neg(a), turn]),
            ]
        }
        _ => {
            let a = node::func1("acos", c.clone());
            vec![node::add(vec![a.clone(), turn.clone()]), node::add(vec![node::neg(a), turn])]
        }
    };
    let mut list = Vec::new();
    for angle in angles {
        let r = zeros(&node::sub(w.clone(), angle), var, domain, depth + 1)?;
        for mut root in r.list {
            if root.param.is_some() {
                return Err(CasError::CannotSolve);
            }
            if root.value.depends_on(param) {
                root.param = Some(param.to_owned());
            }
            list.push(root);
        }
    }
    Ok(Roots::of(list))
}

pub(super) fn tidy(value: Node) -> Result<Node> {
    simplify(&value)
}
