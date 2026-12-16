//! The helix entry keeps its typed angle (#7374; Gate map: covers
//! motion::machining2d::descent_helix, links::typed_turns): whole turns of
//! exactly the typed pitch, from one plane at most one turn over the top of
//! the cut down to the floor, reached by a feed (never a rapid) under the
//! plunge height.

use super::super::pocket::{PocketParams, pocket};
use super::super::pocket_strategy::PocketStrategy;
use crate::cl::{Move, MoveKind};
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::links::{Links, typed_turns};

const TOP: f64 = 0.0;
const FLOOR: f64 = -4.0;
const RH: f64 = 3.0;
const ANGLE: f64 = 3.0;

fn region(pts: Vec<Point2>) -> Region {
    let Ok(l) = Loop::new(pts) else { panic!("loop") };
    let Ok(r) = Region::new(vec![l]) else { panic!("region") };
    r
}

/// Control 1 of the issue: a round pocket, D50.
fn round() -> Region {
    region((0..360).map(|k| f64::from(k).to_radians()).map(|a| Point2::new(25.0 * a.cos(), 25.0 * a.sin())).collect())
}

/// Control 2 of the issue: a T pocket.
fn tee() -> Region {
    let pts = [(-8.0, -25.0), (8.0, -25.0), (8.0, 5.0), (25.0, 5.0), (25.0, 20.0), (-25.0, 20.0), (-25.0, 5.0), (-8.0, 5.0)];
    region(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect())
}

/// The issue's input: tool D8, helix radius 3, helix angle 3 deg, optimal
/// load 0.2, top of stock Z0, floor Z-4 in one level.
fn params() -> PocketParams {
    let mut links = Links::PLANAR;
    links.approach.helix_angle = ANGLE;
    PocketParams {
        tool_diameter: 8.0,
        stepover: 1.6,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: Some(5.0),
        top_z: TOP,
        bottom_z: FLOOR,
        stepdown: 4.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Helix,
        helix_radius: RH,
        optimal_load: 0.2,
        blend_turns: false,
        blend_radius: None,
        links,
    }
}

/// The first helix of the path (its run of descending arcs) and the moves
/// before it.
fn first_helix(moves: &[Move]) -> (&[Move], &[Move]) {
    let down = |m: &Move| m.arc.is_some() && m.to.z < m.from.z - 1e-9;
    let Some(s) = moves.iter().position(down) else { panic!("no helix in {} moves", moves.len()) };
    let n = moves[s..].iter().take_while(|m| down(m)).count();
    (&moves[..s], &moves[s..s + n])
}

fn check(region: &Region, what: &str) {
    let path = match pocket(region, &params()) {
        Ok(p) => p,
        Err(e) => panic!("{what}: refused: {e}"),
    };
    let (before, helix) = first_helix(&path.moves);
    let (z0, z1) = (helix[0].from.z, helix[helix.len() - 1].to.z);
    let turns = helix.len() as f64 / 2.0;
    let per = (z0 - z1) / turns;
    let want = 2.0 * std::f64::consts::PI * RH * ANGLE.to_radians().tan();
    let angle = (per / (2.0 * std::f64::consts::PI * RH)).atan().to_degrees();
    assert!((angle - ANGLE).abs() <= 0.01, "{what}: helix angle {angle:.4} deg, not {ANGLE}");
    assert!((per - want).abs() <= 1e-3, "{what}: drop of {per:.4} per turn, not {want:.4}");
    assert!((z1 - FLOOR).abs() < 1e-9, "{what}: helix ends at Z{z1}, not on the floor");
    assert!(z0 > TOP && z0 <= TOP + want + 1e-6, "{what}: helix starts at Z{z0:.4}, not within one turn over the top");
    assert!(z0 <= 0.99, "{what}: helix starts at Z{z0:.4}");
    for m in helix {
        let c = m.arc.map_or(Point2::new(0.0, 0.0), |a| a.center);
        let r = (m.to.x - c.x).hypot(m.to.y - c.y);
        assert!((r - RH).abs() < 1e-3, "{what}: helix radius {r:.4}");
    }
    let low_rapid = before.iter().find(|m| m.kind == MoveKind::Rapid && m.to.z < TOP + 2.0 - 1e-9);
    assert!(low_rapid.is_none(), "{what}: a rapid under the plunge height before the helix: {low_rapid:?}");
}

#[test]
fn a_round_pocket_helix_keeps_the_typed_angle() {
    check(&round(), "round D50");
}

#[test]
fn a_tee_pocket_helix_keeps_the_typed_angle() {
    check(&tee(), "T pocket");
}

#[test]
fn typed_turns_counts_whole_pitches_from_the_top() {
    let per = 2.0 * std::f64::consts::PI * RH * ANGLE.to_radians().tan();
    let Some((start, t)) = typed_turns(TOP + 2.0, TOP, FLOOR, RH, per) else { panic!("turns") };
    assert_eq!(t, 5.0);
    assert!((start - (FLOOR + 5.0 * per)).abs() < 1e-12, "{start}");
    // A later level (the plane above under the top): as before, the turns
    // rounded up over the whole drop, never steeper than typed.
    let Some((from, t2)) = typed_turns(-1.0, TOP, FLOOR, RH, per) else { panic!("turns") };
    assert_eq!((from, t2), (-1.0, 4.0));
    // No plunge height: no room under the descent plane.
    let Some((from, _)) = typed_turns(TOP, TOP, FLOOR, RH, per) else { panic!("turns") };
    assert_eq!(from, TOP);
    // A drop of whole pitches from the descent plane: the helix it always
    // was, one turn over the top, never started on the top itself.
    assert_eq!(typed_turns(TOP + 2.0, TOP, -2.0, 1.0, 0.0), Some((TOP + 2.0, 2.0)));
}
