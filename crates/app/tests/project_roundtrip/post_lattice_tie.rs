//! Pin for #5790: the program a session posts is the program its saved
//! file posts. The save writes each move on the 1 um lattice, and the
//! post rounds to 0.001 mm. A coordinate just under a half-micron tie
//! (35.0005 - 4e-8) rounded down in the session and up after an open,
//! so one job gave two programs. The document's toolpath cache now
//! holds the lattice values the file holds.
//! Provenance: our own fixture (a round bar and a 2D Chamfer on its
//! rim, the job `chamfer_modelled_edge.rs` posts on the Haas post).
//!
//! Gate map: covers app::schema, app::project (entity), app::posting, cl::cl.

use camcraft_app::cl::lattice;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::schema::{PostRef, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const CONE: &str = "CM-0600-90";

/// A round bar, radius 10, z 0..10, as a closed 256-sided mesh.
fn bar() -> Mesh {
    let points: Vec<_> = (0..256)
        .map(|index| {
            let angle = f64::from(index) * std::f64::consts::TAU / 256.0;
            Point3::new(10.0 * angle.cos(), 10.0 * angle.sin(), 0.0)
        })
        .collect();
    let top = |point: Point3| Point3::new(point.x, point.y, 10.0);
    let mut facets = Vec::with_capacity(4 * points.len());
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        facets.extend([
            Triangle::new(Point3::ZERO, b, a),
            Triangle::new(top(Point3::ZERO), top(a), top(b)),
            Triangle::new(a, b, top(b)),
            Triangle::new(a, top(b), top(a)),
        ]);
    }
    Mesh::from_facets(facets)
}

fn chamfer(width: f64) -> OpParams {
    let base = OpParams::Face {
        holes: Default::default(),
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 25.0),
        cut_z: Height::of(HeightReference::TopOfStock, 0.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        picks: Default::default(),
    };
    let mut p = operation::retype_params(&base, OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D { width: w, .. } = &mut p {
        *w = width;
    }
    p
}

/// The bar as model and stock, one generated 2D Chamfer `OP`, Haas post.
fn job() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("bar", bar()));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "bar".into() }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == CONE).map(|(_, t)| t).expect("catalog cone");
    h.execute(&world, AddTool::new(&world, CONE, tool).expect("tool"));
    let op = CreateOperation::new(&world, "OP", CONE, SrcRef::Entity("bar".into()), chamfer(0.5));
    h.execute(&world, op.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    posting::post_set(&world, &PostRef::Named("Haas".into()));
    world
}

fn cached(world: &World) -> Toolpath {
    let e = model::find_by_name(world, "OP").expect("op");
    model::toolpath_of(world, &e).expect("cached path")
}

fn program(world: &World) -> String {
    posting::post_setup_unwritten(world).expect("the job posts").program
}

/// The post's rounding: 0.001 mm, half away from zero.
fn milli(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

#[test]
fn a_move_just_under_a_half_micron_tie_posts_the_same_before_save_and_after_open() {
    let world = job();

    // Raise the clearance plane (the highest Z of the path, so no cut
    // moves) to a hair under a tie. Every end at that height moves
    // with it, so the path stays chained.
    let mut t = cached(&world);
    let ends = |t: &Toolpath| -> Vec<f64> { t.path.moves.iter().flat_map(|m| [m.from.z, m.to.z]).collect() };
    let plane = ends(&t).into_iter().fold(f64::NEG_INFINITY, f64::max);
    assert!(plane.is_finite(), "the generated path has moves");
    let raised = plane + 0.0005 - 4e-8;
    assert_ne!(
        milli(raised),
        milli(lattice(raised)),
        "fixture: {raised} must round differently at 0.001 before and after the lattice snap"
    );
    for m in &mut t.path.moves {
        for z in [&mut m.from.z, &mut m.to.z] {
            if *z == plane {
                *z = raised;
            }
        }
    }
    let e = model::find_by_name(&world, "OP").expect("op");
    e.entity_view(&world).set(Toolpath::new(t.path, t.warnings));

    // The session's cache holds the value the file will hold.
    let session = cached(&world);
    let top = ends(&session).into_iter().fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(top, lattice(raised), "the stored path stands on the lattice");

    let before = program(&world);
    assert_eq!(before, program(&world), "fixture: the post repeats itself");

    let path = super::tmp_path("post_lattice_tie");
    project::save(&world, &path).expect("save");
    let world2 = new_world();
    let loaded = project::load(&world2, &path);
    let _ = std::fs::remove_file(&path);
    loaded.expect("load");
    posting::post_set(&world2, &PostRef::Named("Haas".into()));

    assert_eq!(cached(&world2).path.moves, session.path.moves, "the opened file holds the session's moves");
    assert_eq!(program(&world2), before, "one job, one program: before the save and after the open");
}
