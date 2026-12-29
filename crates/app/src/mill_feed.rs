//! #9884: the start feeds of a milling operation, as its tool states them.
//!
//! - A new operation cuts at the feed of the row that names the material (#890).
//!   Without such a row it cuts at the feed that the tool states
//!   (`feed_rating::rated_feed`), and at most at the start value of its kind: so no
//!   program feeds faster than before this rule.
//! - It plunges at a quarter of that, 300 mm/min at most, as a face to size does
//!   (`open_feeds::plunge_of`, #9636).
//! - A tool that states no usable feed leaves the start values of the kind.
//! - Another tool can lower a feed that is still a start value: that of the kind, or
//!   that of the tool before for any of its materials. It raises none, and a typed
//!   number stays, as for an insert (`turn_feed`, #9631).
//!
//! A Drill and a Thread have their own rule (`feed_rating`), and so do the turning
//! kinds (`turn_feed`). Nothing here runs on load, and nothing refuses a program.
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use flecs_ecs::prelude::World;

use crate::cutting_rows::named_row;
use crate::open_feeds::{OpenFeeds, plunge_of};
use crate::operation::feed_rating::rated_feed;
use crate::operation::{OpParams, seed_params};
use crate::tools::{Tool, WorkMaterial};

/// Two feeds (mm/min) that are the same number.
const SAME: f64 = 1e-6;

/// The cutting and the plunge feed, mm/min.
type Feeds = (f64, f64);

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < SAME
}

/// The cutting and the plunge feed of a kind that mills; `None` for each other kind.
pub fn feeds_mut(params: &mut OpParams) -> Option<(&mut f64, &mut f64)> {
    match params {
        OpParams::Face { feed, plunge_feed, .. }
        | OpParams::Contour { feed, plunge_feed, .. }
        | OpParams::Pocket { feed, plunge_feed, .. }
        | OpParams::Adaptive2D { feed, plunge_feed, .. }
        | OpParams::Offset2D { feed, plunge_feed, .. }
        | OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Circular { feed, plunge_feed, .. }
        | OpParams::Slot { feed, plunge_feed, .. }
        | OpParams::TrochoidalSlot { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::Bore { feed, plunge_feed, .. }
        | OpParams::Pocket3D { feed, plunge_feed, .. }
        | OpParams::Finish3D { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. } => Some((feed, plunge_feed)),
        OpParams::SlotUndercut(p) => Some((&mut p.feed, &mut p.plunge_feed)),
        _ => None,
    }
}

/// The fixed start values of the kind of `params`, for a kind that mills.
fn kind_start(params: &OpParams) -> Option<Feeds> {
    feeds_mut(&mut seed_params(params.kind().ordinal())).map(|(f, p)| (*f, *p))
}

/// The start feeds with `tool` in `material`, where `kind` are those of the kind;
/// `document` is the document's material, which the tool's running feed follows.
fn start(tool: &Tool, material: Option<WorkMaterial>, document: Option<WorkMaterial>, kind: Feeds) -> Feeds {
    let row = named_row(tool, material).map(|r| r.feed).filter(|f| f.is_finite() && *f > 0.0);
    // Less than 1 mm/min gives 1, because a post can write less as F0 (`open_feeds::cap`).
    let feed = row.or_else(|| rated_feed(tool, material, document).map(|f| kind.0.min(f.max(1.0))));
    feed.map_or(kind, |f| (f, kind.1.min(plunge_of(f))))
}

/// The start feeds of a NEW operation, whose `params` have the start values of its
/// kind, from its `tool`. A no-op for each kind that does not mill.
pub(crate) fn seed_into(params: &mut OpParams, tool: &Tool, material: Option<WorkMaterial>, document: Option<WorkMaterial>) {
    if let (Some(kind), Some((feed, plunge))) = (kind_start(params), feeds_mut(params)) {
        (*feed, *plunge) = start(tool, material, document, kind);
    }
}

/// `params` of an operation on `setup`, when its tool `old` is replaced by `new`: a feed
/// that is still a start value goes down to that of `new`. A feed that `open` marks
/// follows its tool where it runs (`open_feeds`), so its stored number stays. `None` when
/// nothing moves.
#[must_use]
pub fn on_tool_change(world: &World, setup: Option<&str>, params: &OpParams, open: OpenFeeds, old: &str, new: &Tool) -> Option<OpParams> {
    let kind = kind_start(params)?;
    let (material, document) = (crate::stock_material::in_force(world, setup), crate::cutting::material_of(world));
    let mut starts = vec![kind];
    if let Some(old) = crate::model::find_by_name(world, old).and_then(|e| crate::model::tool_of(world, &e)) {
        let rows = old.cutting.iter().filter(|r| !r.is_recipe()).map(|r| r.material);
        starts.extend(rows.chain([None, material]).map(|m| start(&old, m, document, kind)));
    }
    let to = start(new, material, document, kind);
    let mut next = params.clone();
    let (feed, plunge) = feeds_mut(&mut next)?;
    let mut moved = false;
    for (field, marked, start_of, to) in [(feed, open.feed, (|s| s.0) as fn(&Feeds) -> f64, to.0), (plunge, open.plunge_feed, |s| s.1, to.1)] {
        if !marked && to < *field && !same(to, *field) && starts.iter().any(|s| same(start_of(s), *field)) {
            *field = to;
            moved = true;
        }
    }
    moved.then_some(next)
}
