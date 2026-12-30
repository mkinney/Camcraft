//! #10002: the cutter on a rapid after a leaning cut, on the stock reading of law (d7) ([`super`]). Our own reading of the shop rule "traverse only through air" (machine-tool handbooks); no vendor material consulted.
//!
//! Law (d) ([`super::super::rapids`]) reads each cut of the path as an upright disc: all
//! metal over the line of the tip is gone. A leaning tool did not take the metal on the
//! side that it leans away from, so a later rapid can go through metal that stands with no
//! finding. This law reads each rapid that has a leaning cut before it one more time. The
//! upright cuts clear their column as before, and a leaning cut clears the place of its
//! flutes alone ([`LeaningCuts`]). It only adds findings: what law (d) names stays named.
//!
//! **It names only what is sure to be metal**, because the cutter goes back through its own
//! cuts all the time and a correct program must post. So each doubt about a cut makes the
//! cut larger, the other way round from the shank and the holder:
//!
//! - the tip of the cutter is a stack of slices. The rapid has the slices inside the real
//!   tip, less the tolerance that law (d) grants a leaning rapid. A cut has the slices round
//!   it. A ball that cuts is exact;
//! - a piece of an arc or of a turn is larger by the most that the real tool stands off it;
//! - each cut is larger by the gouge tolerance, so a cusp where two cuts meet is no metal;
//! - the grid of the program ahead bounds each cell from above. A cell stands as high as the
//!   lowest of the eight round it, so a line where two cuts meet is no wall.
//!
//! What stays unseen for that reason: metal in the rapid that is thinner than a slice of the
//! tip, or than half a step of a turn (0.25 mm at the far end of the flutes), the outer cell
//! of what the program ahead left, and a sliver between the lines of the lattice.
//!
//! A turn that a machine can make either way round clears the tool at its two ends alone,
//! and a rapid that can not be read is named.

use super::super::midpose;
use super::super::probe::{Cutter, Prof};
use super::super::rapid_stack::StandingStock;
use super::super::rapid_stack_lean_cuts::{CutShape, LeaningCuts, upright_only_path};
use super::super::rest::Rest;
use super::super::stock_top_shell::closed_shell;
use super::super::types::{Mode, VerifyContext, Warning};
use super::super::upright::is_upright;
use super::{Band, Pose, Reading, meets_as, read};

use crate::cl::{MoveKind, Toolpath, normalize_axis};

/// How many slices stand for a tip that is no cylinder.
const SLICES: usize = 8;
/// The least that the cutter of a rapid is smaller by, mm: rounding.
const LEAST: f64 = 1e-3;
/// What two slices of a cut go into each other, mm: rounding.
const JOIN: f64 = 1e-6;
/// How many places of a rapid are read on one lattice.
const PLACES: usize = 40;

/// A part of the cutter from `z0` to `z1` up the axis: the cylinder in it, and the one round it.
struct Slice {
    z0: f64,
    z1: f64,
    inner: f64,
    outer: f64,
}

/// The cutter from the tip to the end of its flutes, bottom-up. Empty when the numbers
/// describe no tool.
fn slices(cx: &VerifyContext) -> Vec<Slice> {
    let judged = Cutter::judged(cx.tool, cx.cutter);
    let mut out = Vec::new();
    for a in judged.atoms().iter().filter(|a| a.z0 < judged.flute_len && a.z1 <= judged.flute_len + LEAST) {
        let n = if matches!(a.prof, Prof::Flat(_)) { 1 } else { SLICES };
        // The radius of a round tip grows with the root of the height.
        let round = matches!(a.prof, Prof::Bull { .. } | Prof::Ball(_) | Prof::Zone { .. });
        let at = |k: usize| {
            let t = k as f64 / n as f64;
            a.z0 + (a.z1 - a.z0) * if round { t * t } else { t }
        };
        // Each profile is concave, so its least radius is at an end.
        out.extend((0..n).map(|k| (at(k), at(k + 1))).map(|(z0, z1)| Slice { z0, z1, inner: a.rho(z0).min(a.rho(z1)), outer: a.rho_peak(z0, z1) }));
    }
    out
}

