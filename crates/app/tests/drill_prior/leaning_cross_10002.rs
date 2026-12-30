//! #10002: a Multi-Axis Contour on the four top edges of a thin plate in two halves.
//! The ball leans 45 degrees to +Y on two edges and 45 degrees to -Y on the other two,
//! 4 mm under the stock top. With a low Retract the links go back over the strip that the
//! cuts before them left: the last one leans to -Y where only a cut that leaned to +Y was.
//! The metal on its -Y side stands there. Verify must name both links and the turn between them, and the post must
//! refuse. With Retract over the stock the same job posts.
//!
//! Provenance: our own synthetic fixture (two plates of 0.4 mm that stand past a
//! 40 x 40 x 44 block at each end); no vendor material.
//!
//! Gate map (#10002): covers sim::verify (rapids, rest, rapids_posed), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::feature;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;

/// The top of the plates; the stock stands to Z 44.
const TOP: f64 = 40.0;
const STOCK_TOP: f64 = 44.0;
/// Half the width of a plate.
const HALF: f64 = 0.2;
/// The radius of the ball.
const R: f64 = 3.0;
/// The section where the metal is read: over the half at X -30 to X -0.1.
const X: f64 = -10.0;

/// How deep the point `p` (y, z) is in a ball tool with its tip at `t` and its axis `a`,
/// in a section square to X. The cuts and the links here run along X.
fn depth(p: (f64, f64), t: (f64, f64), a: (f64, f64)) -> f64 {
    let (vy, vz) = (p.0 - t.0 - a.0 * R, p.1 - t.1 - a.1 * R);
    let s = (vy * a.0 + vz * a.1).max(0.0);
    R - (vy - s * a.0).hypot(vz - s * a.1)
}

/// The tip (y, z) and the axis (y, z) of `m` where it goes through [`X`].
fn at_section(m: &Move) -> Option<((f64, f64), (f64, f64))> {
    let a = m.axis?;
    ((m.from.x < X) != (m.to.x < X)).then(|| {
        let t = (X - m.from.x) / (m.to.x - m.from.x);
        ((m.from.y + t * (m.to.y - m.from.y), m.from.z + t * (m.to.z - m.from.z)), (a[1], a[2]))
    })
}

/// The most metal that rapid `i` meets in the section, less every cut before it, on a
/// grid of 0.05 mm. It reads no code of the laws.
fn metal(moves: &[Move], i: usize) -> f64 {
    let Some((t, a)) = at_section(&moves[i]) else { return 0.0 };
    let cuts: Vec<_> = moves[..i].iter().filter(|m| m.kind != MoveKind::Rapid).filter_map(at_section).collect();
    let mut worst = 0.0_f64;
    for iy in -200..=200 {
        for iz in 0..=80 {
            let p = (f64::from(iy) * 0.05, TOP + f64::from(iz) * 0.05);
            if p.1 <= STOCK_TOP && cuts.iter().all(|&(t, a)| depth(p, t, a) <= 0.0) {
                worst = worst.max(depth(p, t, a));
            }
        }
    }
    worst
}

/// The job with its links at `retract`: the moves, the rapids that verify names for the
/// stock, and what the post says.
fn job(retract: f64) -> (Vec<Move>, Vec<usize>, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: STOCK_TOP };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "Ball", ball).expect("tool"));
    let half = |x0: f64, x1: f64| cube(Point3::new(x0, -HALF, 0.0), Point3::new(x1, HALF, TOP)).facets;
    let plates = Mesh::from_facets([half(-30.0, -0.1), half(0.1, 30.0)].concat());
    h.execute(&world, ImportModel::from_mesh("part", plates));
    let part = model::find_by_name(&world, "part").expect("part");
    let f = model::features_of(&world, &part).expect("features");
    let edge = |(x, y): (f64, f64)| {
        let on = |p: &[f64; 3]| (p[2] - TOP).abs() < 1e-6 && (p[1] - y).abs() < 1e-6 && p[0] * x > 0.0;
        let c = feature::chains(&f).into_iter().find(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(on)
        });
        GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.expect("a top edge").id) }
    };
    let edges = [(1.0, HALF), (-1.0, HALF), (1.0, -HALF), (-1.0, -HALF)].map(edge).to_vec();
    let params = OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(retract)),
        top_z: Height::fixed(TOP + 1.0),
        bottom_z: Height::fixed(TOP - 1.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 75.0,
        shank_avoid: false,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Edges", "Ball", SrcRef::Selection(edges), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Edges").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Edges").expect("op")).expect("path");
    let named = tp.warnings.iter().filter_map(|w| match *w {
        Warning::RapidInStock { at } => Some(at),
        _ => None,
    });
    let posted = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}"));
    (tp.path.moves.clone(), named.collect(), posted)
}

/// The two rapids that go through the section, each with its lean in Y.
fn links(moves: &[Move]) -> Vec<(usize, f64)> {
    let links = moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid);
    links.filter_map(|(i, m)| at_section(m).map(|(_, a)| (i, a.0))).collect()
}

#[test]
fn a_leaning_link_through_the_metal_beside_a_leaning_cut_holds_the_post() {
    let (moves, named, posted) = job(42.0);
    let links = links(&moves);
    let [(first, lean), (last, back)] = links[..] else { panic!("two links: {links:?}") };
    assert!(lean > 0.7 && back < -0.7, "the first link leans to +Y and the last one to -Y: {links:?}");
    let (a, b) = (metal(&moves, first), metal(&moves, last));
    assert!(a > 0.8 && b > 2.8, "the links go through metal: {a:.3} mm and {b:.3} mm");
    // The rapid after the first link turns the ball from +Y to -Y in place, 2 mm over the cut.
    let turn = first + 1;
    assert!(moves[turn].kind == MoveKind::Rapid && moves[turn].axis.is_some_and(|a| a[1] < -0.7) && moves[turn].to.z < STOCK_TOP);
    assert_eq!(named, vec![first, turn, last], "verify names both links and the turn between them");
    assert!(posted.is_err(), "the post refuses");
}

#[test]
fn the_same_job_with_its_links_over_the_stock_posts() {
    let (moves, named, posted) = job(47.0);
    let links = links(&moves);
    assert_eq!(links.len(), 2, "{links:?}");
    assert!(links.iter().all(|&(i, _)| metal(&moves, i) == 0.0), "the links are clear");
    assert_eq!((named, posted), (vec![], Ok(())));
}
