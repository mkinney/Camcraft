//! #9199: the declared material that lies between two layers of the uncut carried stock - our own design notes (the solid layers of a vertical line through a closed mesh), no vendor material consulted.
//!
//! An open channel of a carried model is a hollow after a side-on turn: a leg
//! stands over it and a leg under it. The highest and the lowest surface of
//! such a column are those of the full block, so a rule that reads only these
//! two does not see the declared material in the hollow.
//!
//! - **Each crossing of a column is read.** From the top down, a surface that
//!   faces up opens a layer and one that faces down closes it. A point on a rim
//!   can meet two surfaces of one side: the layer then takes the two in, and
//!   the neighbours of the column answer for the other side of that rim.
//! - **A convex stock has one layer.** Nothing is read for it.
//! - **Each closed shell of the declared stock is read alone** (#9245,
//!   `declared_shells`). In one list, the surfaces of shells that overlap give a
//!   hollow that is not there, and the material in it is missed. Where the
//!   surfaces of a shell cannot be counted, all from its highest to its lowest
//!   surface is material: that is the strict side.
//! - **A part that is not closed can miss a surface.** Where its own surfaces go
//!   in at the top, out at the bottom, and in as often as out, the column is
//!   solid from the highest to the lowest surface of the whole declared stock.
//!   In each other column that it meets, a surface is missing at a height that
//!   nothing tells: the column is solid through all of the declared stock. This
//!   is read for a convex carried stock too. A column that meets no surface at
//!   all, between a missing top and a missing bottom, still reads as empty (#9286).

use super::declared_gaps::{UNDER, crossings};
use super::declared_shells::shells;
use crate::geometry::{Point3, Triangle};

/// The most facets that [`is_convex`] compares, each with all the points.
const CONVEX_FACETS: usize = 1000;

/// The top of the highest declared material that no layer of `carried` holds,
/// for each point (`xs[i]`, `ys[j]`), row by row; `-inf` for none. `None` where
/// `carried` has one layer only and `declared` is closed: the highest and the
/// lowest surface then say all.
pub(super) fn uncovered_tops(declared: &[Triangle], carried: &[Triangle], xs: &[f64], ys: &[f64]) -> Option<Vec<f64>> {
    let mut out = vec![f64::NEG_INFINITY; xs.len() * ys.len()];
    if is_same(declared, carried) {
        return Some(out);
    }
    let parts = shells(declared);
    let convex = is_convex(carried);
    if convex && parts.open.is_empty() {
        return None;
    }
    let have = layers(carried, xs, ys);
    let mut cover = |want: &[Layer]| {
        let mut c = 0;
        for column in want.chunk_by(|a, b| a.0 == b.0) {
            let Some(k) = column.first().map(|l| l.0) else { continue };
            c += have[c..].partition_point(|l| l.0 < k);
            let held = &have[c..c + have[c..].partition_point(|l| l.0 == k)];
            if let Some(top) = column.iter().find_map(|l| past(l.1, l.2, held)) {
                out[k] = out[k].max(top);
            }
        }
    };
    for shell in &parts.closed {
        cover(&shell_layers(shell, xs, ys));
    }
    cover(&open_layers(&parts.open, declared, xs, ys));
    Some(out)
}

