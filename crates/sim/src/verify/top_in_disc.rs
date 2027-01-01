//! #10299: the highest point of a closed mesh under a disc, exact for its flat faces. The undercut law ([`super::undercut`])
//! reads the metal there that the sliced outline of the stock misses. Provenance: a linear height over a convex shape is highest
//! at a corner of it, or at the rim point that the slope points to (linear programming, textbook material); our own code.

use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

/// The highest Z of `facets` inside the closed disc `(c, r)`; `NEG_INFINITY` where the disc meets no facet. A disc or a facet
/// that is not finite is unknown: `NAN`, which the caller reads as material.
pub(super) fn top_in_disc(facets: &[Triangle], c: Point2, r: f64) -> f64 {
    if !(c.x.is_finite() && c.y.is_finite() && r.is_finite()) {
        return f64::NAN;
    }
    let r = r.max(0.0);
    let mut top = f64::NEG_INFINITY;
    for t in facets {
        let p = [t.a, t.b, t.c];
        if p.iter().any(|v| !(v.x.is_finite() && v.y.is_finite() && v.z.is_finite())) {
            return f64::NAN;
        }
        let span = |f: fn(&Point3) -> f64| {
            p.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
        };
        let ((x0, x1), (y0, y1)) = (span(|v| v.x), span(|v| v.y));
        // Not over the disc, or nowhere higher than what is found already.
        if x0 > c.x + r || x1 < c.x - r || y0 > c.y + r || y1 < c.y - r || span(|v| v.z).1 <= top {
            continue;
        }
        for k in 0..3 {
            top = top.max(edge_top(&p[k], &p[(k + 1) % 3], c, r));
        }
        top = top.max(rim_top(&p, c, r));
    }
    top
}

/// The highest Z of the edge `a..b` inside the disc.
fn edge_top(a: &Point3, b: &Point3, c: Point2, r: f64) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (ex, ey) = (a.x - c.x, a.y - c.y);
    let (dd, ed, ee) = (dx * dx + dy * dy, ex * dx + ey * dy, ex * ex + ey * ey - r * r);
    if dd <= f64::EPSILON {
        // An upright edge is one point in XY.
        return if ee <= 0.0 { a.z.max(b.z) } else { f64::NEG_INFINITY };
    }
    let disc = ed * ed - dd * ee;
    if disc < 0.0 {
        return f64::NEG_INFINITY;
    }
    let root = disc.sqrt();
    let (lo, hi) = (((-ed - root) / dd).max(0.0), ((-ed + root) / dd).min(1.0));
    if lo > hi {
        return f64::NEG_INFINITY;
    }
    let z = |s: f64| a.z + (b.z - a.z) * s;
    z(lo).max(z(hi))
}

/// The Z of the face at the rim point that its slope points to (at the centre for a level face), where that point is on the face.
fn rim_top(p: &[Point3; 3], c: Point2, r: f64) -> f64 {
    let [a, b, d] = p;
    let (ux, uy, uz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let (vx, vy, vz) = (d.x - a.x, d.y - a.y, d.z - a.z);
    let den = ux * vy - uy * vx;
    if den.abs() < 1e-18 {
        return f64::NEG_INFINITY; // an upright face: its edges have its top
    }
    let (gx, gy) = ((uz * vy - vz * uy) / den, (vz * ux - uz * vx) / den);
    let g = gx.hypot(gy);
    let (qx, qy) = if g > 0.0 { (c.x + gx / g * r, c.y + gy / g * r) } else { (c.x, c.y) };
    let (wx, wy) = (qx - a.x, qy - a.y);
    let (s, t) = ((wx * vy - wy * vx) / den, (ux * wy - uy * wx) / den);
    if s >= 0.0 && t >= 0.0 && s + t <= 1.0 { a.z + gx * wx + gy * wy } else { f64::NEG_INFINITY }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::cube;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    #[test]
    fn a_flat_plate_is_read_up_to_its_rim_and_no_further() {
        let plate = cube(p(0.0, 0.0, 16.0), p(40.0, 40.0, 16.6)).facets;
        for (x, y) in [(20.0, 20.0), (-9.99, 20.0), (-7.0, -7.0)] {
            assert_eq!(top_in_disc(&plate, Point2::new(x, y), 10.0), 16.6, "disc at {x}, {y}");
        }
        // Past the side, and past the corner (10.04 mm from it), though the box round the disc meets the plate.
        for (x, y) in [(-10.01, 20.0), (-7.1, -7.1)] {
            assert_eq!(top_in_disc(&plate, Point2::new(x, y), 10.0), f64::NEG_INFINITY, "disc at {x}, {y}");
        }
    }

    #[test]
    fn a_slope_is_read_at_the_disc_and_not_at_its_far_corner() {
        // Z = X over a wide face: the highest point under the disc is at its rim, X + r.
        let slope = [Triangle::new(p(-100.0, -100.0, -100.0), p(100.0, -100.0, 100.0), p(-100.0, 100.0, -100.0))];
        let top = top_in_disc(&slope, Point2::new(-40.0, -40.0), 5.0);
        assert!((top + 35.0).abs() < 1e-9, "{top}");
        // At the long edge (X + Y = 0) the disc hangs over: the highest point is on the edge.
        let top = top_in_disc(&slope, Point2::new(3.0, 0.0), 5.0);
        let want = 1.5 + (25.0f64 - 4.5).sqrt() * std::f64::consts::FRAC_1_SQRT_2;
        assert!((top - want).abs() < 1e-9, "{top} and {want}");
    }

    #[test]
    fn what_is_not_finite_is_unknown() {
        let plate = cube(p(0.0, 0.0, 0.0), p(1.0, 1.0, 1.0)).facets;
        assert!(top_in_disc(&plate, Point2::new(f64::NAN, 0.0), 1.0).is_nan());
        let bad = [Triangle::new(p(0.0, 0.0, f64::NAN), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0))];
        assert!(top_in_disc(&bad, Point2::new(0.0, 0.0), 1.0).is_nan());
        assert_eq!(top_in_disc(&[], Point2::new(0.0, 0.0), 1.0), f64::NEG_INFINITY);
    }
}
