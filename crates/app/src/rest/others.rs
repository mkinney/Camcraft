//! The places of the program ahead where an operation itself is not cut (#9280).
//!
//! A pattern folder can cut on more than one block. So a place where only an operation ahead of another folder cuts shows that a
//! block can stand there. That is so for an operation with copies of its own, and for one that is cut at its own place only.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::{EntityViewGet, World};

use super::across::{Chain, chain_of};
use super::ahead::Ahead;
use super::copies::{Placing, V, near, turned, turns_after};
use crate::stock_sim::CarryTurn;

/// `a` is in the program with a path, so a block can stand at each of its places. `Ahead::cut` is less: it is false too for a tool that
/// gets no credit for what it cut (`credit::of`: a T-slot cutter), and for an operation whose copy 1 is off (#9101).
pub(super) fn shows(world: &World, a: &Ahead) -> bool {
    let posted = || {
        let e = crate::model::find_by_name(world, &a.name)?;
        crate::model::operation_of(world, &e).filter(|op| !op.suppressed)?;
        e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| !t.path.moves.is_empty())
    };
    a.cut || posted().unwrap_or(false)
}

/// Where the operations ahead of the other folders are, in the frame of the operation: those that `takes` accepts. With each place,
/// is it one of the first setup? No part is narrower there than the uncut block.
pub(super) fn cut_ahead(p: &Placing, chain: &Chain, turns: &[Vec<CarryTurn>], takes: impl Fn(&Ahead) -> bool) -> Vec<(V, bool)> {
    let ops = chain.segments.iter().zip(turns).enumerate().flat_map(|(i, (s, t))| s.ops.iter().map(move |a| (a, t, i == 0)));
    ops.filter(|(a, ..)| takes(a) && !p.with(a)).flat_map(|(a, t, first)| p.places(a).into_iter().map(move |v| (turned(t, v), first))).collect()
}

/// The places of [`cut_ahead`] where `name` is not cut itself.
///
/// # Errors
/// As [`chain_of`].
pub(crate) fn places_of_others(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<V>, String> {
    let p = Placing::of_each(world, name);
    if p.no_others() {
        return Ok(Vec::new());
    }
    let chain = chain_of(world, name, setup, false)?;
    let mut out: Vec<V> = cut_ahead(&p, &chain, &turns_after(&chain), |a| shows(world, a)).into_iter().map(|(v, _)| v).collect();
    out.retain(|v| !near(*v, [0.0; 3]) && !p.own.iter().any(|(_, c)| near(*c, *v)));
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| near(*a, *b));
    Ok(out)
}
