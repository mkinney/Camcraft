//! Issue #5607: one 2D Pocket over four separate 20 x 20 squares of one
//! DXF layer, in a box stock, keep-down level links, helix entry, a D10
//! bull nose. A level of a later square starts above the stock that the
//! level above left in THAT square: no rapid ends under it, and verify
//! is silent only because no rapid does.
//!
//! Provenance: our own fixture, built from the issue's parameters; the
//! DXF text is hand-built from the public ASCII DXF group conventions.
//!
//! Gate map: covers app::operation (generate's 2D Pocket arm and verify
//! wiring), app::sketch, motion::machining2d (levels, ladder_links),
//! sim::verify (rapids).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, SetStock};
use camcraft_app::geometry::{IDENTITY_Q, Point3};
use camcraft_app::links::{Link, Links};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TOOL: &str = "BN-1000-R08";
const TOP: f64 = 2.0;
const BOTTOM: f64 = -27.5;
const SIDE: f64 = 20.0;
/// The squares' low corners in the drawing and in the world: the drawing
/// lands on the stock top at the stock origin, the block's centre in X/Y.
const SQUARES: [(f64, f64); 4] = [(-25.0, -25.0), (5.0, -25.0), (-25.0, 5.0), (5.0, 5.0)];

fn dxf() -> String {
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for (x, y) in SQUARES {
        let (x1, y1) = (x + SIDE, y + SIDE);
        s.push_str(&format!(
            "0\nLWPOLYLINE\n8\npockets\n90\n4\n70\n1\n10\n{x}\n20\n{y}\n10\n{x1}\n20\n{y}\n10\n{x1}\n20\n{y1}\n10\n{x}\n20\n{y1}\n"
        ));
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

fn pocket_op(strategy: PocketStrategy) -> OpParams {
    let mut links = Links { level: Link::KeepDown, ..Links::PLANAR };
    links.approach.helix_angle = 4.5;
    links.approach.helix_min_radius = 1.0;
    links.approach.ramp_feed = 1200.0;
    links.approach.equal_steps = true;
    OpParams::Pocket {
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(80.0),
        retract_z: Some(Height::fixed(TOP + 5.0)),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(BOTTOM),
        stepdown: 4.0,
        feed: 2400.0,
        plunge_feed: 1200.0,
        climb: true,
        strategy,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        optimal_load: 0.4,
        blend_turns: false,
        tilt: None,
        links,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

/// The op generated through the commands: the path and its warnings.
fn generate(strategy: PocketStrategy) -> (Toolpath, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    // A 60 x 60 block about the origin, from Z -30 to the top of the cut.
    // No solid model: the op is checked against the stock and the chains.
    let at = Location { pos: Point3::new(0.0, 0.0, -30.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 + TOP }, at).expect("stock"));
    let base = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::BullNose).map(|(_, t)| t).expect("a catalog bull nose");
    let tool = Tool { diameter: 10.0, corner_r: 0.8, flute_len: 35.0, ..base };
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let cmd = ImportDxf::from_bytes(&world, None, "pockets.dxf", dxf().as_bytes(), &DxfOptions::default()).expect("dxf");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let src = SrcRef::Selection(vec![GeoSel { entity: name, feature: FeatureSel::SketchLayer("pockets".into()) }]);
    h.execute(&world, CreateOperation::new(&world, "Pkt", TOOL, src, pocket_op(strategy)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Pkt").expect("generate"));
    let e = model::find_by_name(&world, "Pkt").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    (tp.path.clone(), tp.warnings.clone())
}

fn square_of(x: f64, y: f64) -> Option<usize> {
    SQUARES.iter().position(|&(x0, y0)| (x0..=x0 + SIDE).contains(&x) && (y0..=y0 + SIDE).contains(&y))
}

/// Every rapid that ends under the stock still there: the lowest Z an
/// earlier cutting move reached in the same square (the stock top where
/// none did). `(move index, square, rapid end Z, stock Z there)`.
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

fn assert_clean(strategy: PocketStrategy) {
    // The verifier reads a rapid against the stock's footprint: a square
    // off the 60 x 60 block would have no stock for a rapid to be in.
    for (x, y) in SQUARES {
        assert!(x >= -30.0 && y >= -30.0 && x + SIDE <= 30.0 && y + SIDE <= 30.0, "square at ({x}, {y}) is off the stock");
    }
    let (t, warns) = generate(strategy);
    for sq in 0..SQUARES.len() {
        let cut = t.moves.iter().any(|m| {
            m.kind == MoveKind::Feed && (m.to.z - BOTTOM).abs() < 1e-6 && square_of(m.to.x, m.to.y) == Some(sq)
        });
        assert!(cut, "{strategy:?}: square {sq} is not cut to the bottom; notes: {:#?}", t.notes);
    }
    let bad = rapids_under_stock(&t);
    assert!(
        bad.is_empty(),
        "{strategy:?}: {} rapids end under the stock left there; first (move, square, rapid end Z, stock Z): {:?}; \
         verify said: {warns:?}",
        bad.len(),
        bad.iter().take(4).collect::<Vec<_>>()
    );
    assert!(warns.is_empty(), "{strategy:?}: verify is not silent on a path with no rapid under stock: {warns:?}");
}

#[test]
fn offset_rings_start_each_level_of_each_square_above_the_stock_left_there() {
    assert_clean(PocketStrategy::OffsetRings);
}
