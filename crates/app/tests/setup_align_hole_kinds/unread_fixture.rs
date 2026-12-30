//! #10199: a fixture whose shape cannot be read is never taken as clear. An open mesh of
//! Setup2 crosses the casting that Setup1 cuts. The question of a new jaw in the casting
//! (#10111) needs a solid, so nothing asked, and the program posted. Now the post reads the
//! box of such a fixture against the tool, and a fixture with no shape holds the post.
//! Provenance: the rows of the issue, over the job of `turn_fixture_casting`.
use super::import_into_casting::{JAW, jaw, source, tag_for, typed_heights};
use super::turn_casting::reviewed;
use super::turn_fixture_casting::{casting, program, vise};
use super::version_into_casting::{at, import_over, move_to};
use super::version_places::{own_notes, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{CreatePatternFolder, DeleteFixture, ImportFixture, MarkOperationReviewed, RepairModel, UntagFixture};
use camcraft_app::fixture_unread::{NO_SHAPE, UNREAD};
use camcraft_app::project;
use camcraft_app::schema::PatternKind;

type Shape = Vec<Triangle>;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The facet of the issue. The centre of it is outside the casting, whose side is at X-50.
fn facet() -> Shape {
    vec![Triangle::new(p(-150.0, -120.0, 6.0), p(-150.0, 120.0, 6.0), p(0.0, 0.0, 6.0))]
}

/// A block from X-160 to X-10 without one facet of its top. No facet has its centre in the casting.
fn open_shell() -> Shape {
    let mut t = at(-85.0, 0.0, block(150.0, 240.0, 14.0));
    t.pop();
    t
}

fn reversed(tris: &[Triangle]) -> Shape {
    tris.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect()
}

/// The shapes that have a box, but no inside: each of them goes through the slot at X-34..-26.
fn unread_shapes() -> [(&'static str, Shape); 5] {
    let mut twice = open_shell();
    twice.extend(reversed(&open_shell()));
    [
        ("one facet", facet()),
        ("a shell with a gap", open_shell()),
        ("a shell with a gap, drawn on both sides", twice),
        ("a facet with no area", vec![Triangle::new(p(-150.0, 0.0, 6.0), p(0.0, 0.0, 6.0), p(-75.0, 0.0, 6.0))]),
        ("a facet on two points", vec![Triangle::new(p(-150.0, 0.0, 6.0), p(-150.0, 0.0, 6.0), p(0.0, 0.0, 6.0))]),
    ]
}

/// The same shape `x` further.
fn along(tris: &[Triangle], x: f64) -> Shape {
    at(x, 0.0, tris.to_vec())
}

fn import_for(world: &World, h: &mut History, setup: &str, shape: Shape) {
    let import = ImportModel::from_mesh(JAW, Mesh::from_facets(shape));
    h.execute(world, ImportFixture::new(world, import, Some(setup)).expect("the fixture"));
}

/// The Slot of Setup1 cuts the casting down to Z6. Its places are on the part or on the stock.
fn slot(on_part: bool) -> (World, History) {
    let (world, h) = casting();
    typed_heights(&world, OpType::Slot);
    if on_part {
        source(&world, "part");
    }
    (world, h)
}

/// What the post says with no new path: the saved one must not go out either.
fn post_as_it_is(world: &World) -> Result<String, String> {
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

fn reopened(world: &World) -> World {
    let read = new_world();
    project::open(&read, &project::save_text(world).expect("save")).expect("open");
    read
}

fn is_refused(end: &Result<String, String>, says: &str) -> bool {
    end.as_ref().is_err_and(|why| why.contains(JAW) && why.contains("Setup2") && why.contains(says))
}

/// The four rows of the issue, for each shape, and the three other ways in. The review of the
/// operation is no way out: nobody can see a clear jaw in a shape that nobody can read.
fn is_held_on_each_way_in(on_part: bool) {
    let mut bad = Vec::new();
    for (what, shape) in unread_shapes() {
        for way in ["import", "move", "new version", "import over it", "tag"] {
            let (world, mut h) = slot(on_part);
            match way {
                "import" => {}
                "move" => import_for(&world, &mut h, "Setup2", along(&shape, -300.0)),
                "tag" => import_for(&world, &mut h, "Setup1", shape.clone()),
                _ => import_for(&world, &mut h, "Setup2", jaw(-80.0)),
            }
            reviewed(&world, &mut h);
            let before = program(&world, &mut h);
            // An unread shape of Setup1 is held by its box already.
            if before.is_err() != (way == "tag") {
                bad.push(format!("{what}, {way}: before {before:?}"));
            }
            match way {
                "import" => import_for(&world, &mut h, "Setup2", shape.clone()),
                "move" => move_to(&world, &mut h, JAW, 300.0, 0.0),
                "new version" => update(&world, &mut h, JAW, shape.clone()),
                "import over it" => import_over(&world, &mut h, JAW, shape.clone()),
                _ => tag_for(&world, &mut h, "Setup2"),
            }
            reviewed(&world, &mut h);
            for (when, end) in [("the old path", post_as_it_is(&world)), ("a new path", program(&world, &mut h)), ("saved and opened", post_as_it_is(&reopened(&world)))] {
                if !is_refused(&end, UNREAD) {
                    bad.push(format!("{what}, {way}, {when}: {end:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "part={on_part}, {} rows:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn an_unread_fixture_in_the_casting_holds_an_operation_on_the_part() {
    is_held_on_each_way_in(true);
}

#[test]
fn an_unread_fixture_in_the_casting_holds_an_operation_on_the_stock() {
    is_held_on_each_way_in(false);
}

/// The undo of the move takes the refusal away, and the redo gives it again.
#[test]
fn an_undo_of_the_move_ends_the_refusal() {
    let (world, mut h) = slot(true);
    import_for(&world, &mut h, "Setup2", along(&facet(), -300.0));
    let before = program(&world, &mut h).expect("posts before");
    move_to(&world, &mut h, JAW, 300.0, 0.0);
    assert!(is_refused(&post_as_it_is(&world), UNREAD));
    assert!(h.undo(&world));
    assert_eq!(post_as_it_is(&world).as_ref(), Ok(&before));
    assert!(h.redo(&world));
    assert!(is_refused(&post_as_it_is(&world), UNREAD));
}

/// A right job does not stop: the fixture is away from the casting, against it, or in a corner of
/// it where no tool goes. The program is the one of the job with no fixture.
#[test]
fn an_unread_fixture_that_the_tool_does_not_reach_holds_nothing() {
    let open = |dx: f64, dy: f64, dz: f64| { let mut t = block(dx, dy, dz); t.pop(); t };
    let up = |z: f64, tris: Shape| moved(tris, p(0.0, 0.0, z), [0.0, 0.0, 0.0, 1.0]);
    let rows = [
        ("far away", along(&open_shell(), -400.0)),
        ("a facet far away", along(&facet(), -400.0)),
        ("against the side", at(-65.0, 0.0, open(30.0, 60.0, 20.0))),
        ("under the casting", up(-20.0, open(200.0, 200.0, 20.0))),
        ("a flat table under the casting", up(-10.0, vec![Triangle::new(p(-200.0, -200.0, 0.0), p(200.0, -200.0, 0.0), p(0.0, 300.0, 0.0))])),
        ("in a corner of the casting", at(40.0, 25.0, open(8.0, 8.0, 14.0))),
        ("below the floor of the slot", up(-8.0, open(100.0, 60.0, 20.0))),
    ];
    let mut bad = Vec::new();
    for on_part in [true, false] {
        let (world, mut h) = slot(on_part);
        let plain = program(&world, &mut h).expect("the job with no fixture");
        for (what, shape) in &rows {
            let (world, mut h) = slot(on_part);
            import_for(&world, &mut h, "Setup2", shape.clone());
            reviewed(&world, &mut h);
            let end = program(&world, &mut h);
            if end.as_ref() != Ok(&plain) {
                bad.push(format!("part={on_part}, {what}: {end:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A flat shape says nothing of its thickness. This one lies 4 mm under the floor of the slot.
#[test]
fn a_flat_shape_under_the_tool_has_no_thickness_to_trust() {
    let (world, mut h) = slot(true);
    import_for(&world, &mut h, "Setup2", moved(facet(), p(0.0, 0.0, -4.0), [0.0, 0.0, 0.0, 1.0]));
    let end = program(&world, &mut h);
    assert!(is_refused(&end, UNREAD), "{end:?}");
}

/// A closed solid keeps its answer: one that comes into the casting asks one time and posts after
/// the review, and one that touches it or is clear of it asks nothing. A shell that is turned inside
/// out, and two shells that cross, are closed too, and the check can read them.
#[test]
fn a_solid_that_can_be_read_keeps_its_answer() {
    let big = at(-85.0, 0.0, block(150.0, 240.0, 14.0));
    let mut crossed = big.clone();
    crossed.extend(reversed(&at(-70.0, 3.0, block(150.0, 200.0, 13.0))));
    let rows = [
        ("inside", jaw(-30.0), true),
        ("inside out", reversed(&big), true),
        ("two shells that cross", crossed, true),
        ("touching", at(-65.0, 0.0, block(30.0, 8.0, 14.0)), false),
        ("clear", jaw(-80.0), false),
    ];
    for (what, shape, asks) in rows {
        for on_part in [true, false] {
            let (world, mut h) = slot(on_part);
            let plain = program(&world, &mut h).expect("the job with no fixture");
            import_for(&world, &mut h, "Setup2", shape.clone());
            assert_eq!(own_notes(&world, "Slot").is_empty(), !asks, "{what}, part={on_part}");
            assert_eq!(program(&world, &mut h).is_err(), asks, "{what}, part={on_part}: before the review");
            reviewed(&world, &mut h);
            assert_eq!(program(&world, &mut h).as_ref(), Ok(&plain), "{what}, part={on_part}");
        }
    }
}

/// Each way out that the refusal names works. A repair that closes the mesh, or a closed shape
/// over it, makes the fixture one that asks as each other one.
#[test]
fn each_way_out_of_the_refusal_works() {
    type Way = fn(&World, &mut History);
    let ways: [(&str, Way); 4] = [
        ("Repair Model", |w, h| h.execute(w, RepairModel::new(w, JAW, 0.001, 8).expect("the repair"))),
        ("a closed shape over it", |w, h| import_over(w, h, JAW, at(-85.0, 0.0, block(150.0, 240.0, 14.0)))),
        ("a move out of the stock", |w, h| move_to(w, h, JAW, -300.0, 0.0)),
        ("not a fixture on this machine", |w, h| h.execute(w, DeleteFixture::new(w, JAW).expect("delete"))),
    ];
    for (what, way) in ways {
        let (world, mut h) = slot(true);
        let plain = program(&world, &mut h).expect("the job with no fixture");
        import_for(&world, &mut h, "Setup2", open_shell());
        assert!(is_refused(&program(&world, &mut h), UNREAD), "{what}");
        way(&world, &mut h);
        if !own_notes(&world, "Slot").is_empty() {
            h.execute(&world, MarkOperationReviewed::new(&world, "Slot").expect("review"));
        }
        assert_eq!(program(&world, &mut h).as_ref(), Ok(&plain), "{what}");
    }
}

/// The fixture `JAW` as a file can have it: with no facets, or with a bad number in one of them.
fn give(world: &World, shape: Shape) {
    let e = model::find_by_name(world, JAW).expect("the fixture");
    model::set_facets(world, &e, shape.into());
}

/// No box, or one that is too small, so nobody knows where the steel is: held for each setup, and
/// wherever the fixture has its place. The shape again gives the first answer again.
#[test]
fn a_fixture_with_no_shape_holds_the_post_of_each_setup() {
    let mut one_bad = jaw(-80.0);
    one_bad[0].a.x = f64::NAN;
    let endless: Shape = jaw(-80.0).iter().map(|t| Triangle::new(p(f64::INFINITY, t.a.y, t.a.z), t.b, t.c)).collect();
    for setup in ["Setup1", "Setup2"] {
        for (what, shape) in [("no facets", &Vec::new()), ("one bad number", &one_bad), ("no end", &endless)] {
            let (world, mut h) = slot(true);
            import_for(&world, &mut h, setup, jaw(-80.0));
            let before = program(&world, &mut h).expect("posts before");
            give(&world, shape.clone());
            let why = post_as_it_is(&world).expect_err("no check can read it");
            assert!(why.contains(JAW) && why.contains(setup) && why.contains(NO_SHAPE), "{setup}, {what}: {why}");
            let import = ImportModel::from_mesh(JAW, Mesh::from_facets(jaw(-80.0)));
            h.execute(&world, ImportFixture::new(&world, import, Some(setup)).expect("its shape again"));
            reviewed(&world, &mut h);
            assert_eq!(program(&world, &mut h).as_ref(), Ok(&before), "{setup}, {what}: the shape again");
        }
    }
}

/// A saved project whose fixture lost its facets says so after it is opened. A body with no tag
/// is no fixture, and this law does not read it.
#[test]
fn a_saved_fixture_that_lost_its_shape_holds_the_post() {
    let (world, mut h) = slot(true);
    import_for(&world, &mut h, "Setup2", jaw(-80.0));
    program(&world, &mut h).expect("posts before");
    let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("the project");
    let rows = file["entities"].as_array_mut().expect("its bodies");
    let row = rows.iter_mut().find(|e| e["name"] == JAW).expect("the fixture");
    assert!(row.as_object_mut().expect("a row").remove("facets").is_some(), "the file has its facets");
    let read = new_world();
    project::open(&read, &file.to_string()).expect("the project opens");
    let end = post_as_it_is(&read);
    assert!(is_refused(&end, NO_SHAPE), "{end:?}");
    let mut h = History::default();
    h.execute(&read, UntagFixture::new(&read, JAW).expect("no fixture"));
    let end = post_as_it_is(&read);
    assert!(!end.as_ref().is_err_and(|why| why.contains(NO_SHAPE)), "{end:?}");
}

/// The fixture report that MCP reads says it too. An operation on the shape itself, as a soft jaw
/// that is cut on purpose, does not stop for it.
#[test]
fn the_fixture_report_names_it_and_a_jaw_cut_on_purpose_is_no_obstacle() {
    let (world, mut h) = slot(true);
    import_for(&world, &mut h, "Setup2", open_shell());
    h.execute(&world, GenerateOperation::new(&world, "Slot").expect("generates"));
    let said = |world: &World| posting::fixture_findings(world).expect("a report").unjudged.join("; ");
    assert!(said(&world).contains(UNREAD) && said(&world).contains(JAW), "{}", said(&world));
    source(&world, JAW);
    reviewed(&world, &mut h);
    h.execute(&world, GenerateOperation::new(&world, "Slot").expect("generates"));
    assert!(!said(&world).contains(UNREAD), "{}", said(&world));
}

/// The first copy of the slot is clear of the fixture, and the second one goes into it.
#[test]
fn a_copy_of_a_pattern_that_goes_into_it_is_named() {
    let (world, mut h) = slot(true);
    let mut corner = at(20.0, 0.0, block(12.0, 12.0, 14.0));
    corner.pop();
    import_for(&world, &mut h, "Setup2", corner);
    reviewed(&world, &mut h);
    program(&world, &mut h).expect("posts with one copy");
    let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 50.0 };
    h.execute(&world, CreatePatternFolder::new(&world, &row, Default::default(), &["Slot".to_owned()]).expect("folder"));
    let end = program(&world, &mut h);
    assert!(is_refused(&end, UNREAD) && end.as_ref().is_err_and(|why| why.contains("copy 2")), "{end:?}");
}

/// One mesh with the two jaws of a vise, and a gap in one of them. The space between the jaws is
/// no steel, so the slot posts. A jaw that comes into the slot holds it, the closed one and the
/// open one.
#[test]
fn a_gap_in_one_jaw_does_not_fill_the_opening_of_the_vise() {
    for (gap, held) in [(0.0, false), (-22.0, true)] {
        for open in [0, 12] {
            let (world, mut h) = slot(true);
            let plain = program(&world, &mut h).expect("the job with no fixture");
            let mut jaws = vise(gap, 50.0);
            jaws.remove(open);
            import_for(&world, &mut h, "Setup2", jaws);
            reviewed(&world, &mut h);
            let end = program(&world, &mut h);
            assert!(if held { is_refused(&end, UNREAD) } else { end.as_ref() == Ok(&plain) }, "jaws at {gap}, open facet {open}: {end:?}");
        }
    }
}
