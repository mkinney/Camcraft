//! A stated block over a later stock that is only an old copy (#9275).
//!
//! The own stock of a setup ends the material over it when the user stated that
//! stock: a lower top is the user's word. An unedited copy
//! (`setup_stock_copy::is_copy`) is nobody's word. When such a copy ends under
//! the top of the stated block, no check of the later setup sees the material
//! over it, and a rapid there posted. So the copy is compared on each side.
//!
//! - A copy with the same facets as the stated block has all of it. This is the
//!   usual job of one stepped blank in each setup.
//! - A top that a lower block took away is lost only inside the outline of that
//!   lower block, which the caller compares. Only the top is compared here then.
//!   A laid bar is read by its round, not by its bounds.
//! - A model that is not a plain full block cannot show that it covers a block.
//!
//! Provenance: our own design; plain re-clamp practice and standard geometry.
//! No vendor material consulted.

use flecs_ecs::prelude::World;

use super::{Block, TOL, points};
use crate::geometry::{Point3, Triangle, transform_point};
use crate::setup_stock_copy::{is_copy, length, missing};
use crate::stock::StockShape;

/// Why the own stock of `stands` (`own`) does not cover the stated `block`, when
/// it is an unedited copy; `None` where it covers it, and for a stated stock.
/// `over_low`: the block is lost only over this Z, the top of a lower block in
/// the same hold.
pub(super) fn ends_inside(world: &World, stands: &str, own: &Block, block: &Block, over_low: Option<f64>) ->Result<Option<String>, String> {
    if !is_copy(world, stands) || same_solid(own, block) {
        return Ok(None);
    }
    let out = |lost: &[Point3]| missing(lost, &own.shape, own.at, Some((own.bounds.min, own.bounds.max)));
    let past = match over_low {
        None => out(&points(&block.facets).collect::<Vec<_>>())?,
        Some(low) if lies(own) => out(&points_over(&block.facets, low))?,
        Some(_) => {
            let up = block.bounds.max.z - own.bounds.max.z;
            if up > TOL { vec![format!("{} in +Z", length(up))] } else { Vec::new() }
        }
    };
    if !past.is_empty() {
        return Ok(Some(format!(
            "is a copy of an earlier stock that nobody changed, and that block stands past it by {}, seen in '{stands}'",
            past.join(", ")
        )));
    }
    let open = matches!(own.shape, StockShape::FromModel { .. }) && !own.fills_its_bounds();
    Ok(open.then(|| {
        "is a copy of an earlier stock that nobody changed, a model that is not a plain full block, so that block can \
         stand past it"
            .to_owned()
    }))
}

/// Whether the stock is a round bar that does not stand upright: its shoulders
/// are lower than the top of its bounds.
fn lies(own: &Block) -> bool {
    let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, own.at.rot);
    matches!(own.shape, StockShape::Cylinder { .. }) && axis.z.abs() <= 0.5
}

/// The corners of the part of `facets` over the height `z`. A facet that goes
/// through that height is cut there. The distance from an axis is largest at
/// such a corner.
fn points_over(facets: &[Triangle], z: f64) -> Vec<Point3> {
    let mut out = Vec::new();
    for f in facets {
        for (a, b) in [(f.a, f.b), (f.b, f.c), (f.c, f.a)] {
            if a.z >= z {
                out.push(a);
            }
            if (a.z < z) != (b.z < z) {
                let t = (z - a.z) / (b.z - a.z);
                out.push(Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, z));
            }
        }
    }
    out
}

/// Whether the two stocks have the same facets, in the same order and place.
fn same_solid(a: &Block, b: &Block) -> bool {
    a.facets.len() == b.facets.len()
        && points(&a.facets).zip(points(&b.facets)).all(|(p, q)| {
            (p.x - q.x).abs() <= TOL && (p.y - q.y).abs() <= TOL && (p.z - q.z).abs() <= TOL
        })
}
