//! A sheet between closed bodies (#9414). A body with two sides and a gap has
//! two facets on each edge of the gap. Where closed bodies stand against that
//! edge, the count of its facets is even and they are on different sides, so
//! the edge alone shows no gap (`open_edge`).
//!
//! The law here: **a facet of a closed body has the solid on one side, so no
//! straight way leaves from that side without a crossing.** A facet with a free
//! way to the outside from each of its two sides has no solid behind it, and
//! the mesh has a gap. Each doubt counts as a crossing, so a mesh of closed
//! bodies is never called open.
//!
//! Provenance: the crossing of a ray with a closed surface (Jordan-Brouwer
//! separation; textbook point-in-polyhedron test, O'Rourke, "Computational
//! Geometry in C", 1998, ch. 7). Our own code, no vendor material.

use std::sync::Arc;

use super::open_edge::is_needle;
use crate::geometry::{Point3, Triangle};
use crate::pick::ray_index;

/// The least part of a way that goes square away from the facet. A way that is
/// flatter runs along the facet, and it shows nothing.
const AWAY: f64 = 0.2;

/// The middle of a facet of `tris` with a free way to the outside from its two
/// sides. Each facet is read: the free ones can lie away from the edges of the
/// closed bodies. The lowest place is given.
pub(super) fn free_on_both_sides(tris: Vec<Triangle>, tol: f64) -> Option<Point3> {
    let tris: Arc<[Triangle]> = tris.into();
    let mut from: Vec<(Point3, Point3)> = tris
        .iter()
        .filter(|t| !is_needle(t, tol))
        .map(|t| (middle(t), t.normal()))
        .filter(|(_, n)| n.dot(*n) > 0.0)
        .collect();
    from.sort_by(|(a, _), (b, _)| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z)));
    let both = |(o, n): &(Point3, Point3)| [1.0, -1.0].iter().all(|s| is_free(&tris, *o, *n, *s, tol));
    from.iter().find(|way| both(way)).map(|(o, _)| *o)
}

fn middle(t: &Triangle) -> Point3 {
    let third = |a: f64, b: f64, c: f64| (a + b + c) / 3.0;
    Point3::new(third(t.a.x, t.b.x, t.c.x), third(t.a.y, t.b.y, t.c.y), third(t.a.z, t.b.z, t.c.z))
}

/// Does one of the ways from `o` leave the mesh on the side `s` of the facet
/// with the normal `n`? The ways are the normal, the six axes, and four flat
/// ways for a sheet that stands a little over a different body.
fn is_free(tris: &Arc<[Triangle]>, o: Point3, n: Point3, s: f64, tol: f64) -> bool {
    let axes = [1.0, -1.0].into_iter().flat_map(|v| [Point3::new(0.0, 0.0, v), Point3::new(v, 0.0, 0.0), Point3::new(0.0, v, 0.0)]);
    let (u, w) = square_to(n);
    let flat = [(u, 1.0), (u, -1.0), (w, 1.0), (w, -1.0)].map(|(e, v)| {
        let (up, out) = (0.25 * s, v * (1.0_f64 - 0.25 * 0.25).sqrt());
        Point3::new(n.x * up + e.x * out, n.y * up + e.y * out, n.z * up + e.z * out)
    });
    std::iter::once(Point3::new(n.x * s, n.y * s, n.z * s))
        .chain(axes)
        .chain(flat)
        .filter(|d| d.dot(n) * s >= AWAY)
        .any(|d| !ray_index::facets_near(tris, o, d, 2.0 * tol).any(|(_, t)| crosses(t, o, d, n, tol)))
}

/// Two unit vectors square to the unit vector `d` and to each other.
fn square_to(d: Point3) -> (Point3, Point3) {
    let flat = if d.x.abs() < 0.6 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
    let u = d.cross(flat);
    let len = u.dot(u).sqrt();
    let u = Point3::new(u.x / len, u.y / len, u.z / len);
    (u, d.cross(u))
}

/// Does the way from `o` along the unit vector `d` cross `t`, or pass it within
/// `tol`? A facet in the plane of the start (its normal is `n`) is the start
/// itself or its other side: the way leaves that plane at once.
fn crosses(t: &Triangle, o: Point3, d: Point3, n: Point3, tol: f64) -> bool {
    let v = [t.a - o, t.b - o, t.c - o];
    if v.iter().all(|p| p.dot(n).abs() <= tol) {
        return false;
    }
    // Seen along the way: the way is the point 0, 0.
    let (u, w) = square_to(d);
    let p = v.map(|q| (q.dot(u), q.dot(w)));
    if !holds_zero(p, tol) {
        return false;
    }
    // The place on the way, kept between the corners: a steep facet that the
    // way passes beside has its plane far off.
    let along = v.map(|q| q.dot(d));
    let (lo, hi) = along.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), a| (lo.min(*a), hi.max(*a)));
    let plane = (v[1] - v[0]).cross(v[2] - v[0]);
    let at = plane.dot(v[0]) / plane.dot(d);
    if at.is_finite() { at.max(lo).min(hi) > 0.0 } else { hi > 0.0 }
}

/// Is the point 0, 0 in the triangle `p`, or within `tol` of it?
fn holds_zero(p: [(f64, f64); 3], tol: f64) -> bool {
    let sides = [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])];
    let turn = sides.map(|(a, b)| a.0 * b.1 - a.1 * b.0);
    let within = turn.iter().all(|c| *c >= 0.0) || turn.iter().all(|c| *c <= 0.0);
    // A triangle seen on its edge has no inside: only its sides count.
    let near = sides.iter().any(|(a, b)| {
        let e = (b.0 - a.0, b.1 - a.1);
        let len2 = e.0 * e.0 + e.1 * e.1;
        let k = if len2 > 0.0 { (-(a.0 * e.0 + a.1 * e.1) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let off = (a.0 + e.0 * k, a.1 + e.1 * k);
        off.0 * off.0 + off.1 * off.1 <= tol * tol
    });
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
    near || (within && area != 0.0)
}

#[cfg(test)]
#[path = "sheet_tests.rs"]
mod tests;
