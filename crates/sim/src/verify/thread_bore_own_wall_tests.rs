//! #10167, the other side: the hole's own wall in the span of the thread, and
//! its own mouth face, keep their grant - with a draft, in each number of
//! rings, and with the entry declared under the mouth. A second record at the
//! place, and a cone over the entry or under the exit, get none.
//!
//! Provenance: clean-room synthetic mesh fixtures over our solid law.

use super::*;
use crate::verify::thread_opening::wall::wall_facets;

/// Ordinary M3 x 0.5: the 60 degree thread is 0.5413 P deep (ISO 724).
const R: f64 = 1.25;
const CREST: f64 = R + 0.5413 * 0.5;
const EDGE: f64 = 0.9;
const MOUTH: f64 = 20.0;

fn m3(top: f64, exit: Option<f64>, floor: Option<f64>) -> ThreadBore {
    ThreadBore { xy: Point2::new(0.0, 0.0), minor: R, major: CREST, top, exit, opening_floor: floor, wall: None, insert: None }
}

/// The record of one hole, through to 0 and blind to `floor`.
fn both_kinds(top: f64, floor: f64) -> [ThreadBore; 2] {
    [m3(top, Some(0.0), None), m3(top, None, Some(floor))]
}

/// A round body with a hole down `profile` ((r, z), from the mouth to the exit).
fn body(profile: &[(f64, f64)]) -> Vec<Triangle> {
    let mut p = Plate(Vec::new());
    let ((r0, z0), (r1, z1)) = (profile[0], profile[profile.len() - 1]);
    p.band((r0, z0), (6.0, z0), |_| UP);
    for w in profile.windows(2) {
        let flat = w[0].1 == w[1].1;
        let facing = if w[1].0 < w[0].0 { UP } else { DOWN };
        p.band(w[0], w[1], |a| if flat { facing } else { Point3::new(-a.cos(), -a.sin(), 0.0) });
    }
    p.band((6.0, z0), (6.0, z1), |a| Point3::new(a.cos(), a.sin(), 0.0));
    p.band((r1, z1), (6.0, z1), |_| DOWN);
    p.0
}

/// One wall from `(r0, z0)` to `(r1, z1)` in `rings` rings.
fn rings((r0, z0): (f64, f64), (r1, z1): (f64, f64), rings: usize) -> Vec<(f64, f64)> {
    (0..=rings).map(|k| {
        let f = k as f64 / rings as f64;
        (r0 + f * (r1 - r0), z0 + f * (z1 - z0))
    }).collect()
}

/// The findings of a quarter turn of the thread with its tip at `z`.
fn turn(faces: &[Triangle], bores: &[ThreadBore], z: f64, flute: f64) -> Vec<Warning> {
    let geom = ToolGeom { radius: EDGE, nose_radius: 0.0, flute_len: flute, shank_radius: 0.5, shank_len: 4.0, holder_radius: 0.5, holder_len: 20.0 };
    let r = CREST - EDGE;
    let m = Move::new(MoveKind::Feed, Point3::new(r, 0.0, z), Point3::new(0.0, r, z + 0.125), Some(300.0)).with_arc(Point2::new(0.0, 0.0), true);
    let path = Toolpath { moves: vec![m], ..Toolpath::default() };
    solid_hits_threaded(&path, faces, &Cutter::flat(&geom), &SolidLaw { step: 0.25, allow: 0.01, hole_walls: false }, &[], bores)
}

fn clean(faces: &[Triangle], bore: ThreadBore, what: &str) {
    for (z, flute) in [(10.5, 0.5), (10.5, 2.5), (14.0, 15.0), (bore.top - 1.0, 2.5), (bore.top - 0.3, 0.5)] {
        assert_eq!(turn(faces, &[bore], z, flute), Vec::new(), "{what}: tip {z}, flute {flute}, {bore:?}");
    }
}

/// Both reviews of `eb43e94422`, first blocker.
#[test]
fn a_drafted_wall_in_the_span_is_the_bores_own_in_each_number_of_rings() {
    for draft in [0.015, 0.05] {
        for n in [1, 2, 3, 8] {
            for (mouth, exit) in [(R + draft, R), (R, R + draft)] {
                let faces = body(&rings((mouth, MOUTH), (exit, 0.0), n));
                for b in both_kinds(MOUTH, 8.0) {
                    clean(&faces, b, &format!("draft {draft}, {n} rings, mouth {mouth}"));
                }
            }
        }
    }
}

/// First review of `eb43e94422`, second blocker.
#[test]
fn an_entry_declared_under_the_mouth_keeps_the_wall_and_the_mouth_face() {
    for draft in [0.0, 0.015, 0.05] {
        for n in [1, 2, 3, 8] {
            let faces = body(&rings((R + draft, MOUTH), (R, 0.0), n));
            for top in [19.95, 19.85, 18.0, 13.0] {
                for b in both_kinds(top, 8.0) {
                    clean(&faces, b, &format!("draft {draft}, {n} rings, entry {top}"));
                }
            }
        }
    }
}

