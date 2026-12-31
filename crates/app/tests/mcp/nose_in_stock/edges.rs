//! The setups, copies and leaning tools of the nose read (#10179, #10225).
//!
//! Provenance: our own numbers, from the issue.

use super::*;

/// The channel is cut in one setup and the short slot in the next, which takes the stock over or has a block of its own.
#[test]
fn the_stock_of_the_setup_before_is_read() {
    let two = |tag: &str, source: &str, width: f64| {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
        job.c.ok("add_setup", json!({ "name": "S1" }));
        job.slot("LONG", "C1", 0.0, width, [100.0, 10.0]);
        job.c
            .ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
        job.c.ok(
            "set_setup_stock_source",
            json!({ "setup": "S2", "source": source }),
        );
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        job.verify()
    };
    let (found, _) = two("setups", "from_previous", 60.0);
    assert!(
        found.len() == 1 && found[0].0.contains("C2") && found[0].1.contains("goes 22.0 mm"),
        "{found:?}"
    );
    let (found, line) = two("setups_wide", "from_previous", 92.0);
    assert!(found.is_empty() && !line.contains(LINE), "{found:?} {line}");
    let (found, _) = two("setups_own", "own", 60.0);
    assert!(found.len() == 1 && found[0].0.contains("C2"), "{found:?}");
    // The setup states a whole block, and the program cut that block before.
    let (found, line) = two("setups_own_wide", "own", 92.0);
    assert!(
        found.is_empty()
            && line.contains(LINE)
            && line.contains("an earlier setup in the same hold cut the stock (C2)"),
        "{found:?} {line}"
    );
}

/// A cut that is not in the program makes no room: the walls that it took away stand.
#[test]
fn a_suppressed_cut_ahead_is_not_taken_as_clear() {
    let mut job = channel("suppressed", Nose::Whole, 92.0, 0.0);
    job.c.ok(
        "set_operation_suppressed",
        json!({ "name": "C1", "suppressed": true }),
    );
    let (found, line) = job.verify();
    assert!(
        found.is_empty() && line.contains(LINE) && line.contains("suppressed C1"),
        "{found:?} {line}"
    );
    job.post()
        .expect_err("the post gate names the cut that is gone");
    let mut job = channel("suppressed_narrow", Nose::Whole, 60.0, 0.0);
    job.c.ok(
        "set_operation_suppressed",
        json!({ "name": "C1", "suppressed": true }),
    );
    let (found, _) = job.verify();
    assert!(
        found.len() == 1 && found[0].0.contains("C2"),
        "more stock stands than before: {found:?}"
    );
}

/// Each place of a pattern folder is read as every other operation.
#[test]
fn a_copy_in_a_pattern_folder_is_read() {
    let folder = |tag: &str, width: f64, dir: [u8; 2], spacing: f64| {
        let mut job = channel(tag, Nose::Whole, width, 0.0);
        let pattern = json!({ "type": "linear", "dir": dir, "count": 2, "spacing": spacing });
        job.c.ok(
            "create_pattern_folder",
            json!({ "pattern": pattern, "members": ["C2"] }),
        );
        job.c.ok("generate", json!({}));
        job.verify()
    };
    let (found, _) = folder("folder", 60.0, [0, 1], 30.0);
    assert!(found.len() == 1 && found[0].0.contains("C2"), "{found:?}");
    let (found, line) = folder("folder_along", 92.0, [0, 1], 30.0);
    assert!(found.is_empty() && !line.contains(LINE), "{found:?} {line}");
    // 5 mm across the channel is 4 mm in the wall.
    let (found, line) = folder("folder_across", 92.0, [1, 0], 5.0);
    assert!(
        found.len() == 1 && found[0].1.contains("goes 22.0 mm"),
        "{found:?} {line}"
    );
}

