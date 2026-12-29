//! #9059: a thin strip of the block of copy 2, in a grid cell that the first block fills in part. The raw solid of the hop is the
//! first block only, so it must not narrow that cell: the grid of the program ahead holds the blocks of the two copies.
//! Three readings name this hop: the first place, what a copy meets past it, and each rapid at each copy. So this test is a
//! check of the result. It stays green when one of the three does not see the strip.
//! Provenance: our own synthetic fixture.

use super::*;

/// The side of the first block. The cells of the 16 mm drill are 1 mm, so the last one goes from Y19.9 to Y20.9.
const EDGE: f64 = 20.1;
/// The side of the block of copy 2.
const NEXT: f64 = 20.2;
const HOLDER_R: f64 = 14.0;

/// A channel along X from `x.0` to `x.1`, between the two `y`, down to Z10.
fn channel(x: (f64, f64), y: (f64, f64)) -> OpParams {
    let mut p = super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, .. } = &mut p {
        let mid = 0.5 * (y.0 + y.1);
        (*a, *b, *width) = (Point2::new(x.0, mid), Point2::new(x.1, mid), y.1 - y.0);
    }
    p
}

/// Is the hop named? The block is 100 x 40.2 x 30, and its copy is 40.3 mm further along Y. "Low" cuts the side of the first block
/// down, but not at its end. "Beside" cuts the block of copy 2 down from Y`from` on. The hop goes from the cut side out to that end,
/// where its holder is at Y`reach`: clear of the first block, and in what stands from Y20.2 to Y`from`.
///
/// Only the hop is read. The law for the holder on a feed names the first hole in each of these jobs, so the post holds them all.
fn hop_is_named(from: f64, reach: f64) -> bool {
    let mut d = Doc::new(30.0, None);
    d.activate("Setup1");
    d.declare_at(full(100.0, 2.0 * EDGE, 30.0), Point3::new(0.0, 0.0, 0.0));
    d.add("Low", "Mill", SrcRef::Stock, channel((-60.0, 25.0), (8.0, 28.0)));
    d.add("Beside", "Mill", SrcRef::Stock, channel((-70.0, 70.0), (from, 56.0)));
    let w = &d.world;
    let tool = Tool { diameter: 16.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 2.0 * HOLDER_R, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(0.0, 12.0, 8.0);
    if let OpParams::Drill { holes, .. } = &mut params {
        for (hole, (x, y)) in holes.iter_mut().zip([(-45.0, HOLDER_R + 19.0), (45.0, HOLDER_R + reach)]) {
            hole.xy = Point2::new(x, y);
        }
    }
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), params);
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: EDGE + NEXT };
    let members = ["Low", "Beside", "Drill1"].map(str::to_owned);
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &members).expect("folder"));
    for name in &members {
        d.generate(name);
    }
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 80.0;
    let hop = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { at, .. } if *at == hop))
}

#[test]
fn a_thin_strip_of_the_block_of_a_copy_beside_the_first_one_is_named() {
    for (from, reach) in [(20.7, 20.4), (20.7, 20.6), (20.85, 20.4), (20.85, 20.6)] {
        assert!(hop_is_named(from, reach), "the block of copy 2 stands from Y20.2 to Y{from}, and the holder is at Y{reach}");
    }
    for reach in [20.4, 20.6] {
        assert!(!hop_is_named(20.0, reach), "no strip stands, and the holder is at Y{reach}");
    }
}
