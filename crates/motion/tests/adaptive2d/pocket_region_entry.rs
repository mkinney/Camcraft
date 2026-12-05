//! Issue #5607: one 2D Pocket over several separate regions, keep-down
//! level links. A level of a later region starts above the stock that
//! the level above left in THAT region: no rapid ends under it. Fixture:
//! four 20 x 20 squares, a D10 tool, eight equal levels from Z 2 to
//! Z -27.5, helix entry (the issue's operation). The verifier names such
//! a rapid when one is put into the generator's own path.
//!
//! Provenance: our own fixture, built from the issue's parameters and the
//! shop rule "never rapid into uncut stock"; no vendor material.
//!
//! Gate map: covers camcraft_motion::machining2d (levels, ladder_links,
//! descent_dive, pocket_emit), camcraft_sim::verify (rapids, rest).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Approach, Link, Links};
use camcraft_motion::machining2d::{PocketParams, PocketStrategy, pocket};
use camcraft_motion::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};

const TOP: f64 = 2.0;
const BOTTOM: f64 = -27.5;
/// The four squares: (x0, y0), each 20 x 20.
const SQUARES: [(f64, f64); 4] = [(0.0, 0.0), (30.0, 0.0), (0.0, 30.0), (30.0, 30.0)];
const SIDE: f64 = 20.0;

fn squares(n: usize) -> Region {
    let loops = SQUARES
        .iter()
        .take(n)
        .map(|&(x, y)| {
            let pts = [(x, y), (x + SIDE, y), (x + SIDE, y + SIDE), (x, y + SIDE)];
            let Ok(l) = Loop::new(pts.iter().map(|&(px, py)| Point2::new(px, py)).collect()) else {
                panic!("fixture loop")
            };
            l
        })
        .collect();
    let Ok(r) = Region::new(loops) else { panic!("fixture region") };
    r
}

fn params(strategy: PocketStrategy, level: Link) -> PocketParams {
    let approach = Approach { helix_angle: 4.5, helix_min_radius: 1.0, ramp_feed: 1200.0, equal_steps: true, ..Approach::DEFAULT };
    PocketParams {
        blend_radius: None,
        tool_diameter: 10.0,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: 80.0,
        retract_z: Some(5.0),
        top_z: TOP,
        bottom_z: BOTTOM,
        stepdown: 4.0,
        feed: 2400.0,
        plunge_feed: 1200.0,
        climb: true,
        strategy,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        optimal_load: 0.4,
        blend_turns: false,
        links: Links { level, approach, ..Links::PLANAR },
    }
}

/// Which square holds `(x, y)`.
fn square_of(x: f64, y: f64) -> Option<usize> {
    SQUARES.iter().position(|&(x0, y0)| (x0..=x0 + SIDE).contains(&x) && (y0..=y0 + SIDE).contains(&y))
}

/// Every rapid that ends under the stock still there: the lowest Z an
/// earlier cutting move reached in the same square (the top of the cut
/// where none did). `(move index, square, rapid end Z, stock Z there)`.
fn rapids_under_stock(t: &Toolpath) -> Vec<(usize, usize, f64, f64)> {
    let mut floor = [TOP; 4];
    let mut out = Vec::new();
    for (i, m) in t.moves.iter().enumerate() {
        let Some(sq) = square_of(m.to.x, m.to.y) else { continue };
        if m.kind == MoveKind::Rapid {
            if m.to.z < floor[sq] - 1e-6 {
                out.push((i, sq, m.to.z, floor[sq]));
            }
        } else if square_of(m.from.x, m.from.y) == Some(sq) {
            floor[sq] = floor[sq].min(m.to.z);
        }
    }
    out
}

fn assert_no_rapid_under_stock(n: usize, strategy: PocketStrategy, level: Link) {
    let t = match pocket(&squares(n), &params(strategy, level)) {
        Ok(t) => t,
        Err(e) => panic!("pocket refused: {e:?}"),
    };
    // The fixture cuts every square to the bottom.
    for (sq, &(x0, y0)) in SQUARES.iter().take(n).enumerate() {
        let cut = t.moves.iter().any(|m| {
            m.kind == MoveKind::Feed && (m.to.z - BOTTOM).abs() < 1e-6 && square_of(m.to.x, m.to.y) == Some(sq)
        });
        assert!(cut, "square {sq} at ({x0}, {y0}) is not cut to the bottom");
    }
    let bad = rapids_under_stock(&t);
    assert!(
        bad.is_empty(),
        "{n} squares, {strategy:?}, level link {level:?}: {} rapids end under the stock left there; \
         first (move, square, rapid end Z, stock Z): {:?}",
        bad.len(),
        bad.iter().take(4).collect::<Vec<_>>()
    );
}

/// The issue's operation: four squares, Offset rings, keep-down levels.
#[test]
fn four_squares_keep_down_levels_start_each_level_above_the_stock_left_there() {
    assert_no_rapid_under_stock(4, PocketStrategy::OffsetRings, Link::KeepDown);
}

