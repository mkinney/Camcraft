//! The wall and the mouth of a thread's own hole, found in the mesh (#10101,
//! #10167): metal is the thread's by its PLACE - metal of the same hole, in the
//! span of the thread or joined to it - and not by its shape alone. The answer
//! follows the HEIGHT of the cut, so it does not change with the rings that the
//! mesh is cut into ([`OwnWall`]).
//!
//! - **In the span** (between the bottom and the entry) each wall facet on the
//!   band of the bore is its own, with a draft too (a cast or moulded hole). A
//!   facet that also stands past an end is its own up to that end.
//! - **Past an end of the span** a wall is the bore's while it goes on from the
//!   wall in the span: over shared edges, and on the line of the wall beside
//!   that end ([`Line`]). A cone or a step at the end is a different feature,
//!   also when the cone begins inside the span, and so is a second body.
//! - **The mouth face** can stand over the declared entry, where the record
//!   names an entry under the real mouth. It is the bore's where it touches a
//!   wall that the bore was granted. A steep face there is judged as one surface
//!   from its foot to the circle of the crests: a round is, a slow cone is not.
//!
//! Provenance: our own mesh adjacency on the welding lattice of
//! `thread_opening`. No vendor source consulted.

use std::collections::{HashMap, HashSet, VecDeque};

use super::super::thread_bore::{CHORD_CREDIT, ThreadBore, WALL_BAND};
use super::{PLANE_TOL, Vertex, key, neighbours};
use crate::geometry::{Point3, Triangle};

/// The least upward part of a mouth face's normal, 27 degrees off the axis. A
/// chosen limit: of the cones measured in #10288 the crests of a thread stand
/// in the one of 20 degrees and leave the one of 30.
const MOUTH_NZ: f64 = 0.45;

/// The same for a mouth whose foot is the declared entry, 11.5 degrees: there a
/// cone in one ring is granted by its place ([`ThreadBore::reach`], #10288), and
/// a round of 3 mm, which stands at 12, gets the same answer in each number of
/// rings. A chosen limit.
const ENTRY_NZ: f64 = 0.2;

/// The most that a wall can lean and still be read as a draft from a part of the
/// span alone, 1 degree (a chosen limit; a wall with one line over the whole
/// span has none).
const DRAFT: f64 = 0.0175;

/// How near the wall beside an end stands to one line, mm: an exact mesh, and a
/// mesh file with three decimals. A short stretch next to a different draft
/// needs the first, or that draft turns the line.
const LINE_TOL: [f64; 2] = [0.0002, 0.002];

fn corners(t: &Triangle) -> [Point3; 3] {
    [t.a, t.b, t.c]
}

fn heights(t: &Triangle) -> (f64, f64) {
    (t.a.z.min(t.b.z).min(t.c.z), t.a.z.max(t.b.z).max(t.c.z))
}

/// The three sides of a facet as `(height, radius)` ends. A height on a side is
/// read between its two corners, so the chord of a side does not count as draft.
fn sides(bore: &ThreadBore, t: &Triangle) -> [[(f64, f64); 2]; 3] {
    let [a, b, c] = corners(t).map(|p| (p.z, bore.rho(p)));
    [[a, b], [b, c], [c, a]]
}

/// A facet of a bore's own wall or mouth: the radius that the cap reads, and the
/// heights between which the metal is the thread's.
#[derive(Clone, Copy, Debug)]
pub(in crate::verify) struct OwnWall {
    pub(in crate::verify) hole: usize,
    pub(in crate::verify) wall: f64,
    from: f64,
    to: f64,
}

impl OwnWall {
    fn whole(hole: usize, wall: f64) -> Self {
        Self { hole, wall, from: f64::NEG_INFINITY, to: f64::INFINITY }
    }

    /// The parts of `t` past the heights of the grant: another feature's metal.
    pub(in crate::verify) fn past(&self, t: &Triangle) -> Vec<Triangle> {
        let (lo, hi) = heights(t);
        let mut parts = Vec::new();
        if hi > self.to {
            parts.extend(cut(t, self.to, 1.0));
        }
        if lo < self.from {
            parts.extend(cut(t, self.from, -1.0));
        }
        parts
    }
}

/// The part of `t` over the height `z` (`side` 1) or under it (-1).
fn cut(t: &Triangle, z: f64, side: f64) -> Vec<Triangle> {
    let c = corners(t);
    let mut out = Vec::with_capacity(4);
    for k in 0..3 {
        let (p, q) = (c[k], c[(k + 1) % 3]);
        let (dp, dq) = (side * (p.z - z), side * (q.z - z));
        if dp >= 0.0 {
            out.push(p);
        }
        if dp * dq < 0.0 {
            let f = dp / (dp - dq);
            out.push(Point3::new(p.x + f * (q.x - p.x), p.y + f * (q.y - p.y), z));
        }
    }
    (2..out.len()).map(|k| Triangle::new(out[0], out[k - 1], out[k])).collect()
}

