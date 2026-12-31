//! The spindle nose against the stock while an upright tool works (#10179). A nose that is wider than the channel it goes down
//! into runs in the walls of that channel, and no part of the tool under it touches them.
//!
//! The nose is the cylinder that stands on the top of the assembly ([`super::way_out`]). It is read against a height field: the
//! stock that stands before the operation. The own cuts of the path are taken out of it move by move, because a path that clears
//! a wide floor makes the room that its nose goes down into.
//!
//! **No place is left out.** The nose is wider than the cutter, so it comes over the stock ahead before the cutter does. A column counts
//! from the moment that the nose is over it to the moment that the cutter is: from then on it is no higher than the cutter leaves it.
//!
//! A cell of the field has one height. So the read has two radii: a column whose centre is under the nose is met, and one that
//! only its cell reaches is near ([`NoseRead`]). The caller asks a finer field where the answer is near. That read convicts. It
//! acquits nothing, because a fin can stand between two centres. [`Nose::surely_clear`] acquits: over a field that is nowhere
//! under the stock, where a cut takes only the cells that it covers whole.
//!
//! A tool that leans is not read here, except one axis that does not change ([`super::nose_pose`]). A changing axis is named ([`super::nose_lean`]).
//!
//! Provenance: our own reading of the shop rule that the spindle stays clear of standing stock (machine-tool handbooks), over our
//! own height field; the reach of a disc on a straight run is plane geometry. No vendor material consulted.

use super::Cutter;
use super::nose_far::Far;
use super::way_out::top;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::stock_sim::{Dexel, SimOp, check_ops, rim_rise};

mod walk;

/// The side of a block of columns that has one highest top.
pub(super) const BLOCK: usize = 16;
/// A sloped run is read in parts that go down by no more than this, mm.
const DROP: f64 = 0.25;
/// The most parts of one run.
const MOST_PARTS: f64 = 256.0;

/// A run that is shorter than this in the plane is a plunge, mm.
pub(super) const STILL: f64 = 1e-8;
/// The chord error of an arc, in cells.
const ARC: f64 = 0.1;
/// The chord error of an arc that is only read for its lowest point, mm.
const CHORD: f64 = 1e-3;

/// The nose over a tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nose {
    pub radius: f64,
    /// From the tip to the face of the nose, mm.
    pub foot: f64,
    /// How far it can go into the stock with no finding, mm. Under 0: the stock can be larger than its field.
    pub allow: f64,
}

/// What the tool of the path surely takes away: `lift` over the tip of each move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnCut {
    pub radius: f64,
    pub ball: bool,
    pub cone: Option<f64>,
    pub corner: Option<f64>,
    pub lift: f64,
}

/// Where the nose is in the stock: the first move, and how deep it goes at the deepest one, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoseHit {
    pub at: usize,
    pub deep: f64,
}

/// One read of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoseRead {
    Clear,
    /// The nose is closer to the stock than the cells can tell.
    Near(NoseHit),
    Meets(NoseHit),
}

impl Nose {
    /// The nose of `radius` that stands on the top of `cutter`.
    #[must_use]
    pub fn on(cutter: &Cutter, radius: f64, allow: f64) -> Self {
        Self {
            radius,
            foot: top(cutter),
            allow,
        }
    }

    /// Does the tool stand upright on each move of `path`, but for float noise?
    #[must_use]
    pub fn stands_on(path: &Toolpath) -> bool {
        path.moves
            .iter()
            .all(|m| m.axis.is_none_or(|a| super::upright::is_upright(&a)))
    }

    /// Does the face of the nose go under `z` on `path`? The path is upright. A number that is not finite counts.
    #[must_use]
    pub fn goes_under(&self, path: &Toolpath, z: f64) -> bool {
        let clear = |low: f64| low + self.foot + self.allow >= z;
        !start(path).is_none_or(|from| clear(from.z))
            || !path.moves.iter().all(|m| match m.arc {
                // An arc in a vertical plane can go under its ends.
                Some(a) if !a.plane.is_xy() => m
                    .segments3(CHORD)
                    .iter()
                    .all(|(a, b)| clear(a.z.min(b.z) - CHORD)),
                _ => clear(m.to.z),
            })
    }

    /// Read `path` over `stock`, the field that stands before it. `own`: what its tool cuts (`None`: nothing that counts).
    /// `None`: a move leans or turns the part, or a number is not finite.
    #[must_use]
    pub fn read(&self, path: &Toolpath, own: Option<&OwnCut>, stock: &Dexel) -> Option<NoseRead> {
        let scan = self.scan(path, own, stock, false)?;
        Some(match (scan.meets, scan.near) {
            (Some(hit), _) => NoseRead::Meets(hit),
            (None, Some(hit)) => NoseRead::Near(hit),
            (None, None) => NoseRead::Clear,
        })
    }

