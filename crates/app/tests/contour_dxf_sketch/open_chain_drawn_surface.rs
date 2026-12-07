//! Persistence (v95) and MCP contract pins for `open_direction: "drawn"` (#5606).
//! Gate map: covers app::project (file, apply, params, open_direction_dto),
//! app::mcp (kind_fields, edit, edit_params).
//! Provenance: synthetic ASCII DXF lines over CamCraft project save/load and MCP.

use super::*;
use camcraft_app::mcp::Server;
use camcraft_app::operation::OpenDirection;

fn opposite_rows_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLINE\n8\nrows\n10\n0\n20\n15\n11\n40\n21\n15\n\
     0\nLINE\n8\nrows\n10\n100\n20\n45\n11\n60\n21\n45\n\
     0\nENDSEC\n0\nEOF\n"
}

fn mcp_call(server: &mut Server, name: &str, args: Value) -> (bool, Value) {
    let reply = server
        .handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": args } }))
        .expect("MCP reply");
    let result = &reply["result"];
    let error = result["isError"] == json!(true);
    let body = if error { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
    (error, body)
}

fn mcp_ok(server: &mut Server, name: &str, args: Value) -> Value {
    let (error, body) = mcp_call(server, name, args);
    assert!(!error, "{name} refused: {body}");
    body
}

#[test]
fn project_version_steps_to_v95_only_for_drawn_and_round_trips_byte_identically() {
    let dir = tmp_dir("5606-project");
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 100.0, dy: 60.0, dz: 10.0 };
    run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool), "tool");
    let dxf = write_dxf(&dir, "rows.dxf", opposite_rows_dxf());
    run(&world, &mut history, ImportDxf::new(&world, None, &dxf, &DxfOptions::default()), "import");
    let src = SrcRef::Selection(vec![GeoSel { entity: "rows".into(), feature: FeatureSel::SketchLayer("rows".into()) }]);

    // Default Climb writes PROJECT_VERSION (88) and omits `"open_direction"`.
    let mut params = stock_contour_params();
    if let OpParams::Contour { lead, .. } = &mut params { *lead = Lead::Linear { length: 8.0 }; }
    run(&world, &mut history, CreateOperation::new(&world, "Rows", TOOL, src.clone(), params.clone()), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Rows"), "gen");
    let text_climb = project::save_text(&world).expect("save climb");
    let doc_climb: Value = serde_json::from_str(&text_climb).expect("parse");
    assert_eq!(doc_climb["version"], json!(project::PROJECT_VERSION));
    assert!(!text_climb.contains("open_direction"), "default Climb must stay off the wire");

    // Switching to Drawn steps to OPEN_DIRECTION_PROJECT_VERSION (95).
    assert_eq!(project::OPEN_DIRECTION_PROJECT_VERSION, 95);
    assert!(project::NEWEST_PROJECT_VERSION >= 95);
    if let OpParams::Contour { open_direction, .. } = &mut params { *open_direction = OpenDirection::Drawn; }
    run(&world, &mut history, EditOperationParams::new(&world, "Rows", params), "edit drawn");
    run(&world, &mut history, GenerateOperation::new(&world, "Rows"), "gen drawn");
    let drawn_moves = model::toolpath_of(&world, &model::find_by_name(&world, "Rows").expect("op")).expect("cache").path.moves;
    let text_drawn = project::save_text(&world).expect("save drawn");
    let doc_drawn: Value = serde_json::from_str(&text_drawn).expect("parse");
    assert_eq!(doc_drawn["version"], json!(95));
    assert!(text_drawn.contains("\"open_direction\": \"drawn\""));

    // Byte-identical round-trip with fresh cache.
    let fresh = new_world();
    project::open(&fresh, &text_drawn).expect("open v95");
    assert_eq!(project::save_text(&fresh).expect("resave"), text_drawn, "v95 round-trip must be byte-identical");
    let fresh_e = model::find_by_name(&fresh, "Rows").expect("op");
    assert_eq!(operation::status_of(&fresh, &fresh_e), OpStatus::Ok, "v95 cache stays fresh on reopen");
    assert_eq!(model::toolpath_of(&fresh, &fresh_e).expect("cache").path.moves, drawn_moves);

    // Combining v94 (predrilled_only) and v95 (open_direction: "drawn") writes v95 and round-trips both.
    let mut pocket = operation::seed_params(OpType::Pocket.ordinal());
    if let Some(l) = pocket.links_mut() {
        l.approach.predrilled = true;
        l.approach.predrilled_only = true;
    }
    run(&world, &mut history, CreateOperation::new(&world, "P1", TOOL, SrcRef::Stock, pocket), "create pocket");
    let text_both = project::save_text(&world).expect("save v94+v95");
    let doc_both: Value = serde_json::from_str(&text_both).expect("parse");
    assert_eq!(doc_both["version"], json!(95));
    let both_world = new_world();
    project::open(&both_world, &text_both).expect("open v94+v95");
    assert_eq!(project::save_text(&both_world).expect("resave both"), text_both);
    let p_e = model::find_by_name(&both_world, "P1").expect("pocket");
    let p_op = model::operation_of(&both_world, &p_e).expect("op");
    let p_app = &p_op.params.links().expect("links").approach;
    assert!(p_app.predrilled && p_app.predrilled_only);

    // Future version above NEWEST_PROJECT_VERSION is refused.
    let mut future = doc_drawn;
    future["version"] = json!(project::NEWEST_PROJECT_VERSION + 1);
    let err = project::open(&new_world(), &future.to_string()).expect_err("future version must refuse");
    assert!(matches!(err, project::ProjectError::UnsupportedVersion(v) if v == project::NEWEST_PROJECT_VERSION + 1), "{err}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn mcp_lists_edits_validates_and_undoes_open_direction() {
    let dir = tmp_dir("5606-mcp");
    let dxf = write_dxf(&dir, "rows.dxf", opposite_rows_dxf());
    let mut server = Server::new();
    server.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18" } })).expect("init");

    // `list_operation_types` exposes `open_direction` on `contour` with enum values.
    let types = mcp_ok(&mut server, "list_operation_types", json!({}));
    let contour = types["kinds"].as_array().expect("kinds")
        .iter().find(|t| t["key"] == json!("contour")).expect("contour type");
    let field = contour["fields"].as_array().expect("fields")
        .iter().find(|f| f["name"] == json!("open_direction")).expect("open_direction field");
    assert_eq!(field["type"], json!("string"));
    assert_eq!(field["values"], json!(["climb", "drawn"]));
    assert_eq!(field["optional"], json!(true));

    mcp_ok(&mut server, "set_stock", json!({ "box": { "dx": 100.0, "dy": 60.0, "dz": 10.0 } }));
    mcp_ok(&mut server, "add_tool", json!({ "catalog": TOOL }));
    mcp_ok(&mut server, "import_dxf", json!({ "path": dxf.to_string_lossy() }));

    let mut params = stock_contour_params();
    if let OpParams::Contour { lead, open_direction, .. } = &mut params {
        *lead = Lead::Linear { length: 8.0 };
        *open_direction = OpenDirection::Drawn;
    }
    mcp_ok(&mut server, "add_operation", json!({
        "name": "Rows", "kind": "2D Contour", "tool": TOOL, "source": "rows",
        "params": &project::params_to_json(&params)["contour"],
    }));
    let generated = mcp_ok(&mut server, "generate", json!({ "name": "Rows" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let notes: Vec<&str> = generated["generated"][0]["notes"].as_array().expect("notes")
        .iter().filter_map(Value::as_str).collect();
    assert!(notes.iter().any(|n| n.contains("follow their drawn direction")), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("drawn direction from (100.000, 45.000) to (60.000, 45.000)")), "{notes:?}");

    // Explicit `"climb"`, `"drawn"`, and `null` edits all succeed and walk undo/redo.
    mcp_ok(&mut server, "edit_operation", json!({ "name": "Rows", "params": { "open_direction": "climb" } }));
    let saved_climb = dir.join("mcp_climb.camproj");
    mcp_ok(&mut server, "save_project", json!({ "path": saved_climb.to_string_lossy() }));
    assert!(!std::fs::read_to_string(&saved_climb).expect("read").contains("open_direction"));

    mcp_ok(&mut server, "undo", json!({}));
    let saved_undo = dir.join("mcp_undo.camproj");
    mcp_ok(&mut server, "save_project", json!({ "path": saved_undo.to_string_lossy() }));
    assert!(std::fs::read_to_string(&saved_undo).expect("read").contains("\"open_direction\": \"drawn\""));

    mcp_ok(&mut server, "edit_operation", json!({ "name": "Rows", "params": { "open_direction": null } }));
    let saved_null = dir.join("mcp_null.camproj");
    mcp_ok(&mut server, "save_project", json!({ "path": saved_null.to_string_lossy() }));
    assert!(!std::fs::read_to_string(&saved_null).expect("read").contains("open_direction"));

    // Invalid value and non-Contour operation kind are refused.
    let (err, msg) = mcp_call(&mut server, "edit_operation", json!({ "name": "Rows", "params": { "open_direction": "bogus" } }));
    assert!(err, "invalid open_direction word must refuse");
    assert!(msg.as_str().unwrap_or("").contains("bad params patch"), "{msg}");

    mcp_ok(&mut server, "add_operation", json!({ "name": "P1", "kind": "2D Pocket", "tool": TOOL }));
    let (err, msg) = mcp_call(&mut server, "edit_operation", json!({ "name": "P1", "params": { "open_direction": "drawn" } }));
    assert!(err, "open_direction on Pocket must refuse as unknown field");
    assert!(msg.as_str().unwrap_or("").contains("unknown field open_direction"), "{msg}");

    std::fs::remove_dir_all(dir).expect("remove fixture");
}
