//! Collinear-vertex strip for the slicer's cycles: a chord end that lies on
//! the straight line between its neighbours carries no boundary and is
//! dropped before the cycle reaches the 1 nm region lattice (#5356).
//!
//! Provenance: removal of vertices within a distance tolerance of the chord
//! of their neighbours is the standard polyline-simplification construction
//! (the distance test of Ramer 1972 / Douglas & Peucker 1973, applied as a
//! greedy forward scan); our own code.
//!
//! Why: a planar wall quad is two triangles, and the plane crosses their
//! shared diagonal at a point that is on the wall's own chord up to float
//! rounding (about 1e-13 mm). Which diagonal a tessellator picks, and the
//! last bit of each vertex, differ between platforms. Snapped to the 1 nm
//! lattice, such a phantom vertex sits up to 0.7 nm off the chord of its
//! snapped neighbours, at a place that depends on the diagonal - and every
//! later polygon union or offset then intersects it at platform-dependent
//! points. Without the phantom, the cycle holds only crossings of real wall
//! edges, which snap alike on every platform.
//!
//! Prime Directive: the strip never moves a vertex. It only removes one,
//! and only when the removed vertex - and every vertex removed in the same
//! run - lies within [`COLLINEAR_TOL`] of the chord that replaces them, so
//! the stripped ring is within `COLLINEAR_TOL` (Hausdorff) of the input.
//! That is a tenth of the lattice unit: below what a `Region` can represent.

use crate::geo2d::Point2;

/// A cycle vertex at most this far (mm) from the chord of its kept
/// neighbours is dropped. 1e-7 mm = 0.1 nm: a million times above the float
/// rounding that puts a diagonal crossing off its wall chord (about
/// 1e-13 mm at part-sized coordinates), and ten times below the 1 nm region
/// lattice (`geo2d::SCALE`), so no boundary the region layer can hold
/// changes by a representable amount.
pub(super) const COLLINEAR_TOL: f64 = 1e-7;

/// Longest run of dropped vertices behind one chord. Each step re-checks
/// its whole run, so the cap bounds the scan at `MAX_RUN` checks per
/// vertex; a longer collinear stretch simply keeps one vertex per cap.
const MAX_RUN: usize = 256;

/// `ring` (a closed cycle, with or without its first vertex repeated at the
/// end) without its collinear vertices, in the same order and from the same
/// start where that start is kept. A ring with no clear corner, or one that
/// would fall under three vertices, is returned as it came: refusing a
/// degenerate cycle stays the caller's (`Loop::new`) job.
pub(super) fn strip(mut ring: Vec<Point2>) -> Vec<Point2> {
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    let n = ring.len();
    if n < 4 {
        return ring;
    }
    let at = |k: usize| ring[k % n];
    // A vertex that is a corner against its own neighbours is always kept:
    // the scan starts there, so its result does not depend on where the
    // cycle walk happened to begin.
    let Some(anchor) = (0..n).find(|&i| off_chord(at(i), at(i + n - 1), at(i + 1))) else {
        return ring;
    };
    let mut keep = vec![true; n];
    let mut kept = n;
    // `from` is the last kept vertex; `from + 1 ..= t` is the run that the
    // chord `from -> t + 1` would replace. Every vertex of the run is
    // checked against that chord, so tolerance never accumulates.
    let mut from = anchor;
    for t in anchor + 1..anchor + n {
        let to = at(t + 1);
        let fits = t - from <= MAX_RUN && (from + 1..=t).all(|m| !off_chord(at(m), at(from), to));
        if fits {
            keep[t % n] = false;
            kept -= 1;
        } else {
            from = t;
        }
    }
    if kept < 3 {
        return ring;
    }
    let mut it = keep.iter();
    ring.retain(|_| it.next().copied().unwrap_or(true));
    ring
}

