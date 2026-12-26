//! The plate that a copy of a pattern folder stands on with the first place (#9212), and what the blocks of the other copies fill
//! past its edge (#9270).
//!
//! A copy that is as far away as the stock is wide has a block of its own. A nearer copy stands on the plate of the first place.
//! Past the edge of that plate it meets nothing, but for such a block of another copy: a copy between two blocks that touch
//! stands on the two of them.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use super::copies::{V, near, sub};

/// Float noise of a size (mm).
const SAME: f64 = 1e-6;

/// x0, x1, y0, y1.
pub(super) type Rect = [f64; 4];

/// One plate holds the first place and the copy at `at`.
#[derive(Clone)]
pub(super) struct Plate {
    at: V,
    block: Rect,
    /// What the blocks of other copies fill of the plate of the first place, as this copy sees it.
    beside: Vec<Rect>,
    pub(super) bottom: f64,
}

/// Two blocks beside each other are at least one block apart along an axis: a shorter shift stays on one plate.
fn on_the_first(block: Rect, c: V) -> bool {
    c[0].abs() < block[1] - block[0] - SAME && c[1].abs() < block[3] - block[2] - SAME
}

/// The part of `block` that `block` moved by `v` fills.
fn met(block: Rect, v: V) -> Option<Rect> {
    let [x0, x1, y0, y1] = block;
    let m = [x0.max(x0 + v[0]), x1.min(x1 + v[0]), y0.max(y0 + v[1]), y1.min(y1 + v[1])];
    (m[1] - m[0] > SAME && m[3] - m[2] > SAME).then_some(m)
}

fn holds(a: Rect, b: Rect) -> bool {
    a[0] <= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] >= b[3]
}

impl Plate {
    /// The plate of the copy at `at`; none for a copy that has a block of its own. `places` are all the places where the
    /// program cuts, of this folder and of the others: each one past the first block shows a block there.
    pub(super) fn of(at: V, places: &[V], block: Rect, bottom: f64) -> Option<Self> {
        if !on_the_first(block, at) {
            return None;
        }
        let mut beside: Vec<Rect> = Vec::new();
        for r in places.iter().filter(|c| !on_the_first(block, **c)).filter_map(|c| met(block, sub(*c, at))) {
            if !beside.iter().any(|b| holds(*b, r)) {
                beside.retain(|b| !holds(r, *b));
                beside.push(r);
            }
        }
        Some(Self { at, block, beside, bottom })
    }

    /// Where stock can stand as this copy sees it: its part of the plate of the first place, and the blocks beside it.
    pub(super) fn parts(&self) -> Vec<Rect> {
        // The first place is at `-at` as this copy sees it.
        met(self.block, sub([0.0; 3], self.at)).into_iter().chain(self.beside.iter().copied()).collect()
    }

    /// The box round all of [`Self::parts`].
    pub(super) fn bounds(&self) -> (f64, f64, f64, f64) {
        let none = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
        let [x0, x1, y0, y1] = self.parts().iter().fold(none, |b, p| [b[0].min(p[0]), b[1].max(p[1]), b[2].min(p[2]), b[3].max(p[3])]);
        (x0, x1, y0, y1)
    }

    /// The copy at the first place.
    pub(super) fn is_first(&self) -> bool {
        near(self.at, [0.0; 3])
    }

    /// Its numbers, for a key.
    pub(super) fn numbers(&self) -> Vec<f64> {
        let mut out = self.at.to_vec();
        out.extend(self.block);
        out.extend([self.bottom, self.beside.len() as f64]);
        out.extend(self.beside.iter().flatten());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Rect = [-50.0, 50.0, -20.0, 20.0];

    fn plate(at: f64, places: &[f64]) -> Option<Plate> {
        let places: Vec<V> = places.iter().map(|y| [0.0, *y, 0.0]).collect();
        Plate::of([0.0, at, 0.0], &places, BLOCK, 0.0)
    }

    #[test]
    fn a_copy_sees_the_first_plate_and_each_block_that_reaches_it() {
        let parts = |at, own: &[f64]| plate(at, own).expect("on the plate").parts();
        assert_eq!(parts(-20.0, &[0.0, -20.0]), [[-50.0, 50.0, 0.0, 20.0]], "one plate: air past its edge");
        assert_eq!(parts(-20.0, &[0.0, -20.0, -40.0]), [[-50.0, 50.0, 0.0, 20.0], [-50.0, 50.0, -20.0, 0.0]], "two blocks that touch");
        assert_eq!(parts(-30.0, &[0.0, -30.0, -60.0]), [[-50.0, 50.0, 10.0, 20.0], [-50.0, 50.0, -20.0, -10.0]], "20 mm of air between them");
        assert_eq!(parts(0.0, &[0.0, -20.0, -40.0]), [BLOCK], "the first place sees its own block");
        assert!(plate(-40.0, &[0.0, -40.0]).is_none(), "a block of its own");
    }

    #[test]
    fn the_box_round_the_parts_holds_the_block_beside() {
        assert_eq!(plate(-20.0, &[0.0, -20.0, -40.0]).expect("plate").bounds(), (-50.0, 50.0, -20.0, 20.0));
        assert_eq!(plate(-20.0, &[0.0, -20.0]).expect("plate").bounds(), (-50.0, 50.0, 0.0, 20.0));
    }

    #[test]
    fn a_block_beside_is_in_the_key() {
        assert_ne!(plate(-20.0, &[0.0, -20.0]).expect("plate").numbers(), plate(-20.0, &[0.0, -20.0, -40.0]).expect("plate").numbers());
    }
}