/// One solid layer for each column that meets the facets `open`, which are in no
/// closed shell of `declared`. The side that they miss can lie in another body,
/// so a column that can be counted goes from the highest to the lowest surface of
/// all of `declared`. One that cannot goes through the whole height of it.
fn open_layers(open: &[Triangle], declared: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<Layer> {
    if open.is_empty() {
        return Vec::new();
    }
    // The volume of an open part tells no side, so its facets count as they are
    // wound. A part that is inside out cannot be counted: that is the strict side.
    let (own, all) = (crossed(open, xs, ys, true), surfaces(declared, xs, ys));
    let zs = || declared.iter().flat_map(|f| [f.a.z, f.b.z, f.c.z]);
    let (lo, hi) = (zs().fold(f64::INFINITY, f64::min), zs().fold(f64::NEG_INFINITY, f64::max));
    let mut out: Vec<Layer> = Vec::new();
    for column in own.chunk_by(|a, b| a.0 == b.0) {
        let turns = turns(column);
        let (Some(first), Some(last)) = (turns.first(), turns.last()) else { continue };
        let k = first.0;
        let ups = turns.iter().filter(|t| t.2).count();
        let met = &all[all.partition_point(|m| m.0 < k)..all.partition_point(|m| m.0 <= k)];
        out.push(match (met.first(), met.last()) {
            (Some(top), Some(bottom)) if first.2 && !last.2 && 2 * ups == turns.len() => (k, top.1, bottom.1),
            _ => (k, hi, lo),
        });
    }
    out
}

/// The surfaces of one column, highest first, with the facets on the two sides
/// of an edge as one surface.
fn turns(column: &[Surface]) -> Vec<Surface> {
    let mut turns = column.to_vec();
    turns.dedup_by(|b, a| a.2 == b.2 && a.1 - b.1 <= UNDER);
    turns
}

/// Are the two the same facets, one by one?
fn is_same(a: &[Triangle], b: &[Triangle]) -> bool {
    let near = |p: Point3, q: Point3| sub(p, q).iter().all(|d| d.abs() <= UNDER);
    a.len() == b.len() && a.iter().zip(b).all(|(f, g)| near(f.a, g.a) && near(f.b, g.b) && near(f.c, g.c))
}

/// The solid layers of one closed shell of a declared stock, by column, and the
/// highest first. A column that does not go in and out in turn is one layer.
fn shell_layers(facets: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<Layer> {
    let met = surfaces(facets, xs, ys);
    let mut out: Vec<Layer> = Vec::new();
    for column in met.chunk_by(|a, b| a.0 == b.0) {
        let turns = turns(column);
        if turns.len().is_multiple_of(2) && turns.iter().enumerate().all(|(i, t)| t.2 == (i % 2 == 0)) {
            out.extend(turns.as_chunks::<2>().0.iter().map(|[top, bottom]| (top.0, top.1, bottom.1)));
        } else if let (Some(top), Some(bottom)) = (column.first(), column.last()) {
            out.push((top.0, top.1, bottom.1));
        }
    }
    out
}

/// The top of the highest part of the layer from `top` down to `bottom` that is
/// in no layer of `held`, highest first.
fn past(mut top: f64, bottom: f64, held: &[Layer]) -> Option<f64> {
    for (_, t, b) in held {
        if top - t.max(bottom) > UNDER {
            return Some(top);
        }
        top = top.min(*b);
    }
    (top - bottom > UNDER).then_some(top)
}

/// A column, and the top and the bottom of one solid layer in it.
type Layer = (usize, f64, f64);

/// A column, the Z of one surface in it, and if that surface faces up.
type Surface = (usize, f64, bool);

/// The surfaces of the closed mesh `facets` in each column, the highest first.
fn surfaces(facets: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<Surface> {
    // The facets of a mesh that is inside out face the other way.
    let origin = Point3::new(0.0, 0.0, 0.0);
    let volume: f64 = facets.iter().map(|f| dot(cross(sub(f.a, origin), sub(f.b, origin)), sub(f.c, origin))).sum();
    crossed(facets, xs, ys, volume >= 0.0)
}

/// The surfaces of `facets` in each column, the highest first. `outward`: a
/// facet that is counterclockwise seen from +Z faces up.
fn crossed(facets: &[Triangle], xs: &[f64], ys: &[f64], outward: bool) -> Vec<Surface> {
    let mut met: Vec<Surface> = Vec::new();
    crossings(facets, xs, ys, |k, z, up| met.push((k, z, up == outward)));
    // At one height, a layer closes before the next one opens.
    met.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    met
}

/// The solid layers of the carried stock `facets`, by column, and the highest
/// first.
fn layers(facets: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<Layer> {
    let mut out: Vec<Layer> = Vec::new();
    let mut open: Option<(usize, f64)> = None;
    for (k, z, up) in surfaces(facets, xs, ys) {
        match open {
            // A layer without an underside is no layer.
            _ if up && open.is_none_or(|(at, _)| at != k) => open = Some((k, z)),
            Some((at, top)) if !up && at == k => {
                out.push((k, top, z));
                open = None;
            }
            // A second surface that faces down: the layer goes on to it.
            None if !up => {
                if let Some(last) = out.last_mut().filter(|l| l.0 == k) {
                    last.2 = z;
                }
            }
            _ => {}
        }
    }
    out
}

/// Is no point of `facets` over the plane of one of them? A mesh with many
/// facets reads `false`: its layers are then read, and that is right too.
fn is_convex(facets: &[Triangle]) -> bool {
    if facets.len() > CONVEX_FACETS {
        return false;
    }
    facets.iter().all(|f| {
        let n = cross(sub(f.b, f.a), sub(f.c, f.a));
        let slack = UNDER * dot(n, n).sqrt();
        let (mut over, mut under) = (false, false);
        for p in facets.iter().flat_map(|g| [g.a, g.b, g.c]) {
            let d = dot(n, sub(p, f.a));
            over |= d > slack;
            under |= d < -slack;
        }
        !(over && under)
    })
}

pub(super) fn sub(p: Point3, q: Point3) -> [f64; 3] {
    [p.x - q.x, p.y - q.y, p.z - q.z]
}

pub(super) fn dot(u: [f64; 3], v: [f64; 3]) -> f64 {
    u[0] * v[0] + u[1] * v[1] + u[2] * v[2]
}

pub(super) fn cross(u: [f64; 3], v: [f64; 3]) -> [f64; 3] {
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

#[cfg(test)]
#[path = "declared_layers_tests.rs"]
mod tests;
