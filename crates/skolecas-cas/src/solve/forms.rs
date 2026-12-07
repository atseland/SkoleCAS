//! Likningsformene: faktorer, rot, absoluttverdi, logaritmer, trigonometri og eksponentialer.

use super::*;

/// Skriv om eksponentialuttrykk slik at like grunntall slås sammen: `4^(x+1) = 4·2^(2x)`.
pub(crate) fn prepare(f: &Node, var: &str) -> Node {
    let f = f.map(&mut |c| prepare(c, var));
    let Node::Pow(b, x) = &f else { return f };
    let Some(base) = b.as_num() else {
        return f;
    };
    if !x.depends_on(var) || !base.is_positive() {
        return f;
    }
    let (root, k) = match arith::perfect_power(base) {
        Some(p) => p,
        None if base.numer().is_one() && !base.denom().is_one() => (base.recip(), -1),
        None => (base.clone(), 1),
    };
    let (root, k) = if root.numer().is_one() && !root.denom().is_one() {
        (root.recip(), -k)
    } else {
        (root, k)
    };
    let exponent = simplify::expand(&node::mul(vec![node::n(k), (**x).clone()]))
        .unwrap_or_else(|_| (**x).clone());
    let terms = match &exponent {
        Node::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let (whole, rest): (Vec<Node>, Vec<Node>) =
        terms.into_iter().partition(|t| t.as_num().is_some_and(BigRational::is_integer));
    let base = node::num(root);
    node::mul(vec![node::pow(base.clone(), node::add(whole)), node::pow(base, node::add(rest))])
}

/// Alle løsninger av `f = 0`, uten kontroll av definisjonsmengden.
pub(crate) fn zeros(f: &Node, var: &str, domain: Domain, depth: u32) -> Result<Roots> {
    if depth > MAX_DEPTH {
        return Err(CasError::CannotSolve);
    }
    if !f.depends_on(var) {
        return Ok(Roots { list: Vec::new(), all: simplify::is_zero(f) });
    }
    let (factors, all) = factor::numerator_factors(f)?;
    if all {
        return Ok(Roots { list: Vec::new(), all: true });
    }
    let mut list = Vec::new();
    // `a(x - b) = 0` har bare løsningen `b` når `a ≠ 0`.
    let mut outside = Vec::new();
    for p in factors {
        if p.depends_on(var) {
            let r = solve_factor(&p, var, domain, depth)?;
            if r.all {
                return Ok(r);
            }
            list.extend(r.list);
        } else if p.has_symbols() {
            outside.push(Constraint::NonZero(p));
        }
    }
    for root in &mut list {
        root.conditions.extend(outside.iter().cloned());
    }
    Ok(Roots::of(list))
}

pub(super) fn solve_factor(p: &Node, var: &str, domain: Domain, depth: u32) -> Result<Roots> {
    let (rat, gens) = mpoly::rational_form(p, true)?;
    let poly = rat.n;
    let active: Vec<usize> =
        poly.vars().into_iter().filter(|i| gens.list[*i].depends_on(var)).collect();
    if active.is_empty() {
        return Ok(Roots::default());
    }
    if let [v] = active.as_slice() {
        let coeffs: Vec<Node> = poly.coeffs(*v).iter().map(|c| c.to_node(&gens)).collect();
        let g = gens.list[*v].clone();
        if g == node::sym(var) {
            return Ok(Roots::of(polynomial(&coeffs, domain)?));
        }
        let mut list = Vec::new();
        for u in polynomial(&coeffs, Domain::Real)? {
            let mut r = invert(&g, &u.value, var, domain, depth + 1)?;
            for root in &mut r.list {
                if !u.exact && root.exact {
                    *root = match numeric::value(&root.sample()).and_then(Root::approximate) {
                        Some(a) => a,
                        None => continue,
                    };
                }
            }
            if r.all {
                return Ok(r);
            }
            list.extend(r.list);
        }
        return Ok(Roots::of(list));
    }
    if let Some(r) = radical(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = absolute(p, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = logarithms(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = sine_cosine(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = pythagorean(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    if let Some(r) = exponentials(&poly, &gens, &active, var, domain, depth)? {
        return Ok(r);
    }
    Err(CasError::CannotSolve)
}

pub(super) fn marked(mut r: Roots) -> Roots {
    for root in &mut r.list {
        root.check = true;
    }
    r
}

/// Krev `g ≥ 0` i hver rot, der `g` kan inneholde den ukjente.
pub(super) fn require_at_roots(r: &mut Roots, g: &Node, var: &str) {
    for root in &mut r.list {
        root.conditions.push(Constraint::NonNegative(g.subs(var, &root.value)));
    }
}

/// Isoler en rot og opphøy begge sider.
pub(super) fn radical(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    for &v in active {
        let Node::Pow(w, x) = &gens.list[v] else { continue };
        let Some(q) = x.as_num().filter(|r| r.numer().is_one()).and_then(|r| r.denom().to_u32())
        else {
            continue;
        };
        if q < 2 {
            continue;
        }
        let c = poly.coeffs(v);
        // Roten er ikke negativ, så den andre siden kan heller ikke være det (partallsrøtter).
        let mut side = None;
        let equation = if q == 2 {
            // p = A·√w + B  ⇒  A²·w = B²
            let mut a = Vec::new();
            let mut b = Vec::new();
            for (k, coefficient) in c.iter().enumerate() {
                let term = node::mul(vec![
                    coefficient.to_node(gens),
                    node::pow((**w).clone(), node::n((k / 2) as i64)),
                ]);
                if k % 2 == 0 { b.push(term) } else { a.push(term) }
            }
            let (a_sum, b_sum) = (node::add(a.clone()), node::add(b.clone()));
            side = Some(node::neg(node::mul(vec![a_sum, b_sum])));
            node::sub(
                node::mul(vec![node::pow(node::add(a), node::n(2)), (**w).clone()]),
                node::pow(node::add(b), node::n(2)),
            )
        } else if c.len() == 2 {
            if q % 2 == 0 {
                side = Some(node::neg(node::mul(vec![c[0].to_node(gens), c[1].to_node(gens)])));
            }
            let k = node::n(i64::from(q));
            node::sub(
                node::mul(vec![node::pow(c[1].to_node(gens), k.clone()), (**w).clone()]),
                node::pow(node::neg(c[0].to_node(gens)), k),
            )
        } else {
            continue;
        };
        let equation = simplify::expand(&equation)?;
        let mut roots = marked(zeros(&equation, var, domain, depth + 1)?);
        if let Some(side) = side {
            require_at_roots(&mut roots, &side, var);
        }
        return Ok(Some(roots));
    }
    Ok(None)
}

pub(super) fn absolute(
    p: &Node,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    for &v in active {
        let g = &gens.list[v];
        let Node::Func(name, args) = g else { continue };
        if name != "abs" || args.len() != 1 {
            continue;
        }
        let mut list = Vec::new();
        for w in [args[0].clone(), node::neg(args[0].clone())] {
            let replaced = p.replace(g, &w);
            let r = zeros(&replaced, var, domain, depth + 1)?;
            if r.all {
                return unsupported(msg!("cas.infinitelyManySolutions")).map(Some);
            }
            let mut r = marked(r);
            // |u| = w gjelder bare der w ≥ 0.
            require_at_roots(&mut r, &w, var);
            list.extend(r.list);
        }
        return Ok(Some(Roots::of(list)));
    }
    Ok(None)
}

/// `Σ kᵢ·ln(uᵢ) + c = 0` blir `Π uᵢ^kᵢ = e^(-c)`.
pub(super) fn logarithms(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    let mut base: Option<Node> = None;
    for &v in active {
        let found = match &gens.list[v] {
            Node::Func(n, a) if n == "ln" && a.len() == 1 => node::e(),
            Node::Func(n, a) if n == "lg" && a.len() == 1 => node::n(10),
            _ => return Ok(None),
        };
        if base.as_ref().is_some_and(|b| *b != found) {
            return Ok(None);
        }
        base = Some(found);
    }
    let Some(base) = base else { return Ok(None) };
    let mut coefficients = Vec::new();
    let mut constant = poly.clone();
    for &v in active {
        let c = poly.coeffs(v);
        let Some(k) = (c.len() == 2).then(|| c[1].as_constant()).flatten() else {
            return Ok(None);
        };
        constant = constant.sub(&c[1].mul(&MPoly::var(v, 1))?);
        coefficients.push((v, k));
    }
    let scale = coefficients.iter().fold(BigInt::one(), |l, (_, k)| l.lcm(k.denom()));
    let scale = BigRational::from_integer(scale);
    let mut left = Vec::new();
    for (v, k) in &coefficients {
        let Node::Func(_, args) = &gens.list[*v] else { return Ok(None) };
        left.push(node::pow(args[0].clone(), node::num(k * &scale)));
    }
    let right = node::pow(base, node::mul(vec![node::num(-scale), constant.to_node(gens)]));
    let equation = node::sub(node::mul(left), right);
    Ok(Some(marked(zeros(&equation, var, domain, depth + 1)?)))
}

/// `a·sin u + b·cos u = c` blir `tan u = -b/a` når `c = 0`, ellers `sin(u + φ) = c/√(a² + b²)`.
pub(super) fn sine_cosine(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    let [i, j] = active else { return Ok(None) };
    let find = |name: &str| {
        [*i, *j].into_iter().find_map(|v| match &gens.list[v] {
            Node::Func(n, a) if n == name && a.len() == 1 => Some((v, a[0].clone())),
            _ => None,
        })
    };
    let (Some((s, u)), Some((c, w))) = (find("sin"), find("cos")) else { return Ok(None) };
    if u != w || poly.degree(s) != 1 || poly.degree(c) != 1 {
        return Ok(None);
    }
    let split = poly.coeffs(s);
    if split[1].degree(c) != 0 {
        return Ok(None);
    }
    let rest = split[0].coeffs(c);
    let a = split[1].to_node(gens);
    let b = rest[1].to_node(gens);
    let d = rest[0].to_node(gens);
    if [&a, &b, &d].iter().any(|k| k.depends_on(var)) {
        return Ok(None);
    }
    if simplify::is_zero(&d) {
        let ratio = simplify(&node::neg(node::div(b, a)))?;
        let tan = Node::Func("tan".into(), vec![u]);
        return Ok(Some(invert(&tan, &ratio, var, domain, depth + 1)?));
    }
    let Some(direction) = sign(&a).filter(|s| *s != 0) else { return Ok(None) };
    if b.has_symbols() || d.has_symbols() {
        return Ok(None);
    }
    let turn = node::n(i64::from(direction));
    let a = simplify(&node::mul(vec![turn.clone(), a]))?;
    let b = simplify(&node::mul(vec![turn.clone(), b]))?;
    let d = node::mul(vec![turn, d]);
    let radius = node::sqrt(simplify(&simplify::expand(&node::add(vec![
        node::pow(a.clone(), node::n(2)),
        node::pow(b.clone(), node::n(2)),
    ]))?)?);
    let target = simplify(&node::neg(node::div(d, radius)))?;
    let phase = node::func1("atan", simplify(&node::div(b, a))?);
    let sine = Node::Func("sin".into(), vec![node::add(vec![u, phase])]);
    Ok(Some(invert(&sine, &target, var, domain, depth + 1)?))
}

/// Når `sin u` bare forekommer i partallspotenser, kan `sin² u` byttes med `1 − cos² u`
/// (og omvendt), så likningen blir et polynom i én funksjon.
pub(super) fn pythagorean(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    let [i, j] = active else { return Ok(None) };
    for (even, other) in [(*i, *j), (*j, *i)] {
        let (Node::Func(a, u), Node::Func(b, w)) = (&gens.list[even], &gens.list[other]) else {
            return Ok(None);
        };
        let pair = matches!((a.as_str(), b.as_str()), ("sin", "cos") | ("cos", "sin"));
        if !pair || u != w {
            return Ok(None);
        }
        let coefficients = poly.coeffs(even);
        if coefficients.iter().skip(1).step_by(2).any(|c| !c.is_zero()) {
            continue;
        }
        let square = node::sub(node::n(1), node::pow(gens.list[other].clone(), node::n(2)));
        let terms = coefficients
            .iter()
            .step_by(2)
            .enumerate()
            .map(|(k, c)| {
                node::mul(vec![c.to_node(gens), node::pow(square.clone(), node::n(k as i64))])
            })
            .collect();
        let rewritten = simplify::expand(&node::add(terms))?;
        return Ok(Some(zeros(&rewritten, var, domain, depth + 1)?));
    }
    Ok(None)
}

/// `tan u` skrives `sin u / cos u` når likningen også har `sin` eller `cos`, så den blir et
/// polynom i dem (`2 sin x = tan x`). Nevneren `cos u ≠ 0` ligger allerede i definisjonsmengden
/// til likningen slik den er skrevet.
pub(super) fn tangent_as_ratio(f: &Node) -> Node {
    let has = |names: &[&str]| {
        f.any(&|x| matches!(x, Node::Func(n, a) if a.len() == 1 && names.contains(&n.as_str())))
    };
    if !has(&["tan"]) || !has(&["sin", "cos"]) {
        return f.clone();
    }
    fn rewrite(f: &Node) -> Node {
        match f {
            Node::Func(n, a) if n == "tan" && a.len() == 1 => {
                let u = rewrite(&a[0]);
                node::div(node::func1("sin", u.clone()), node::func1("cos", u))
            }
            other => other.map(&mut rewrite),
        }
    }
    rewrite(f)
}

/// Skriv `sin 2u` og `cos 2u` med enkle vinkler når `u` også forekommer.
pub(super) fn double_angles(f: &Node) -> Node {
    fn angles(f: &Node, out: &mut Vec<(String, Node)>) {
        if let Node::Func(name, args) = f
            && matches!(name.as_str(), "sin" | "cos")
            && args.len() == 1
        {
            out.push((name.clone(), args[0].clone()));
        }
        for c in f.children() {
            angles(c, out);
        }
    }
    let mut list = Vec::new();
    angles(f, &mut list);
    let mut out = f.clone();
    for (name, v) in &list {
        let half = list.iter().find(|(_, w)| {
            let twice = node::mul(vec![node::n(2), w.clone()]);
            v.has_symbols() && simplify::is_zero(&node::sub(v.clone(), twice))
        });
        let Some((_, w)) = half else { continue };
        let has = |n: &str| list.iter().any(|(m, a)| m == n && a == w);
        let sine = || node::func1("sin", w.clone());
        let cosine = || node::func1("cos", w.clone());
        let square = |g: Node, k: i64| node::mul(vec![node::n(k), node::pow(g, node::n(2))]);
        let value = if name == "sin" {
            node::mul(vec![node::n(2), sine(), cosine()])
        } else if has("cos") {
            node::add(vec![square(cosine(), 2), node::n(-1)])
        } else {
            node::add(vec![node::n(1), square(sine(), -2)])
        };
        out = out.replace(&Node::Func(name.clone(), vec![v.clone()]), &value);
    }
    out
}

/// To ledd med eksponentialfunksjoner: ta logaritmen av begge sider.
pub(super) fn exponentials(
    poly: &MPoly,
    gens: &Gens,
    active: &[usize],
    var: &str,
    domain: Domain,
    depth: u32,
) -> Result<Option<Roots>> {
    let exponential = |v: usize| {
        matches!(&gens.list[v], Node::Pow(b, _)
            if !b.depends_on(var) && sign(b).is_none_or(|s| s > 0))
    };
    if poly.0.len() != 2 || !active.iter().all(|v| exponential(*v)) {
        return Ok(None);
    }
    let mut sides = Vec::new();
    for (m, c) in &poly.0 {
        let mut coefficient = vec![node::num(c.clone())];
        let mut log = Vec::new();
        for (i, k) in m.iter().enumerate().filter(|(_, k)| **k > 0) {
            let k = node::n(i64::from(*k));
            match &gens.list[i] {
                Node::Pow(b, x) if active.contains(&i) => {
                    log.push(node::mul(vec![k, (**x).clone(), node::ln((**b).clone())]));
                }
                g => coefficient.push(node::pow(g.clone(), k)),
            }
        }
        sides.push((node::mul(coefficient), node::add(log)));
    }
    let ratio = node::neg(node::div(sides[1].0.clone(), sides[0].0.clone()));
    let ratio = simplify(&ratio)?;
    match sign(&ratio) {
        Some(1) => {}
        Some(_) => return Ok(Some(Roots::default())),
        None => return Ok(None),
    }
    let equation = node::add(vec![
        sides[0].1.clone(),
        node::neg(sides[1].1.clone()),
        node::neg(node::ln(ratio)),
    ]);
    Ok(Some(zeros(&simplify::expand(&equation)?, var, domain, depth + 1)?))
}

/// `log_b(c)` når `c` er et produkt av brøktall og røtter med rasjonal logaritme.
pub(super) fn exact_log(base: &BigRational, c: &Node) -> Option<BigRational> {
    match c {
        Node::Num(r) => arith::exact_log(base, r),
        Node::Pow(b, x) => Some(arith::exact_log(base, b.as_num()?)? * x.as_num()?),
        Node::Mul(f) => f.iter().try_fold(BigRational::from_integer(0.into()), |sum, g| {
            Some(sum + exact_log(base, g)?)
        }),
        _ => None,
    }
}
