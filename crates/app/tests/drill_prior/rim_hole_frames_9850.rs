//! #9850: the exact round of the R plane law stands where the operation is
//! generated. A WCS yaw turns the stock, the holes and the grid of the program
//! ahead about the work offset, and a carried stock moves with its setup; the
//! round has to go with them. A round that stays behind refuses a drill in
//! open air, or takes a drill on the uncut rim for one in air.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9850): covers app::operation (drill_r_plane, drill_reach, job).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{ActivateSetup, CreateSetup, History, ImportModel, SetSetupRelative, SetStock, SetWcsOrigin};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, quat_from_axis_angle, Point3, IDENTITY_Q};
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{effective_stock_aabb, uses_carried_stock};
use camcraft_app::stock::StockShape;
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

use super::rim_hole_dive_9337::{spot, FLOOR, R_PLANE, STOCK_R, STOCK_TOP};
use super::rim_hole_program_9850::{expect_row, program, program_in, second_at, Ahead, Second};

/// The 100 x 30 upright round with its axis at (`x`, 0), in the active setup.
fn put_round(world: &World, h: &mut History, x: f64) {
    let at = Location { pos: Point3::new(x, 0.0, 0.0), rot: IDENTITY_Q };
    let shape = StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP };
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

/// The round at (`x`, 0), and a work offset on Z30 that is turned 90 degrees.
fn turned(x: f64) -> (World, History) {
    let (world, mut h) = (camcraft_app::world::new_world(), History::default());
    put_round(&world, &mut h, x);
    let rot = quat_from_axis_angle(2, std::f64::consts::FRAC_PI_2);
    h.execute(&world, SetWcsOrigin::new(&world, Location { pos: Point3::new(0.0, 0.0, STOCK_TOP), rot }).expect("yaw"));
    (world, h)
}

/// The round of Setup1 at (80, 0), carried into Setup2, which holds the part
/// turned 180 degrees about Z: there it stands at (-80, 0).
fn carried() -> (World, History) {
    let (world, mut h) = (camcraft_app::world::new_world(), History::default());
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    put_round(&world, &mut h, 80.0);
    // The link turns the part about its own middle, here X0 Y0. The drills are on
    // the stock and do not read the part.
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0, 0.0, 180.0]).expect("half turn"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    assert!(uses_carried_stock(&world, Some("Setup2")), "the link carries the stock");
    let b = effective_stock_aabb(&world, Some("Setup2")).expect("the carried stock");
    assert!((b.min.x + 130.0).abs() < 1e-6 && (b.max.x + 30.0).abs() < 1e-6, "the stock of Setup2: {b:?}");
    (world, h)
}

/// A `pilot` mm hole at `at`, then the 6 mm drill `off` mm beside it down to R Z12.
fn dive((world, h): (World, History), pilot: f64, at: Point2, off: f64) -> Result<World, String> {
    let second = second_at(6.0, Point2::new(at.x + off, at.y), R_PLANE, R_PLANE, None, 1);
    program_in(world, h, Ahead::Raw, Some((pilot, at, 0.0)), second)
}

/// The row stands in open air: it generates, with no rapid in the stock.
fn in_air(name: &str, res: Result<World, String>) -> Option<String> {
    let world = match res {
        Ok(world) => world,
        Err(e) => return Some(format!("{name}: refused, but the drill is in air - {e}")),
    };
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op")).expect("path");
    let rapid = tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. }));
    rapid.then(|| format!("{name}: a rapid warning in air"))
}

fn none_wrong(rows: impl IntoIterator<Item = Option<String>>) {
    let wrong: Vec<String> = rows.into_iter().flatten().collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_round_turns_with_the_work_offset() {
    let rim = Point2::new(50.0 + spot(0.05).x, spot(0.05).y);
    none_wrong([
        in_air("yaw 90, 60 mm beside the round", dive(turned(80.0), 5.9, Point2::new(0.0, 80.0), 0.0)),
        expect_row("yaw 90, a 5.9 mm hole at the rim", dive(turned(50.0), 5.9, rim, 0.0), "refused"),
        expect_row("yaw 90, a 6 mm hole 0.01 mm beside", dive(turned(50.0), 6.0, rim, 0.01), "refused"),
        // The credit itself holds in the turned frame.
        in_air("yaw 90, an 8 mm hole at the rim", dive(turned(50.0), 8.0, rim, 0.0)),
    ]);
}

#[test]
fn the_round_moves_with_the_carried_setup() {
    let rim = Point2::new(-80.0 + spot(0.05).x, spot(0.05).y);
    none_wrong([
        in_air("carried, 110 mm beside the round", dive(carried(), 5.9, Point2::new(80.0, 0.0), 0.0)),
        expect_row("carried, a 5.9 mm hole at the rim", dive(carried(), 5.9, rim, 0.0), "refused"),
        in_air("carried, an 8 mm hole at the rim", dive(carried(), 8.0, rim, 0.0)),
    ]);
}

/// Place 1 of the folder stands in air at X60, and place 2 on a sliver of
/// 0.05 mm of the rim at X52.95. The hole ahead is at the centre.
#[test]
fn a_first_place_in_air_does_not_clear_the_second_at_the_rim() {
    let folder = Second {
        dia: 6.0,
        at: Point2::new(60.0, 0.0),
        entry: R_PLANE,
        floor: FLOOR,
        r: R_PLANE,
        tap: None,
        places: 2,
        spacing: 7.05,
        dir: [-1.0, 0.0, 0.0],
    };
    let res = program(Ahead::Raw, Some((6.0, Point2::new(0.0, 0.0), 0.0)), folder);
    none_wrong([expect_row("a folder from air onto the rim", res, "refused")]);
}
