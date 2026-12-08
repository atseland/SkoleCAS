//! Forklaringen under svaret på en likning: hva en tom løsningsmengde betyr, og om en likning bare
//! er regnet ut uten å bli løst. Meldingene er koder som andre feil og beskjeder.

use skolecas_expr::commands::{self, CasOp, Op};
use skolecas_expr::{Expr, Message, msg};

use crate::{CasMode, ValueDto};

/// Lengste tekst for de komplekse løsningene i selve beskjeden.
const LENGTH: usize = 60;

/// Beskjeden under et tomt svar på `Løs`, `KLøs` eller `NLøs`. `complex` regner ut det komplekse
/// spørsmålet den får, og kalles bare når de reelle løsningene er tomme.
pub(crate) fn empty_solution(
    question: &Expr,
    answer: &Expr,
    complex: impl FnOnce(Expr) -> Option<Expr>,
) -> Option<Message> {
    // `L := Løs(…)` er det samme spørsmålet.
    let question = match question {
        Expr::Assign { params: None, pieces, .. } => &pieces[0].value,
        other => other,
    };
    let answer = match answer {
        Expr::Assign { pieces, .. } => &pieces[0].value,
        other => other,
    };
    if !matches!(answer, Expr::List(items) if items.is_empty()) {
        return None;
    }
    let Expr::Call { name, args } = question else { return None };
    match skolecas_cas::command_op(name)? {
        CasOp::Solve => {
            let asked = commands::norwegian(Op::Cas(CasOp::ComplexSolve));
            let found = complex(Expr::call(asked, args.clone()));
            Some(match found {
                Some(found @ Expr::List(_)) if !matches!(&found, Expr::List(v) if v.is_empty()) => {
                    let solutions = crate::cas_engine::shown(&found);
                    if solutions.text.chars().count() > LENGTH {
                        msg!("solve.noRealUseComplex")
                    } else {
                        msg!("solve.noRealComplex", solutions = math(solutions))
                    }
                }
                _ => msg!("solve.noReal"),
            })
        }
        CasOp::ComplexSolve => Some(msg!("solve.none")),
        // Et numerisk søk kan ikke love mer enn at det ikke fant noe.
        CasOp::NumericSolve => Some(msg!("solve.noneFound")),
        _ => None,
    }
}

/// Et uttrykk inne i en beskjed. Teksten er reserven; grensesnittet setter `latex` som formel,
/// slik svar settes.
fn math(value: ValueDto) -> Message {
    msg!("math.value", text = value.text).with("latex", value.latex)
}

/// Er raden en likning som er regnet ut uten å bli løst? Grensesnittet merker den «Likning».
pub(crate) fn unsolved(mode: CasMode, typed: &Expr) -> bool {
    let computed = matches!(mode, CasMode::Exact | CasMode::Numeric | CasMode::Keep);
    computed && matches!(typed, Expr::Equation { .. }) && !typed.free_symbols().is_empty()
}
