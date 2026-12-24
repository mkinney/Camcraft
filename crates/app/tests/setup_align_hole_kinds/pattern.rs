//! #8528: a pattern folder keeps its direction when the part is turned, so
//! its copies wait for one look at the pattern before a program is written.
//! Provenance: the analytic plate of the parent suite; the second hole
//! stands one 40 mm pitch along X from the first.
use super::*;
use camcraft_app::commands::{
    CreatePatternFolder, CreateSetup, EditPatternFolder, MarkPatternReviewed, MoveModel, PatternEdit, RenameOperation,
    SetPatternInstanceEnabled, SetSetupRelative,
};
use camcraft_app::pattern_folder::pattern_of;
use camcraft_app::project;
use camcraft_app::schema::{PatternKind, PatternOrder};

fn along_x(count: u32, spacing: f64) -> PatternKind {
    PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing }
}

fn folder(world: &World, h: &mut History, kind: &PatternKind) {
    h.execute(world, CreatePatternFolder::new(world, kind, PatternOrder::ByTool, &["Cut".to_owned()]).expect("folder"));
}

/// A Drill with the hole at X-20 only.
fn first_hole() -> (World, History) {
    let (p, tool) = params(OpType::Drill);
    let (world, mut h) = document(Case::Baked, tool);
    let src = SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, src.clone(), p.clone()).expect("create"));
    let mut found = operation::detect_holes(&world, "Cut", &p, Some("Setup1"), &src).expect("two upright holes").params;
    let OpParams::Drill { holes, .. } = &mut found else { panic!("expected Drill") };
    holes.retain(|hole| hole.xy.x < 0.0);
    assert_eq!(holes.len(), 1);
    h.execute(&world, EditOperationParams::new(&world, "Cut", found).expect("one hole"));
    generate_cut(&world, &mut h);
    (world, h)
}

/// The whole part by its outline, a stated pitch apart on the table.
fn outline() -> (World, History) {
    let (world, mut h) = document(Case::Baked, "EM-1000-4FL");
    let cmd = CreateOperation::new(&world, "Cut", "EM-1000-4FL", SrcRef::Entity("part".into()), contour_params());
    h.execute(&world, cmd.expect("create"));
    generate_cut(&world, &mut h);
    (world, h)
}

fn generate_cut(world: &World, h: &mut History) {
    h.execute(world, GenerateOperation::new(world, "Cut").expect("generate"));
}

fn quarter_turn(world: &World, h: &mut History) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup1", [0.0, 0.0, 90.0]).expect("quarter turn"));
    generate_cut(world, h);
}

/// Does the program go to this XY?
fn goes_to(world: &World, x: f64, y: f64) -> bool {
    let posted = posting::post_setup_unwritten(world).unwrap_or_else(|e| panic!("it posts: {e}"));
    posted.line_pos.iter().flatten().any(|p| (p[0] - x).hypot(p[1] - y) < 1e-3)
}

fn assert_held(world: &World) {
    let Err(why) = posting::post_setup_unwritten(world) else {
        panic!("the copies of a pattern set before the turn were posted in silence");
    };
    let why = why.to_string();
    assert!(why.contains("Pattern1") && why.contains("the part was turned"), "{why}");
}

#[test]
fn hole_copies_wait_for_a_look_at_the_pattern_after_a_turn() {
    let (world, mut h) = first_hole();
    folder(&world, &mut h, &along_x(2, 40.0));
    assert!(goes_to(&world, -20.0, 0.0) && goes_to(&world, 20.0, 0.0), "the copy is on the second hole");
    quarter_turn(&world, &mut h);
    assert_held(&world);
    // The direction that the part has now: the copy is on the hole again.
    let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 40.0 };
    let edit = PatternEdit { kind: Some(kind), ..Default::default() };
    h.execute(&world, EditPatternFolder::new(&world, "Pattern1", &edit).expect("the new direction"));
    assert!(goes_to(&world, 0.0, -20.0) && goes_to(&world, 0.0, 20.0));
    assert!(!goes_to(&world, 40.0, -20.0));
    assert!(h.undo(&world));
    assert_held(&world);
}

