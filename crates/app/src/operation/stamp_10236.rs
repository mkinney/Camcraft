//! The scoped salt of #10236: first-level pass restarts, crossing hops, and
//! axial plunges of 3D roughing ladders now read the setup `stock_top` via
//! `Pocket3DParams::stock_ceiling` even when no rapid enters the stock. A
//! cache made before can contain an un-ramped plunge straight into overstanding
//! stock (and pass verify cleanly), so it reads Stale once for `Pocket3D` and
//! `MultiAxisRough` when the stock stands above resolved `top_z`. Operations
//! whose `top_z` is already at or above stock top (including `top_of_stock`
//! catalog examples), `RotaryOffset`, and all other kinds keep their prior
//! stamp unchanged.
//!
//! Provenance: our own staleness design (`stamp`, the `#3704` law, the
//! `#9360` / `#10002` pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Whether #10236 can change this operation's path: `Pocket3D` or
/// `MultiAxisRough` with setup stock standing above resolved `top_z`.
pub(super) fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if !matches!(params, OpParams::Pocket3D { .. } | OpParams::MultiAxisRough { .. }) {
        return false;
    }
    let frame = match params.tilt() {
        Some(t) => match t.frame() {
            Some(f) => Some(f),
            None => return true,
        },
        None => None,
    };
    let Ok(resolved) = super::resolve_params_folded(world, setup, Some(src), params, frame.as_ref()) else {
        return true;
    };
    let Some(top_z) = resolved.top else {
        return true;
    };
    let Some(stock) = crate::setup_stock::effective_stock_facets(world, setup) else {
        return false;
    };
    let stock_top = match frame {
        Some(f) => f
            .local_facets(&stock)
            .iter()
            .flat_map(|t| [t.a.z, t.b.z, t.c.z])
            .filter(|z| z.is_finite())
            .reduce(f64::max),
        None => stock
            .iter()
            .flat_map(|t| [t.a.z, t.b.z, t.c.z])
            .filter(|z| z.is_finite())
            .reduce(f64::max),
    };
    stock_top.is_some_and(|s| s > top_z + 1e-6)
}

/// Write the #10236 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    if !skip_salt() && applies(world, setup, src, params) {
        h.write(b"pocket3d-stock-ceiling-reentry-10236");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#10236): digest as a document saved before the salt did.
    static SKIP_10236: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_10236.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, History, SetStock};
    use crate::operation::{Height, HeightReference, OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn a_pocket3d_op_cache_reads_stale_under_the_10236_law() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let tool = |id: &str| {
            crate::tools::catalog().into_iter().find(|(n, _)| *n == id).map(|(_, t)| t).expect("catalog tool")
        };
        h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool("EM-1000-4FL")).expect("flat"));
        h.execute(&world, AddTool::new(&world, "BN-0600", tool("BN-0600")).expect("ball"));
        h.execute(
            &world,
            SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, Location::default())
                .expect("stock"),
        );
        let mut salted = |name: &str, tool_name: &str, params: &OpParams| {
            h.execute(
                &world,
                CreateOperation::new(&world, name, tool_name, SrcRef::Stock, params.clone()).expect("op"),
            );
            let stamp = |skip: bool| {
                SKIP_10236.with(|c| c.set(skip));
                let s = current_stamp(&world, tool_name, &SrcRef::Stock, params, name, None).expect("digest");
                SKIP_10236.with(|c| c.set(false));
                s
            };
            stamp(false) != stamp(true)
        };
        let mut p3d_under = seed_params(OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { top_z, bottom_z, .. } = &mut p3d_under {
            *top_z = Height::fixed(28.5);
            *bottom_z = Height::fixed(20.0);
        }
        assert!(salted("P3D-Under", "EM-1000-4FL", &p3d_under));

        let mut p3d_flush = seed_params(OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { top_z, bottom_z, .. } = &mut p3d_flush {
            *top_z = Height::of(HeightReference::TopOfStock, 0.0);
            *bottom_z = Height::fixed(20.0);
        }
        assert!(!salted("P3D-Flush", "EM-1000-4FL", &p3d_flush));

        let mut mar_under = seed_params(OpType::MultiAxisRough.ordinal());
        if let OpParams::MultiAxisRough { top_z, bottom_z, .. } = &mut mar_under {
            *top_z = Height::fixed(28.5);
            *bottom_z = Height::fixed(20.0);
        }
        assert!(salted("MAR-Under", "BN-0600", &mar_under));

        assert!(!salted("P2D", "EM-1000-4FL", &seed_params(OpType::Pocket.ordinal())));
        assert!(!salted("ROff", "BN-0600", &seed_params(OpType::RotaryOffset.ordinal())));
    }
}
