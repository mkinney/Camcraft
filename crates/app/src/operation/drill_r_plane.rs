//! #9337's R-plane crossing proofs on the round stock (#9850 review):
//! the upright cylinder the stock's exact geometry names, the roof proof
//! over the whole mesh, and the three exact proofs that clear a rapid's
//! crossing where the mesh-wall test refused.
//!
//! Provenance: a cylinder's axis and radius from its placement, and a
//! disc's distance to a circle, are textbook analytic geometry; the
//! prior-grid peak is the re-machining prior's own over-estimate
//! (`super::drill_prior`). Our own design notes; no vendor material
//! consulted.

use crate::geo2d::Point2;
use crate::geometry::{quat_mul, quat_rotate_point, transform_point, Point3, Triangle};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::stock_sim::{Columns, Dexel};
use flecs_ecs::prelude::World;

use super::TOL;

/// The most that the axis of an upright round can lean: the XY part of its
/// unit vector. It is the rounding of a placement: the wall of a stock 300 mm
/// high leaves the circle by 0.0003 mm. The Z part alone does not show a lean
/// (0.05 degrees changes it by 4e-7, and moves the top of 30 mm by 0.026 mm).
const LEAN: f64 = 1e-6;

/// The setup's round stock as an exact upright cylinder (#9850 review):
/// its axis centre in XY and its true radius. Only an UPRIGHT cylinder is
/// one - a bar lying on its side (axis not parallel to the setup Z) has
/// no XY disc to clear, and the credit and the proofs below are the
/// upright round's; a lying stock keeps the grid's read, as a box does.
///
/// It is read in the frame in which the operation is generated, or it is not
/// read (#9850 review): [`Self::of_setup`] carries it into the setup, and
/// [`Self::moved`] into the turned frame of a WCS yaw.
#[derive(Clone, Copy, Debug)]
pub(in crate::operation) struct RoundCyl {
    center: Point2,
    radius: f64,
}

impl RoundCyl {
    /// The round stock that `setup` stands on, in the frame of that setup: a
    /// stock carried from an earlier setup takes the move between the two, as
    /// `setup_stock::effective_stock_facets` moves its mesh. `None`: the stock
    /// is no cylinder, it does not stand upright in this setup, or the carry
    /// is refused.
    pub(in crate::operation) fn of_setup(world: &World, setup: Option<&str>) -> Option<RoundCyl> {
        let (e, carry) = if crate::setup_stock::uses_carried_stock(world, setup) {
            let (origin, _, carry) = crate::setup_stock::carried_origin_stock(world, setup)?;
            (crate::setup::stock_entity(world, Some(&origin))?, Some(carry))
        } else {
            (crate::setup::stock_entity(world, setup)?, None)
        };
        let Some(StockShape::Cylinder { diameter, .. }) = crate::model::stock_def_of(world, &e) else { return None };
        let own = crate::model::transform_of(world, &e)?;
        let at = match carry {
            Some(c) => Location { pos: transform_point(own.pos, c.pos, c.rot), rot: quat_mul(c.rot, own.rot) },
            None => own,
        };
        Self::of(diameter, &at)
    }

    /// The exact cylinder of a `Cylinder` stock shape at `loc`, or `None`
    /// when it is not upright: the local Z axis rotated by the placement
    /// must stand parallel to the setup Z. A non-finite axis, centre or
    /// radius is `None` - the safe side is the grid's read, never a proof.
    pub(in crate::operation) fn of(diameter: f64, loc: &Location) -> Option<RoundCyl> {
        let axis = quat_rotate_point(loc.rot, Point3::new(0.0, 0.0, 1.0));
        let lean = axis.x.hypot(axis.y);
        if !lean.is_finite() || lean > LEAN || !axis.z.is_finite() || axis.z.abs() < 1.0 - TOL {
            return None;
        }
        let radius = 0.5 * diameter;
        if !radius.is_finite() || radius <= 0.0 {
            return None;
        }
        if !(loc.pos.x.is_finite() && loc.pos.y.is_finite()) {
            return None;
        }
        Some(RoundCyl { center: Point2::new(loc.pos.x, loc.pos.y), radius })
    }