    /// Is the nose clear of the solid that `stock` covers, on the whole of `path`? `stock` is nowhere under that solid
    /// ([`Dexel::covering`], [`crate::stock_sim::simulate_sure`]), and the own cuts take only the cells that they cover whole. So `true`
    /// is a proof, and `false` is none.
    #[must_use]
    pub fn surely_clear(&self, path: &Toolpath, own: Option<&OwnCut>, stock: &Dexel) -> bool {
        self.scan(path, own, stock, true)
            .is_some_and(|scan| scan.near.is_none())
    }

    fn scan<'n>(
        &'n self,
        path: &Toolpath,
        own: Option<&'n OwnCut>,
        stock: &Dexel,
        sure: bool,
    ) -> Option<walk::Scan<'n>> {
        let numbers = [self.radius, self.foot, self.allow, stock.cell];
        if !path.all_finite() || !numbers.iter().all(|n| n.is_finite()) || stock.cell <= 0.0 {
            return None;
        }
        if !Self::stands_on(path) || path.moves.iter().any(|m| m.rotary.is_some()) {
            return None;
        }
        let atom = own.map(|o| SimOp {
            moves: &[],
            radius: o.radius,
            ball: o.ball,
            cone: o.cone,
            corner: o.corner,
        });
        if atom.is_some_and(|a| check_ops(&[a]).is_err())
            || own.is_some_and(|o| !o.lift.is_finite())
        {
            return None;
        }
        // How far over the tip the cutter leaves a column that it was over.
        let rim = atom
            .as_ref()
            .and_then(rim_rise)
            .zip(own)
            .map_or(f64::INFINITY, |(rim, own)| rim + own.lift);
        let blocks = walk::Blocks::of(stock);
        let high = blocks.highest();
        // The columns that the nose is over on each move are left out, and with them each run and each cut that is far from the others.
        // The answer is the same.
        let reached =
            self.radius - self.allow + stock.cell * (std::f64::consts::FRAC_1_SQRT_2 + ARC);
        let lowest = lowest(path);
        let far = Far::of(stock, lowest + self.foot + self.allow);
        let mut scan = walk::Scan {
            nose: self,
            own,
            atom,
            rim,
            sure,
            left: stock.clone(),
            blocks,
            far,
            near: None,
            meets: None,
        };
        let mut cut = 0;
        for (i, m) in path.moves.iter().enumerate() {
            // The first rapid comes from a place that is not known: it is read at its end.
            let m = if i == 0 && m.kind == MoveKind::Rapid {
                Move {
                    from: m.to,
                    arc: None,
                    ..*m
                }
            } else {
                *m
            };
            // After a sure hit only a deeper one counts.
            let level = scan.meets.map_or(self.allow, |h| h.deep.max(self.allow));
            if m.from.z.min(m.to.z) + self.foot + level >= high
                && m.arc.is_none_or(|a| a.plane.is_xy())
            {
                continue;
            }
            let runs = m.segments3(stock.cell * ARC);
            if runs
                .iter()
                .all(|(a, b)| a.z.min(b.z) >= lowest && scan.far.is_clear(*a, *b, reached))
            {
                continue;
            }
            for ahead in path.moves.get(cut..i).unwrap_or_default() {
                scan.cut(ahead, 0.0);
            }
            cut = i + 1;
            let chord = if m.arc.is_some() {
                stock.cell * ARC
            } else {
                0.0
            };
            for (a, b) in runs {
                for (a, b) in parts(a, b) {
                    scan.run(i, m.kind, (a, b), chord)?;
                    if sure && scan.near.is_some() {
                        return Some(scan);
                    }
                    scan.cut(&Move::new(m.kind, a, b, None), chord);
                }
            }
        }
        Some(scan)
    }
}

/// The lowest Z of the tip on `path`, but for the depth of an arc in a vertical plane.
fn lowest(path: &Toolpath) -> f64 {
    path.moves
        .iter()
        .map(|m| m.to.z)
        .chain(start(path).map(|p| p.z))
        .fold(f64::INFINITY, f64::min)
}

/// Where the first move starts. A first rapid comes from a place that is not known.
fn start(path: &Toolpath) -> Option<Point3> {
    path.moves
        .first()
        .filter(|m| m.kind != MoveKind::Rapid)
        .map(|m| m.from)
}

/// `a` to `b` in parts: a run that goes down takes its own stock away before the nose is under it.
fn parts(a: Point3, b: Point3) -> impl Iterator<Item = (Point3, Point3)> {
    let still = (b.x - a.x).hypot(b.y - a.y) < STILL;
    let n = if still {
        1.0
    } else {
        ((b.z - a.z).abs() / DROP).ceil().clamp(1.0, MOST_PARTS)
    };
    let at = move |k: f64| {
        let t = k / n;
        Point3::new(
            a.x + (b.x - a.x) * t,
            a.y + (b.y - a.y) * t,
            a.z + (b.z - a.z) * t,
        )
    };
    // `n` is a whole number up to MOST_PARTS.
    (0..n as usize).map(move |k| (at(k as f64), at(k as f64 + 1.0)))
}

#[cfg(test)]
#[path = "nose_cut_tests.rs"]
mod tests;
