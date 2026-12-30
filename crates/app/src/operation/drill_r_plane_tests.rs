//! #9850 review: the exact round of the R plane law, on bad and leaned
//! placements, on unknown grid cells, and in a pattern folder.
//!
//! Provenance: our own synthetic numbers; no vendor material.

use super::*;
use crate::geometry::{quat_from_axis_angle, IDENTITY_Q};

fn at(x: f64, y: f64, rot: [f64; 4]) -> Location {
    Location { pos: Point3::new(x, y, 0.0), rot }
}

#[test]
fn only_a_finite_upright_round_is_one() {
    assert!(RoundCyl::of(100.0, &at(80.0, 0.0, IDENTITY_Q)).is_some());
    // Turned over, and turned about its own axis: still upright.
    assert!(RoundCyl::of(100.0, &at(80.0, 0.0, quat_from_axis_angle(0, std::f64::consts::PI))).is_some());
    assert!(RoundCyl::of(100.0, &at(80.0, 0.0, quat_from_axis_angle(2, 0.7))).is_some());
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(RoundCyl::of(100.0, &at(bad, 0.0, IDENTITY_Q)).is_none(), "centre X {bad}");
        assert!(RoundCyl::of(100.0, &at(0.0, bad, IDENTITY_Q)).is_none(), "centre Y {bad}");
        assert!(RoundCyl::of(bad, &at(0.0, 0.0, IDENTITY_Q)).is_none(), "diameter {bad}");
    }
    // A lean of 0.05 degrees moves the top of a 30 mm round by 0.026 mm.
    assert!(RoundCyl::of(100.0, &at(0.0, 0.0, quat_from_axis_angle(0, 0.05f64.to_radians()))).is_none());
}

#[test]
fn an_unknown_cell_blocks_and_air_does_not() {
    for (z, under) in [(12.0, true), (12.1, false), (f64::NEG_INFINITY, true), (f64::INFINITY, false), (f64::NAN, false)] {
        assert_eq!(top_under(z, 12.0), under, "a cell that reads {z}");
    }
}

#[test]
fn the_first_place_of_a_folder_does_not_clear_its_copies() {
    let round = RoundCyl::of(100.0, &at(0.0, 0.0, IDENTITY_Q)).expect("upright");
    let q = Point2::new(60.0, 0.0);
    assert!(disc_clears_round(round, false, None, q, 3.0, 12.0, Some(30.0)), "alone, in air");
    assert!(!disc_clears_round(round, true, None, q, 3.0, 12.0, Some(30.0)), "a copy can stand on the rim");
}