/// A flare at the exit takes nothing from the wall over a low entry: the wall in
/// the span has no one line then, and the radius of the straight part holds.
#[test]
fn a_flare_at_the_exit_leaves_the_straight_wall_over_a_low_entry() {
    let faces = body(&[(R, MOUTH), (R, 18.0), (R, 2.0), (R + 0.05, 0.0)]);
    for b in both_kinds(18.0, 8.0) {
        clean(&faces, b, "flare at the exit");
    }
}

/// The part of a cone in the span is the thread's, as on `main`. What goes on
/// under the exit is not: the cone's own line does not carry the grant there.
#[test]
fn a_cone_that_begins_in_the_span_grants_nothing_under_the_exit() {
    let mut one = vec![(R, MOUTH)];
    one.extend(rings((R, 10.0), (R + 0.1, 6.0), 10));
    one.push((R + 0.1, 0.0));
    // The second cone lies on the line from the mouth to the exit, the wall between does not.
    let two = [(R, MOUTH), (R, 14.0), (R + 0.06, 8.0), (R + 0.08, 4.0), (R + 0.08, 0.0)];
    let b = m3(MOUTH, Some(8.0), None);
    for faces in [body(&one), body(&two)] {
        assert_eq!(turn(&faces, &[b], 8.5, 0.5), Vec::new(), "in the span");
        assert!(!turn(&faces, &[b], 7.0, 0.5).is_empty(), "under the exit");
    }
}

/// A wider hole over the entry whose mesh begins with a ring of 0.05 mm: the ring
/// is in the band of the entry, and it seeds nothing.
#[test]
fn a_wider_hole_over_the_entry_that_begins_with_a_low_ring_is_refused() {
    let r = R + 0.05;
    let faces = body(&[(r, 26.0), (r, MOUTH + 0.05), (r, MOUTH), (R, MOUTH), (R, 0.0)]);
    for b in both_kinds(MOUTH, 8.0) {
        assert!(!turn(&faces, &[b], 19.5, 2.5).is_empty(), "{b:?}");
    }
}

/// Second review of `eb43e94422`: 0.09 wide and 0.16 high, its foot is the entry.
#[test]
fn an_edge_break_at_the_mouth_is_the_mouth() {
    let faces = body(&[(R + 0.09, MOUTH), (R, 19.84), (R, 0.0)]);
    for top in [19.84, 18.0] {
        for b in both_kinds(top, 8.0) {
            clean(&faces, b, &format!("edge break, entry {top}"));
        }
    }
}

#[test]
fn a_steep_cone_over_the_mouth_of_a_low_entry_is_not_the_mouth() {
    // 6.5 degrees from the wall over 6 mm: the crests stand in it, one ring or many.
    for n in [1, 4, 40] {
        let mut profile = rings((R + 0.684, 26.0), (R, MOUTH), n);
        profile.push((R, 0.0));
        let faces = body(&profile);
        for b in both_kinds(18.0, 8.0) {
            assert!(!turn(&faces, &[b], 17.5, 15.0).is_empty(), "{n} rings, {b:?}");
        }
    }
}

/// A wall that starts at the entry seeds nothing: with a seed there, a slow
/// cone would grant itself. The same for one that ends at the exit.
#[test]
fn a_slow_cone_that_starts_at_an_end_of_the_span_grants_nothing_past_it() {
    let mut up = rings((R + 0.075, 20.76), (R, MOUTH), 10);
    up.push((R, 12.0));
    let mut down = vec![(R, MOUTH)];
    down.extend(rings((R, 12.0), (R + 0.075, 11.24), 10));
    for (faces, bores) in [(body(&up), [m3(MOUTH, Some(12.0), None), m3(MOUTH, None, Some(12.0))]), (body(&down), [m3(MOUTH, Some(12.0), None); 2])] {
        for b in bores {
            let granted = wall_facets(&faces, &[b]);
            assert!(!granted.is_empty(), "the wall of the bore");
            for i in granted.keys() {
                let z = [faces[*i].a.z, faces[*i].b.z, faces[*i].c.z];
                assert!(z.iter().all(|z| (12.0 - 0.16..=MOUTH + 0.16).contains(z)), "{b:?}: {z:?}");
            }
        }
    }
}

/// Both reviews of `ab4b124e50`: straight below and drafted above, with the entry
/// under the mouth. The split of the mesh does not decide.
#[test]
fn a_wall_of_two_lines_under_a_low_entry_is_the_bores_own() {
    for wider in [0.012, 0.02, 0.05] {
        for split in [6.0, 10.0, 14.0] {
            for n in [1, 3] {
                let mut profile = rings((R + wider, MOUTH), (R, split), n);
                profile.push((R, 0.0));
                let faces = body(&profile);
                for top in [19.95, 19.85, 18.0, 16.0] {
                    for b in both_kinds(top, 4.0) {
                        clean(&faces, b, &format!("wider {wider}, split {split}, {n} rings, entry {top}"));
                    }
                }
            }
        }
    }
}

