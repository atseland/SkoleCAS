//! Utregningen: definisjonene settes inn, og kommandoene regnes ut.

use super::*;

pub(super) struct Evaluator<'a> {
    pub(super) lookup: &'a dyn Lookup,
    /// Definisjoner satt inn så langt; stopper eksponentiell vekst.
    pub(super) expansions: usize,
    /// Leddene i følgene som er regnet ut.
    pub(super) sequences: Tables,
    /// Ulikheter fra definisjonsmengdene til funksjonene som er satt inn med argumenter som ikke
    /// kan avgjøres ennå (`f(x)` i `Løs(f(x) = 16)`). Kommandoen som bruker uttrykket, tar dem med.
    pub(super) restrictions: Vec<Expr>,
    /// Spørres det etter punktene på en graf, legges svaret på `Nullpunkt`/`Ekstremalpunkt` her.
    pub(super) graph: Option<GraphQuery>,
}

/// Et spørsmål om punkter på en graf: svaret står her når kommandoen er regnet ut.
pub(super) struct GraphQuery {
    pub(super) at: cas::Where,
    pub(super) answer: Option<cas::GraphPoints>,
}

/// Kommandoene som skal holde seg innenfor definisjonsmengdene til funksjonene i første argument.
fn respects_domain(name: &str) -> bool {
    matches!(
        cas::command_op(name),
        Some(
            CasOp::Solve
                | CasOp::ComplexSolve
                | CasOp::Roots
                | CasOp::Extremum
                | CasOp::LocalMaximum
                | CasOp::LocalMinimum
                | CasOp::StationaryInflection
                | CasOp::Inflection
                | CasOp::Tangent
        )
    )
}

/// Ulikhetene i `parts` som én betingelse.
fn all_of(parts: Vec<Expr>) -> Option<Expr> {
    parts.into_iter().reduce(|a, b| Expr::binary(BinaryOp::And, a, b))
}

