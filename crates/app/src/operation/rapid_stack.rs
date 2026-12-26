//! #9001: generate's wiring of `verify::rapid_stack_hits` - the shank and the holder on a lateral rapid, read against the stock that stands beside or under the cutter; our own reading of the shop rule "the whole tool must clear the work on a rapid", no vendor material consulted.

use crate::cl::Toolpath;
use crate::geometry::{Point3, Triangle, slice};
use crate::stock_sim::Columns;
use crate::verify::{self, StandingStock, VerifyContext, Warning};

use super::drill_prior::PriorCell;
use super::material::FOOTPRINT_SAMPLES;

/// The raw stock that [`judge`] reads, in the frame of the path.
pub(super) struct RawStock<'a> {
    /// The solid of the raw stock (`stock_top_law::kerf_stock`). In a setup that
    /// takes its stock from an earlier one it is the box round that stock.
    pub solid: Option<&'a [Triangle]>,
    /// Its chord is known (#1056).
    pub known: bool,
    /// `material::judged_excess`.
    pub excess: f64,
    /// The true shape of a carried stock, and the copies.
    pub carried: &'a TrueStock,
}

/// Where the stock is, beside the box that the other laws read.
pub(super) struct TrueStock {
    /// The true shape of a carried stock, where it is proved.
    pub carried: Option<Carried>,
    /// The places of a path that a pattern folder posts at more than its own
    /// one, as they stand on the stock of the first place (#9212). A copy that
    /// is further away than the stock is wide has a stock of its own, so it is
    /// read at the first place. Empty for a path that is read there only.
    copies: Vec<[f64; 3]>,
}

/// The most copies that are read one by one.
const MOST_COPIES: usize = 256;

impl TrueStock {
    /// For the operation; `boxed`: its stock is judged as the box round it.
    pub(super) fn of(world: &flecs_ecs::prelude::World, op_name: &str, setup: Option<&str>, boxed: bool) -> Self {
        let carried = boxed.then(|| Carried::of(world, op_name, setup)).flatten();
        let mut copies = crate::rest::places(world, op_name);
        if copies != [[0.0; 3]] {
            let stocks = [crate::setup_stock::effective_stock_aabb(world, setup), crate::model::stock_world_aabb_for(world, setup)];
            let size = |hi: fn(&crate::geometry::Aabb) -> f64, lo: fn(&crate::geometry::Aabb) -> f64| {
                let ends = |f: fn(&crate::geometry::Aabb) -> f64| stocks.iter().flatten().map(f).collect::<Vec<_>>();
                ends(hi).into_iter().fold(f64::NEG_INFINITY, f64::max) - ends(lo).into_iter().fold(f64::INFINITY, f64::min)
            };
            let (dx, dy) = (size(|b| b.max.x, |b| b.min.x), size(|b| b.max.y, |b| b.min.y));
            copies.iter_mut().filter(|c| c[0].abs() >= dx || c[1].abs() >= dy).for_each(|c| *c = [0.0; 3]);
            copies.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            copies.dedup();
        }
        if copies == [[0.0; 3]] {
            copies.clear();
        }
        Self { carried, copies }
    }

    /// The same in the frame of a 3+2 plane.
    pub(super) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        let zero = frame.to_local(Point3::new(0.0, 0.0, 0.0));
        let turned = |c: &[f64; 3]| {
            let p = frame.to_local(Point3::new(c[0], c[1], c[2]));
            [p.x - zero.x, p.y - zero.y, p.z - zero.z]
        };
        Self { carried: self.carried.as_ref().map(|c| c.in_plane(frame)), copies: self.copies.iter().map(turned).collect() }
    }

    /// `solids` as each copy has them, in the frame of the path; none when
    /// there are too many copies to read, and that clears no rapid.
    fn at_copies(&self, solids: &[&[Triangle]]) -> Vec<Vec<Triangle>> {
        if self.copies.len() > MOST_COPIES {
            return Vec::new();
        }
        let seen = |f: &[Triangle], c: &[f64; 3]| {
            let to = |p: Point3| Point3::new(p.x - c[0], p.y - c[1], p.z - c[2]);
            f.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect()
        };
        self.copies.iter().flat_map(|c| solids.iter().map(move |f| seen(f, c))).collect()
    }
}

/// The solids that a carried stock is inside of, and the largest distance that
/// a true stock stands past its mesh.
pub(super) struct Carried {
    solids: Vec<Vec<Triangle>>,
    error: f64,
}

