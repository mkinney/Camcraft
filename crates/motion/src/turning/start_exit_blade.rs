//! Turning start and exit points of the blade kinds (#3331 slice 3: Groove
//! Rough, Groove Finish). The pick is a point in the lathe's (Z, X) plane,
//! as for the nose kinds ([`super::start_exit`]): the first plunge starts
//! at the start pick and the last plunge leaves at the exit pick. The moves
//! carry the middle of the blade's tip; the blade has a width, and its body
//! stands outward of the tip. A pick that the laws below cannot hold is
//! refused by name and never moved.
//!
//! The laws, each in the meridian plane:
//! - the pick stands at X zero or above: a pick on the far side of the
//!   axis is refused, not folded over;
//! - the pick stands in air: the tip outside the bar's radius, or the
//!   blade's side past the bar's free end, each by a gap of the tolerance;
//! - a rapid to or from the pick does not cross that bar;
//! - the feed between the pick and the cut is read as the band that the
//!   verdict reads ([`super::revolve`]): the whole stretch of stations that
//!   the blade travels, grown by half the width on each side, at the lower
//!   tip radius. The part in that band, and the stock to leave on it, stay
//!   under the tip. Thus the two side faces of the blade are tested, not
//!   only its middle;
//! - where that band leaves the groove window (the stations that the
//!   path's own feeds cover) below the bar's free end, the bar's radius
//!   stays under the tip too: the path cuts no stock there;
//! - that feed runs along the blade's length: the pick stands outward of
//!   the cut, so the blade is not dragged sideways along a floor.
//!
//! Provenance: the approach and retract of a grooving blade along its own
//! length (machine-tool handbooks); the band test is this crate's boxcar
//! law ([`super::revolve::span_max`]). No vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::path_picks::{PathPick, PathPicks, PickRole};

use super::profile::{self, Frame};
use super::revolve::{self, Segs};
use super::start_exit::{said, Bar, Sr, EPS};

/// What the blade pick law reads of the operation.
#[derive(Clone, Copy, Debug)]
pub struct BladePickLaw<'a> {
    /// The kind's label: each refusal starts with it.
    pub kind: &'a str,
    /// The blade's width (mm): the moves carry the middle of its tip.
    pub width: f64,
    /// The stock that the kind leaves on the floor (mm); 0 for a finish.
    pub leave: f64,
    /// The kind's tolerance (mm): the slack of the clearance test.
    pub tolerance: f64,
}

/// The least radius that the feed gains for each mm of its length: a
/// climb of about 6 degrees, the nose law's lift.
const RISE: f64 = 0.1;

/// The band test of one feed between a pick and the cut.
struct Sweep<'a> {
    sg: &'a Segs,
    half: f64,
    leave: f64,
    tol: f64,
    /// The stations that the path's own feeds cover with the blade: the
    /// groove window. Outside it the path cuts nothing, so the stock stands.
    win: (f64, f64),
    /// The bar's radius and free end station, not grown (the part is the
    /// bar when the setup has no stock).
    bar: Sr,
}

/// What the blade on a pick's feed enters.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// The part, or its stock to leave.
    Part,
    /// The stock beside the groove window.
    Stock,
}

impl Sweep<'_> {
    /// What the blade on the move `a -> b` enters, if anything. The band
    /// is the stations that the blade covers on the move: the part (and
    /// its stock to leave) everywhere in it, and the bar wherever the band
    /// leaves the groove window below the bar's free end.
    fn hit(&self, a: Sr, b: Sr) -> Option<Hit> {
        let (lo, hi) = (a.0.min(b.0) - self.half, a.0.max(b.0) + self.half);
        let tip = a.1.min(b.1);
        if revolve::span_max(self.sg, lo, hi) + self.leave > tip + self.tol + EPS {
            return Some(Hit::Part);
        }
        if self.bar.0 <= tip + self.tol + EPS {
            return None;
        }
        // The stretches of the band before and past the window, cut off at
        // the bar's free end: is one of them longer than nothing?
        let end = self.bar.1;
        let before = hi.min(self.win.0).min(end) - lo > EPS;
        let past = hi.min(end) - lo.max(self.win.1) > EPS;
        (before || past).then_some(Hit::Stock)
    }
}

/// The pick's side of the axis, or its refusal. A turning point is given
/// at X zero or above; the moves carry it by its radius, so a pick at X
/// below zero would be folded onto the near side, and a pick is never
/// moved.
fn on_side(pick: PathPick, what: &str) -> Result<(), String> {
    if pick.xy.x >= -ON_SIDE {
        return Ok(());
    }
    Err(format!(
        "the {what} at X {:.3} is on the far side of the axis - a turning point is given at X zero or above, and it is never moved to the near side; move it or clear it",
        pick.xy.x
    ))
}

/// How far below X zero a pick may stand (mm): rounding only.
const ON_SIDE: f64 = 1e-6;

/// Does the feed from the cut's end `cut` to `pick` (or back) run along the
/// blade's length? The pick stands outward of the cut by [`RISE`].
fn along(pick: Sr, cut: Sr) -> bool {
    let len = ((pick.0 - cut.0).powi(2) + (pick.1 - cut.1).powi(2)).sqrt();
    len > EPS && pick.1 - cut.1 >= RISE * len
}

