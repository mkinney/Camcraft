//! #9212: the low hop of #9001 in a pattern folder. The path is judged one time and posted at each enabled copy, so a hop through
//! the empty corner of the box is clear only when it clears the true stock at each of them.
//! Provenance: our own synthetic fixtures.

use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::PatternKind;

use super::*;

/// The hop of `d` at `holes` in a folder with a second copy at `by`, and the copy `off`.
fn folder(mut d: Doc, holes: [Hole; 2], by: Hole, off: Option<u32>) -> Doc {
    let _ = hop(&mut d, holes);
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [by.0, by.1, 0.0], count: 2, spacing: by.0.hypot(by.1) };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Drill1".to_owned()]).expect("folder"));
    if let Some(n) = off {
        switch(&mut d, n, false);
    }
    d.generate("Drill1");
    d
}

fn switch(d: &mut Doc, copy: u32, on: bool) {
    let w = &d.world;
    let key = folder_of_member(w, "Drill1").expect("a folder").0;
    d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, copy, on).expect("copy"));
}

fn held(d: &Doc) -> bool {
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    let named = tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. }));
    let posted = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"));
    assert_eq!(named, posted.is_err(), "{:?} {posted:?}", tp.warnings);
    named
}

/// Copy 1 has its holder 15 mm clear of the round, in the empty corner of its box. At X-12 Y-12 from there the holder is 2 mm in
/// the round, and at X-5 Y-5 it is 8 mm clear.
#[test]
fn a_hop_is_clear_only_when_each_copy_clears_the_round() {
    // With the narrower block the setup is judged with the box round the two, and without it with the round itself.
    for what in ["the round", "a declared block"] {
        let doc = || if what == "the round" { round() } else { declaring(round(), full(100.0, 60.0, 30.0)) };
        assert!(held(&folder(doc(), corner(1.0), (-12.0, -12.0), None)), "{what}: copy 2 goes through the round");
        assert!(!held(&folder(doc(), corner(1.0), (-5.0, -5.0), None)), "{what}: the two are clear");
        assert!(!held(&folder(doc(), corner(1.0), (-12.0, -12.0), Some(2))), "{what}: copy 2 is off");
        assert!(held(&folder(doc(), corner(1.0), (-12.0, -12.0), Some(1))), "{what}: copy 1 is off, and copy 2 goes through the round");
        assert!(!held(&folder(doc(), front(0.5), (0.0, 10.0), Some(1))), "{what}: copy 1 goes through the round and is off");
        // As far away as the stock is wide: copy 2 has a round of its own, and the first one still stands.
        assert!(held(&folder(doc(), front(0.5), (0.0, 100.0), Some(1))), "{what}: copy 2 goes through its own round");
        assert!(held(&folder(doc(), corner(1.0), (-100.0, 0.0), None)), "{what}: copy 2 goes 3.2 mm into the first round");
        assert!(!held(&folder(doc(), corner(1.0), (120.0, 120.0), None)), "{what}: the two are clear of the two rounds");
        for by in [-99.9, -100.0] {
            assert!(held(&folder(doc(), front(-2.0), (0.0, by), None)), "{what}: copy 2 at {by} goes through the middle of the first round");
        }
        assert!(held(&folder(doc(), front(-2.0), (0.0, 110.0), None)), "{what}: copy 1 goes through the round of copy 2");
        assert!(!held(&folder(doc(), front(-2.0), (0.0, 200.0), None)), "{what}: two rounds far from each other");
        assert!(!held(&folder(doc(), front(-2.0), (0.0, -100.0), Some(2))), "{what}: copy 2 is off");
    }
}

/// The verdict reads the copies, so a copy that is switched on makes the path Stale.
#[test]
fn a_copy_that_is_switched_on_is_judged() {
    let mut d = folder(round(), corner(1.0), (-12.0, -12.0), Some(2));
    assert!(d.fresh("Drill1"));
    switch(&mut d, 2, true);
    assert!(!d.fresh("Drill1"), "copy 2 is not judged yet");
    assert!(posting::post_setup_unwritten(&d.world).is_err(), "the old path is held");
    d.generate("Drill1");
    assert!(d.fresh("Drill1") && held(&d), "copy 2 goes through the round");
}

/// A block of 100 x 40 x 30. "Slot" goes along the edge at Y20, `width` wide about `y`, and "Drill1" hops there at Y24 with its
/// holder from Y14 to Y34 and from Z24 up. The two are in one folder, with copy 2 at Y-30.
fn along_the_edge((y, width): (f64, f64), hop_z: f64, off: Option<u32>) -> bool {
    let mut d = Doc::new(30.0, None);
    let mut slot = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, .. } = &mut slot {
        (*a, *b, *w) = (Point2::new(-45.0, y), Point2::new(45.0, y), width);
    }
    d.add("Slot", "Mill", SrcRef::Stock, slot);
    let w = &d.world;
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), drill(24.0, hop_z, 3.0));
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 30.0 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned(), "Drill1".to_owned()]).expect("folder"));
    if let Some(n) = off {
        switch(&mut d, n, false);
    }
    d.generate("Slot");
    d.generate("Drill1");
    held(&d)
}

