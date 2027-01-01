//! The scoped salt of #10299. The law of the undercut cutters (`sim::verify::undercut`) now reads the metal of the stock that
//! the outline of its slices misses, for example a thin flange. A cache saved before can hold a move in Z through that metal
//! with a clean verdict, so it reads Stale once and cannot post. Only a Slot Undercut on a stock that has not one section at
//! each height (`verify::outline_is_exact`) is salted. One on a block or an upright round, one with no stock, and every other
//! operation keep their stamp.
//!
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9360 scoped salt); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;

/// Whether the verdict of this op can change under #10299.
fn applies(world: &World, setup: Option<&str>, params: &OpParams) -> bool {
    matches!(params, OpParams::SlotUndercut(_))
        && crate::setup_stock::effective_stock_facets(world, setup).is_some_and(|f| !crate::verify::outline_is_exact(&f))
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(world, setup, params) {
        h.write(b"undercut-metal-past-outline-10299");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{History, ImportModel, SetStock};
    use crate::geometry::{Mesh, Point3, cube};
    use crate::operation::{OpType, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    fn salted(world: &World, kind: OpType) -> bool {
        let mut h = std::hash::DefaultHasher::new();
        write(world, None, &seed_params(kind.ordinal()), &mut h);
        h.finish() != std::hash::DefaultHasher::new().finish()
    }

    #[test]
    fn a_slot_undercut_on_a_stock_with_a_flange_is_salted_and_one_on_a_block_is_not() {
        let world = crate::world::new_world();
        let mut h = History::default();
        assert!(!salted(&world, OpType::SlotUndercut), "no stock");
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("block"));
        assert!(!salted(&world, OpType::SlotUndercut), "a block has one section");
        let mut f = cube(Point3::new(-40.0, -30.0, 0.0), Point3::new(50.0, 30.0, 20.0)).facets.to_vec();
        f.extend(cube(Point3::new(-70.0, -30.0, 16.0), Point3::new(-30.0, 30.0, 16.6)).facets.iter().cloned());
        h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(f)));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
        assert!(salted(&world, OpType::SlotUndercut), "a flange between two slices");
        assert!(!salted(&world, OpType::Slot), "each other operation keeps its stamp");
    }
}
