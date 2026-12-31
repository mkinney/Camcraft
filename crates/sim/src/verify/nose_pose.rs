//! A spindle nose on a tool that keeps one axis (#10225). The path, the stock and the cuts ahead are turned into the frame whose +Z is
//! that axis, and the upright read ([`Nose::read`]) judges them there. A path whose axis changes, or that turns the part, is not read here:
//! the caller names it.
//!
//! Provenance: a rigid frame ([`crate::cl::TiltedFrame`]) and the upright height field. No vendor material consulted.

use super::nose_cut::{Nose, NoseHit, NoseRead, OwnCut};
use crate::cl::{Move, MoveKind, TiltedFrame, Toolpath, normalize_axis};
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::{Dexel, SimOp, auto_cell, simulate, simulate_sure};

/// How often the cell is halved where the nose is near the stock. The same bound as the upright read.
const HALVINGS: i32 = 3;
/// A cell this fine is not halved again, mm.
const FINE: f64 = 0.1;
/// The chord error of an arc before it is read as an upright run, mm.
const CHORD: f64 = 0.1;
/// Two stated axes closer than this are the same one.
const SAME: f64 = 1e-8;

/// One cut ahead of the operation, in the setup frame: moves that share the tool axis, and the cylinder that takes them.
#[derive(Clone, Copy)]
pub struct PriorCut<'a> {
    pub moves: &'a [Move],
    pub radius: f64,
}

/// What the posed read says. `Clear` is a proof. `Unsure` found no hit and no proof. `Hit` is a centre under the nose (`near`: only a cell).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PoseSeen {
    Clear,
    Unsure,
    Hit(NoseHit, bool),
}

/// The one axis of `path`, when every cutting move states it, none of them is upright, none turns the part, and every number is finite.
#[must_use]
pub fn constant_axis(path: &Toolpath) -> Option<[f64; 3]> {
    if path.moves.is_empty() || !path.all_finite() || path.moves.iter().any(|m| m.rotary.is_some())
    {
        return None;
    }
    let mut axis = None;
    for m in &path.moves {
        let Some(raw) = m.axis else {
            if m.kind == MoveKind::Rapid {
                continue;
            }
            return None;
        };
        let a = normalize_axis(raw)?;
        if super::upright::is_upright(&a) {
            return None;
        }
        match axis {
            None => axis = Some(a),
            Some(b) if !same_axis(a, b) => return None,
            Some(_) => {}
        }
    }
    axis
}