/// The issue's operation again: every level below the first is entered,
/// in the three squares that are not the level's first, from the plunge
/// height (2 mm) above the floor of the level above. (A rapid under that
/// floor is what `rapids_under_stock` reads, square by square.)
#[test]
fn later_squares_start_each_level_two_mm_above_the_floor_of_the_level_above() {
    let t = match pocket(&squares(4), &params(PocketStrategy::OffsetRings, Link::KeepDown)) {
        Ok(t) => t,
        Err(e) => panic!("pocket refused: {e:?}"),
    };
    let level = |k: u32| TOP + (BOTTOM - TOP) * f64::from(k) / 8.0;
    for k in 2..=8 {
        let ends_at = |z: f64| {
            t.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z && (m.to.z - z).abs() < 1e-6).count()
        };
        assert_eq!(ends_at(level(k - 1) + 2.0), 3, "level {k}: rapids down to 2 mm above the floor of level {}", k - 1);
    }
}

/// Offset rings over two squares, three levels: each stepover, pass link,
/// level link, transition, tool kind and stock-top reading.
#[test]
fn offset_rings_variants_never_rapid_under_the_stock_left_there() {
    let mut ran = 0;
    for stepover in [2.5, 4.0, 6.0] {
        for pass in [Link::Retract, Link::KeepDown, Link::Clearance] {
            for level in [Link::KeepDown, Link::Retract, Link::Clearance] {
                for cc in [true, false] {
                    for transition in [None, Some(Entry3D::Helix), Some(Entry3D::Ramp), Some(Entry3D::Plunge)] {
                        for stock_top in [None, Some(TOP)] {
                            let mut p = params(PocketStrategy::OffsetRings, level);
                            p.stepover = stepover;
                            p.bottom_z = -9.0;
                            p.links.pass = pass;
                            p.links.transition = transition;
                            p.links.approach.center_cutting = cc;
                            p.links.approach.stock_top = stock_top;
                            // A refusal is a visible answer; the law is on the paths posted.
                            let Ok(t) = pocket(&squares(2), &p) else { continue };
                            ran += 1;
                            let bad = rapids_under_stock(&t);
                            assert!(
                                bad.is_empty(),
                                "stepover {stepover}, pass {pass:?}, level {level:?}, centre-cutting {cc}, transition \
                                 {transition:?}, stock top {stock_top:?}: first (move, square, rapid end Z, stock Z): {:?}",
                                bad.first()
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(ran >= 200, "only {ran} variants posted a path");
}

/// The same law for two squares, each pocket strategy and each level link.
#[test]
fn two_squares_no_strategy_or_level_link_rapids_under_the_stock_left_there() {
    for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Adaptive, PocketStrategy::Zigzag, PocketStrategy::Waterline] {
        for level in [Link::Clearance, Link::Retract, Link::KeepDown] {
            assert_no_rapid_under_stock(2, strategy, level);
        }
    }
}

/// The verifier's reading of `t`: the issue's D10 bull nose in a block
/// that holds the four squares, its top at the top of the cut.
fn rapids_in_stock(t: &Toolpath, pockets: &Region) -> Vec<usize> {
    let pts = [(-5.0, -5.0), (55.0, -5.0), (55.0, 55.0), (-5.0, 55.0)];
    let Ok(block) = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()) else { panic!("fixture block") };
    let Ok(stock) = Region::new(vec![block]) else { panic!("fixture stock") };
    let tool = ToolGeom {
        radius: 5.0,
        nose_radius: 0.0,
        flute_len: 35.0,
        shank_radius: 5.0,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    let cx = VerifyContext {
        region: pockets,
        stock: Some(&stock),
        model: None,
        tool: &tool,
        cutter: Some(Cutter { corner_r: 0.8, ..Cutter::flat(&tool) }),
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
    let rapid = |w: &Warning| if let Warning::RapidInStock { at } = w { Some(*at) } else { None };
    verify(t, &cx).iter().filter_map(rapid).collect()
}

/// Done means (2) on the generator's own path: the path as posted is
/// clean; with every later-square entry rapid lowered by one level (to
/// 2 mm above its OWN floor - the reported defect), the verifier names
/// each lowered rapid.
#[test]
fn verify_names_each_entry_rapid_lowered_into_the_stock_the_level_above_left() {
    let pockets = squares(4);
    let mut t = match pocket(&pockets, &params(PocketStrategy::OffsetRings, Link::KeepDown)) {
        Ok(t) => t,
        Err(e) => panic!("pocket refused: {e:?}"),
    };
    assert_eq!(rapids_in_stock(&t, &pockets), Vec::<usize>::new(), "the path as posted");
    let step = (TOP - BOTTOM) / 8.0;
    let level = |k: u32| TOP - step * f64::from(k);
    let mut lowered = Vec::new();
    for i in 0..t.moves.len().saturating_sub(1) {
        let m = t.moves[i];
        let entry = (1..8).any(|k| (m.to.z - (level(k) + 2.0)).abs() < 1e-6);
        if m.kind == MoveKind::Rapid && m.to.z < m.from.z && entry && t.moves[i + 1].kind != MoveKind::Rapid {
            t.moves[i].to.z -= step;
            t.moves[i + 1].from.z -= step;
            lowered.push(i);
        }
    }
    assert_eq!(lowered.len(), 21, "three later squares at each of the seven lower levels");
    assert!(t.is_chained(), "the lowered path stays chained");
    let own: Vec<usize> = rapids_under_stock(&t).iter().map(|b| b.0).collect();
    assert_eq!(own, lowered, "the fixture's own reading");
    assert_eq!(rapids_in_stock(&t, &pockets), lowered, "the verifier names each lowered rapid, and no other");
}