impl Carried {
    /// For the setup of `op_name`; `None` when no stock is carried, or when the
    /// shape or the mesh error of one of its stocks is not known. Then the box
    /// round the stock stands.
    pub(super) fn of(world: &flecs_ecs::prelude::World, op_name: &str, setup: Option<&str>) -> Option<Self> {
        let stocks = crate::rest::carried_solids(world, op_name, setup).ok().flatten()?;
        let mut error = 0.0_f64;
        for (setup, _) in &stocks {
            error = error.max(super::contour_stock::allowance(world, setup.as_deref())?);
        }
        Some(Self { solids: stocks.into_iter().map(|(_, facets)| facets).collect(), error })
    }

    /// The same in the frame of a 3+2 plane.
    pub(super) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        Self { solids: self.solids.iter().map(|s| frame.local_facets(s)).collect(), error: self.error }
    }
}

/// Name each lateral rapid whose shank or holder meets standing stock, in
/// the frame that `cx` was judged in. An unknown chord of the raw stock gives
/// an outline, never a proof of air.
///
/// A carried stock is judged as the box round it, and a round does not fill the
/// corners of that box. So a rapid that meets the box is read against the true
/// solids too ([`Carried`]), and one that clears them is clear. The box stands
/// for each other rapid, and where the shape is not proved.
///
/// A path that a pattern folder posts at more than one place is clear when it
/// clears the true solids at each of them (#9212). The raw stock is the one at
/// the first place, and so is the grid. So a rapid that is beside the stock
/// there, and in the stock of a copy, is named here.
///
/// The program ahead is cut only when the raw stock does not clear a
/// rapid. It is read on the sure grid (#6224); where a carried stock has
/// none, on the grid of this setup's own cuts over the stock that entered
/// it uncut (#7236). With neither, and in a 3+2 plane's frame (`prior` is
/// `None`), the raw stock stands, as for the cutter's own rapid law.
///
/// `excess` is `material::judged_excess`, the number that `stamp_9001` reads:
/// the mark of an unknown chord is not in it. As a number the mark would put
/// each holder through the block, and a vouch does not judge the path again.
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    raw: &RawStock<'_>,
    prior: Option<&mut PriorCell>,
    warns: &mut Vec<Warning>,
) {
    let stock = raw.solid;
    let cx = &VerifyContext { model_excess: raw.excess, ..cx.clone() };
    let solid = stock.filter(|_| raw.known);
    let mut suspects = verify::rapid_stack_suspects(path, cx, solid);
    let TrueStock { carried, copies } = raw.carried;
    if copies.is_empty() {
        if let Some(carried) = carried {
            suspects = verify::rapid_stack_unproved(path, cx, &carried.solids, carried.error, &suspects);
        }
    } else if let Some((solids, error)) = carried.as_ref().map(|c| (c.solids.iter().map(Vec::as_slice).collect::<Vec<_>>(), c.error)).or_else(|| stock.map(|s| (vec![s], 0.0))) {
        let solids = raw.carried.at_copies(&solids);
        let lateral = verify::rapid_stack_suspects(path, cx, None);
        let struck = verify::rapid_stack_unproved(path, cx, &solids, error, &lateral);
        let named = |at: usize| warns.iter().any(|w| matches!(*w, Warning::ShankHit { at: i, .. } | Warning::RapidInStock { at: i } if i == at));
        let new: Vec<usize> = struck.into_iter().filter(|at| !suspects.contains(at) && !named(*at)).collect();
        warns.extend(new.into_iter().map(|at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }));
        // A mesh of unknown fidelity clears nothing.
        if raw.known || carried.is_some() {
            suspects = verify::rapid_stack_unproved(path, cx, &solids, error, &suspects);
        }
    }
    if suspects.is_empty() {
        return;
    }
    // The setup's own grid starts at the top of the carried stock. A block that
    // the setup declares higher is not in it, so it proves no air there (#9049).
    let raw_top = stock.map_or(cx.stock_top_z, |s| s.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max));
    let holds_the_top = |d: &&crate::stock_sim::Dexel| d.stock_z >= raw_top - cx.z_tol;
    let dex = prior.and_then(|p| if p.sure().is_some() { p.sure() } else { p.setup_sure().filter(holds_the_top) });
    let columns = dex.map(Columns::of_grid);
    // The projected outline: a Stock source has none in its context, and
    // its region is the operation's own, not the block's.
    let outline = match (&columns, stock) {
        (None, Some(s)) => slice::project(s, FOOTPRINT_SAMPLES).ok().filter(|r| !r.is_empty()),
        _ => None,
    };
    let standing = StandingStock { solid, outline: outline.as_ref(), prior: columns.as_ref() };
    verify::rapid_stack_hits(path, cx, bodies, &suspects, &standing, warns);
}
