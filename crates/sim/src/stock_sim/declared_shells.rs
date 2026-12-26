//! #9245: the closed shells of a mesh, by the edges that its facets share - our own design notes (a closed shell uses each edge the same number of times in each direction; a flat set of facets is given by its rim alone), no vendor material consulted.
//!
//! Two shells of one model can overlap. In a column, the surfaces of one shell
//! then lie between those of the other one, and a rule that reads them as one
//! list finds a hollow that is not there. Each shell alone has no such column.
//!
//! - **An edge joins two facets** when they are the only two on it and run along
//!   it in opposite directions. An edge with more facets is where two shells
//!   touch: it joins none, and each shell holds together through its other edges.
//! - **A face that two bodies share is no surface.** No edge of its rim joins, so
//!   it is a flat part of its own, one for each body. Two flat parts with one rim,
//!   run in opposite directions, are the same face seen from its two sides: they
//!   go out together, and the two bodies then hold together as one. How each
//!   side is cut into facets does not count.
//! - **What is not closed is kept apart.** A torn mesh, or one whose facets do
//!   not meet at equal corners, has no inside that a count can tell.

use std::collections::HashMap;

use super::declared_gaps::UNDER;
use super::declared_layers::{cross, dot, sub};
use crate::geometry::{Point3, Triangle};

/// The facets of a mesh, by shell.
pub(super) struct Shells {
    /// Each closed shell.
    pub(super) closed: Vec<Vec<Triangle>>,
    /// The facets that are in no closed shell.
    pub(super) open: Vec<Triangle>,
}

/// A corner by the bits of its numbers.
type Corner = [u64; 3];

/// Facets that hold together, and the directed edges where they end: none for a
/// closed shell.
struct Part {
    facets: Vec<Triangle>,
    rim: Vec<(Corner, Corner)>,
}

fn corner(p: Point3) -> Corner {
    // A sum with 0 makes one zero of the two.
    [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits())
}

/// The shells of `facets`. A facet with two equal corners has no area and is
/// left out.
pub(super) fn shells(facets: &[Triangle]) -> Shells {
    let (mut closed, open) = split(facets);
    let (more, open) = split(&without_shared_faces(open));
    closed.extend(more);
    Shells {
        closed: closed.into_iter().map(|p| p.facets).collect(),
        open: open.into_iter().flat_map(|p| p.facets).collect(),
    }
}

/// The parts of `facets` that are closed, and those that are not.
fn split(facets: &[Triangle]) -> (Vec<Part>, Vec<Part>) {
    parts(facets).into_iter().partition(|p| p.rim.is_empty())
}

/// The facets of `parts` without each face that two bodies share.
fn without_shared_faces(parts: Vec<Part>) -> Vec<Triangle> {
    let mut waits: HashMap<Vec<(Corner, Corner)>, Vec<usize>> = HashMap::new();
    let mut out = vec![false; parts.len()];
    for (i, part) in parts.iter().enumerate().filter(|(_, p)| is_flat(&p.facets)) {
        let mut other_side: Vec<_> = part.rim.iter().map(|(p, q)| (*q, *p)).collect();
        other_side.sort_unstable();
        if let Some(j) = waits.get_mut(&other_side).and_then(Vec::pop) {
            (out[i], out[j]) = (true, true);
        } else {
            waits.entry(part.rim.clone()).or_default().push(i);
        }
    }
    parts.into_iter().zip(out).filter(|(_, gone)| !gone).flat_map(|(p, _)| p.facets).collect()
}

/// Are all the corners of `facets` in one plane?
fn is_flat(facets: &[Triangle]) -> bool {
    let across = |f: &Triangle| cross(sub(f.b, f.a), sub(f.c, f.a));
    let size = |f: &Triangle| dot(across(f), across(f));
    let Some(widest) = facets.iter().max_by(|f, g| size(f).total_cmp(&size(g))) else { return false };
    let (n, slack) = (across(widest), UNDER * size(widest).sqrt());
    slack > 0.0 && facets.iter().flat_map(|f| [f.a, f.b, f.c]).all(|p| dot(n, sub(p, widest.a)).abs() <= slack)
}

/// The parts of `facets` that hold together, in the order of their first facet.
fn parts(facets: &[Triangle]) -> Vec<Part> {
    let mut edges: HashMap<(Corner, Corner), Vec<(usize, i32)>> = HashMap::new();
    let mut flat = vec![false; facets.len()];
    for (i, f) in facets.iter().enumerate() {
        let [a, b, c] = [f.a, f.b, f.c].map(corner);
        if a == b || b == c || c == a {
            flat[i] = true;
            continue;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            edges.entry((p.min(q), p.max(q))).or_default().push((i, if p < q { 1 } else { -1 }));
        }
    }
    let mut up: Vec<usize> = (0..facets.len()).collect();
    for uses in edges.values() {
        if let [(i, m), (j, n)] = uses[..]
            && m != n
        {
            let (a, b) = (root(&mut up, i), root(&mut up, j));
            up[a] = b;
        }
    }
    let mut out: Vec<Part> = Vec::new();
    let mut at: HashMap<usize, usize> = HashMap::new();
    for (i, f) in facets.iter().enumerate().filter(|(i, _)| !flat[*i]) {
        let k = *at.entry(root(&mut up, i)).or_insert_with(|| {
            out.push(Part { facets: Vec::new(), rim: Vec::new() });
            out.len() - 1
        });
        out[k].facets.push(*f);
    }
    for ((p, q), uses) in edges {
        let mut ways: Vec<(usize, i32)> = uses.iter().map(|(i, way)| (root(&mut up, *i), *way)).collect();
        ways.sort_unstable();
        for of_part in ways.chunk_by(|a, b| a.0 == b.0) {
            let net: i32 = of_part.iter().map(|(_, way)| way).sum();
            let edge = if net > 0 { (p, q) } else { (q, p) };
            if let Some(part) = of_part.first().and_then(|(r, _)| at.get(r)).and_then(|k| out.get_mut(*k)) {
                part.rim.extend((0..net.unsigned_abs()).map(|_| edge));
            }
        }
    }
    for part in &mut out {
        part.rim.sort_unstable();
    }
    out
}

/// The root of `i` in `up`, with a shorter way to it for the next call.
fn root(up: &mut [usize], mut i: usize) -> usize {
    while up[i] != i {
        up[i] = up[up[i]];
        i = up[i];
    }
    i
}