/// Read `nose` on `path` against `stock`, after `priors`, in the frame of the tool. `radius` is the tool that sets the cell.
/// `own` is what this tool takes, with its lift along the tool. `None`: the axis is not one constant lean, a cut ahead does not share
/// it, or the stock has no area in the tool's plane.
#[must_use]
pub fn read_posed(
    nose: &Nose,
    path: &Toolpath,
    own: Option<&OwnCut>,
    stock: &[Triangle],
    priors: &[PriorCut<'_>],
    radius: f64,
) -> Option<PoseSeen> {
    let axis = constant_axis(path)?;
    if !(radius.is_finite() && radius > 0.0) || stock.is_empty() {
        return None;
    }
    let frame = TiltedFrame::new(Point3::ZERO, axis)?;
    if priors
        .iter()
        .any(|p| !(p.radius.is_finite() && p.radius > 0.0) || !shares(p.moves, axis))
    {
        return None;
    }
    let local_stock = frame.local_facets(stock);
    let local_path = upright_path(&frame, path)?;
    let prior_moves: Vec<Vec<Move>> = priors
        .iter()
        .map(|p| upright_moves(&frame, p.moves))
        .collect::<Option<_>>()?;
    let (span_x, span_y) = spans(&local_stock)?;
    let mut last: Option<(PoseSeen, f64)> = None;
    for k in 0..=HALVINGS {
        let r = radius * 0.5_f64.powi(k);
        let cell = auto_cell(r, span_x, span_y);
        if proved(
            nose,
            &local_path,
            own,
            &local_stock,
            priors,
            &prior_moves,
            cell,
        ) {
            return Some(PoseSeen::Clear);
        }
        let mut dex = Dexel::from_facets(&local_stock, cell).ok()?;
        if !prior_moves.is_empty() {
            let ops = sim_ops(&prior_moves, priors);
            simulate(&mut dex, &ops).ok()?;
        }
        if last.is_some_and(|(_, was)| dex.cell > 0.99 * was) {
            break;
        }
        let seen = match nose.read(&local_path, own, &dex)? {
            NoseRead::Clear => PoseSeen::Unsure,
            NoseRead::Near(hit) => PoseSeen::Hit(hit, true),
            NoseRead::Meets(hit) => PoseSeen::Hit(hit, false),
        };
        let fine = dex.cell;
        last = Some((seen, fine));
        if fine <= FINE || matches!(seen, PoseSeen::Hit(_, false)) {
            break;
        }
    }
    last.map(|(seen, _)| seen)
}

fn same_axis(a: [f64; 3], b: [f64; 3]) -> bool {
    (a[0] - b[0]).hypot((a[1] - b[1]).hypot(a[2] - b[2])) < SAME
}

/// Does every cutting move of `moves` state `axis`, and no move turn the part?
fn shares(moves: &[Move], axis: [f64; 3]) -> bool {
    moves.iter().all(|m| {
        m.rotary.is_none()
            && match m.axis {
                Some(a) => normalize_axis(a).is_some_and(|a| same_axis(a, axis)),
                None => m.kind == MoveKind::Rapid,
            }
    })
}

fn spans(facets: &[Triangle]) -> Option<(f64, f64)> {
    let mut x = (f64::INFINITY, f64::NEG_INFINITY);
    let mut y = (f64::INFINITY, f64::NEG_INFINITY);
    for t in facets {
        for p in [t.a, t.b, t.c] {
            if !p.is_finite() {
                return None;
            }
            x = (x.0.min(p.x), x.1.max(p.x));
            y = (y.0.min(p.y), y.1.max(p.y));
        }
    }
    (x.1 > x.0 && y.1 > y.0).then_some((x.1 - x.0, y.1 - y.0))
}

fn upright_path(frame: &TiltedFrame, path: &Toolpath) -> Option<Toolpath> {
    Some(Toolpath::new(upright_moves(frame, &path.moves)?))
}

fn upright_moves(frame: &TiltedFrame, moves: &[Move]) -> Option<Vec<Move>> {
    let mut out = Vec::new();
    for m in moves {
        if m.rotary.is_some() || !m.from.is_finite() || !m.to.is_finite() {
            return None;
        }
        for (a, b) in m.segments3(CHORD) {
            out.push(Move::new(
                m.kind,
                frame.to_local(a),
                frame.to_local(b),
                m.feed,
            ));
        }
    }
    Some(out)
}

fn sim_ops<'a>(moves: &'a [Vec<Move>], priors: &[PriorCut<'_>]) -> Vec<SimOp<'a>> {
    moves
        .iter()
        .zip(priors)
        .map(|(m, p)| SimOp {
            moves: m,
            radius: p.radius,
            ball: false,
            cone: None,
            corner: None,
        })
        .collect()
}

/// Is the nose surely clear of a field that is nowhere under the stock, less the sure cuts ahead?
fn proved(
    nose: &Nose,
    path: &Toolpath,
    own: Option<&OwnCut>,
    stock: &[Triangle],
    priors: &[PriorCut<'_>],
    moves: &[Vec<Move>],
    cell: f64,
) -> bool {
    let Ok(mut dex) = Dexel::covering(stock, cell) else {
        return false;
    };
    if !moves.is_empty() {
        let ops = sim_ops(moves, priors);
        if simulate_sure(&mut dex, &ops).is_err() {
            return false;
        }
    }
    nose.surely_clear(path, own, &dex)
}

#[cfg(test)]
#[path = "nose_pose_tests.rs"]
mod tests;
