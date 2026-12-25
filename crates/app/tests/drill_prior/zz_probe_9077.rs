//! Scratch probe, never committed: a rib between two cell centres, carried in on its side beside the declared block.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;

use super::low_hop_beside_9001::{catalog_tool, drill, slot, HOLDER};

/// Setup1: a channel along X at `y`, 6 mm wide, through the 34 mm block.
fn through(y: f64) -> OpParams {
    let mut p = slot(0.0, 6.0);
    if let OpParams::Slot { a, b, top_z, clearance_z, bottom_z, .. } = &mut p {
        (*a, *b) = (Point2::new(-22.0, y), Point2::new(22.0, y));
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(60.0), Height::fixed(34.0), Height::fixed(-1.0));
    }
    p
}

/// Setup2's frame, as the turn seats it: the block is X -5..29, Z 14..44.
const OX: f64 = 12.0;
const OZ: f64 = 14.0;

fn wall_down() -> OpParams {
    let mut p = slot(OX, 20.0);
    if let OpParams::Slot { a, b, top_z, clearance_z, bottom_z, .. } = &mut p {
        (*a, *b) = (Point2::new(OX - 22.0, 11.25), Point2::new(OX + 22.0, 11.25));
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(50.0 + OZ), Height::fixed(30.0 + OZ), Height::fixed(10.0 + OZ));
    }
    p
}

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

fn job(what: &str, rib: Option<(f64, f64)>, y: f64) {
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
    history.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    // The lower side of the block (Y -30..-20) and the upper side (Y 20..30).
    let ys = match rib {
        Some((lo, hi)) => vec![-23.0, -27.5, lo - 3.0, hi + 3.0, 27.5],
        None => vec![-23.0, -27.5, 19.5, 23.0, 27.5],
    };
    let mut ops: Vec<(String, &str, SrcRef, OpParams)> = Vec::new();
    for (i, y) in ys.into_iter().enumerate() {
        ops.push((format!("Through{i}"), "Mill", SrcRef::Stock, through(y)));
    }
    let run = |history: &mut History, ops: Vec<(String, &str, SrcRef, OpParams)>| {
        for (name, tool, src, params) in ops {
            history.execute(&world, CreateOperation::new(&world, &name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
            history.execute(&world, GenerateOperation::new(&world, &name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        }
    };
    run(&mut history, ops);
    history.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    history.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 90.0, 0.0]).expect("turn"));
    let _ = SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious); // the default already
    history.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    let turned = model::stock_world_aabb_for(&world, Some("Setup2")).map(|b| (b.min, b.max));
    let at = Location { pos: Point3::new(OX, 0.0, OZ), ..Default::default() };
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 34.0, dy: 40.0, dz: 30.0 }, at).expect("declared"));
    let declared = model::stock_world_aabb_for(&world, Some("Setup2")).map(|b| (b.min, b.max));
    run(
        &mut history,
        vec![
            ("WallDown".into(), "Mill", SrcRef::Stock, wall_down()),
            ("Drill1".into(), "Drill", SrcRef::Entity("part".into()), holes(y)),
        ],
    );
    let down = model::toolpath_of(&world, &model::find_by_name(&world, "WallDown").expect("op")).expect("path");
    let far = down.path.moves.iter().map(|m| m.from.y.max(m.to.y)).fold(f64::NEG_INFINITY, f64::max);
    println!("PROBE {what}: WallDown's centre goes to Y{far}, its 6 mm cutter to Y{}", far + 3.0);
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    let m = &tp.path.moves[link];
    let posted = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}").chars().take(700).collect::<String>());
    println!(
        "PROBE {what} rib={rib:?} y={y} link={link} from={:?} to={:?} before={turned:?} declared={declared:?}\nPROBE    warns={:?}\nPROBE    notes={:?}\nPROBE    posted={posted:?}",
        m.from, m.to, tp.warnings, tp.path.notes
    );
}

/// Cells of 0.375 mm from Y-30 have centres at 22.6875 and 23.0625.
#[test]
fn zz_probe_rib() {
    std::thread::scope(|s| {
        s.spawn(|| job("rib between centres", Some((22.72, 23.03)), 28.0));
        s.spawn(|| job("rib over a centre", Some((22.5, 23.2)), 28.0));
        s.spawn(|| job("no rib", None, 28.0));
        s.spawn(|| job("rib, holder clear of it", Some((22.72, 23.03)), 34.0));
    });
}
