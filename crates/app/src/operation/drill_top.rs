//! The material top over a drill's body disk, and the R-plane law it
//! feeds (issue #91): a cycle rapids straight down onto its R plane, so
//! nothing of the part or the stock may stand above R there. Each facet
//! is read over its part inside the disk (a drafted top counts at the
//! hole, not at its far vertex), never under-estimated.
//!
//! Provenance: polygon clipping (Sutherland-Hodgman) and a plane's
//! maximum over a convex region at a corner are textbook computational
//! geometry; "never rapid into uncut stock" is the machine-tool
//! handbooks' shop rule. Our own design notes; no vendor material
//! consulted.

use super::{TOL, seg_dist};
use super::super::bore_ahead::{drilled_floor, hole_ahead};
use crate::cl::Cycle;
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::rest::DrillsAhead;

/// The highest material over the XY disk (`c`, `r`): the part's facets
/// and the stock's, as they stand (issue #91: the stock above the R
/// plane is no longer clipped away - [`r_plane_clear`] refuses it
/// first, so the rapid laws are never asked to vouch for it). `prior`
/// is the surface the setup's earlier operations left over the same
/// disk (issue #89, read conservatively by the caller): the stock
/// stands no higher than it. `None` is the raw stock.
pub(in crate::operation) fn top_over(
    part: &[Triangle],
    stock: &[Triangle],
    cx: f64,
    cy: f64,
    r: f64,
    prior: Option<f64>,
) -> Option<f64> {
    let p = highest(part, cx, cy, r);
    let s = cut_by(highest(stock, cx, cy, r), prior);
    match (p, s) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// A raw height `z` under the prior surface (issue #89): the lower of
/// the two when the prior is a number, the raw height otherwise - an
/// unknown prior is the raw stock, never air. A prior of minus infinity
/// is not unknown (#9103): it is the turned grid's own reading that no
/// material stands over the disk, and air cuts a finite raw height
/// away. A non-finite raw height stays: the laws still refuse it.
pub(super) fn cut_by(z: Option<f64>, prior: Option<f64>) -> Option<f64> {
    match (z, prior.filter(|p| !p.is_nan())) {
        // `NaN.min(p)` is `p`: a non-finite raw height stays NaN so the
        // laws refuse it (#89 review).
        (Some(z), _) if z.is_nan() => Some(z),
        // #9103: the turned grid holds no source cell under the disk -
        // a confident "no material here", not an unknown. Air cuts a
        // finite raw height away; a non-finite raw height (a corrupt
        // facet, a degenerate parameter) stays and the laws refuse it.
        (Some(z), Some(p)) if p.is_infinite() && p.is_sign_negative() => {
            if z.is_finite() {
                None
            } else {
                Some(z)
            }
        }
        (Some(z), Some(p)) => Some(z.min(p)),
        (z, _) => z,
    }
}

/// The highest point of the facets whose projection meets the disk,
/// each read over its part inside the disk ([`facet_top`]) - on a
/// drafted top the far vertex does not count (#91 review).
fn highest(facets: &[Triangle], cx: f64, cy: f64, r: f64) -> Option<f64> {
    facets.iter().filter(|t| meets_disk(t, cx, cy, r)).map(|t| facet_top(t, cx, cy, r)).reduce(f64::max)
}

/// The facet's highest Z over the disk: the triangle clipped to the
/// octagon circumscribing the disk (Sutherland-Hodgman, the cut points
/// interpolated along the 3D edges, so on the facet's plane), read at
/// the clipped polygon's corners - a plane's maximum over a convex
/// region stands at one of its corners, and the octagon holds the disk,
/// so this never under-estimates. A non-finite height reads +inf (the
/// laws then refuse it); a clip lost to rounding reads the facet's
/// highest vertex.
pub(super) fn facet_top(t: &Triangle, cx: f64, cy: f64, r: f64) -> f64 {
    let v = [t.a, t.b, t.c];
    if v.iter().any(|p| !p.z.is_finite()) {
        return f64::INFINITY;
    }
    let mut poly: Vec<Point3> = v.to_vec();
    let d = r + TOL;
    for k in 0..8 {
        let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
        let (nx, ny) = (a.cos(), a.sin());
        let side = |p: &Point3| (p.x - cx) * nx + (p.y - cy) * ny - d;
        let mut out = Vec::with_capacity(poly.len() + 1);
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (sp, sq) = (side(&p), side(&q));
            if sp <= 0.0 {
                out.push(p);
            }
            if (sp < 0.0 && sq > 0.0) || (sp > 0.0 && sq < 0.0) {
                let s = sp / (sp - sq);
                out.push(Point3::new(p.x + s * (q.x - p.x), p.y + s * (q.y - p.y), p.z + s * (q.z - p.z)));
            }
        }
        poly = out;
        if poly.is_empty() {
            break;
        }
    }
    let vmax = t.a.z.max(t.b.z).max(t.c.z);
    poly.iter().map(|p| p.z).reduce(f64::max).filter(|z| z.is_finite()).unwrap_or(vmax)
}