impl Evaluator<'_> {
    /// Funksjonen `name` settes inn med argumentet `argument`: ligger det utenfor
    /// definisjonsmengden `domain` (ulikheter om parameteren), er det en feil. Kan det ikke
    /// avgjøres ennå, huskes betingelsen for kommandoen funksjonen står i.
    fn within(
        &mut self,
        name: &str,
        param: &str,
        domain: &Expr,
        argument: &Expr,
    ) -> Result<(), Message> {
        let condition = substitute(domain, &[(param.to_owned(), argument.clone())]);
        match cas::decide(&condition) {
            Some(true) => {}
            Some(false) => {
                return Err(msg!(
                    "fn.outsideDomain",
                    name = name,
                    value = skolecas_expr::to_text(argument),
                    domain = skolecas_expr::domain::text(domain)
                ));
            }
            None => self.restrictions.push(condition),
        }
        Ok(())
    }

    /// Biten av en delt forskrift som gjelder for argumentet: den første der betingelsen holder.
    /// Ligger argumentet utenfor alle bitene, er det `fn.outsideDomain`. Kan det ikke avgjøres
    /// (argumentet har en ukjent), støttes det ikke ennå.
    #[expect(
        clippy::too_many_arguments,
        reason = "forskriften, argumentet og tilstanden til gjennomgangen går inn hver for seg"
    )]
    fn chosen_piece<'p>(
        &mut self,
        name: &str,
        params: &[String],
        pieces: &'p [Piece],
        walked: &[Expr],
        inner: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<&'p Piece, Message> {
        let mut decided_all = true;
        for piece in pieces {
            let Some(condition) = &piece.condition else {
                return Err(msg!("fn.piecewiseUnsupported", name = name));
            };
            let condition = self.walk(condition, inner, keep, depth + 1)?;
            let condition = substitute(&condition, &[(params[0].clone(), walked[0].clone())]);
            match cas::decide(&condition) {
                Some(true) => return Ok(piece),
                Some(false) => {}
                None => decided_all = false,
            }
        }
        if !decided_all {
            return Err(msg!("fn.piecewiseUnsupported", name = name));
        }
        let domain: Vec<String> = pieces
            .iter()
            .filter_map(|p| p.condition.as_ref().map(skolecas_expr::domain::text))
            .collect();
        Err(msg!(
            "fn.outsideDomain",
            name = name,
            value = skolecas_expr::to_text(&walked[0]),
            domain = domain.join("; ")
        ))
    }

    pub(super) fn binding(&mut self, name: &str, depth: u32) -> Result<Option<Binding>, Message> {
        let found = self.lookup.binding(name);
        if found.is_some() {
            self.expansions += 1;
            if depth >= MAX_DEPTH || self.expansions > MAX_NODES {
                return Err(too_large());
            }
        }
        Ok(found)
    }

    /// Den deriverte funksjonen bak `f'`, med definisjonene satt inn.
    fn derivative(
        &mut self,
        name: &str,
        keep: &Names,
        depth: u32,
    ) -> Result<Option<(String, Expr)>, Message> {
        let Some((mut params, body, order)) = derived_function(name, self.lookup) else {
            return Ok(None);
        };
        self.expansions += 1;
        if depth >= MAX_DEPTH || self.expansions > MAX_NODES {
            return Err(too_large());
        }
        let param = params.remove(0);
        let body = self.walk(&body, &Names::from([param.clone()]), keep, depth + 1)?;
        let result = cas::derivative(&body, &param, order).map_err(|e| e.message())?;
        Ok(Some((param, result)))
    }

    /// Sett inn definisjonene og regn ut kommandoene. `bound` er variablene til en funksjon,
    /// `keep` variablene til en omsluttende kommando.
    pub(super) fn walk(
        &mut self,
        expr: &Expr,
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        let out = match expr {
            Expr::Symbol(name) if !bound.contains(name) && !keep.contains(name) => {
                if let Some((_, body)) = self.derivative(name, keep, depth)? {
                    body
                } else {
                    match self.binding(name, depth)? {
                        None => expr.clone(),
                        Some(Binding::Value(v)) => self.walk(&v, &Names::new(), keep, depth + 1)?,
                        Some(Binding::Function { params, pieces }) => {
                            let [piece] = pieces.as_slice() else {
                                return Err(msg!("fn.piecewiseUnsupported", name = name));
                            };
                            let inner = params.into_iter().collect();
                            self.walk(&piece.value, &inner, keep, depth + 1)?
                        }
                        // `a` alene er ikke et ledd; bare `a(k)` regnes ut.
                        Some(Binding::Sequence(_)) => expr.clone(),
                        Some(Binding::Unusable) => return Err(unusable(name)),
                    }
                }
            }
            Expr::Call { name, args } => self.call(name, args, bound, keep, depth)?,
            Expr::Assign { params: Some(params), .. } => {
                let mut inner = bound.clone();
                inner.extend(params.iter().cloned());
                expr.try_map_children(|e| self.walk(e, &inner, keep, depth))?
            }
            other => other.try_map_children(|e| self.walk(e, bound, keep, depth))?,
        };
        if size(&out) > MAX_NODES {
            return Err(too_large());
        }
        Ok(out)
    }

    fn call(
        &mut self,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        match reading(name, args, self.lookup) {
            Some(Reading::List(op)) => return self.list(op, name, args, bound, keep, depth),
            Some(Reading::Regression(command)) => {
                return self.regression(command, args, bound, keep, depth);
            }
            Some(Reading::Series(kind)) if self.lookup.binding(name).is_none() => {
                return self.series(kind, name, args, bound, keep, depth);
            }
            Some(Reading::Command(kind)) if self.lookup.binding(name).is_none() => {
                return self.command(kind, name, args, bound, keep, depth);
            }
            _ => {}
        }
        if let Some(value) = self.lookup.hook(name, args) {
            return Ok(value);
        }
        let walked =
            args.iter().map(|a| self.walk(a, bound, keep, depth)).collect::<Result<Vec<_>, _>>()?;
        // Vinkel mellom tallpar regnes i radianer, så gradmodus må kunne omregne den.
        if self.lookup.binding(name).is_none()
            && vectors::is_literal_angle(name, args)
            && let Some(out) = vectors::literal_angle(&walked)
        {
            return simplified(&out);
        }
        // `y(0)` i en betingelse er den ukjente, ikke noe dokumentet har definert.
        if keep.contains(name) {
            return Ok(Expr::call(name, walked));
        }
        if !is_builtin_function(name) {
            if let [argument] = walked.as_slice()
                && let Some((param, body)) = self.derivative(name, keep, depth)?
            {
                return Ok(substitute(&body, &[(param, argument.clone())]));
            }
            match self.binding(name, depth)? {
                Some(Binding::Function { params, pieces }) => {
                    if params.len() != walked.len() {
                        return Err(msg!("arity", name = name));
                    }
                    let inner = params.iter().cloned().collect();
                    let piece = if let [only] = pieces.as_slice() {
                        if let Some(domain) = &only.condition {
                            let domain = self.walk(domain, &inner, keep, depth + 1)?;
                            self.within(name, &params[0], &domain, &walked[0])?;
                        }
                        only
                    } else {
                        self.chosen_piece(name, &params, &pieces, &walked, &inner, keep, depth)?
                    };
                    let body = self.walk(&piece.value, &inner, keep, depth + 1)?;
                    let values: Vec<(String, Expr)> = params.into_iter().zip(walked).collect();
                    let out = substitute(&body, &values);
                    // Et ledd `a(n)` i funksjonen kan først regnes ut når `n` har fått en verdi.
                    if self.has_sequence_call(&out) {
                        return self.walk(&out, bound, keep, depth + 1);
                    }
                    return Ok(out);
                }
                Some(Binding::Sequence(sequence)) => {
                    return self.sequence_call(name, &sequence, walked, depth);
                }
                Some(_) => return Err(msg!("fn.notFunction", name = name)),
                None => {}
            }
        }
        Ok(Expr::call(name, walked))
    }

    fn command(
        &mut self,
        kind: Family,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        cas::computed_scope(|| self.run_command(kind, name, args, bound, keep, depth))
    }

    fn run_command(
        &mut self,
        kind: Family,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        if kind == Family::Ode {
            return self.ode(args, bound, keep, depth);
        }
        let mut inner = keep.clone();
        let view = command_view(kind, args);
        let view: &[Expr] = &view;
        inner.extend(command_variables(kind, view, self.lookup));
        let mut ready = Vec::with_capacity(args.len());
        for (index, a) in args.iter().enumerate() {
            if let Some(items) = a.as_options() {
                let walked = items
                    .iter()
                    .map(|item| self.walk(item, bound, &inner, depth))
                    .collect::<Result<Vec<_>, _>>()?;
                ready.push(Expr::options(walked));
                continue;
            }
            let outer = std::mem::take(&mut self.restrictions);
            // En funksjon gitt ved navn sendes med parameteren sin, så motoren kjenner variabelen.
            let function = match a {
                // `Tangent` skiller punktet fra funksjonen på de frie variablene, så den får bare
                // uttrykket.
                Expr::Symbol(s)
                    if kind != Family::Tangent && !bound.contains(s) && !inner.contains(s) =>
                {
                    if self.graph.is_none() && self.is_piecewise(s) {
                        let param = self.piecewise_parameter(s, depth)?;
                        let pieces = self.function_pieces(s, &param, &inner, depth)?;
                        Some((s.clone(), vec![param], pieces))
                    } else {
                        match self.derivative(s, &inner, depth)? {
                            Some((param, body)) => {
                                Some((s.clone(), vec![param], vec![Piece::plain(body)]))
                            }
                            None => match self.binding(s, depth)? {
                                Some(Binding::Function { params, pieces }) => {
                                    let own = params.iter().cloned().collect();
                                    let mut walked = Vec::with_capacity(pieces.len());
                                    for piece in pieces {
                                        let body =
                                            self.walk(&piece.value, &own, &inner, depth + 1)?;
                                        let domain = piece
                                            .condition
                                            .map(|d| self.walk(&d, &own, &inner, depth + 1))
                                            .transpose()?;
                                        walked.push(Piece::new(body, domain));
                                    }
                                    Some((s.clone(), params, walked))
                                }
                                _ => None,
                            },
                        }
                    }
                }
                _ => None,
            };
            let lifted = if function.is_none() && index == 0 && self.graph.is_none() {
                self.lift(a, bound, &inner, depth)?
            } else {
                None
            };
            let mut item = match function {
                Some((name, params, pieces)) => Expr::Assign { name, params: Some(params), pieces },
                None if lifted.is_some() => {
                    let lifted = lifted.unwrap_or_else(|| unreachable!());
                    Expr::Assign {
                        name: String::new(),
                        params: Some(vec![lifted.var]),
                        pieces: lifted.pieces,
                    }
                }
                None if kind == Family::Derivative && is_integral_of_variable(a) => {
                    self.unevaluated_integral(a, bound, &inner, depth)?
                }
                None => self.walk(a, bound, &inner, depth)?,
            };
            // Funksjonene som står i argumentet har sine definisjonsmengder med inn i kommandoen.
            let found = std::mem::replace(&mut self.restrictions, outer);
            if index == 0 && respects_domain(name) {
                item = self.restricted(item, found);
            }
            ready.push(item);
        }
        if let Some(Expr::Assign { pieces, .. }) = ready.first()
            && pieces.len() > 1
            && self.graph.is_none()
        {
            return cas::computed_scope(|| self.piecewise_command(name, &ready));
        }
        if let Some(query) = &mut self.graph
            && matches!(cas::command_op(name), Some(CasOp::Roots | CasOp::Extremum))
        {
            let points = cas::eval_graph(name, &ready, query.at).map_err(|e| e.message())?;
            query.answer = Some(points);
            return Ok(Expr::List(Vec::new()));
        }
        let result = cas::eval_command(name, &ready, cas::Mode::Exact).map_err(|e| e.message())?;
        Ok(match result {
            Expr::Assign { params: Some(_), mut pieces, .. } if pieces.len() == 1 => {
                pieces.remove(0).value
            }
            other => other,
        })
    }

    /// Funksjonen eller likningen `item` med ulikhetene `found` fra funksjonene som er satt inn i
    /// den. Står den med én variabel, blir den `variabel ↦ item` med ulikhetene som definisjonsmengde,
    /// i samme form som en funksjon gitt ved navn; ellers følger ikke mengden med.
    fn restricted(&self, item: Expr, found: Vec<Expr>) -> Expr {
        let Some(extra) = all_of(found) else { return item };
        match item {
            Expr::Assign { name, params: Some(params), pieces } if pieces.len() > 1 => {
                let pieces = pieces
                    .into_iter()
                    .map(|p| {
                        let condition = match p.condition {
                            Some(own) => Expr::binary(BinaryOp::And, own, extra.clone()),
                            None => extra.clone(),
                        };
                        Piece::new(p.value, Some(condition))
                    })
                    .collect();
                Expr::Assign { name, params: Some(params), pieces }
            }
            Expr::Assign { name, params: Some(params), mut pieces } if pieces.len() == 1 => {
                let piece = pieces.remove(0);
                let condition = match piece.condition {
                    Some(own) => Expr::binary(BinaryOp::And, own, extra),
                    None => extra,
                };
                Expr::Assign {
                    name,
                    params: Some(params),
                    pieces: vec![Piece::new(piece.value, Some(condition))],
                }
            }
            other => {
                let free = other.free_symbols();
                let mut free = free.into_iter();
                match (free.next(), free.next()) {
                    (Some(var), None) => Expr::Assign {
                        name: String::new(),
                        params: Some(vec![var]),
                        pieces: vec![Piece::new(other, Some(extra))],
                    },
                    _ => other,
                }
            }
        }
    }

    /// `Integral(f; t, a, b)` med definisjonene satt inn, men uten å regnes ut: `Deriver` av et
    /// integral med variabel grense bruker analysens fundamentalteorem, og integranden trenger
    /// ikke ha en antiderivert.
    fn unevaluated_integral(
        &mut self,
        integral: &Expr,
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        let Expr::Call { name, args } = integral else {
            return self.walk(integral, bound, keep, depth);
        };
        let mut inside = keep.clone();
        inside.extend(command_variables(Family::Integral, args, self.lookup));
        let walked = args
            .iter()
            .enumerate()
            .map(|(i, a)| self.walk(a, bound, if i < 2 { &inside } else { keep }, depth))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Expr::call(name.clone(), walked))
    }

    /// Differensiallikningen med dokumentets verdier satt inn for parametrene.
    fn ode(
        &mut self,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        let mut inner = keep.clone();
        inner.extend(command_variables(Family::Ode, args, self.lookup));
        // En likning skrevet øverst i argumentet kan være lest som en tilordning.
        let ready = self.walk_all(args, bound, &inner, depth)?;
        cas::solve_ode(&ready).map_err(|e| e.message())
    }

    /// Argumentene til en regresjon med innsatte navn, valgene etter semikolon som egen gruppe.
    /// I en egen modell settes ingen navn inn i modellen: de er variabelen og konstantene.
    fn walk_regression(
        &mut self,
        model: fit::Model,
        args: &[Expr],
        keep: &Names,
        depth: u32,
    ) -> Result<Vec<Expr>, Message> {
        if model == fit::Model::Custom {
            let (data, written) = fit::custom_parts(args)?;
            let mut walked = self.walk_all(data, &Names::new(), keep, depth)?;
            let own: Names = written.free_symbols().into_iter().collect();
            walked.push(Expr::options(vec![self.walk(written, &own, keep, depth)?]));
            return Ok(walked);
        }
        let (main, options) = Expr::call_groups("", args);
        let mut walked = self.walk_all(main, &Names::new(), keep, depth)?;
        if let Some(options) = options {
            walked.push(Expr::options(self.walk_all(options, &Names::new(), keep, depth)?));
        }
        Ok(walked)
    }

    fn walk_all(
        &mut self,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Vec<Expr>, Message> {
        args.iter().map(|a| self.walk(a, bound, keep, depth)).collect()
    }

    fn list(
        &mut self,
        op: lists::Op,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        let walked = if op == lists::Op::Filter {
            // Variabelen i vilkåret settes inn ledd for ledd, ikke fra definisjonene.
            let mut inner = keep.clone();
            inner.extend(lists::bound_in_filter(args, self.lookup));
            let mut out = vec![
                self.walk(&args[0], bound, keep, depth)?,
                self.walk(&args[1], bound, &inner, depth)?,
            ];
            out.extend(args.get(2).cloned());
            out
        } else {
            self.walk_all(args, bound, keep, depth)?
        };
        lists::apply(op, name, &walked)
    }

    fn regression(
        &mut self,
        command: fit::Command,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        let var = bound.iter().next().cloned().unwrap_or_else(|| "x".to_owned());
        let fit::Command::RSquared = command else {
            let fit::Command::Fit(model) = command else { unreachable!() };
            let walked = self.walk_regression(model, args, keep, depth)?;
            return fit::expression(model, &walked, &var);
        };
        // `Forklaringsgrad(f)` eller `Forklaringsgrad(RegLin(l))`: dataene står i regresjonen.
        let (data, function) = match args {
            [model] => {
                let written = match model {
                    Expr::Symbol(f) => self.lookup.definition(f),
                    other => Some(other.clone()),
                };
                let call = written.map(|e| match e.assigned_value() {
                    Some(value) => value.clone(),
                    None => e,
                });
                let Some(Expr::Call { name, args }) = &call else {
                    return Err(msg!("fit.input"));
                };
                let Some(fit::Command::Fit(kind)) = fit::claims(name, args, self.lookup) else {
                    return Err(msg!("fit.input"));
                };
                let walked = self.walk_regression(kind, args, keep, depth)?;
                (fit::points(kind, &walked)?.0, model.clone())
            }
            [data @ .., function] => {
                let walked = self.walk_all(data, &Names::new(), keep, depth)?;
                (fit::data(&walked)?, function.clone())
            }
            [] => return Err(msg!("fit.input")),
        };
        let (var, body) = match &function {
            Expr::Symbol(f) => match self.binding(f, depth)? {
                Some(Binding::Function { params, pieces }) if params.len() == 1 => {
                    let [piece] = pieces.as_slice() else {
                        return Err(msg!("fn.piecewiseUnsupported", name = f));
                    };
                    let var = params[0].clone();
                    let inner = Names::from([var.clone()]);
                    (var, self.walk(&piece.value, &inner, keep, depth + 1)?)
                }
                _ => return Err(msg!("fn.notOneVariable", name = f)),
            },
            other => {
                let x = Names::from(["x".to_owned()]);
                ("x".to_owned(), self.walk(other, &x, keep, depth)?)
            }
        };
        let value = fit::r_squared(&data, &body, &var)?;
        number(value)
    }

    fn series(
        &mut self,
        kind: Series,
        name: &str,
        args: &[Expr],
        bound: &Names,
        keep: &Names,
        depth: u32,
    ) -> Result<Expr, Message> {
        let flat = series_flat(kind, args);
        let args: &[Expr] = &flat;
        let Some((var, body)) = series_body(args) else {
            return Err(msg!("fn.secondVariable", name = name));
        };
        let mut inner = keep.clone();
        inner.insert(var.clone());
        let limits = args[2..]
            .iter()
            .map(|a| self.walk(a, bound, keep, depth))
            .collect::<Result<Vec<_>, _>>()?;
        let numbers: Option<Vec<f64>> =
            limits.iter().map(|e| eval_f64(e, &EmptyEnv).ok().filter(|v| v.is_finite())).collect();
        // Lukkede former når leddene ikke kan telles opp.
        let countable = numbers
            .as_ref()
            .is_some_and(|n| (n[1] - n[0]) / n.get(2).copied().unwrap_or(1.0) < MAX_TERMS);
        if kind == Series::Sum && args.len() == 4 && !countable {
            let term = self.walk(&body, bound, &inner, depth)?;
            if let Ok(closed) = cas::sum(&term, &Expr::symbol(var.clone()), &limits[0], &limits[1])
            {
                return Ok(closed);
            }
        }
        // En divergent rekke skal gi feilmelding, ikke bli
        // stående uregnet.
        let infinite = limits.iter().any(|l| matches!(l, Expr::Constant(Constant::Infinity)));
        if kind == Series::Sum && args.len() == 4 && infinite {
            let term = self.walk(&body, bound, &inner, depth)?;
            return cas::sum(&term, &Expr::symbol(var), &limits[0], &limits[1])
                .map_err(|e| e.message());
        }
        let Some(numbers) = numbers else {
            // Ukjente grenser: la uttrykket stå.
            let body = self.walk(&body, bound, &inner, depth)?;
            let mut options = vec![Expr::symbol(var)];
            options.extend(limits);
            return Ok(match kind {
                Series::Sequence => {
                    let mut out = vec![body];
                    out.extend(options);
                    Expr::call(name, out)
                }
                _ => Expr::call(name, vec![body, Expr::options(options)]),
            });
        };
        let (from, to) = (numbers[0], numbers[1]);
        let step = numbers.get(2).copied().unwrap_or(1.0);
        if kind != Series::Sequence && (from.fract() != 0.0 || to.fract() != 0.0) {
            return Err(msg!("fn.integerBounds", name = name));
        }
        if step == 0.0 {
            return Err(msg!("list.zeroStep"));
        }
        let count = ((to - from) / step + 1e-9).floor() + 1.0;
        if count > MAX_TERMS {
            return Err(too_large());
        }
        let count = count.max(0.0) as usize;
        let mut terms = Vec::with_capacity(count);
        let mut total = 0;
        for k in 0..count {
            let at = number(from + step * k as f64)?;
            let term = substitute(&body, &[(var.clone(), at)]);
            let mut term = self.walk(&term, bound, keep, depth)?;
            // Brukerens valg 2026-12-07: leddene i en sum med desimaltall regnes som desimaltall.
            // Eksakt blir summen av mange ledd med `e^(-0.4k)` en brøk uten ende.
            if term.free_symbols().is_empty() && cas::has_decimal(&term) {
                term = cas::decimalize(&term, 15).map_err(|e| e.message())?;
            }
            total += size(&term);
            if total > 4 * MAX_NODES {
                return Err(too_large());
            }
            terms.push(term);
        }
        // Leddene settes sammen av den felles regnemåten for `Sum` og `Produkt`.
        let reduced = match kind {
            Series::Sequence => return cas::simplify(&Expr::List(terms)).map_err(|e| e.message()),
            Series::Sum => cas::reduce(lists::Op::Sum, &terms, &[]),
            Series::Product => cas::reduce(lists::Op::Product, &terms, &[]),
        };
        reduced.map_err(|e| e.message())
    }
}

/// `Integral(f; t, a, b)` med en variabel som andre argument.
fn is_integral_of_variable(e: &Expr) -> bool {
    matches!(e, Expr::Call { name, args }
        if args.len() == 4
            && matches!(args[1], Expr::Symbol(_))
            && cas::command_op(name) == Some(skolecas_expr::commands::CasOp::Integral))
}
