//! #9059 (review of #9077): a thin rib that an earlier setup left beside the
//! block that the later setup declares. Setup1 cuts five through channels and
//! leaves a rib between two cell centres. Setup2 carries that stock on its side
//! and declares a block that ends before the rib. A low hop takes the holder
//! through the rib, and the post must refuse it. When this test was written the
//! carried body did not show the rib, and only the setup's own grid held it. Now
//! the raw solid goes out to the rib too, so two readings hold this post.
//!
//! Provenance: our own synthetic fixture (a 30 x 60 x 34 block); no vendor
//! material.
//!
//! Gate map (#9059): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;

use super::low_hop_beside_9001::{HOLDER, catalog_tool, drill, slot};

/// Setup2's frame, as the turn seats it: the block is X -5..29, Z 14..44.
const OX: f64 = 12.0;
const OZ: f64 = 14.0;

/// A 6 mm channel along X at `y`, through the 34 mm block of Setup1.
fn through(y: f64) -> OpParams {
    let mut p = slot(0.0, 6.0);
    if let OpParams::Slot { a, b, top_z, clearance_z, bottom_z, .. } = &mut p {
        (*a, *b) = (Point2::new(-22.0, y), Point2::new(22.0, y));
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(60.0), Height::fixed(34.0), Height::fixed(-1.0));
    }
    p
}

/// Setup2's slot: the declared block is down to Z24 at Y 0 to 20, its own side. A
/// slot past that side cuts what stands outside the declared block, and is refused.
fn block_down() -> OpParams {
    let mut p = slot(OX, 20.0);
    if let OpParams::Slot { a, b, top_z, clearance_z, bottom_z, .. } = &mut p {
        (*a, *b) = (Point2::new(OX - 22.0, 10.0), Point2::new(OX + 22.0, 10.0));
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(50.0 + OZ), Height::fixed(30.0 + OZ), Height::fixed(10.0 + OZ));
    }
    p
}

/// Two holes at `y`; the holder's bottom is at Z38 on the rapid between them.
fn holes(y: f64) -> OpParams {
    let mut p = drill(y, 12.0, 3.0);
    if let OpParams::Drill { clearance_z, retract_z, top_z, holes, .. } = &mut p {
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(55.0 + OZ), Some(Height::fixed(12.0 + OZ)), Height::fixed(12.0 + OZ));
        for h in holes {
            h.xy.x += OX;
            h.entry_z += OZ;
            h.floor_z += OZ;
        }
    }
    p
}

/// The findings of the drill at `y` beside the rib `rib` (its two Y sides), its
/// hole-to-hole rapid, and what the post says.
fn run(rib: (f64, f64), y: f64) -> (Vec<Warning>, usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let (shank_d, shank_len, holder_d) = HOLDER;
    let shaped = Tool { diameter: 6.0, flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("DR-0600") };
    let long = Tool { flute_len: 45.0, shank_len: 10.0, ..catalog_tool("EM-0600-4FL") };
    for (name, tool) in [("Mill", long), ("Drill", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(9.0, -16.0, 0.0), Point3::new(15.0, 16.0, 34.0))));
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 60.0, dz: 34.0 }, Default::default()).expect("stock"));
    let generate = |history: &mut History, name: &str, tool: &str, src: SrcRef, params: OpParams| {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    history.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    for (i, y) in [-23.0, -27.5, rib.0 - 3.0, rib.1 + 3.0, 27.5].into_iter().enumerate() {
        generate(&mut history, &format!("Through{i}"), "Mill", SrcRef::Stock, through(y));
    }
    history.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    history.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 90.0, 0.0]).expect("turn"));
    history.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    let at = Location { pos: Point3::new(OX, 0.0, OZ), ..Default::default() };
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 34.0, dy: 40.0, dz: 30.0 }, at).expect("declared"));
    generate(&mut history, "BlockDown", "Mill", SrcRef::Stock, block_down());
    generate(&mut history, "Drill1", "Drill", SrcRef::Entity("part".into()), holes(y));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("path");
    let hop = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(hop).expect("a hole-to-hole rapid");
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

/// The drill names its hop, and the post refuses the job: with what words.
fn held((warns, link, posted): (Vec<Warning>, usize, Result<(), String>)) -> (usize, String) {
    assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }]);
    (link, posted.expect_err("the holder goes through the rib"))
}

/// The cells of 0.375 mm have centres at Y22.6875 and Y23.0625: the rib is
/// between the two, so no centre is in it.
#[test]
fn a_holder_through_a_carried_rib_between_two_cell_centres_holds_the_post() {
    let (link, refusal) = held(run((22.72, 23.03), 28.0));
    assert!(refusal.contains(&format!("shank/holder at move {link}")), "{refusal}");
}

/// Over a cell centre the carried body shows the rib. The post then refuses
/// the slot of Setup2 first, because it cuts stock outside the declared block.
#[test]
fn a_holder_through_a_carried_rib_over_a_cell_centre_holds_the_post() {
    held(run((22.5, 23.2), 28.0));
}

/// The same thin rib, and the holder passes beside it.
#[test]
fn a_holder_beside_the_carried_rib_posts() {
    let (warns, _, posted) = run((22.72, 23.03), 34.0);
    assert_eq!(warns, vec![]);
    assert!(posted.is_ok(), "{posted:?}");
}
