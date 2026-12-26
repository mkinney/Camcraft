//! #9001: generate's wiring of `verify::rapid_stack_hits` - the shank and the holder on a lateral rapid, read against the stock that stands beside or under the cutter; our own reading of the shop rule "the whole tool must clear the work on a rapid", no vendor material consulted.

use crate::cl::Toolpath;
use crate::geometry::{Point3, Triangle, slice};
use crate::stock_sim::{Columns, DeclaredGaps, Dexel};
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
    /// How a path that a pattern folder posts at more than its own place sees
    /// the stock (#9212): the shift of each such place from each block. The
    /// block of the first place always stands. A copy that is as far away as
    /// the stock is wide has a block of its own too. Empty for a path that is
    /// read at the first place only.
    copies: Vec<[f64; 3]>,
    /// There are more copies than are read one by one.
    too_many: bool,
    /// What the operations ahead cut at each copy in the same way.
    cuts: Option<crate::rest::SharedCuts>,
}

/// The most copies, and the most blocks near a path, that are read one by one.
const MOST_COPIES: usize = 256;
/// Two shifts nearer than this (mm) are one.
const SAME: f64 = 1e-6;

impl TrueStock {
    /// For the operation; `boxed`: its stock is judged as the box round it.
    pub(super) fn of(world: &flecs_ecs::prelude::World, op_name: &str, setup: Option<&str>, boxed: bool) -> Self {
        let carried = boxed.then(|| Carried::of(world, op_name, setup)).flatten();
        let places = crate::rest::places(world, op_name);
        if places == [[0.0; 3]] || places.len() > MOST_COPIES {
            return Self { carried, copies: Vec::new(), too_many: places.len() > MOST_COPIES, cuts: None };
        }
        let stocks = [crate::setup_stock::effective_stock_aabb(world, setup), crate::model::stock_world_aabb_for(world, setup)];
        let (lo, hi) = stocks.iter().flatten().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), b| {
            ([lo[0].min(b.min.x), lo[1].min(b.min.y)], [hi[0].max(b.max.x), hi[1].max(b.max.y)])
        });
        let far = |c: &&[f64; 3]| c[0].abs() >= hi[0] - lo[0] || c[1].abs() >= hi[1] - lo[1];
        let blocks = std::iter::once(&[0.0; 3]).chain(places.iter().filter(far));
        let mut copies: Vec<[f64; 3]> = blocks.flat_map(|b| places.iter().map(|c| [c[0] - b[0], c[1] - b[1], c[2] - b[2]])).collect();
        copies.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        copies.dedup_by(|a, b| a.iter().zip(b.iter()).all(|(a, b)| (a - b).abs() < SAME));
        Self { carried, copies, too_many: false, cuts: crate::rest::SharedCuts::of(world, op_name, setup).ok() }
    }

    /// The same in the frame of a 3+2 plane, without the cuts: they are upright.
    pub(super) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        let zero = frame.to_local(Point3::new(0.0, 0.0, 0.0));
        let turned = |c: &[f64; 3]| {
            let p = frame.to_local(Point3::new(c[0], c[1], c[2]));
            [p.x - zero.x, p.y - zero.y, p.z - zero.z]
        };
        Self { carried: self.carried.as_ref().map(|c| c.in_plane(frame)), copies: self.copies.iter().map(turned).collect(), too_many: self.too_many, cuts: None }
    }

    /// `solids` as the copies have them, in the frame of the path, where they
    /// come into `reach`. `None` when that is too much to read.
    fn at_copies(&self, solids: &[&[Triangle]], reach: Span) -> Option<Vec<Vec<Triangle>>> {
        let mut out = Vec::new();
        for f in solids {
            let own = Span::of(f.iter().flat_map(|t| [t.a, t.b, t.c]));
            for c in &self.copies {
                if !own.moved([-c[0], -c[1]]).meets(reach) {
                    continue;
                }
                let to = |p: Point3| Point3::new(p.x - c[0], p.y - c[1], p.z - c[2]);
                out.push(f.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect());
            }
        }
        (!self.too_many && out.len() <= MOST_COPIES).then_some(out)
    }
}

/// A box in XY: x0, y0, x1, y1.
#[derive(Clone, Copy)]
struct Span([f64; 4]);

impl Span {
    fn of(points: impl Iterator<Item = Point3>) -> Self {
        let none = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        Self(points.fold(none, |s, p| [s[0].min(p.x), s[1].min(p.y), s[2].max(p.x), s[3].max(p.y)]))
    }

    fn moved(self, v: [f64; 2]) -> Self {
        let s = self.0;
        Self([s[0] + v[0], s[1] + v[1], s[2] + v[0], s[3] + v[1]])
    }

    fn grown(self, r: f64) -> Self {
        let s = self.0;
        Self([s[0] - r, s[1] - r, s[2] + r, s[3] + r])
    }

    fn meet(self, o: Self) -> Self {
        let (s, o) = (self.0, o.0);
        Self([s[0].max(o[0]), s[1].max(o[1]), s[2].min(o[2]), s[3].min(o[3])])
    }

