//! #9884: a new milling operation starts at the feed that its tool states, and plunges
//! at a quarter of it. A typed feed, a saved project and the row of the material keep
//! their numbers, and another tool lowers a feed that is still a start value.
//!
//! Gate map (M4.4): covers app::mill_feed, app::operation::seed (seed_for_tool),
//! app::commands (EditOperationLinks), app::mcp (add_operation, set_tool).
//! Provenance: our own tests over our own command model.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationLinks, EditOperationParams, GenerateOperation, History, SetStock, SetWorkMaterial};
use camcraft_app::mcp::Server;
use camcraft_app::mill_feed::feeds_mut;
use camcraft_app::operation::{self, KindInfo, OpParams, OpType, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: CuttingRow = CuttingRow::plain(Some(WorkMaterial::MildSteel), 3100.0, 410.0);
const BRASS: CuttingRow = CuttingRow::plain(Some(WorkMaterial::Brass), 8200.0, 2500.0);

/// The kinds that the measurement of the issue names, and the other milling kinds.
const MILLS: [&str; 30] = [
    "Face", "2D Contour", "2D Pocket", "2D Adaptive", "2D Offset", "Slot", "Trochoidal slot", "Slot Undercut", "Trace", "Engrave",
    "V-Carve", "2D Chamfer", "Circular", "Bore", "3D Pocket", "3D Finish", "Deburr", "Multi-Axis Deburr", "Multi-Axis Rough",
    "5-Axis Contour", "5-Axis Parallel", "5-Axis Flow", "Swarf", "Advanced Swarf", "Multi-Axis Contour", "Rotary Contour",
    "Rotary Parallel", "Rotary Offset", "Rotary Flow", "Rotary Guided",
];

fn mill(feed: f64) -> Tool {
    let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog entry");
    Tool { feed, cutting: Vec::new(), ..tool }
}

fn tabled(feed: f64) -> Tool {
    Tool { cutting: vec![STEEL, BRASS], ..mill(feed) }
}

fn feeds(p: &OpParams) -> (f64, f64) {
    feeds_mut(&mut p.clone()).map(|(f, d)| (*f, *d)).expect("a milling kind")
}

fn feeds_in(w: &World, name: &str) -> (f64, f64) {
    feeds(&model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("operation").params)
}

fn seeded(w: &World, kind: usize, tool: &Tool) -> OpParams {
    let mut p = operation::seed_params(kind);
    operation::seed_for_tool(w, &mut p, tool);
    p
}

/// A stocked document with the tools `T` and `T2`, and a new Face `Op` on `T`.
fn doc(tool: Tool, other: Tool, material: Option<WorkMaterial>) -> (World, History) {
    let (w, mut h) = (new_world(), History::default());
    if material.is_some() {
        h.execute(&w, SetWorkMaterial::new(&w, material).expect("material"));
    }
    h.execute(&w, AddTool::new(&w, "T", tool).expect("tool"));
    h.execute(&w, AddTool::new(&w, "T2", other).expect("tool"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let t = model::find_by_name(&w, "T").and_then(|e| model::tool_of(&w, &e)).expect("tool");
    let p = seeded(&w, OpType::Face.ordinal(), &t);
    h.execute(&w, CreateOperation::new(&w, "Op", "T", SrcRef::Stock, p).expect("operation"));
    (w, h)
}

fn retarget(w: &World, h: &mut History) {
    h.execute(w, EditOperationLinks::new(w, "Op", Some("T2"), None).expect("another tool"));
}

fn posted(w: &World, what: &str) -> String {
    let path = std::env::temp_dir().join(format!("cc9884-{}-{what}.nc", std::process::id()));
    posting::post_setup(w, &path).expect("posts");
    let nc = std::fs::read_to_string(&path).expect("nc");
    let _ = std::fs::remove_file(&path);
    nc
}

/// The feed words of a program, each one time.
fn f_words(nc: &str) -> Vec<String> {
    let mut words: Vec<String> = nc
        .split_whitespace()
        .filter(|t| t.strip_prefix('F').is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit())))
        .map(str::to_owned)
        .collect();
    words.sort_unstable();
    words.dedup();
    words
}

#[test]
fn each_milling_kind_starts_at_the_feed_of_its_tool_in_each_case() {
    let found: Vec<&str> = (0..KindInfo::ALL.len())
        .filter(|k| feeds_mut(&mut operation::seed_params(*k)).is_some())
        .map(|k| KindInfo::ALL[k].label)
        .collect();
    for label in MILLS {
        assert!(found.contains(&label), "{label} is a milling kind: {found:?}");
    }
    assert_eq!(found.len(), MILLS.len(), "each milling kind is named here: {found:?}");
    let cases = [
        ("no material", None, mill(600.0), (600.0, 150.0)),
        ("the row of the material", Some(WorkMaterial::MildSteel), tabled(600.0), (410.0, 102.0)),
        ("a row above the start value", Some(WorkMaterial::Brass), tabled(600.0), (2500.0, 300.0)),
        ("no row for the material", Some(WorkMaterial::Plastics), tabled(600.0), (600.0, 150.0)),
        ("a feed of 0", None, mill(0.0), (1200.0, 300.0)),
        ("a feed that is not a number", None, mill(f64::NAN), (1200.0, 300.0)),
        ("a feed that has no end", None, mill(f64::INFINITY), (1200.0, 300.0)),
        ("a tool faster than the start value", None, mill(2500.0), (1200.0, 300.0)),
        ("a feed below 1", None, mill(0.2), (1.0, 1.0)),
    ];
    for (what, material, tool, want) in cases {
        let (w, mut h) = (new_world(), History::default());
        if material.is_some() {
            h.execute(&w, SetWorkMaterial::new(&w, material).expect("material"));
        }
        for label in &found {
            let kind = KindInfo::ALL.iter().position(|k| k.label == *label).expect("kind");
            assert_eq!(feeds(&seeded(&w, kind, &tool)), want, "{label}: {what}");
        }
    }
}

#[test]
fn a_new_operation_posts_the_feed_of_its_tool() {
    for (what, material, want) in [
        ("none", None, ["F150.", "F600."]),
        ("steel", Some(WorkMaterial::MildSteel), ["F102.", "F410."]),
        ("plastics", Some(WorkMaterial::Plastics), ["F150.", "F600."]),
    ] {
        let (w, mut h) = doc(tabled(600.0), mill(300.0), material);
        h.execute(&w, GenerateOperation::new(&w, "Op").expect("generate"));
        assert_eq!(f_words(&posted(&w, what)), want, "{what}");
    }
}

#[test]
fn mcp_gives_the_feed_of_the_tool_and_a_named_feed_stays() {
    let mut server = Server::new();
    let mut id = 0;
    let mut call = |name: &str, args: Value| {
        id += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let r = server.handle(&msg).expect("a response")["result"].clone();
        assert_ne!(r["isError"], json!(true), "{name}: {r}");
        r["structuredContent"].clone()
    };
    for (name, feed) in [("T", 600.0), ("SLOW", 200.0)] {
        call("add_tool", json!({ "name": name, "definition": project::tool_to_json(&mill(feed)), "holder": "none" }));
    }
    call("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    let mut feeds = |name: &str, tool: &str, params: Value, then: Option<&str>| {
        call("add_operation", json!({ "kind": "Face", "tool": tool, "name": name, "params": params }));
        if let Some(tool) = then {
            call("set_tool", json!({ "operation": name, "tool": tool }));
        }
        let job = call("get_job", json!({}));
        let op = job["operations"].as_array().and_then(|ops| ops.iter().find(|o| o["name"] == json!(name))).expect("the operation");
        let face = &op["params"]["face"];
        (face["feed"].as_f64(), face["plunge_feed"].as_f64())
    };
    assert_eq!(feeds("A", "T", json!({}), None), (Some(600.0), Some(150.0)));
    assert_eq!(feeds("B", "T", json!({ "feed": 777.0 }), None), (Some(777.0), Some(150.0)));
    assert_eq!(feeds("C", "T", json!({ "feed": 777.0, "plunge_feed": 222.0 }), Some("SLOW")), (Some(777.0), Some(222.0)), "typed feeds stay");
    assert_eq!(feeds("D", "T", json!({}), Some("SLOW")), (Some(200.0), Some(50.0)), "start values go down");
}

#[test]
fn another_tool_lowers_a_start_value_in_one_undo_step() {
    for (what, old, new, material, want) in [
        ("a slower tool", mill(600.0), mill(300.0), None, (300.0, 75.0)),
        ("a faster tool", mill(600.0), mill(900.0), None, (600.0, 150.0)),
        ("a tool with the row", mill(600.0), tabled(600.0), Some(WorkMaterial::MildSteel), (410.0, 102.0)),
        ("from a row to a tool without one", tabled(600.0), mill(300.0), Some(WorkMaterial::MildSteel), (300.0, 75.0)),
    ] {
        let (w, mut h) = doc(old, new, material);
        let before = feeds_in(&w, "Op");
        retarget(&w, &mut h);
        assert_eq!(feeds_in(&w, "Op"), want, "{what}");
        assert!(h.undo(&w));
        assert_eq!(feeds_in(&w, "Op"), before, "{what}: undo");
    }
}

#[test]
fn a_typed_feed_and_an_old_start_value_with_another_tool() {
    // Each of the two feeds on its own: the typed one stays, the start value goes down.
    for (typed, want) in [((777.0, 150.0), (777.0, 75.0)), ((600.0, 111.0), (300.0, 111.0)), ((1200.0, 300.0), (300.0, 75.0))] {
        let (w, mut h) = doc(mill(600.0), mill(300.0), None);
        let mut p = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("operation").params;
        let (f, d) = feeds_mut(&mut p).expect("feeds");
        (*f, *d) = typed;
        h.execute(&w, EditOperationParams::new(&w, "Op", p).expect("typed"));
        retarget(&w, &mut h);
        assert_eq!(feeds_in(&w, "Op"), want, "typed {typed:?}");
    }
}

#[test]
fn a_saved_project_keeps_its_old_feeds_and_posts_them() {
    let (w, mut h) = doc(mill(600.0), mill(300.0), None);
    let mut p = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("operation").params;
    let (f, d) = feeds_mut(&mut p).expect("feeds");
    (*f, *d) = (1200.0, 300.0); // what a project from before this rule holds
    h.execute(&w, EditOperationParams::new(&w, "Op", p).expect("old feeds"));
    let path = std::env::temp_dir().join(format!("cc9884-{}.camproj", std::process::id()));
    project::save(&w, &path).expect("save");
    let back = new_world();
    project::load(&back, &path).expect("load");
    let _ = std::fs::remove_file(&path);
    assert_eq!(feeds_in(&back, "Op"), (1200.0, 300.0));
    History::default().execute(&back, GenerateOperation::new(&back, "Op").expect("generate"));
    assert_eq!(f_words(&posted(&back, "saved")), ["F1200.", "F300."]);
}