    /// The same round after `to` moved its axis: a turn about Z, which keeps
    /// it upright and keeps its radius (#760: the frame of a WCS yaw).
    pub(in crate::operation) fn moved(self, to: impl FnOnce(Point2) -> Point2) -> RoundCyl {
        RoundCyl { center: to(self.center), ..self }
    }

    /// The distance from `q` to the cylinder's wall circle, negative
    /// inside: the exact analytic reading the mesh-wall test replaced
    /// (#9850 review: a lying bar's facets are not walls of an upright
    /// disc, and the mesh's chords read inside the true circle).
    fn wall_dist(&self, q: Point2) -> f64 {
        (q.x - self.center.x).hypot(q.y - self.center.y) - self.radius
    }
}

/// Nothing of `part` or `stock` stands over `r_z`. An empty mesh is no
/// material (a stock-source drill passes the part as empty, #7436). A
/// non-finite height is unknown and blocks the proof: the safe side is
/// to leave the refusal standing. The peak is the highest finite vertex,
/// so a disc that meets no facet (the rim) is still cleared when R is
/// at or over the whole stock.
pub(super) fn nothing_stands_over(part: &[Triangle], stock: &[Triangle], r_z: f64) -> bool {
    if !r_z.is_finite() {
        return false;
    }
    let mut peak = f64::NEG_INFINITY;
    for t in part.iter().chain(stock) {
        for p in [t.a, t.b, t.c] {
            if !p.z.is_finite() {
                return false;
            }
            peak = peak.max(p.z);
        }
    }
    peak.is_finite() && r_z >= peak - TOL
}

/// Proof (a) of the #9850 review: every finite cell of the prior grid
/// stands at or below `r_z`, so nothing stands over R anywhere - the rim
/// included, where the disc meets no facet. The grid over-estimates the
/// stock (drill_prior's own law), so a peak at or under R proves it.
pub(super) fn grid_peak_under(dex: &Dexel, r_z: f64) -> bool {
    if !r_z.is_finite() {
        return false;
    }
    let cols = Columns::of_grid(dex);
    (0..cols.ny()).all(|iy| (0..cols.nx()).all(|ix| top_under(cols.top_at(ix, iy), r_z)))
}

/// One read `z` of the grid stands at or under `r_z` (the `cut_by`
/// convention): the #9103 air sentinel `NEG_INFINITY` is "no material here",
/// which stands under every R; a NaN or a +inf is unknown and blocks.
fn top_under(z: f64, r_z: f64) -> bool {
    z == f64::NEG_INFINITY || (z.is_finite() && r_z >= z - TOL)
}

/// Proof (b) of the #9850 review: the tool disc (`q`, `body`) does not
/// meet the exact analytic cylinder - its whole body stands at or beyond
/// the wall - so no stock stands under the disc, and the rapid down to R
/// travels in air outside the round.
pub(super) fn disc_outside_round(cyl: RoundCyl, q: Point2, body: f64) -> bool {
    q.x.is_finite() && q.y.is_finite() && body.is_finite() && cyl.wall_dist(q) >= body - TOL
}

/// The prior grid clears the crossing for the disc (`q`, `body`) at the
/// R plane `r_z`, under the review's proofs, cheapest first:
/// (b) the disc stands wholly outside the exact cylinder, for a cycle that
/// is not in a pattern folder (`folded`: `q` is the first place only, and a
/// copy can stand on the rim, #9850 review); the disc-local
/// read `pb` stands at or under `r_z` (the grid over the padded disc is
/// the over-estimate of the material under the disc, so a read at or
/// under R proves the rapid's descent meets nothing over R there - this
/// is the review's proof (c) without the insideness gate, #9337 P1g:
/// the folder grid's far over-estimate strip must not defeat a disc that
/// the prior program cut to at or under R); (a) else every finite cell
/// of the grid stands at or under `r_z`. `None` is the safe side: no
/// proof, the refusal stands.
pub(super) fn disc_clears_round(
    cyl: RoundCyl,
    folded: bool,
    grid: Option<&Dexel>,
    q: Point2,
    body: f64,
    r_z: f64,
    pb: Option<f64>,
) -> bool {
    (!folded && disc_outside_round(cyl, q, body))
        || pb.is_some_and(|z| top_under(z, r_z))
        || grid.is_some_and(|dex| grid_peak_under(dex, r_z))
}

#[cfg(test)]
#[path = "drill_r_plane_tests.rs"]
mod tests;