/// Where the nose is not read the coverage text says so, and says it for no other job.
#[test]
fn a_nose_that_is_not_read_is_named() {
    let why = "machine 'NOSE HEAD' states no spindle body diameter and length";
    channel("bare", Nose::No, 60.0, 0.0).assert_named("C2", why);
    channel("bare_long", Nose::No, 60.0, 22.0).assert_right();

    // The nose is 15 mm long and in a wide channel, and the head over it starts at Z 93.
    let head = |tag: &str, len: f64| {
        let mut job = Job::new(tag, Nose::Only, len, [100.0, 120.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
        job.slot("LONG", "C1", 0.0, 92.0, [100.0, 10.0]);
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        job
    };
    head("head", 15.0).assert_named("C2", "the head above it goes under the top of the stock");
    head("head_over", 23.0).assert_right();

    // The same channel, and the tool leans 5 degrees in it.
    let mut job = channel("leans", Nose::Whole, 60.0, 22.0);
    leaning_slot(&mut job, 5.0, [0.0, 0.0, 8.0]);
    let (found, line) = job.verify();
    assert!(
        found.is_empty() && line.contains(LINE) && line.contains(LEANS),
        "{found:?} {line}"
    );
}

/// `C3`: a slot along Y through `origin`, 2 mm deep, with the tool `deg` over to +X.
/// The two ends and the heights count from the work zero, not from `origin`.
fn leaning_slot(job: &mut Job, deg: f64, origin: [f64; 3]) {
    let tilt = json!({ "basis_version": 1, "a_deg": 0.0, "b_deg": deg, "origin": origin });
    job.op("slot", "T10", "C3", [origin[2], origin[2] - 2.0], json!({
        "tilt": tilt, "a": [origin[0], -80.0], "b": [origin[0], 80.0], "width": 11.0, "stepdown": 2.0
    }));
}

/// The middle of the face is over the block and its low side can be in it. Where no width is stated, a tool that leans is named as long
/// as one can reach, and a longer tool that none can reach is not.
#[test]
fn a_leaning_tool_with_no_stated_width_over_it_is_named() {
    // The tip is at Z 6, and the far corner of the block 98 mm along the tool. The face is at 96 mm and at 110 mm.
    for (tag, more, named) in [("bare_leans", 26.0, true), ("bare_leans_long", 40.0, false)] {
        let mut job = channel(tag, Nose::No, 60.0, more);
        leaning_slot(&mut job, 5.0, [0.0, 0.0, 8.0]);
        let (found, line) = job.verify();
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            line.contains(LINE) && line.contains(LEANS),
            named,
            "{tag}: {line}"
        );
    }
    // The stated nose is 8 mm over a wide block, and the head over the nose has no width.
    for (tag, nose, named) in [
        ("head_leans", Nose::Only, true),
        ("whole_leans", Nose::Whole, false),
    ] {
        let mut job = Job::new(tag, nose, 110.0, [400.0, 120.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
        leaning_slot(&mut job, 45.0, [-150.0, 0.0, 92.0]);
        let (found, line) = job.verify();
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            line.contains(LINE) && line.contains(LEANS),
            named,
            "{tag}: {line}"
        );
    }
}

/// The channel and the slot of the issue, in one setup, with the tool at 90 degrees (#10225).
fn tilted(tag: &str, nose: Nose, width: f64, more: f64) -> Job {
    let mut job = Job::new(tag, nose, 110.0, [100.0, 120.0, 100.0]);
    job.tool("T10", "end_mill", 10.0, [25.0, 15.0 + more, 30.0]);
    // B90 maps the tool axis to +X. Origin X puts the floor 8 mm inside the far face, the upright channel.
    let tilt =
        json!({ "basis_version": 1, "a_deg": 0.0, "b_deg": 90.0, "origin": [-50.0, 0.0, 0.0] });
    let ends = json!({ "a": [0.0, -80.0], "b": [0.0, 80.0] });
    job.op("slot", "LONG", "C1", [100.0, 10.0], json!({ "tilt": tilt.clone(), "width": width, "stepdown": 5.0, "a": ends["a"], "b": ends["b"] }));
    job.op(
        "slot",
        "T10",
        "C2",
        [10.0, 8.0],
        json!({ "tilt": tilt, "width": 11.0, "stepdown": 2.0, "a": ends["a"], "b": ends["b"] }),
    );
    job
}

#[test]
fn a_channel_tilted_by_90_degrees_holds_the_nose() {
    // Red before the repair: the nose is in the walls, and the post is held.
    tilted("tilt90", Nose::Whole, 60.0, 0.0).assert_held("C2", "22.0");
}

/// The nose law is quiet. A horizontal entry can still meet the block under the rapid law; that post is not this one.
fn nose_is_clear(mut job: Job) {
    let (found, line) = job.verify();
    assert!(found.is_empty(), "{found:?}");
    assert!(!line.contains(LINE), "{line}");
}

#[test]
fn a_longer_tilted_tool_clears_the_nose() {
    // 22 mm more puts the face on the far side of the same channel. The program that posts is the
    // 60 degree job: there the longer tool is the only change, and it matches the unstated nose.
    nose_is_clear(tilted("tilt90_long", Nose::Whole, 60.0, 22.0));
}

#[test]
fn a_wide_tilted_channel_clears_the_nose() {
    // A channel wider than the nose takes the wall away before the slot.
    nose_is_clear(tilted("tilt90_wide", Nose::Whole, 92.0, 0.0));
}

#[test]
fn a_tilted_slot_past_the_edge_clears_the_nose() {
    // The slot is past the side of the block. The nose never meets the stock.
    let mut job = Job::new("tilt90_edge", Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
    job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
    let tilt =
        json!({ "basis_version": 1, "a_deg": 0.0, "b_deg": 90.0, "origin": [-50.0, 0.0, 0.0] });
    job.op(
        "slot",
        "T10",
        "C2",
        [10.0, 8.0],
        json!({ "tilt": tilt, "width": 11.0, "stepdown": 2.0, "a": [120.0, -80.0], "b": [120.0, 80.0] }),
    );
    nose_is_clear(job);
}
