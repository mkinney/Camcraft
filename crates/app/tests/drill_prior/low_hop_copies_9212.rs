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
        // As far away as the stock is wide: a round of its own, so it is read as the first place.
        assert!(held(&folder(doc(), front(0.5), (0.0, 100.0), Some(1))), "{what}: copy 2 goes through a round of its own");
        assert!(!held(&folder(doc(), corner(1.0), (-100.0, 0.0), None)), "{what}: copy 2 is clear of a round of its own");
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