/// Issue #91: the cycle rapids straight down onto its R plane, so no
/// material may stand above R over the tool's body disk at the hole -
/// the rapid would cross it (a collision no feed law sees). Material is
/// the part (its facets and the hole's entry surface) and the stock
/// together - the part alone when there is no stock; when the stock is
/// the op's own source the caller passes no part and the stock as stock
/// (#7436); the message names whichever stands higher.
/// Removal by the setup's earlier operations (`prior`, issue #89: the
/// surface they left over the disk, `None` when unknown) lowers the
/// stock and the hole's own mouth - a faced or pocketed top is air; an
/// unknown prior leaves both at their raw heights. The turned grid's
/// no-stock reading (minus infinity, #9103) is air: it cuts a finite
/// raw height away instead of refusing with a top that is not a
/// number. A non-finite height is refused, never waved through, and
/// the refusal names it in words (#9103: no message of this law shows
/// "-inf").
pub(super) fn r_plane_clear(
    part: &[Triangle],
    stock: &[Triangle],
    c: &Cycle,
    body: f64,
    prior: Option<f64>,
) -> Result<f64, GenError> {
    // The part as it stands before this cycle: its facets over the disk,
    // and the hole's own mouth - the modelled hole is what the cycle
    // cuts, so its bore is not yet air (unless an earlier op cut it).
    let entry = cut_by(Some(c.entry_z), prior).unwrap_or(c.entry_z);
    let p = highest(part, c.xy.x, c.xy.y, body).map_or(entry, |p| p.max(entry));
    let s_raw = highest(stock, c.xy.x, c.xy.y, body);
    let (top, what) = match cut_by(s_raw, prior) {
        Some(s) if s >= p || p.is_nan() => (s, "stock"),
        _ => (p, "part"),
    };
    if top.is_finite() && c.entry_z.is_finite() && c.r_z.is_finite() && c.r_z >= top - TOL {
        return Ok(top);
    }
    // #677: the spot is the material top over the hole (the entry when
    // the top is unknown); a non-finite one is dropped by `invalid_at`.
    let z = if top.is_finite() { top } else { c.entry_z };
    // #9103: a non-finite top is named in words, never printed as
    // "-inf" or "inf" - the sentinel no longer reaches this law, and a
    // corrupt or degenerate height is told from a number.
    let top_text = if top.is_nan() {
        "not a number".to_string()
    } else if top.is_infinite() && top.is_sign_negative() {
        "minus infinity".to_string()
    } else if top.is_infinite() {
        "plus infinity".to_string()
    } else {
        format!("{top:.3}")
    };
    Err(GenError::invalid_at(
        format!(
            "R plane Z {:.3} is below the {what} top Z {top_text} over the hole at ({:.3}, {:.3}) - the rapid down to R \
             would cross uncut stock (a collision); raise Top of Part Z (the R plane) to the {what} top or above \
             (an earlier operation's removal counts only once that operation is generated, upright, in this setup)",
            c.r_z, c.xy.x, c.xy.y
        ),
        Point3::new(c.xy.x, c.xy.y, z),
    ))
}

