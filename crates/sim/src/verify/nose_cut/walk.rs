//! The column walk of one nose read (#10179). Split from `nose_cut` so that file stays within the line budget.
//!
//! Provenance: the same reading as `nose_cut`: our own height field and the reach of a disc on a straight run. No vendor material consulted.

use super::super::nose_far::Far;
use super::{BLOCK, Nose, NoseHit, OwnCut, STILL};
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::{Dexel, SimOp, cut_surely, reach, subtract_moves};

pub(super) struct Scan<'n> {
    pub(super) nose: &'n Nose,
    pub(super) own: Option<&'n OwnCut>,
    pub(super) atom: Option<SimOp<'static>>,
    pub(super) rim: f64,
    /// Only what is sure counts as cut.
    pub(super) sure: bool,
    pub(super) left: Dexel,
    pub(super) blocks: Blocks,
    pub(super) far: Far,
    pub(super) near: Option<NoseHit>,
    pub(super) meets: Option<NoseHit>,
}

impl Scan<'_> {
    /// Take the cut of `m`, which is within `chord` of what the tool does, out of the stock. A rapid takes nothing.
    pub(super) fn cut(&mut self, m: &Move, chord: f64) {
        let (Some(atom), Some(own)) = (&self.atom, self.own) else {
            return;
        };
        if m.kind == MoveKind::Rapid {
            return;
        }
        // The arc is nowhere further from its chords than a cell.
        let reached = own.radius + 3.0 * self.left.cell;
        if m.segments3(self.left.cell)
            .iter()
            .all(|(a, b)| self.far.is_clear(*a, *b, reached))
        {
            return;
        }
        let mut m = *m;
        m.from.z += own.lift;
        m.to.z += own.lift;
        let chord_tol = self.left.cell * 0.25;
        if self.sure {
            cut_surely(&mut self.left, atom, &m, chord);
        } else {
            subtract_moves(&mut self.left, atom, &[m], chord_tol);
        }
        for (a, b) in m.segments3(chord_tol) {
            if let Some((x, y)) = window(&self.left, a, b, own.radius + 2.0 * self.left.cell) {
                self.blocks.lowered(x, y);
            }
        }
    }

    /// The nose on the straight run of move `at`, which is within `chord` of the move. `None`: a column has no height that is a number.
    pub(super) fn run(
        &mut self,
        at: usize,
        kind: MoveKind,
        (a, b): (Point3, Point3),
        chord: f64,
    ) -> Option<()> {
        let (dx, dy, cell) = (b.x - a.x, b.y - a.y, self.left.cell);
        let foot = self.nose.foot;
        let wide = self.nose.radius - self.nose.allow;
        // From the centre of a cell to its corner.
        let half = cell * std::f64::consts::FRAC_1_SQRT_2;
        let reached = wide + half + chord;
        // On a feed the cutter takes the column down. It stays under the face of the nose, also where the run goes on down from there.
        // A plunge does not go away from its columns.
        let down = if dx.hypot(dy) < STILL {
            0.0
        } else {
            (b.z - a.z).abs()
        };
        let under = self.rim + down <= foot;
        let own = self
            .own
            .filter(|_| kind != MoveKind::Rapid && under)
            .map(|o| o.radius);
        if wide <= 0.0 {
            return Some(());
        }
        let (x, y) = window(&self.left, a, b, reached)?;
        let around = reached + cell * BLOCK as f64;
        for (bx, by) in (y.0 / BLOCK..y.1.div_ceil(BLOCK))
            .flat_map(|by| (x.0 / BLOCK..x.1.div_ceil(BLOCK)).map(move |bx| (bx, by)))
        {
            // After a sure hit only a deeper one counts.
            let level = a.z.min(b.z)
                + foot
                + self
                    .meets
                    .map_or(self.nose.allow, |h| h.deep.max(self.nose.allow));
            let mid = self
                .left
                .center(bx * BLOCK + BLOCK / 2, by * BLOCK + BLOCK / 2);
            if self.blocks.top(bx, by) <= level
                || reach(mid.x - a.x, mid.y - a.y, dx, dy, around).is_none()
                || self.blocks.read(&self.left, bx, by) <= level
            {
                continue;
            }
            for iy in (by * BLOCK).max(y.0)..((by + 1) * BLOCK).min(y.1) {
                for ix in (bx * BLOCK).max(x.0)..((bx + 1) * BLOCK).min(x.1) {
                    let top = self.left.top_at(ix + iy * self.left.nx);
                    if top <= level {
                        continue;
                    }
                    let c = self.left.center(ix, iy);
                    let (wx, wy) = (c.x - a.x, c.y - a.y);
                    let z = |t: f64| a.z + (b.z - a.z) * t;
                    // The nose is over the column from `t0`, and the cutter from `cut` on. Z is linear, so the nose is lowest at one of
                    // the two. A nose that is smaller than the cutter comes to what stands over the cutter then.
                    let deep = |r: f64, cutter: f64| {
                        let (t0, t1) = reach(wx, wy, dx, dy, r)?;
                        let cut = own
                            .map(|o| o + cutter)
                            .filter(|o| *o >= 0.0)
                            .and_then(|o| reach(wx, wy, dx, dy, o))
                            .map_or(1.0, |t| t.0);
                        Some(top - foot - z(t0.min(cut)).min(z(t1.min(cut))))
                    };
                    let Some(near) = deep(reached, -half - chord) else {
                        continue;
                    };
                    if !top.is_finite() {
                        return None;
                    }
                    note(&mut self.near, at, near, self.nose.allow);
                    if let Some(deep) = Some(wide - chord)
                        .filter(|r| *r > 0.0)
                        .and_then(|r| deep(r, chord))
                    {
                        note(&mut self.meets, at, deep, self.nose.allow);
                    }
                }
            }
        }
        Some(())
    }
}