#[test]
fn copies_of_a_whole_part_keep_their_direction_when_it_is_confirmed() {
    let (world, mut h) = outline();
    folder(&world, &mut h, &along_x(2, 200.0));
    posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("it posts before the turn: {e}"));
    quarter_turn(&world, &mut h);
    assert_held(&world);
    // The same pattern stated again is the user's answer.
    let edit = PatternEdit { kind: Some(along_x(2, 200.0)), ..Default::default() };
    h.execute(&world, EditPatternFolder::new(&world, "Pattern1", &edit).expect("the same direction, confirmed"));
    let posted = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("it posts: {e}"));
    let far = posted.line_pos.iter().flatten().filter(|p| p[0] > 150.0).count();
    assert!(far > 0 && far < posted.line_pos.iter().flatten().count(), "both copies are cut, still along X");
}

fn turned(world: &World) -> bool {
    let e = model::find_by_name(world, "Pattern1").expect("folder");
    pattern_of(world, &e).expect("a pattern").turned
}

/// A turned drill with a folder of two copies that nobody looked at.
fn held() -> (World, History) {
    let (world, mut h) = first_hole();
    folder(&world, &mut h, &along_x(2, 40.0));
    quarter_turn(&world, &mut h);
    assert_held(&world);
    (world, h)
}

/// The turn and the state of the folder are one undo step.
#[test]
fn undo_and_redo_keep_the_folder_with_the_part() {
    let (world, mut h) = first_hole();
    folder(&world, &mut h, &along_x(2, 40.0));
    let before = pattern_of(&world, &model::find_by_name(&world, "Pattern1").unwrap());
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    assert!(turned(&world));
    assert!(h.undo(&world));
    assert_eq!(pattern_of(&world, &model::find_by_name(&world, "Pattern1").unwrap()), before);
    assert!(goes_to(&world, 20.0, 0.0), "it posts as before the turn");
    assert!(h.redo(&world));
    assert!(turned(&world));
}

/// Only copies away from copy 1 are at risk. The state stays below, so a copy
/// that comes back later is held too.
#[test]
fn one_copy_or_a_suppressed_folder_is_not_held() {
    let (world, mut h) = held();
    h.execute(&world, SetPatternInstanceEnabled::new(&world, "Pattern1", 2, false).expect("copy 2 off"));
    assert!(goes_to(&world, 0.0, -20.0), "copy 1 follows the part");
    h.execute(&world, SetPatternInstanceEnabled::new(&world, "Pattern1", 2, true).expect("copy 2 on"));
    assert_held(&world);
    let suppress = |on| PatternEdit { suppressed: Some(on), ..Default::default() };
    h.execute(&world, EditPatternFolder::new(&world, "Pattern1", &suppress(true)).expect("suppress"));
    assert!(goes_to(&world, 0.0, -20.0));
    h.execute(&world, EditPatternFolder::new(&world, "Pattern1", &suppress(false)).expect("back"));
    assert_held(&world);
    // Copy 1 off: the one copy that is left stands away from its place.
    h.execute(&world, SetPatternInstanceEnabled::new(&world, "Pattern1", 1, false).expect("copy 1 off"));
    assert_held(&world);
}

#[test]
fn the_hold_names_the_label_and_one_look_ends_it() {
    let (world, mut h) = held();
    h.execute(&world, RenameOperation::new(&world, "Pattern1", "Vise row").expect("label"));
    let why = posting::post_setup_unwritten(&world).expect_err("held").to_string();
    assert!(why.contains("Vise row: the part was turned"), "{why}");
    let report = camcraft_app::fixture_clearance::for_setup(&world, Some("Setup1"));
    assert!(report.not_checked.iter().any(|n| n.reason.contains("Vise row: the part was turned")), "{:?}", report.not_checked);
    // A different order of the copies says nothing of their direction.
    let order = PatternEdit { order_mode: Some(PatternOrder::ByPart), ..Default::default() };
    h.execute(&world, EditPatternFolder::new(&world, "Pattern1", &order).expect("by part"));
    assert!(turned(&world));
    h.execute(&world, MarkPatternReviewed::new(&world, "Pattern1").expect("reviewed"));
    assert!(goes_to(&world, 40.0, -20.0), "the direction stays along X");
    assert!(MarkPatternReviewed::new(&world, "Pattern1").is_err(), "nothing waits now");
    assert!(h.undo(&world));
    assert!(turned(&world));
}

