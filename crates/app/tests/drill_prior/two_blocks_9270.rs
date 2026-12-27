//! #9270: a copy of a pattern folder that stands on two touching blocks. The second block read as air, and the drill went at rapid
//! into it.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use camcraft_app::commands::{CreatePatternFolder, GenerateOperation, SetPatternInstanceEnabled};
use camcraft_app::operation::{OpType, seed_params};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::PatternKind;

use super::*;

/// A block of 100 x 40 x 30. "Slot" and "Drill1" have a folder each, with 3 copies `apart` along Y-. Copy 3 is as far away as the
/// block is wide, so it has a block of its own, and copy 2 stands between the two.
#[derive(Clone, Copy)]
struct Between {
    setup: &'static str,
    /// The middle of the slot, 20 mm wide and down to Z10, and of the holes over its floor.
    y: f64,
    apart: f64,
    /// The copies that are on.
    slot: &'static [u32],
    drill: &'static [u32],
    /// A Face over the first block, down to Z10.
    faced: bool,
}

fn switch_of(d: &mut Doc, member: &str, copy: u32, on: bool) {
    let w = &d.world;
    let key = folder_of_member(w, member).expect("a folder").0;
    d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, copy, on).expect("copy"));
}

impl Between {
    fn on(setup: &'static str, slot: &'static [u32], drill: &'static [u32]) -> Self {
        Self { setup, y: -10.0, apart: 20.0, slot, drill, faced: false }
    }

    /// The document, and what the post says or the refusal of "Drill1". Its hop is at Z12, with a holder of 14 mm.
    fn run(self) -> (Doc, Result<(), String>) {
        let mut d = Doc::new(30.0, None);
        d.activate(self.setup);
        if self.faced {
            let mut face = seed_params(OpType::Face.ordinal());
            if let OpParams::Face { clearance_z, cut_z, top_z, stepdown, stepover, .. } = &mut face {
                (*clearance_z, *cut_z, *top_z) = (Height::fixed(55.0), Height::fixed(10.0), Some(Height::fixed(30.0)));
                (*stepdown, *stepover) = (Some(4.0), 2.4);
            }
            d.add("Face", "Mill", SrcRef::Stock, face);
        }
        let mut slot = super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, .. } = &mut slot {
            (*a, *b, *width) = (Point2::new(-45.0, self.y), Point2::new(45.0, self.y), 20.0);
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot);
        let w = &d.world;
        let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
        d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
        d.add("Drill1", "Drill", SrcRef::Entity("part".into()), drill(self.y, 12.0, 3.0));
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: self.apart };
        for member in ["Slot", "Drill1"] {
            d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
        }
        for (member, on) in [("Slot", self.slot), ("Drill1", self.drill)] {
            (1..=3).filter(|n| !on.contains(n)).for_each(|n| switch_of(&mut d, member, n, false));
        }
        d.generate("Slot");
        let made = GenerateOperation::new(&d.world, "Drill1").map_err(|e| e.to_string());
        let posted = made.and_then(|made| {
            d.history.execute(&d.world, made);
            posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"))
        });
        (d, posted)
    }
}

/// The slot leaves Y-40 to Y-20 of the second block, where copy 2 of the drill has its holes: it goes at rapid into Z30.
/// Without a copy 3 of the drill, copy 3 of the slot shows that the block is there.
#[test]
fn a_copy_on_two_touching_blocks_reads_the_second_one() {
    let ons: [&'static [u32]; 4] = [&[1, 2, 3], &[1, 2], &[2, 3], &[2]];
    for setup in ["Setup1", "Setup2"] {
        for drill in ons {
            let why = Between::on(setup, &[1, 3], drill).run().1.expect_err(setup);
            let named = why.contains("copy 2 of pattern folder 'Pattern2' is not cut as the first");
            assert!(named && why.contains("would cross uncut stock"), "{setup} {drill:?}: {why}");
        }
    }
}

/// The control: where the slot is at each copy of the drill, the job posts.
#[test]
fn a_copy_on_two_touching_blocks_that_the_slot_cuts_posts() {
    let ons: [[&'static [u32]; 2]; 4] = [[&[1, 2, 3], &[1, 2, 3]], [&[1, 2, 3], &[2, 3]], [&[1, 2, 3], &[1, 2]], [&[1, 3], &[1, 3]]];
    for setup in ["Setup1", "Setup2"] {
        for [slot, drill] in ons {
            Between::on(setup, slot, drill).run().1.unwrap_or_else(|e| panic!("{setup}, {slot:?} and {drill:?}: {e}"));
        }
    }
}

/// The Face proves one height for the part of the first block that copy 2 sees. That is no proof for the second block.
#[test]
fn a_face_over_the_first_block_does_not_lower_the_second_one() {
    for setup in ["Setup1", "Setup2"] {
        let why = Between { faced: true, ..Between::on(setup, &[1, 3], &[1, 2, 3]) }.run().1.expect_err(setup);
        let named = why.contains("one of the 3 copies"); // the Face is not at copies 2 and 3
        assert!(named && why.contains("below the stock top Z 30.000"), "{setup}: {why}");
    }
}

/// The blocks are 20 mm apart, and copy 2 hops between them: there is air.
#[test]
fn a_copy_between_two_blocks_that_do_not_touch_is_clear() {
    for setup in ["Setup1", "Setup2"] {
        Between { y: 0.0, apart: 30.0, ..Between::on(setup, &[1, 3], &[1, 2, 3]) }.run().1.unwrap_or_else(|e| panic!("{setup}: {e}"));
    }
}

/// The slot cuts each copy of the drill. Its copy 3 is one place more, with a block of its own: the stamp of the drill has it.
#[test]
fn a_block_at_a_copy_of_the_slot_is_in_the_stamp_of_the_drill() {
    let (mut d, posted) = Between { faced: true, ..Between::on("Setup1", &[1, 2], &[1, 2]) }.run();
    posted.expect("the slot is at each copy of the drill");
    assert!(d.fresh("Drill1"));
    switch_of(&mut d, "Slot", 3, true);
    assert!(!d.fresh("Drill1"), "a block more stands there");
}

/// The Face clears the first block. Copy 1 of the slot is off, so its path gets no credit. Its copy 3 shows the second block all the
/// same, and copy 2 of the drill is 18 mm under the top of that one.
#[test]
fn an_operation_whose_copy_1_is_off_shows_its_block_too() {
    for setup in ["Setup1", "Setup2"] {
        let on = |slot| Between { faced: true, ..Between::on(setup, slot, &[1, 2]) };
        let why = on(&[3]).run().1.expect_err(setup);
        assert!(why.contains("copy 2") && why.contains("stock"), "{setup}: {why}");
        let (mut d, posted) = on(&[2]).run();
        posted.unwrap_or_else(|e| panic!("{setup}, one block: {e}"));
        assert!(d.fresh("Drill1"));
        switch_of(&mut d, "Slot", 3, true);
        assert!(!d.fresh("Drill1"), "{setup}: a block more stands there");
    }
}