fn note(hit: &mut Option<NoseHit>, at: usize, deep: f64, allow: f64) {
    if deep > allow {
        let first = hit.map_or(NoseHit { at, deep }, |h| NoseHit {
            deep: h.deep.max(deep),
            ..h
        });
        *hit = Some(first);
    }
}

/// The columns within `r` of the box round the run `a` to `b`, as (from, to) in X and in Y.
fn window(d: &Dexel, a: Point3, b: Point3, r: f64) -> Option<((usize, usize), (usize, usize))> {
    Some((
        span(a.x.min(b.x) - r, a.x.max(b.x) + r, d.x0, d.cell, d.nx)?,
        span(a.y.min(b.y) - r, a.y.max(b.y) + r, d.y0, d.cell, d.ny)?,
    ))
}

/// The columns `from..to` of one axis between `lo` and `hi`; `None` for a number that is not finite.
fn span(lo: f64, hi: f64, origin: f64, cell: f64, n: usize) -> Option<(usize, usize)> {
    let index = |v: f64| ((v - origin) / cell).floor();
    let (lo, hi) = (index(lo), index(hi) + 1.0);
    // The clamp keeps the two in the grid.
    (lo.is_finite() && hi.is_finite()).then(|| {
        (
            lo.clamp(0.0, n as f64) as usize,
            hi.clamp(0.0, n as f64) as usize,
        )
    })
}

/// The highest top in each block of columns. A cut only lowers it, so a block that was cut since is read again when it counts.
pub(super) struct Blocks {
    across: usize,
    tops: Vec<f64>,
    cut: Vec<bool>,
}

impl Blocks {
    pub(super) fn of(d: &Dexel) -> Self {
        let (across, down) = (d.nx.div_ceil(BLOCK), d.ny.div_ceil(BLOCK));
        let mut all = Self {
            across,
            tops: vec![f64::INFINITY; across * down],
            cut: vec![true; across * down],
        };
        for by in 0..down {
            for bx in 0..across {
                all.read(d, bx, by);
            }
        }
        all
    }

    /// A block that is not in the field counts.
    fn top(&self, bx: usize, by: usize) -> f64 {
        self.tops
            .get(bx + by * self.across)
            .copied()
            .unwrap_or(f64::INFINITY)
    }

    fn lowered(&mut self, x: (usize, usize), y: (usize, usize)) {
        for by in y.0 / BLOCK..y.1.div_ceil(BLOCK) {
            for bx in x.0 / BLOCK..x.1.div_ceil(BLOCK) {
                if let Some(cut) = self.cut.get_mut(bx + by * self.across) {
                    *cut = true;
                }
            }
        }
    }

    /// [`Self::top`] as `d` is now.
    fn read(&mut self, d: &Dexel, bx: usize, by: usize) -> f64 {
        let k = bx + by * self.across;
        if self.cut.get(k) == Some(&true) {
            let rows = by * BLOCK..((by + 1) * BLOCK).min(d.ny);
            let tops = rows.flat_map(|iy| {
                (bx * BLOCK..((bx + 1) * BLOCK).min(d.nx)).map(move |ix| d.top_at(ix + iy * d.nx))
            });
            // No number: the block is read column by column.
            let top = tops.fold(f64::NEG_INFINITY, |t, top| {
                if top.is_nan() {
                    f64::INFINITY
                } else {
                    t.max(top)
                }
            });
            if let (Some(t), Some(cut)) = (self.tops.get_mut(k), self.cut.get_mut(k)) {
                (*t, *cut) = (top, false);
            }
        }
        self.top(bx, by)
    }

    pub(super) fn highest(&self) -> f64 {
        self.tops.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    }
}
