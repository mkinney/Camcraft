//! #10225: a tool that keeps one axis. The stock and the cuts ahead are read in the frame of that axis ([`crate::verify::read_posed`]).
//! A path whose axis changes, a part that turns, a mill-turn, a copy, a carried stock or a tool that is not an end mill stays on the
//! naming path. Provenance: the upright read, turned with the tool. No vendor material consulted.

use flecs_ecs::prelude::World;

use super::Operation;
use super::nose_in_stock::Found;
use super::nose_in_stock_job::THIN;
use crate::cl::{Move, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machine::{Kind, Machine};
use crate::model;
use crate::verify::{Cutter, Nose, OwnCut, PoseSeen, PriorCut, read_posed};

/// A place this far from the work zero is another copy.
const HERE: f64 = 1e-6;

/// One operation, as the posed read needs it.
pub(super) struct Ask<'a> {
    pub world: &'a World,
    pub op_name: &'a str,
    pub op: &'a Operation,
    pub path: &'a Toolpath,
    pub nose: Nose,
    pub own: &'a [Triangle],
    pub kind: Kind,
    pub places: &'a [[f64; 3]],
    pub beside: &'a [[f64; 3]],
    pub standing: &'a [Point3],
    pub housing: Option<(f64, f64)>,
    pub machine: Option<&'a Machine>,
    pub cutter: &'a Cutter,
}

/// The posed answer, or `None` when this operation is not one constant lean that the height field can read.
pub(super) fn judge(ask: &Ask<'_>) -> Option<Found> {
    if ask.kind == Kind::MillTurn
        || ask.housing.is_none()
        || ask.machine.is_some_and(|m| m.spindle_nose_only)
    {
        return None;
    }
    if !ask.standing.is_empty() || !ask.beside.is_empty() || !plain(ask.cutter) {
        return None;
    }
    if ask.places.is_empty() || ask.places.iter().any(|p| p.iter().any(|v| v.abs() > HERE)) {
        return None;
    }
    let ahead = ahead(ask.world, ask.op_name, ask.op)?;
    let refs: Vec<PriorCut<'_>> = ahead
        .iter()
        .map(|a| PriorCut {
            moves: &a.moves,
            radius: a.radius,
        })
        .collect();
    let own_cut = OwnCut {
        radius: ask.cutter.radius,
        ball: false,
        cone: None,
        corner: None,
        lift: 0.0,
    };
    let seen = read_posed(
        &ask.nose,
        ask.path,
        Some(&own_cut),
        ask.own,
        &refs,
        ask.cutter.radius,
    )?;
    Some(match seen {
        PoseSeen::Clear => Found::Clear,
        PoseSeen::Unsure => Found::Unread(THIN.into()),
        PoseSeen::Hit(hit, near) => Found::Hold(hit, near),
    })
}

struct Ahead {
    moves: Vec<Move>,
    radius: f64,
}

/// The end-mill cuts before `op_name` in this setup. `None`: one of them is not an end mill on one axis, or the program cannot be read.
fn ahead(world: &World, op_name: &str, op: &Operation) -> Option<Vec<Ahead>> {
    let ops = crate::posting::program_ops(world).ok()?;
    let mut out = Vec::new();
    let mut seen = false;
    for (name, e) in ops {
        if name == op_name {
            seen = true;
            break;
        }
        if crate::active_program::is_suppressed(world, &e) {
            continue;
        }
        let prior = model::operation_of(world, &e)?;
        if prior.setup.as_deref() != op.setup.as_deref() {
            continue;
        }
        let path = model::toolpath_of(world, &e)?;
        if path.path.moves.is_empty() {
            continue;
        }
        let cutter = super::tilted_retract::cutter_of(world, &prior).ok()?;
        if !plain(&cutter) {
            return None;
        }
        out.push(Ahead {
            moves: path.path.moves,
            radius: cutter.radius,
        });
    }
    seen.then_some(out)
}

/// A square end mill: the cylinder the upright stock field subtracts. A point, a ball, a bull nose or a form is not that cylinder.
fn plain(c: &Cutter) -> bool {
    c.radius.is_finite()
        && c.radius > 0.0
        && c.corner_r == 0.0
        && c.tip_angle == 0.0
        && c.undercut.is_none()
        && c.outline.is_none()
        && c.pilot.is_none()
}