/// The hop is over the edge of the block at copy 1. At copy 2 the whole holder is over the block: what the first block does not
/// have is read there too, less the slot of that copy.
#[test]
fn a_hop_over_the_edge_at_the_first_place_is_read_whole_at_the_next_one() {
    assert!(along_the_edge((20.5, 15.0), 12.0, None), "6 mm stand from Y-2 to Y4, under the holder of copy 2");
    assert!(!along_the_edge((20.5, 15.0), 12.0, Some(2)), "copy 2 is off");
    assert!(!along_the_edge((20.5, 15.0), 31.0, None), "the holder hops over the block");
    assert!(!along_the_edge((24.0, 26.0), 12.0, None), "the slot is wider than the holder at each copy");
}

/// #9270: a block of 100 x 40 x 30, and "Drill1" with a 14 mm holder that hops at `y` and `hop_z` over the floor of "Slot" (`width`
/// wide about `y`, down to Z10). The two have a folder each, with 3 copies `apart` along Y-. Copy 3 is as far away as the block is
/// wide, so it has a block of its own, and copy 2 stands between the two. `off`: copy 2 of "Slot" is off. `faced`: a Face over the
/// first block, down to Z10. What the post says, or the refusal of "Drill1".
fn between_two_blocks(setup: &str, (y, width, hop_z): (f64, f64, f64), apart: f64, off: bool, faced: bool) -> Result<(), String> {
    let mut d = Doc::new(30.0, None);
    d.activate(setup);
    if faced {
        let mut face = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Face.ordinal());
        if let OpParams::Face { clearance_z, cut_z, top_z, stepdown, stepover, .. } = &mut face {
            (*clearance_z, *cut_z, *top_z, *stepdown, *stepover) = (Height::fixed(55.0), Height::fixed(10.0), Some(Height::fixed(30.0)), Some(4.0), 2.4);
        }
        d.add("Face", "Mill", SrcRef::Stock, face);
    }
    let mut slot = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, .. } = &mut slot {
        (*a, *b, *w) = (Point2::new(-45.0, y), Point2::new(45.0, y), width);
    }
    d.add("Slot", "Mill", SrcRef::Stock, slot);
    let w = &d.world;
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), drill(y, hop_z, 3.0));
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: apart };
    for member in ["Slot", "Drill1"] {
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
    }
    if off {
        let key = folder_of_member(w, "Slot").expect("a folder").0;
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, 2, false).expect("copy"));
    }
    d.generate("Slot");
    let made = camcraft_app::commands::GenerateOperation::new(&d.world, "Drill1").map_err(|e| e.to_string())?;
    d.history.execute(&d.world, made);
    posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"))
}

/// The slot leaves Y-40 to Y-20 of the second block, where copy 2 of the drill has its holes: it goes at rapid into Z30.
#[test]
fn a_copy_on_two_touching_blocks_reads_the_second_one() {
    for setup in ["Setup1", "Setup2"] {
        let why = between_two_blocks(setup, (-10.0, 20.0, 12.0), 20.0, true, false).expect_err(setup);
        assert!(why.contains("copy 2 of pattern folder 'Pattern2' is not cut as the first one") && why.contains("would cross uncut stock"), "{setup}: {why}");
        between_two_blocks(setup, (-10.0, 20.0, 12.0), 20.0, false, false).unwrap_or_else(|e| panic!("{setup}, the slot at each copy: {e}"));
    }
}

/// The Face proves one height for the part of the first block that copy 2 sees. That is no proof for the second block.
#[test]
fn a_face_over_the_first_block_does_not_lower_the_second_one() {
    for setup in ["Setup1", "Setup2"] {
        let why = between_two_blocks(setup, (-10.0, 20.0, 12.0), 20.0, true, true).expect_err(setup);
        assert!(why.contains("below the stock top Z 30.000") && why.contains("one of the 3 copies"), "{setup}: the Face is not at copies 2 and 3: {why}");
    }
}

/// The blocks are 20 mm apart, and copy 2 hops between them: there is air.
#[test]
fn a_copy_between_two_blocks_that_do_not_touch_is_clear() {
    for setup in ["Setup1", "Setup2"] {
        between_two_blocks(setup, (0.0, 20.0, 12.0), 30.0, true, false).unwrap_or_else(|e| panic!("{setup}: {e}"));
    }
}

/// The holder of a tilted path can be lower at a copy. The post writes no such path at a copy, so the job is held.
#[test]
fn a_tilted_path_in_a_folder_is_held() {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let mut d = Doc::new(30.0, None);
    let mut params = disc_at(80.0, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y);
    if let OpParams::Circular { tilt, retract_z, .. } = &mut params {
        (*tilt, *retract_z) = (Some(lean), Some(Height::fixed(16.0)));
    }
    d.add("Disc", "Short", SrcRef::Stock, params);
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 10.0 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Disc".to_owned()]).expect("folder"));
    d.generate("Disc");
    let why = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")).expect_err("in a folder");
    assert!(why.contains("a tilted (A/B) move"), "{why}");
}