/// One end of the span: its height, and the way out of the span (1 up, -1 down).
#[derive(Clone, Copy)]
struct End {
    z: f64,
    out: f64,
}

impl End {
    /// How far `z` stands past this end.
    fn past(self, z: f64) -> f64 {
        self.out * (z - self.z)
    }
}

/// The line of the wall beside an end, in the plane of the axis: the radius `r`
/// at the depth `at` in the span, and how it changes with the depth.
#[derive(Clone, Copy)]
struct Line {
    end: End,
    at: f64,
    r: f64,
    slope: f64,
}

impl Line {
    fn holds(&self, bore: &ThreadBore, p: Point3) -> bool {
        let depth = -self.end.past(p.z);
        (bore.rho(p) - self.r - self.slope * (depth - self.at)).abs() <= CHORD_CREDIT
    }
}

/// The wall `span` inside the span, from `end` inwards: for each height its
/// depth under the end, and the least and the largest radius.
fn levels(bore: &ThreadBore, end: End, depth: f64, span: &[&Triangle]) -> Vec<(f64, f64, f64)> {
    let mut points: Vec<(f64, f64)> = Vec::new();
    for [p, q] in span.iter().flat_map(|t| sides(bore, t)) {
        let (dp, dq) = (-end.past(p.0), -end.past(q.0));
        let radius = |d: f64| if (dq - dp).abs() > PLANE_TOL { p.1 + (d - dp) / (dq - dp) * (q.1 - p.1) } else { p.1 };
        let (near, far) = (dp.min(dq).max(0.0), dp.max(dq).min(depth));
        if near <= far {
            points.extend([(near, radius(near)), (far, radius(far))]);
        }
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut levels: Vec<(f64, f64, f64)> = Vec::new();
    for (d, r) in points {
        match levels.last_mut() {
            Some(l) if d - l.0 <= PLANE_TOL => (l.1, l.2) = (l.1.min(r), l.2.max(r)),
            _ => levels.push((d, r, r)),
        }
    }
    levels
}

/// The lines of the wall in the span beside `end`: the longest stretch from the
/// end on that stays on one line, read near ([`LINE_TOL`]) and, for a coarse
/// mesh file or a record off the centre, within [`CHORD_CREDIT`]. A stretch that
/// does not cover the span and leans more than [`DRAFT`] is a cone, and says
/// nothing about what is past the end.
fn lines(bore: &ThreadBore, end: End, depth: f64, span: &[&Triangle]) -> Vec<Line> {
    let levels = levels(bore, end, depth, span);
    let Some((&(at, r0, r1), rest)) = levels.split_first() else { return Vec::new() };
    let r = 0.5 * (r0 + r1);
    let stretch = |tol: f64, each_corner: bool| {
        // The slopes of the lines from the end that keep each height within `tol`.
        let (mut least, mut most) = (f64::NEG_INFINITY, f64::INFINITY);
        let mut covers = true;
        for &(d, lo, hi) in rest {
            let mid = 0.5 * (lo + hi);
            let (lo, hi) = if each_corner { (lo, hi) } else { (mid, mid) };
            let a = least.max((hi - r - tol) / (d - at));
            let b = most.min((lo - r + tol) / (d - at));
            if a > b {
                covers = false;
                break;
            }
            (least, most) = (a, b);
        }
        let slope = 0.5 * (least + most);
        (slope.is_finite() && (covers || slope.abs() <= DRAFT)).then_some(Line { end, at, r, slope })
    };
    [stretch(LINE_TOL[0], false), stretch(LINE_TOL[1], false), stretch(CHORD_CREDIT, true)].into_iter().flatten().collect()
}

/// The facets of `span` that can carry the grant past an end: the pieces of
/// joined wall that cover half of the span or more. A second body that only
/// stands a little in the span (a plate under the ear, with the exit declared
/// too low) is no such piece. Without a bottom the wall itself says how long the
/// span is.
fn main_wall(facets: &[Triangle], links: &[Vec<usize>], span: &[usize], top: End, depth: f64) -> HashSet<usize> {
    let inside = |i: usize| {
        let (lo, hi) = heights(&facets[i]);
        ((-top.past(hi)).max(0.0), (-top.past(lo)).min(depth))
    };
    let join = |a: (f64, f64), b: (f64, f64)| (a.0.min(b.0), a.1.max(b.1));
    let none = (f64::INFINITY, f64::NEG_INFINITY);
    let all = span.iter().map(|&i| inside(i)).fold(none, join);
    let long = if depth.is_finite() { depth } else { all.1 - all.0 };
    let mut left: HashSet<usize> = span.iter().copied().collect();
    let mut main = HashSet::new();
    for &seed in span {
        if !left.remove(&seed) {
            continue;
        }
        let (mut piece, mut reach, mut next) = (vec![seed], none, 0);
        while let Some(&i) = piece.get(next) {
            reach = join(reach, inside(i));
            piece.extend(links[i].iter().copied().filter(|k| left.remove(k)));
            next += 1;
        }
        if reach.1 - reach.0 >= 0.5 * long {
            main.extend(piece);
        }
    }
    main
}

/// The wall facets of `bore`, the hole number `hole`.
fn own_walls(facets: &[Triangle], links: &[Vec<usize>], bore: &ThreadBore, hole: usize) -> Vec<(usize, OwnWall)> {
    let bottom = bore.exit.or(bore.opening_floor).filter(|b| b.is_finite() && *b < bore.top);
    let top = End { z: bore.top, out: 1.0 };
    let ends: Vec<End> = [Some(top), bottom.map(|z| End { z, out: -1.0 })].into_iter().flatten().collect();
    let depth = bottom.map_or(f64::INFINITY, |b| bore.top - b);
    let walls: Vec<Option<f64>> = facets.iter().map(|t| bore.vertical_wall_reach(t)).collect();
    // The end that all of a facet stands past.
    let past = |t: &Triangle| {
        let (lo, hi) = heights(t);
        ends.iter().position(|e| if e.out > 0.0 { lo >= e.z - WALL_BAND } else { hi <= e.z + WALL_BAND })
    };
    let span: Vec<usize> = (0..facets.len()).filter(|&i| walls[i].is_some() && past(&facets[i]).is_none()).collect();
    let main = main_wall(facets, links, &span, top, depth);
    let in_span: Vec<&Triangle> = main.iter().map(|&i| &facets[i]).collect();
    let lines: Vec<Vec<Line>> = ends.iter().map(|&e| lines(bore, e, depth, &in_span)).collect();
    // Whether what stands past the end `e` of a facet goes on from the wall. It is
    // never asked against the facet before it, so a cone in many rings cannot
    // creep away.
    let goes_on = |e: usize, t: &Triangle| {
        lines[e].iter().any(|l| corners(t).iter().all(|p| ends[e].past(p.z) <= 0.0 || l.holds(bore, *p)))
    };
    let mut own = Vec::new();
    let mut seen: HashSet<usize> = span.iter().copied().collect();
    // A facet, and the end past which its neighbours are asked.
    let mut queue = VecDeque::new();
    for &i in &span {
        let Some(wall) = walls[i] else { continue };
        let mut grant = OwnWall::whole(hole, wall);
        for (e, end) in ends.iter().enumerate() {
            if main.contains(&i) && goes_on(e, &facets[i]) {
                queue.push_back((i, e));
            } else if end.out > 0.0 {
                grant.to = end.z + WALL_BAND;
            } else {
                grant.from = end.z - WALL_BAND;
            }
        }
        own.push((i, grant));
    }
    while let Some((i, e)) = queue.pop_front() {
        for &k in &links[i] {
            let Some(wall) = walls[k] else { continue };
            if !seen.contains(&k) && past(&facets[k]) == Some(e) && goes_on(e, &facets[k]) {
                seen.insert(k);
                own.push((k, OwnWall::whole(hole, wall)));
                queue.push_back((k, e));
            }
        }
    }
    own
}

/// The height at which the surface over the entry that `start` is a part of gets
/// to the circle of the crests: the highest one, `None` when it does not. With
/// `round` a surface that gets there on a level face is none: a slow cone that
/// ends at the top of the part is no round.
fn crest_height(facets: &[Triangle], links: &[Vec<usize>], bore: &ThreadBore, start: usize, round: bool) -> Option<f64> {
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    let mut height: Option<f64> = None;
    while let Some(i) = queue.pop_front() {
        for [p, q] in sides(bore, &facets[i]) {
            let (dp, dq) = (p.1 - bore.major, q.1 - bore.major);
            if dp * dq <= 0.0 && dp != dq {
                if round && (q.0 - p.0).abs() <= PLANE_TOL {
                    return None;
                }
                let z = p.0 + dp / (dp - dq) * (q.0 - p.0);
                height = Some(height.map_or(z, |h| h.max(z)));
            }
        }
        for &k in &links[i] {
            let t = &facets[k];
            let inside = corners(t).iter().any(|p| bore.rho(*p) < bore.major);
            if inside && heights(t).0 >= bore.top - WALL_BAND && seen.insert(k) {
                queue.push_back(k);
            }
        }
    }
    height
}

/// The faces of the mouth of `bore`: at or over the entry, a corner on the
/// circle, and a corner on a wall of `own` or on a mouth face found before.
fn own_mouth(facets: &[Triangle], links: &[Vec<usize>], bore: &ThreadBore, own: &[(usize, OwnWall)]) -> Vec<(usize, f64)> {
    let thread = bore.major - bore.minor;
    // The height at which the wall under each corner ends. A corner past the
    // heights of a grant stands on no wall of the bore.
    let mut ends: HashMap<Vertex, f64> = HashMap::new();
    for (i, w) in own {
        for p in corners(&facets[*i]).into_iter().filter(|p| p.z >= w.from && p.z <= w.to) {
            if let Some(k) = key(p) {
                ends.insert(k, p.z);
            }
        }
    }
    // Whether the surface from its foot at `end` to the circle of the crests is a
    // mouth, and no cone in their way.
    let opens = |i: usize, end: f64, ring: bool| {
        let least = if end <= bore.top + WALL_BAND { ENTRY_NZ } else { MOUTH_NZ };
        crest_height(facets, links, bore, i, ring).is_some_and(|z| thread >= least * thread.hypot(z - end))
    };
    let mut asked: HashMap<(i64, bool), bool> = HashMap::new();
    // The first ring of a round in many rings stands so steep that it reads as a
    // wall. One that leans out over the entry is asked with the mouth; an upright
    // one, the wall of a wider hole, never is.
    let walls: HashSet<usize> = own.iter().map(|(i, _)| *i).collect();
    let first_ring = |i: usize, t: &Triangle| {
        let n = (t.b - t.a).cross(t.c - t.a);
        let leans = n.z > DRAFT * n.dot(n).sqrt() && heights(t).0 >= bore.top - WALL_BAND;
        (leans && !walls.contains(&i)).then(|| bore.vertical_wall_reach(t)).flatten()
    };
    let mut open: Vec<(usize, f64, bool)> = facets.iter().enumerate()
        .filter_map(|(i, t)| bore.mouth_reach(t).map(|r| (i, r, false)).or_else(|| first_ring(i, t).map(|r| (i, r, true))))
        .collect();
    let mut found = Vec::new();
    loop {
        let before = open.len();
        open.retain(|&(i, wall_r, ring)| {
            let t = &facets[i];
            let keys = corners(t).map(key);
            let end = keys.iter().flatten().filter_map(|k| ends.get(k)).copied().fold(f64::INFINITY, f64::min);
            if end.is_infinite() {
                return true;
            }
            let n = (t.b - t.a).cross(t.c - t.a);
            let steep = ring || n.z.abs() < MOUTH_NZ * n.dot(n).sqrt() && heights(t).1 > end + thread + PLANE_TOL;
            if steep && !*asked.entry(((end / PLANE_TOL).round() as i64, ring)).or_insert_with(|| opens(i, end, ring)) {
                return true;
            }
            for k in keys.into_iter().flatten() {
                ends.entry(k).or_insert(end);
            }
            found.push((i, wall_r));
            false
        });
        if open.len() == before {
            return found;
        }
    }
}

/// Sparse mapping from the facets of a bore's own wall and mouth to the grants
/// that they have (module doc). The two ends of a plain bore, where the face
/// stands at the declared height, are [`ThreadBore::reach`]'s.
pub(in crate::verify) fn wall_facets(facets: &[Triangle], bores: &[ThreadBore]) -> HashMap<usize, Vec<OwnWall>> {
    let mut result: HashMap<usize, Vec<OwnWall>> = HashMap::new();
    if !bores.iter().any(ThreadBore::valid) {
        return result;
    }
    let links = neighbours(facets);
    for (hole, bore) in bores.iter().enumerate().filter(|(_, b)| b.valid()) {
        let own = own_walls(facets, &links, bore, hole);
        let mouth = own_mouth(facets, &links, bore, &own);
        let mouth = mouth.into_iter().map(|(i, wall)| (i, OwnWall::whole(hole, wall)));
        for (i, grant) in own.into_iter().chain(mouth) {
            result.entry(i).or_default().push(grant);
        }
    }
    result
}
