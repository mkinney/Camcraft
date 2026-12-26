//! #9059 (F1): the job of #9001 in two setups. Setup1 cuts the two wells and
//! the wall between them down to Z 10. Setup2 carries that stock and drills,
//! and its hole-to-hole rapid rides at Z 12 with the holder over the place of
//! the wall. That is air, as it is in one setup, and the job must post. Where
//! Setup1 left the wall, or cut only a part of it, the post refuses the job.
//!
//! Provenance: our own synthetic fixture (a 100 x 40 x 30 block); no vendor
//! material.
//!
//! Gate map (#9059): covers app::rest (simulate_setup_sure), app::operation
//! (rapid_stack), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel,
    SetPatternInstanceEnabled, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::SrcRef;
use camcraft_app::posting;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;

use super::low_hop_beside_9001::{HOLDER, WELLS, catalog_tool, drill, slot};

/// The findings of the drill in the last of `setups` setups after `ahead` in
/// Setup1, its hole-to-hole rapid, and what the post says. Each later setup
/// takes the stock that the setup before it leaves.
fn run(setups: usize, ahead: &[(&str, f64, f64)]) -> (Vec<Warning>, usize, Result<(), String>) {
    run_with(setups, ahead, None)
}

/// [`run`] with `Slot3` in a pattern folder of two copies, 200 mm apart, whose
/// copy 1 is on or off as `copy_1` says.
fn run_with(setups: usize, ahead: &[(&str, f64, f64)], copy_1: Option<bool>) -> (Vec<Warning>, usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
    let (shank_d, shank_len, holder_d) = HOLDER;
    let shaped = Tool { diameter: 6.0, flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("DR-0600") };
    for (name, tool) in [("Mill", catalog_tool("EM-0600-4FL")), ("Drill", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
    let add = |history: &mut History, name: &str, tool: &str, src: SrcRef, params| {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    for &(name, x, width) in ahead {
        add(&mut history, name, "Mill", SrcRef::Stock, slot(x, width));
    }
    if let Some(on) = copy_1 {
        let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
        let folder = CreatePatternFolder::new(&world, &row, PatternOrder::ByTool, &["Slot3".to_owned()]).expect("folder");
        let key = folder.name().to_owned();
        history.execute(&world, folder);
        if !on {
            history.execute(&world, SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("copy 1"));
        }
    }
    for k in 2..=setups {
        let (name, before) = (format!("Setup{k}"), format!("Setup{}", k - 1));
        history.execute(&world, CreateSetup::new(&world, Some(&name), Some(&before)).expect("next setup"));
        history.execute(&world, SetSetupStockSource::new(&world, &name, StockSource::FromPrevious).expect("carry"));
        history.execute(&world, ActivateSetup::new(&world, Some(&name)).expect("activate"));
    }
    add(&mut history, "Drill1", "Drill", SrcRef::Entity("part".into()), drill(24.0, 12.0, 3.0));
    let entity = model::find_by_name(&world, "Drill1").expect("op");
    let op = model::operation_of(&world, &entity).expect("operation");
    assert_eq!(op.setup, Some(format!("Setup{setups}")), "the drill is in the last setup");
    let tp = model::toolpath_of(&world, &entity).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    assert_eq!(tp.path.moves[link].from.z, 12.0, "the hop rides at Retract");
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

const WALL: (&str, f64, f64) = ("Slot3", 0.0, 40.0);

#[test]
fn a_hop_over_a_wall_that_an_earlier_setup_cut_down_posts() {
    for setups in [2, 3] {
        let (warns, _, posted) = run(setups, &[WELLS[0], WELLS[1], WALL]);
        assert_eq!(warns, vec![], "{setups} setups");
        assert!(posted.is_ok(), "{setups} setups: {posted:?}");
    }
}

/// The slot of `ridge` is 30 mm wide: it leaves 2 mm of the wall on each side.
#[test]
fn a_hop_through_what_an_earlier_setup_left_of_the_wall_holds_the_post() {
    let ridge = ("Slot3", 0.0, 30.0);
    for (what, ahead) in [("the wall", &[WELLS[0], WELLS[1]][..]), ("a ridge", &[WELLS[0], WELLS[1], ridge])] {
        let (warns, link, posted) = run(2, ahead);
        assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }], "{what}");
        let refusal = posted.expect_err(what);
        assert!(refusal.contains(&format!("shank/holder at move {link}")), "{what}: {refusal}");
    }
}

/// #9101: with copy 1 of its folder off, the program cuts the wall at the
/// other copy only, so the wall stands here.
#[test]
fn a_hop_through_a_wall_that_only_the_other_copies_cut_in_an_earlier_setup_holds_the_post() {
    let ahead = [WELLS[0], WELLS[1], WALL];
    let (warns, _, posted) = run_with(2, &ahead, Some(true));
    assert_eq!(warns, vec![], "each copy on");
    assert!(posted.is_ok(), "each copy on: {posted:?}");
    let (warns, link, posted) = run_with(2, &ahead, Some(false));
    assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }], "copy 1 off");
    posted.expect_err("copy 1 off");
}