/// The cutter that a rapid has for sure: its slices less the tolerance of law (d) at a
/// leaning rapid ([`super::super::rapids_posed`]).
fn bands(cx: &VerifyContext) -> Vec<Band> {
    if matches!(cx.mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return Vec::new();
    }
    let less = cx.tightened(cx.gouge_tol.max(0.0) + cx.finish_tol.unwrap_or(0.0).max(0.0)).max(LEAST);
    let slices = slices(cx);
    let end = slices.iter().map(|s| s.z1).fold(0.0, f64::max);
    let band = |s: &Slice| {
        let (z0, z1) = (s.z0 + less, if s.z1 < end { s.z1 } else { s.z1 - less });
        (z1 > z0 && s.inner > less).then_some((z0, s.inner - less, z1 - z0))
    };
    slices.iter().filter_map(band).collect()
}

/// The cutter that a leaning cut has at the most.
fn cut_shapes(cx: &VerifyContext) -> Vec<CutShape> {
    if let Some(ball) = CutShape::from_context(cx).filter(|s| s.ball.is_some()) {
        return vec![CutShape { outer: true, ..ball }];
    }
    slices(cx).iter().map(|s| CutShape { r: s.outer, s0: s.z0 - JOIN, s1: s.z1 + JOIN, ball: None, outer: true }).collect()
}

/// The rapids of `path` after its first leaning cut whose cutter comes under the stock top.
/// Cheap: it reads no grid and no cut, so the caller cuts the program ahead only when a
/// rapid is left.
#[must_use]
pub fn leaning_cut_rapid_suspects(path: &Toolpath, cx: &VerifyContext) -> Vec<usize> {
    let bands = bands(cx);
    if bands.is_empty() {
        return Vec::new();
    }
    let poses = midpose::poses(path);
    let leans = |p: Pose| p.is_some_and(|a| normalize_axis(a).is_none_or(|a| !is_upright(&a)));
    let cuts = |(m, &(from, to)): (&crate::cl::Move, &(Pose, Pose))| m.kind != MoveKind::Rapid && (leans(from) || leans(to));
    let Some(first) = path.moves.iter().zip(&poses).position(cuts) else { return Vec::new() };
    let cx = &VerifyContext { model_excess: 0.0, ..cx.clone() };
    let rapids = path.moves.iter().zip(&poses).enumerate().skip(first + 1).filter(|(_, (m, _))| m.kind == MoveKind::Rapid);
    rapids.filter(|(_, (m, pose))| !matches!(read(m, **pose, &bands, cx), Reading::Clear)).map(|(i, _)| i).collect()
}

/// Name each of the `suspects` ([`leaning_cut_rapid_suspects`]) whose cutter meets stock that
/// stands at the rapid. `warns` are the findings so far: a rapid that they name as a rapid in
/// stock or a shank hit is not named again. `bodies` as [`super::super::verify_bodies`] reads
/// them.
pub fn leaning_cut_rapid_hits(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    suspects: &[usize],
    stock: &StandingStock<'_>,
    warns: &mut Vec<Warning>,
) {
    let named = |w: &Warning, i: usize| matches!(*w, Warning::ShankHit { at, .. } | Warning::RapidInStock { at } if at == i);
    let open: Vec<usize> = suspects.iter().copied().filter(|&i| !warns.iter().any(|w| named(w, i))).collect();
    if open.is_empty() {
        return;
    }
    // The mesh of the stock is inside the true one by the excess. What the mesh holds is sure.
    let cx = &VerifyContext { model_excess: 0.0, ..cx.clone() };
    let (bands, poses) = (bands(cx), midpose::poses(path));
    let Some(upright) = upright_only_path(path, &poses, cx.mode) else { return };
    let rest = Rest::new(&upright, cx, cx.gouge_tol, bodies);
    // Larger by the gouge tolerance: a cusp thinner than that, where two cuts meet, is no metal.
    let cuts = LeaningCuts::of(path, &poses, &cut_shapes(cx), cx.gouge_tol, -cx.gouge_tol.max(LEAST));
    // An open shell bounds nothing: the raw stock then stands to its cap.
    let stock = &StandingStock { solid: stock.solid.filter(|s| stock.prior.is_none() && closed_shell(s)), ..*stock };
    for i in open {
        let (Some(m), Some(&pose)) = (path.moves.get(i), poses.get(i)) else { continue };
        let hit = match read(m, pose, &bands, cx) {
            Reading::Clear => false,
            Reading::Unread => true,
            // A long rapid in parts: one lattice over all of it can be too large to read.
            Reading::Low(placed) => placed.chunks(PLACES * bands.len().max(1)).any(|p| meets_as(&rest, &cuts, stock, i, p, true)),
        };
        if hit {
            warns.push(Warning::RapidInStock { at: i });
        }
    }
}

#[cfg(test)]
#[path = "rapid_stack_lean_10002_tests.rs"]
mod tests;
