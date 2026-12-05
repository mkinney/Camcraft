//! Issue #5607: one pocket path over two separate squares, two levels.
//! A rapid down in the SECOND square that ends under the floor the level
//! above left in that square is a rapid in stock - whatever the first
//! square was already cut to. The same path with the rapid ending 2 mm
//! above that floor is clean. Hand-built path: a zig-zag descent onto
//! each level (the chords of a helix entry), one ring and a centre pass.
//!
//! Provenance: our own fixture, specced from the Prime Directive and the
//! shop rule "never rapid into uncut stock"; no vendor material.
//!
//! Gate map (#5607): covers camcraft_sim::verify (rapids, rest).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};

/// The stock top and the top of the cut.
const TOP: f64 = 2.0;
/// The two levels: equal steps of 3.6875 (the issue's operation).
const Z1: f64 = -1.6875;
const Z2: f64 = -5.375;
const HOP: f64 = 7.0;
const R: f64 = 5.0;
/// The squares' low X: 20 x 20 each, at Y 0..20.
const X: [f64; 2] = [0.0, 30.0];

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    match Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]) {
        Ok(l) => l,
        Err(e) => panic!("rect: {e:?}"),
    }
}

fn region(loops: Vec<Loop>) -> Region {
    match Region::new(loops) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

struct Path {
    moves: Vec<Move>,
    at: Point3,
}

impl Path {
    fn go(&mut self, kind: MoveKind, x: f64, y: f64, z: f64) -> usize {
        let to = Point3::new(x, y, z);
        let feed = if kind == MoveKind::Rapid { None } else { Some(1200.0) };
        self.moves.push(Move { rotary: None, kind, from: self.at, to, feed, arc: None, axis: None });
        self.at = to;
        self.moves.len() - 1
    }

    /// One level of one square: over to the entry at the hop plane, the
    /// rapid down to `stop`, the zig-zag descent to `z`, the ring, the
    /// centre pass, the lift. Returns the index of the rapid down.
    fn level(&mut self, x0: f64, z: f64, stop: f64) -> usize {
        let (ex, ey) = (x0 + 6.0, 9.0);
        self.go(MoveKind::Rapid, ex, ey, HOP);
        let down = self.go(MoveKind::Rapid, ex, ey, stop);
        let legs = 8;
        for k in 1..=legs {
            let zk = stop + (z - stop) * f64::from(k) / f64::from(legs);
            let (x, y) = if k % 2 == 1 { (ex + 2.83, ey + 2.83) } else { (ex, ey) };
            self.go(MoveKind::Feed, x, y, zk);
        }
        for (x, y) in [(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0), (5.0, 5.0), (15.0, 15.0)] {
            self.go(MoveKind::Feed, x0 + x, y, z);
        }
        self.go(MoveKind::Rapid, x0 + 15.0, 15.0, HOP);
        down
    }
}

/// Both squares at level 1, then at level 2; the second square's level-2
/// rapid stops at `stop`. Returns that rapid's index and the warnings.
fn judge(stop: f64) -> (usize, Vec<Warning>) {
    let mut p = Path { moves: Vec::new(), at: Point3::new(X[0] + 6.0, 9.0, 80.0) };
    p.level(X[0], Z1, TOP + 2.0);
    p.level(X[1], Z1, TOP + 2.0);
    p.level(X[0], Z2, Z1 + 2.0);
    let down = p.level(X[1], Z2, stop);
    let path = Toolpath {
        moves: p.moves,
        cycles: Vec::new(),
        notes: Vec::new(),
        comps: Vec::new(),
        threads: Vec::new(),
        probes: Vec::new(),
        breaks: Vec::new(),
        plasma: None,
    };
    let pockets = region(vec![rect(X[0], 0.0, X[0] + 20.0, 20.0), rect(X[1], 0.0, X[1] + 20.0, 20.0)]);
    let stock = region(vec![rect(-5.0, -5.0, 55.0, 25.0)]);
    let tool = ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 35.0,
        shank_radius: R,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    // The issue's D10 bull nose, corner radius 0.8.
    let cutter = Some(Cutter { corner_r: 0.8, ..Cutter::flat(&tool) });
    let cx = VerifyContext {
        region: &pockets,
        stock: Some(&stock),
        model: None,
        tool: &tool,
        cutter,
        mode: Mode::Area,
        stock_top_z: TOP,
        clearance_z: 80.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    (down, verify(&path, &cx))
}

fn rapids_in_stock(w: &[Warning]) -> Vec<usize> {
    w.iter().filter_map(|w| if let Warning::RapidInStock { at } = w { Some(*at) } else { None }).collect()
}

#[test]
fn a_rapid_under_the_floor_the_level_above_left_in_a_second_region_is_a_rapid_in_stock() {
    // 2 mm above the floor of ITS OWN level: 1.6875 mm under the floor
    // level 1 left in the second square.
    let (down, w) = judge(Z2 + 2.0);
    assert_eq!(rapids_in_stock(&w), vec![down], "the rapid to Z {} under the floor Z {Z1}: {w:?}", Z2 + 2.0);
}

#[test]
fn the_same_rapid_two_mm_above_that_floor_is_clean() {
    let (_, w) = judge(Z1 + 2.0);
    assert!(rapids_in_stock(&w).is_empty(), "{w:?}");
}

#[test]
fn the_same_rapid_onto_that_floor_is_clean_and_a_hair_under_it_is_not() {
    let (_, w) = judge(Z1);
    assert!(rapids_in_stock(&w).is_empty(), "{w:?}");
    let (down, w) = judge(Z1 - 0.01);
    assert_eq!(rapids_in_stock(&w), vec![down], "{w:?}");
}
