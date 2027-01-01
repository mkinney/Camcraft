//! #10299: a Slot Undercut on a stock from a model goes down through a flange that is thinner than the distance between two
//! slices of the stock's outline. The head meets metal there, so the move is refused by name; a head that goes down outside the
//! metal, or over it, posts.
//! Provenance: our own synthetic fixture (a block with a flange, 20 mm T-slot cutter); no vendor material.
//!
//! Gate map (#10299): covers app::operation::generate, app::operation::air_stock, app::operation::stamp,
//! app::operation::stamp_10299, sim::verify::undercut, sim::verify::top_in_disc, app::posting.

use camcraft_app::operation::SlotUndercutOp;
use camcraft_app::tools::ToolKind;
use camcraft_app::verify::Warning;

use super::*;

/// One job: the flange's Z range, the Retract, the run-in, the source, and whether a slot cuts the flange away first.
struct Job {
    flange: (f64, f64),
    retract: f64,
    run_in: f64,
    src: SrcRef,
    cleared: bool,
}

/// Row 1 of the issue: the flange between the slices at Z15.625 and Z16.875, the head down at X-55.
fn row_1() -> Job {
    Job { flange: (16.0, 16.6), retract: 25.0, run_in: 25.0, src: SrcRef::Stock, cleared: false }
}

/// The findings of the undercut, and its post. The stock is a block X-40 to X50, Y-30 to Y30, Z0 to Z20, with the flange from
/// X-70 over the full width in Y. The part is a box under the floor of the slot (Z14).
fn run(job: &Job) -> (Vec<Warning>, Result<(), String>) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-40.0, -30.0, 0.0), Point3::new(50.0, 30.0, 10.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let mut f = cube(Point3::new(-40.0, -30.0, 0.0), Point3::new(50.0, 30.0, 20.0)).facets.to_vec();
    f.extend(cube(Point3::new(-70.0, -30.0, job.flange.0), Point3::new(-30.0, 30.0, job.flange.1)).facets.iter().cloned());
    h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(f)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    let cutter = camcraft_app::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
    h.execute(&world, AddTool::new(&world, "TS", cutter).expect("t-slot"));
    if job.cleared {
        add_tool(&world, &mut h, "EM-0800-4FL");
        let slot = OpParams::Slot {
            links: Links::PLANAR,
            a: Point2::new(-55.0, -15.0),
            b: Point2::new(-55.0, 15.0),
            width: 29.0,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(50.0),
            retract_z: None,
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(14.0),
            stepdown: 6.0,
            stepover: 4.0,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            extend_start: 0.0,
            extend_end: 0.0,
            floor_radius: 0.0,
            picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "Clear", "EM-0800-4FL", SrcRef::Stock, slot).expect("clear op"));
        h.execute(&world, GenerateOperation::new(&world, "Clear").expect("clear generates"));
    }
    let under = OpParams::SlotUndercut(SlotUndercutOp {
        a: Point2::new(-30.0, 0.0),
        b: Point2::new(30.0, 0.0),
        bulge: 0.0,
        width: 24.0,
        run_in: job.run_in,
        neck_slot: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: Some(Height::fixed(job.retract)),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(14.0),
        stepover: 4.0,
        feed: 120.0,
        plunge_feed: 60.0,
        climb: true,
        picks: Default::default(),
    });
    h.execute(&world, CreateOperation::new(&world, "Under", "TS", job.src.clone(), under).expect("undercut op"));
    h.execute(&world, GenerateOperation::new(&world, "Under").expect("undercut generates"));
    let e = model::find_by_name(&world, "Under").expect("op");
    let warns = model::toolpath_of(&world, &e).expect("path").warnings.clone();
    (warns, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|err| format!("{err:?}")))
}

fn refused_on_the_plunge(job: &Job) {
    let (warns, post) = run(job);
    assert!(warns.contains(&Warning::UndercutLift { at: 2 }), "the plunge goes through the flange: {warns:?}");
    let why = post.expect_err("the post must be refused");
    assert!(why.contains("Under: move 2 moves the undercut cutter in Z"), "the refusal names the move: {why}");
}

fn posts(job: &Job) {
    let (warns, post) = run(job);
    assert!(warns.is_empty(), "no finding: {warns:?}");
    assert!(post.is_ok(), "it posts: {post:?}");
}

#[test]
fn a_plunge_through_a_flange_between_two_slices_is_refused() {
    refused_on_the_plunge(&row_1());
}

#[test]
fn a_plunge_from_a_retract_under_the_stock_top_through_the_flange_is_refused() {
    refused_on_the_plunge(&Job { retract: 18.0, ..row_1() });
}

#[test]
fn a_model_as_the_source_reads_the_flange_of_the_stock_too() {
    refused_on_the_plunge(&Job { src: SrcRef::Entity("part".into()), ..row_1() });
}

#[test]
fn a_head_that_goes_down_outside_the_flange_posts() {
    posts(&Job { run_in: 55.0, ..row_1() });
}

/// The height of the metal is read, not the stock top: a flange between two slices, all of it under the head, is air to the move.
#[test]
fn a_head_that_stays_over_a_thin_flange_posts() {
    posts(&Job { flange: (8.9, 9.3), ..row_1() });
}

/// An operation ahead cut the flange away at the entry and at the exit side of it.
#[test]
fn a_flange_that_the_program_ahead_cut_away_posts() {
    posts(&Job { cleared: true, ..row_1() });
}
