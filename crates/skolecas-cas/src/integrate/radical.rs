//! `sqrt(g)` der `g` er kvadratet av en rasjonal funksjon blir `abs(h)`. Det gjør buelengde og
//! rotasjonsflater eksakte når `1 + f'(x)^2` er et fullstendig kvadrat. Fortegnet på `h` avgjøres
//! senere av `abs::split` (bestemt integral); uten kjent fortegn blir `abs(h)` stående.

use super::*;
use crate::mpoly::{self, Gens};

/// `h` slik at `g = h^2`, med `h` som brøk av polynomer. `None` når `g` ikke er et fullstendig
/// kvadrat av en rasjonal funksjon.
fn root_of(g: &Node) -> Option<Node> {
    let mut gens = Gens::new(false);
    gens.seed(g);
    let rat = mpoly::to_rat(g, &mut gens).ok()?.cancel().ok()?;
    let n = rat.n.sqrt()?;
    let d = rat.d.sqrt()?;
    Some(node::mul(vec![n.to_node(&gens), node::pow(d.to_node(&gens), node::n(-1))]))
}

/// `f` med hvert `sqrt(g)` der `g` avhenger av `x` og er et fullstendig kvadrat erstattet med
/// `abs(h)`. `None` når ingenting ble endret.
pub(super) fn square_roots(f: &Node, x: &str) -> Option<Node> {
    fn walk(f: &Node, x: &str, changed: &mut bool) -> Node {
        let f = f.map(&mut |c| walk(c, x, changed));
        if let Node::Pow(b, e) = &f
            && **e == node::ratio(1, 2)
            && b.depends_on(x)
            && !matches!(**b, Node::Num(_))
            && b.size() <= 200
            && let Some(h) = root_of(b)
        {
            *changed = true;
            return func1("abs", h);
        }
        f
    }
    let mut changed = false;
    let out = walk(f, x, &mut changed);
    changed.then_some(out)
}