/// True when `p` is farther than the tolerance from the segment `a`-`b`
/// (the segment, not its line: a spike past either end is a corner). A
/// non-finite distance reads as "off", which keeps the vertex.
fn off_chord(p: Point2, a: Point2, b: Point2) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let s = if len2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dist = (p.x - (a.x + s * dx)).hypot(p.y - (a.y + s * dy));
    dist.is_nan() || dist > COLLINEAR_TOL
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point2 {
        Point2::new(x, y)
    }

    /// Distance from `q` to the closed polyline `ring`.
    fn dist_to_ring(q: Point2, ring: &[Point2]) -> f64 {
        let n = ring.len();
        (0..n)
            .map(|i| {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let len2 = dx * dx + dy * dy;
                let s = if len2 > 0.0 {
                    (((q.x - a.x) * dx + (q.y - a.y) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (q.x - (a.x + s * dx)).hypot(q.y - (a.y + s * dy))
            })
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn midpoints_of_a_square_go_and_its_corners_stay() {
        let ring = vec![
            p(0.0, 0.0),
            p(5.0, 1e-13),
            p(10.0, 0.0),
            p(10.0, 4.0),
            p(10.0, 10.0),
            p(3.0, 10.0),
            p(0.0, 10.0),
            p(-1e-13, 7.0),
            p(0.0, 0.0), // closing repeat, as the cycle walk emits it
        ];
        let out = strip(ring);
        assert_eq!(out, vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)]);
    }

    #[test]
    fn a_start_on_a_collinear_vertex_does_not_survive() {
        // The walk may begin on a phantom; the anchor is the first corner.
        let ring = vec![p(5.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0), p(0.0, 0.0)];
        let out = strip(ring);
        assert_eq!(out, vec![p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0), p(0.0, 0.0)]);
    }

    #[test]
    fn a_corner_just_over_the_tolerance_is_kept() {
        let bump = COLLINEAR_TOL * 1.5;
        let ring = vec![p(0.0, 0.0), p(5.0, -bump), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
        assert_eq!(strip(ring.clone()), ring);
        // ... and one just under it is not.
        let flat = COLLINEAR_TOL * 0.5;
        let ring = vec![p(0.0, 0.0), p(5.0, -flat), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
        assert_eq!(strip(ring).len(), 4);
    }

    #[test]
    fn a_spike_on_the_line_is_a_corner() {
        // (12, 0) is on the line of the bottom edge but past its end.
        let ring = vec![p(0.0, 0.0), p(12.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
        assert_eq!(strip(ring.clone()), ring);
    }

    #[test]
    fn a_shallow_curve_never_drifts_past_the_tolerance() {
        // A bottom edge that sags by 2e-6 mm over 400 vertices: each vertex
        // is within the tolerance of the chord of its own neighbours, but
        // the curve as a whole is 20x the tolerance deep. Dropping every
        // "locally collinear" vertex would flatten it; the run check must
        // keep enough of them.
        let m = 400usize;
        let sag = 2e-6;
        let mut ring: Vec<Point2> = (0..=m)
            .map(|i| {
                let u = i as f64 / m as f64;
                p(10.0 * u, -sag * 4.0 * u * (1.0 - u))
            })
            .collect();
        ring.push(p(10.0, 10.0));
        ring.push(p(0.0, 10.0));
        let out = strip(ring.clone());
        assert!(out.len() < ring.len(), "nothing was dropped");
        assert!(out.len() >= 3);
        let worst = ring.iter().map(|q| dist_to_ring(*q, &out)).fold(0.0, f64::max);
        assert!(worst <= COLLINEAR_TOL, "a dropped vertex is {worst} mm off the stripped ring");
        // Each kept vertex is an input vertex: nothing moved.
        assert!(out.iter().all(|q| ring.contains(q)));
    }

    #[test]
    fn degenerate_rings_pass_through() {
        let tri = vec![p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0)];
        assert_eq!(strip(tri.clone()), tri);
        // All on one line: no corner, returned as it came (Loop::new and
        // the region layer decide what it is).
        let line = vec![p(0.0, 0.0), p(1.0, 0.0), p(2.0, 0.0), p(3.0, 0.0)];
        assert_eq!(strip(line.clone()), line);
        assert_eq!(strip(Vec::new()), Vec::new());
        let nan = vec![p(0.0, 0.0), p(f64::NAN, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
        assert_eq!(strip(nan).len(), 5);
    }
}