/// Second review of `ab4b124e50`: the lower ring covers less than half of the
/// span and goes on past the exit.
#[test]
fn a_drafted_lower_part_keeps_the_wall_in_the_span_and_under_the_exit() {
    for (split, wider) in [(12.5, 0.02), (15.0, 0.02), (12.5, 0.05)] {
        let faces = body(&[(R, MOUTH), (R, split), (R + wider, 0.0)]);
        for exit in [3.0, 6.0] {
            for b in [m3(MOUTH, Some(exit), None), m3(MOUTH, None, Some(exit))] {
                for z in [exit, exit + 1.0, 8.0, 11.0] {
                    assert_eq!(turn(&faces, &[b], z, 1.0), Vec::new(), "split {split}, wider {wider}, tip {z}, {b:?}");
                }
            }
            assert_eq!(turn(&faces, &[m3(MOUTH, Some(exit), None)], exit - 0.5, 0.5), Vec::new(), "break-through, exit {exit}");
        }
    }
}

/// A cone of 1.3 degrees in one ring that begins in the span is the bore's up to
/// the end of the span only.
#[test]
fn a_cone_facet_across_an_end_is_granted_up_to_that_end() {
    let up = body(&[(R + 0.09, 23.5), (R, 19.5), (R, 0.0)]);
    for b in both_kinds(MOUTH, 8.0) {
        assert_eq!(turn(&up, &[b], 19.2, 0.5), Vec::new(), "in the span, {b:?}");
        assert!(!turn(&up, &[b], 19.2, 5.0).is_empty(), "over the entry, {b:?}");
    }
    let down = body(&[(R, MOUTH), (R, 8.5), (R + 0.09, 4.5)]);
    let b = m3(MOUTH, Some(8.0), None);
    assert_eq!(turn(&down, &[b], 8.0, 0.5), Vec::new(), "in the span");
    assert!(!turn(&down, &[b], 6.0, 0.5).is_empty(), "under the exit");
}

/// #10360: a cone in the span that ends at the entry or the exit, then a wider
/// wall, gives one answer in each number of rings.
#[test]
fn a_wider_wall_after_a_cone_in_the_span_is_refused_in_each_number_of_rings() {
    for n in [1, 2, 5, 10, 20] {
        let mut up = vec![(R + 0.05, 26.0)];
        up.extend(rings((R + 0.05, MOUTH), (R, 16.0), n));
        up.push((R, 0.0));
        let mut down = vec![(R, MOUTH)];
        down.extend(rings((R, 12.0), (R + 0.05, 8.0), n));
        down.push((R + 0.05, 0.0));
        for b in both_kinds(MOUTH, 8.0) {
            assert!(!turn(&body(&up), &[b], 19.5, 4.0).is_empty(), "over the entry, {n} rings, {b:?}");
        }
        assert!(!turn(&body(&down), &[m3(MOUTH, Some(8.0), None)], 5.0, 0.5).is_empty(), "under the exit, {n} rings");
    }
}

/// Second review of `ab4b124e50`: a round at the mouth is one surface, not its
/// first ring.
#[test]
fn a_round_at_the_mouth_is_the_mouth_in_each_number_of_rings() {
    // In 8 rings the first one leans 5.6 degrees only and reads as a wall.
    for (round, n) in [(1.0, 4), (1.5, 5), (1.5, 6), (2.0, 5), (2.0, 6), (2.0, 8), (3.0, 8)] {
        let foot = MOUTH - round;
        let mut profile: Vec<(f64, f64)> = (0..=n).rev().map(|k| {
            let a = std::f64::consts::FRAC_PI_2 * k as f64 / n as f64;
            (R + round * (1.0 - a.cos()), foot + round * a.sin())
        }).collect();
        profile.push((R, 0.0));
        let faces = body(&profile);
        for b in both_kinds(foot, 8.0) {
            for z in [foot - 1.0, foot - 0.3, foot + 0.05] {
                assert_eq!(turn(&faces, &[b], z, 0.5), Vec::new(), "round {round}, {n} rings, tip {z}, {b:?}");
            }
        }
    }
}

/// #10247, the row with one floor: a blind record at the place of a through one
/// excuses no wall under its floor.
#[test]
fn a_blind_record_beside_a_through_one_excuses_no_lower_wall() {
    let step = body(&[(R, MOUTH), (R, 12.0), (R + 0.05, 12.0), (R + 0.05, 0.0)]);
    let (through, blind) = (m3(MOUTH, Some(12.0), None), m3(MOUTH, None, Some(12.0)));
    assert!(!turn(&step, &[through], 11.5, 0.5).is_empty(), "the through record alone");
    assert!(!turn(&step, &[through, blind], 11.5, 0.5).is_empty(), "both records");
    let straight = body(&[(R, MOUTH), (R, 0.0)]);
    assert_eq!(turn(&straight, &[through, blind], 11.5, 0.5), Vec::new(), "one straight hole");
}