/// `path` with the start and exit picks of `picks` laid on, for a blade.
/// No pick gives the path back unchanged. `stock` is the setup's stock,
/// read in the part's frame; without it the part is the bar.
pub fn with_blade_picks(
    mut path: Toolpath,
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picks: &PathPicks,
    law: &BladePickLaw,
) -> Result<Toolpath, GenError> {
    if picks.is_empty() {
        return Ok(path);
    }
    let refuse = |why: String| GenError::Invalid(format!("{}: {why}", law.kind));
    if !(law.width.is_finite() && law.leave.is_finite() && law.tolerance.is_finite()) || law.width <= 0.0 || law.tolerance <= 0.0 {
        return Err(refuse("a start or exit point needs a blade width and a tolerance that are positive sizes".into()));
    }
    if !(path.cycles.is_empty() && path.comps.is_empty() && path.threads.is_empty()) {
        return Err(refuse("a start or exit point is not taken on a path with canned cycles or control compensation - clear it".into()));
    }
    if path.moves.iter().any(|m| m.arc.is_some()) {
        return Err(refuse("a start or exit point is not taken on a blade path with arcs - clear it".into()));
    }
    let f = Frame::about(facets)?;
    let pts = profile::silhouette(facets, &f, law.tolerance * 0.25)?;
    let sg = revolve::segs(&pts);
    let half = law.width * 0.5;
    // The tip clear of the bar's radius clears the blade (#130); its side
    // is past the free end when the middle is half a width past it. Each
    // keeps a gap of the tolerance: a pick on the bar is not in air.
    let gap = law.tolerance;
    let bar = Bar::grown(facets, stock, &f, (gap, half + gap), "half the blade width, with a gap of the tolerance")?;
    let (bar_r, bar_top) = bar.reach();
    // The groove window: the stations that the path's own feeds cover.
    let win = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .flat_map(|m| [f.sr(m.from).0, f.sr(m.to).0])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s), hi.max(s)));
    let sweep = Sweep {
        sg: &sg,
        half,
        leave: law.leave.max(0.0),
        tol: law.tolerance,
        win: (win.0 - half, win.1 + half),
        bar: (bar_r - gap, bar_top - half - gap),
    };
    let leave_word = if law.leave > 0.0 { " or its stock to leave" } else { "" };
    let crosses = |from: &str, to: &str, p: Sr, hit: Hit| match hit {
        Hit::Part => format!(
            "the move from the {from} to the {to} crosses the part{leave_word} with the blade - the blade is {:.3} mm wide and the pick is {}; move the point in line with the cut or clear it",
            law.width,
            said(&f, p)
        ),
        Hit::Stock => format!(
            "the move from the {from} to the {to} takes the side of the blade through the stock beside the groove - the blade is {:.3} mm wide, the pick is {} and the stock stands to radius {:.3}; move the point in line with the cut or clear it",
            law.width,
            said(&f, p),
            bar_r - gap
        ),
    };
    let place = |pick: PathPick, what: &str| -> Result<Sr, String> {
        let p = bar.in_air(&f, pick, what)?;
        on_side(pick, what)?;
        Ok(p)
    };

    if let Some(pick) = picks.first(PickRole::Start) {
        let what = "start point";
        let p = place(pick, what).map_err(refuse)?;
        let (Some(first), Some(open)) = (path.moves.iter().position(|m| m.kind == MoveKind::Feed), path.moves.first().copied()) else {
            return Err(refuse(format!("the path has no pass to start at the {what} - clear it")));
        };
        let cut = path.moves[first];
        let (a, t) = (f.sr(open.from), f.sr(cut.to));
        if bar.crossed(a, p) {
            return Err(refuse(format!("the rapid to the {what} {} crosses the stock - move the point or clear it", said(&f, p))));
        }
        if let Some(hit) = sweep.hit(p, t) {
            return Err(refuse(crosses(what, "first pass", p, hit)));
        }
        if !along(p, t) {
            return Err(refuse(format!(
                "the move from the {what} {} to the first pass does not come down onto the cut - a blade enters along its length; move the point outward of the cut or clear it",
                said(&f, p)
            )));
        }
        let at = f.point(p.1, p.0);
        let lead = [Move { kind: MoveKind::Rapid, to: at, feed: None, arc: None, ..open }, Move { from: at, ..cut }];
        path.moves.splice(..=first, lead);
    }

    if let Some(pick) = picks.first(PickRole::Exit) {
        let what = "exit point";
        let p = place(pick, what).map_err(refuse)?;
        let (Some(last), Some(home)) = (path.moves.iter().rposition(|m| m.kind == MoveKind::Feed), path.moves.last().copied()) else {
            return Err(refuse(format!("the path has no pass to leave at the {what} - clear it")));
        };
        let cut = path.moves[last];
        let (e, h) = (f.sr(cut.to), f.sr(home.to));
        if let Some(hit) = sweep.hit(e, p) {
            return Err(refuse(crosses("last pass", what, p, hit)));
        }
        if !along(p, e) {
            return Err(refuse(format!(
                "the move from the last pass to the {what} {} runs along the surface that the pass cut - a blade leaves along its length; move the point outward of the cut or clear it",
                said(&f, p)
            )));
        }
        if bar.crossed(p, h) {
            return Err(refuse(format!("the rapid from the {what} {} crosses the stock - move the point or clear it", said(&f, p))));
        }
        let at = f.point(p.1, p.0);
        let feed = cut.feed.or(home.feed);
        let tail = [Move { kind: MoveKind::Feed, from: cut.to, to: at, feed, arc: None, ..cut }, Move { kind: MoveKind::Rapid, from: at, feed: None, arc: None, ..home }];
        path.moves.splice(last + 1.., tail);
    }
    Ok(path)
}

#[cfg(test)]
#[path = "start_exit_blade_tests.rs"]
mod tests;