/// Issue #9337: the R plane law credits a hole the program ahead opened.
/// `prior` is the grid's material top over the whole tool disc; the
/// padded cell grid cannot say that part of a cell was cut - a pad-ring
/// cell whose centre falls outside a previous hole but inside the disc
/// reads the stock's uncut top, though the whole tool disc lies inside
/// that hole. Where every drill of the program ahead is open to the
/// tool's body disc at the cycle centre `at`, the whole disc above the
/// hole's true full-width floor is air, and the read is lowered to that
/// floor ([`drilled_floor`]): the #5613 note then tells the true floor,
/// and fires only when the R plane truly sits on it.
///
/// The limits of the credit are refusals (#9850's third point), and a
/// refusal is the error of the law, never a read handed on: a hole that
/// stands under the disc but does not carry the tool ([`hole_ahead`] -
/// narrower than the tool, one that stops over the R plane, a pointed
/// drill whose full width does not reach it, a centre 0.01 mm away)
/// refuses the row, because there the grid's read cannot be trusted and
/// the rapid down to R would cross the uncut ring the hole leaves. In a
/// pattern folder every place must show its own carrying hole (#9212):
/// a place with no hole refuses the row too, for its copy rapids down
/// onto unproved ground. Where no hole stands anywhere in the program
/// ahead nothing is invented and the grid's read stands; a drill far
/// from the disc says nothing about it.
///
/// A refusal fires only where the rapid truly crosses material
/// (`crosses`, proved at the call site). The raw top over the disc
/// disproves the crossing when it stands at or below the R plane, and
/// then the cycle's own laws judge the hole (a tap after a shallow drill
/// keeps its pilot law). So does an R plane at or over every finite
/// vertex of the stock and the part: nothing can stand over it, including
/// at the rim where no facet meets the disc. So do the exact round
/// stock's own proofs (`drill_reach::r_plane`, #9850 review): the tool
/// disc stands wholly outside the cylinder, so no stock stands under
/// it (not in a pattern folder: that disc is the first place's alone);
/// or the disc-local padded read stands at or under R - the grid
/// over the padded disc is the over-estimate of the material under it,
/// and no insideness test gates this read; or every finite cell of the
/// grid stands at or under R, so nothing stands over the rapid
/// anywhere. Where none of those proofs hold the refusal stands.
///
/// The credit is the round stock's job - the rim hole #9337 names: a box
/// or model stock keeps the grid's read, and a lathe's meridian read is
/// kept (#1631: this credit is the mill's XY). Where the grid could not
/// be read, the credit still stands on the hole's own proved floor. No
/// margin is added to the open radius as in the open-bore credit (#7454):
/// the rapid crosses the whole disc, so the hole must cover it. A drill
/// of the same diameter covers exactly; bore_ahead's Z_SLACK carries the
/// equality. #9850: the credited read goes to [`r_plane_clear`] alone -
/// the entry, flute and holder laws keep the grid's read.
#[allow(clippy::too_many_arguments)] // the law's inputs + the crossing proof (#9337 review)
pub(super) fn r_plane_open(
    drills: &DrillsAhead,
    round: bool,
    revolved: bool,
    at: Point2,
    r_z: f64,
    body: f64,
    prior: Option<f64>,
    crosses: bool,
) -> Result<Option<f64>, GenError> {
    if !round || revolved {
        return Ok(prior);
    }
    if !drills.each().any(|list| !list.is_empty()) {
        // No hole anywhere in the program ahead: nothing is invented.
        return Ok(prior);
    }
    // #9850 review, BLOCKER 2: the credit stands only when EVERY place of
    // the folder shows its carrying hole. One place with no hole blocks
    // the credit for the whole row - the grid's read stands and the note
    // names the true floor - instead of one covered place's floor being
    // credited for the whole folder (#9212's folder law judges the row).
    let mut floor = f64::NEG_INFINITY;
    let mut all_covered = true;
    for (i, list) in drills.each().enumerate() {
        match drilled_floor(list, at, r_z, body) {
            Some(f) => floor = floor.max(f),
            None => {
                all_covered = false;
                // The crossing proof gates both refusals: where the rapid
                // stops on the surface (`crosses` false) the cycle's own
                // laws judge the hole, and this law stays out of it.
                if crosses && hole_ahead(list, at, body) {
                    return Err(GenError::invalid_at(
                        format!(
                            "R plane Z {r_z:.3} is below the material over the hole at ({:.3}, {:.3}) - the hole \
                             the program ahead opened does not carry the tool's whole disc, so the rapid down to R \
                             would cross uncut stock (a collision); widen the first hole to the tool's width, or \
                             raise Top of Part Z (the R plane) above the material",
                            at.x, at.y
                        ),
                        Point3::new(at.x, at.y, r_z),
                    ));
                }
                if crosses && drills.folded() {
                    return Err(GenError::invalid_at(
                        format!(
                            "R plane Z {r_z:.3} stands over place {} of the pattern folder, which shows no hole - \
                             the copy at that place rapids down onto uncut stock (a collision); drill the first \
                             hole at every place of the folder, or raise Top of Part Z (the R plane) above the \
                             stock top",
                            i + 1
                        ),
                        Point3::new(at.x, at.y, r_z),
                    ));
                }
                // Not in a folder: a drill far from this disc says nothing
                // about it, and the grid's read stands.
            }
        }
    }
    let out = if all_covered && floor.is_finite() {
        Some(prior.map_or(floor, |pb| pb.min(floor)))
    } else {
        prior
    };
    Ok(out)
}

/// Does the facet's XY projection meet the disk? A facet with no area
/// (collapsed to a point or a line - a bad facet) is skipped, so one
/// sliver cannot set a false top. A wall (area in 3D, none in XY) is
/// read by its edges alone: its projection is a segment, and the
/// all-same-sign "inside" test would pass every disk on that
/// segment's line.
pub(super) fn meets_disk(t: &Triangle, cx: f64, cy: f64, r: f64) -> bool {
    let (u, w) = (t.b - t.a, t.c - t.a);
    let n = [u.y * w.z - u.z * w.y, u.z * w.x - u.x * w.z, u.x * w.y - u.y * w.x];
    let area = n[0].hypot(n[1]).hypot(n[2]);
    if area.is_nan() || area <= 1e-12 {
        return false;
    }
    let v = [(t.a.x - cx, t.a.y - cy), (t.b.x - cx, t.b.y - cy), (t.c.x - cx, t.c.y - cy)];
    if v.iter().any(|(x, y)| !(x.is_finite() && y.is_finite())) {
        return false;
    }
    let cross = |i: usize| {
        let (p, q) = (v[i], v[(i + 1) % 3]);
        p.0 * q.1 - p.1 * q.0
    };
    let s = [cross(0), cross(1), cross(2)];
    let flat = n[2].abs() > 1e-12;
    let inside = flat && (s.iter().all(|&c| c >= 0.0) || s.iter().all(|&c| c <= 0.0));
    inside || (0..3).any(|i| seg_dist(v[i], v[(i + 1) % 3]) <= r)
}