    /// A box that is not known meets each other one.
    fn meets(self, o: Self) -> bool {
        let m = self.meet(o).0;
        !(m[0] > m[2] || m[1] > m[3])
    }
}

/// The columns of `solids` that stand over the first block or beside it, near
/// the rapids `at` of `path`, less `cuts`: the grid of the program ahead does
/// not have them. `None` when there is no such one.
///
/// # Errors
/// A solid or a lattice that cannot be read.
fn past_the_first(path: &Toolpath, cx: &VerifyContext, at: &[usize], (solids, first): (&[Vec<Triangle>], &[Triangle]), cuts: Option<&crate::rest::SharedCuts>) -> Result<Option<Dexel>, String> {
    let ends = at.iter().filter_map(|i| path.moves.get(*i)).flat_map(|m| [m.from, m.to]);
    let stock = Span::of(solids.iter().flatten().flat_map(|t| [t.a, t.b, t.c]));
    let area = Span::of(ends).grown(widest(cx) + 1.0).meet(stock);
    let [x0, y0, x1, y1] = area.0;
    if x1 <= x0 || y1 <= y0 {
        return Ok(None);
    }
    // The side that the holder law has where no grid is ahead.
    let cell = (cx.tool.radius / 8.0).clamp(0.05, 1.0).max((x1 - x0).max(y1 - y0) / 1000.0);
    let lattice = Dexel::block(x0, y0, x1, y1, cx.stock_top_z, cell).map_err(|e| e.to_string())?;
    let mut all: Option<DeclaredGaps> = None;
    for solid in solids {
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        all = match (all, DeclaredGaps::of(&lattice, solid, first)?) {
            (Some(all), Some(here)) => Some(all.and(&here)?),
            (all, here) => all.or(here),
        };
    }
    let air = lattice.with_tops(&vec![f64::NEG_INFINITY; lattice.nx * lattice.ny]);
    all.map(|gaps| gaps.fill(&air, |dex| match cuts {
        Some(cuts) => cuts.cut(dex),
        None => Ok(dex),
    })).transpose()
}

/// The largest radius of a shank or a holder that the law reads.
fn widest(cx: &VerifyContext) -> f64 {
    verify::wide_bands(cx.tool, cx.cutter, cx.model_excess).iter().map(|(_, r)| *r).fold(0.0, f64::max)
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
/// the first place, and so is the grid of the program ahead. So what a copy
/// meets over that stock or beside it is read by itself ([`past_the_first`]),
/// less the cuts of this path and of the operations ahead that cut each copy in
/// the same way. What another one cut there counts as standing.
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
    let TrueStock { carried, copies, .. } = raw.carried;
    if copies.is_empty() && !raw.carried.too_many {
        if let Some(carried) = carried {
            suspects = verify::rapid_stack_unproved(path, cx, &carried.solids, carried.error, &suspects);
        }
    } else if let Some(first) = stock {
        let (solids, error) = carried.as_ref().map_or_else(|| (vec![first], 0.0), |c| (c.solids.iter().map(Vec::as_slice).collect(), c.error));
        let cx = &VerifyContext { model_excess: cx.model_excess.max(0.0) + error, ..cx.clone() };
        let reach = Span::of(path.moves.iter().flat_map(|m| [m.from, m.to])).grown(widest(cx) + 1.0);
        let solids = raw.carried.at_copies(&solids, reach);
        // Along a tilted tool a copy can stand lower than the first place.
        let tops = solids.iter().flatten().flatten().flat_map(|t| [t.a.z, t.b.z, t.c.z]);
        let cx = &VerifyContext { stock_top_z: tops.fold(cx.stock_top_z, f64::max), ..cx.clone() };
        let lateral = verify::rapid_stack_suspects(path, cx, None);
        let read = solids.filter(|s| error.is_finite() && verify::closed_solids(s));
        let unproved = |of: &[usize]| read.as_ref().map_or_else(|| of.to_vec(), |s| if s.is_empty() { Vec::new() } else { verify::rapid_stack_unproved(path, cx, s, 0.0, of) });
        let struck = unproved(&lateral);
        match read.as_ref().map(|s| past_the_first(path, cx, &struck, (s, first), raw.carried.cuts.as_ref())) {
            Some(Ok(None)) => {}
            Some(Ok(Some(grid))) => {
                let standing = StandingStock { solid: None, outline: None, prior: Some(&Columns::of_grid(&grid)) };
                verify::rapid_stack_hits(path, cx, bodies, &struck, &standing, warns);
            }
            // What cannot be read clears no rapid.
            None | Some(Err(_)) => {
                let named = |at: usize| warns.iter().any(|w| matches!(*w, Warning::ShankHit { at: i, .. } | Warning::RapidInStock { at: i } if i == at));
                let new: Vec<usize> = struck.iter().copied().filter(|at| !named(*at)).collect();
                warns.extend(new.into_iter().map(|at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }));
            }
        }
        // A mesh of unknown fidelity clears nothing.
        if raw.known || carried.is_some() {
            suspects = unproved(&suspects);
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
