//! Scratch probe, never committed: the random comparison with a 16 mm cutter, and a grid wider than the solid.

use super::*;
use crate::geo2d::Loop;
use crate::geometry::{cube, Mesh, Point3};
use crate::stock_sim::Dexel;
use crate::tools::ToolGeom;

const BIG: ToolGeom = ToolGeom { radius: 8.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: 8.0, shank_len: 4.0, holder_radius: 14.0, holder_len: 25.0 };

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis: None }
}

fn judged(tool: &ToolGeom, solid: &Mesh, moves: Vec<Move>, prior: Option<&Dexel>) -> Vec<Warning> {
    let ring = Loop::new([(-17.0, -20.0), (17.0, -20.0), (17.0, 20.0), (-17.0, 20.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop");
    let outline = Region::new(vec![ring]).expect("region");
    let path = Toolpath::new(moves);
    let cx = VerifyContext { stock: Some(&outline), tool, mode: Mode::Boundary, stock_top_z: 30.0, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let columns = prior.map(Columns::of_grid);
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), prior: columns.as_ref() };
    let mut w = Vec::new();
    rapid_stack_hits(&path, &cx, &[], &rapid_stack_suspects(&path, &cx, Some(&solid.facets)), &stock, &mut w);
    w
}

/// Row B, one seed for each thread.
#[test]
fn zz_probe_big_cutter() {
    std::thread::scope(|s| {
        for start in 1..=4_u64 {
            s.spawn(move || random_jobs(start));
        }
    });
}

fn random_jobs(start: u64) {
    let block = cube(Point3::new(-17.0, -20.0, 0.0), Point3::new(17.0, 20.0, 30.0));
    let mut seed = start * 9077;
    let mut random = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 33) as f64 / f64::from(1_u32 << 31))
    };
    let (mut named, mut clear, mut missed, mut false_hits) = (0, 0, Vec::new(), 0);
    for case in 0..200 {
        let mut moves: Vec<Move> = Vec::new();
        for _ in 0..(random(0.0, 6.0) as usize) {
            let y = random(2.0, 26.0);
            let (x0, x1) = (random(-26.0, 0.0), random(0.0, 26.0));
            moves.push(go(MoveKind::Feed, (x0, y, 10.0), (x1, y + random(-3.0, 3.0), 10.0)));
        }
        let hop = go(MoveKind::Rapid, (random(-36.0, -5.0), random(28.5, 36.0), 10.5), (random(5.0, 36.0), random(28.5, 36.0), 10.5));
        let flat = |m: &Move| (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let cuts: Vec<_> = moves.iter().map(flat).collect();
        let (a, b) = flat(&hop);
        // The largest slack at which some point still stands that deep in the holder.
        let stands = |slack: f64| {
            let reach = 14.0 + slack;
            (0..=170).flat_map(|i| (0..=80).map(move |j| (i, j))).any(|(i, j)| {
                let q = Point2::new(-17.0 + 0.2 * f64::from(i), 12.0 + 0.1 * f64::from(j) + if slack > 0.0 { slack } else { 0.0 });
                dist2_seg(q, a, b) <= reach * reach && cuts.iter().all(|&(u, v)| dist2_seg(q, u, v) > (8.0 - slack) * (8.0 - slack))
            })
        };
        let (deep, near) = (stands(-1.45), stands(0.25));
        moves.push(hop);
        let hit = !judged(&BIG, &block, moves, None).is_empty();
        if deep {
            named += 1;
            if !hit {
                missed.push(case);
            }
        }
        if !near {
            clear += 1;
            false_hits += usize::from(hit);
        }
    }
    println!("PROBE B seed={start} deep={named} missed={missed:?} clear={clear} hits_on_clear={false_hits}");
}

/// Point 1 at the law: the grid holds a rib at Y22..23 beside the solid (Y-20..20), the block is cut down.
#[test]
fn zz_probe_grid_wider_than_solid() {
    let tool = ToolGeom { radius: 3.0, shank_radius: 3.0, holder_radius: 10.0, ..BIG };
    let block = cube(Point3::new(-17.0, -20.0, 0.0), Point3::new(17.0, 20.0, 30.0));
    for rib in [true, false] {
        let mut d = Dexel::block(-17.0, -20.0, 17.0, 30.0, 30.0, 0.375).expect("block");
        for k in 0..d.nx * d.ny {
            let y = d.center(k % d.nx, k / d.nx).y;
            if y > 0.0 && !(rib && y > 22.0 && y < 23.0) {
                d.lower(k, 10.0);
            }
        }
        let hop = go(MoveKind::Rapid, (-30.0, 28.0, 12.0), (30.0, 28.0, 12.0));
        println!("PROBE A-law rib={rib} {:?}", judged(&tool, &block, vec![hop], Some(&d)));
    }
}
