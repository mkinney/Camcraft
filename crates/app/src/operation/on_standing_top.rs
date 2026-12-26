//! #9272: a first rapid at the exact height of the stock that an earlier setup
//! left standing. The laws hold a start that is under a top. A start on that
//! top slides on the stock, and the posted number is rounded, so it can go
//! under it.
//!
//! The same laws run a second time, on the standing stock alone and with the
//! start as low as the posted number can put it. The setup's own stock and the
//! steel are judged as before.
//!
//! Provenance: our own reading of the shop rule "never traverse through uncut
//! stock"; no vendor material consulted.

use crate::cl::{TiltedFrame, Toolpath};
use crate::geometry::Point3;
use crate::verify::{POSTED_ROUNDING, Warning};

use super::OpParams;
use super::first_traverse::{self, Over, Turned};
use super::first_traverse_posed::{self, Posed};

/// Adds the finding of a start on the standing stock to `warns`. A first
/// traverse that is held already has its finding, so nothing is added to it.
/// `path`, `over` and `posed` are the inputs of the two laws before this one.
pub(super) fn judge(
    path: &Toolpath,
    params: &OpParams,
    mill: bool,
    frame: Option<&TiltedFrame>,
    (over, posed): (&Over<'_>, &Posed<'_>),
    standing: &[Point3],
    warns: &mut Vec<Warning>,
) {
    if standing.is_empty() || warns.iter().any(|w| matches!(w, Warning::FirstTraverseLow { .. })) {
        return;
    }
    let Some(path) = lowered(path) else { return };
    let height = |p: &Point3| frame.map_or(p.z, |f| f.z_local(*p));
    let clearance = over.clearance - POSTED_ROUNDING;
    let over = Over {
        stock_top: standing.iter().map(height).fold(f64::NEG_INFINITY, f64::max),
        fixtures: &[],
        names: &[],
        rotaries: over.rotaries,
        z_stroke: over.z_stroke,
        turned: over.turned.map(|t| Turned { axis: t.axis, rides: standing, turning: &[], fixed: &[] }),
        clearance,
    };
    let posed = Posed { turn: posed.turn, rides: standing, fixtures: &[], names: &[], clearance, rotaries: posed.rotaries };
    let mut found = Vec::new();
    // Its note is about the machine table, which this read does not have.
    let _ = first_traverse::judge(&path, params, mill, frame, &over, &mut found);
    first_traverse_posed::judge(&path, params, frame, &posed, &mut found);
    warns.extend(found.into_iter().map(|w| match w {
        // The finding names the height that the user set.
        Warning::FirstTraverseLow { at, height_mm, top_mm, fixture, tilted } => {
            Warning::FirstTraverseLow { at, height_mm: height_mm + POSTED_ROUNDING, top_mm, fixture, tilted }
        }
        other => other,
    }));
}

/// The first move of `path`, with its start lower by the rounding: down in Z,
/// and down along the tool axis of the move.
fn lowered(path: &Toolpath) -> Option<Toolpath> {
    let mut m = path.moves.first().copied()?;
    let low = m.from.z - POSTED_ROUNDING;
    if let Some([x, y, z]) = m.axis {
        m.from = Point3::new(m.from.x - x * POSTED_ROUNDING, m.from.y - y * POSTED_ROUNDING, m.from.z - z * POSTED_ROUNDING);
    }
    m.from.z = m.from.z.min(low);
    Some(Toolpath::new(vec![m]))
}