/// The file as a version before #8528 wrote it.
fn older(text: &str) -> String {
    let mut file: serde_json::Value = serde_json::from_str(text).unwrap();
    let rows = file["entities"].as_array_mut().unwrap();
    let row = rows.iter_mut().find(|r| r["name"] == "Pattern1").unwrap();
    assert!(row["pattern"].as_object_mut().unwrap().remove("direction").is_some(), "the save states it");
    file.to_string()
}

fn reopened(text: &str) -> World {
    let world = new_world();
    project::open(&world, text).expect("open");
    world
}

#[test]
fn save_and_open_keep_the_state_and_an_older_file_is_asked_once() {
    let (world, mut h) = held();
    let text = project::save_text(&world).unwrap();
    assert_held(&reopened(&text));
    // An older version turned the part and said nothing of the pattern.
    assert_held(&reopened(&older(&text)));
    h.execute(&world, MarkPatternReviewed::new(&world, "Pattern1").expect("reviewed"));
    let text = project::save_text(&world).unwrap();
    assert!(goes_to(&reopened(&text), 40.0, -20.0), "one look is enough, also after the next load");
    assert_held(&reopened(&older(&text)));
}

/// A part that lies as modelled adds no key and asks nothing.
#[test]
fn a_project_with_no_turn_keeps_its_file() {
    let (world, mut h) = first_hole();
    folder(&world, &mut h, &along_x(2, 40.0));
    let text = project::save_text(&world).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    let row = file["entities"].as_array().unwrap().iter().find(|r| r["name"] == "Pattern1").unwrap();
    assert!(row["pattern"].get("direction").is_none(), "{row}");
    assert!(goes_to(&reopened(&text), 20.0, 0.0));
}

/// A plain shift takes each copy along. A turn of the model itself does not,
/// and the setup has no sign of it, so the file must keep the state.
#[test]
fn a_move_of_the_part_marks_the_folder_only_when_it_turns() {
    let shift = Location { pos: Point3::new(5.0, 0.0, 0.0), ..Default::default() };
    let turn = Location { rot: setup_align::rotation_from_angles([0.0, 0.0, 90.0]).unwrap(), ..Default::default() };
    for (at, marks) in [(shift, false), (turn, true)] {
        let (world, mut h) = first_hole();
        folder(&world, &mut h, &along_x(2, 40.0));
        h.execute(&world, AlignPartToSetup::new(&world, "Setup1", Some(at)).expect("the setup"));
        assert_eq!(turned(&world), marks);
        assert!(h.undo(&world));
        h.execute(&world, MoveModel::new(&world, "part", at).expect("the model"));
        assert_eq!(turned(&world), marks);
        assert_eq!(turned(&reopened(&project::save_text(&world).unwrap())), marks);
        generate_cut(&world, &mut h);
        if marks {
            assert_held(&world);
        }
    }
}

/// A linked setup turns with its parent, and a setup beside it does not.
#[test]
fn a_linked_setup_takes_its_folder_along() {
    for linked in [true, false] {
        let (world, mut h) = first_hole();
        folder(&world, &mut h, &along_x(2, 40.0));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        if linked {
            h.execute(&world, SetSetupRelative::link(&world, "Setup1", "Setup2", [0.0; 3]).expect("link"));
        }
        assert!(!turned(&world));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("the parent"));
        assert_eq!(turned(&world), linked);
        assert!(h.undo(&world));
        assert!(!turned(&world));
    }
}
