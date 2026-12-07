//! Open DXF centerline chains following their drawn direction (#5606).
//! Gate map: covers app::operation (contour_sketch, contour_sketch_pick,
//! contour_sketch_open, stamp, types, generate, wcs_yaw), app::stock_sim.
//! Provenance: synthetic ASCII DXF lines over CamCraft commands and stock sim.

use super::*;
use camcraft_app::commands::SetWcsOrigin;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_euler};
use camcraft_app::operation::OpenDirection;
use camcraft_app::path_picks::PathPick;

fn opposite_rows_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLINE\n8\nrows\n10\n0\n20\n15\n11\n40\n21\n15\n\
     0\nLINE\n8\nrows\n10\n100\n20\n45\n11\n60\n21\n45\n\
     0\nENDSEC\n0\nEOF\n"
}

fn single_line_dxf(x0: f64, y0: f64, x1: f64, y1: f64) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
         0\nLINE\n8\nrows\n10\n{x0}\n20\n{y0}\n11\n{x1}\n21\n{y1}\n\
         0\nENDSEC\n0\nEOF\n"
    )
}

fn rows_world(tag: &str, dxf: &str) -> (PathBuf, World, History) {
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 100.0, dy: 60.0, dz: 10.0 };
    let stock_loc = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Default::default() };
    run(&world, &mut history, SetStock::new(&world, shape, stock_loc), "stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool.clone()), "tool");
    let mut non_cc = tool;
    non_cc.center_cutting = false;
    run(&world, &mut history, AddTool::new(&world, "NonCC", non_cc), "non-cc tool");
    let path = write_dxf(&dir, "rows.dxf", dxf);
    run(&world, &mut history, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "import dxf");
    let (sk_e, _) = sketch::find(&world, "rows").expect("rows sketch");
    model::set_transform(&world, &sk_e, Location { pos: Point3::new(-50.0, -30.0, 0.0), ..Default::default() });
    (dir, world, history)
}

fn row_cut_span(moves: &[camcraft_app::cl::Move], y: f64) -> (f64, f64, f64) {
    let mut plunge_x = None;
    let mut feed_from = None;
    let mut feed_to = None;
    for m in moves {
        if m.kind == MoveKind::Plunge && (m.to.y - y).abs() < 1e-4 {
            plunge_x.get_or_insert(m.to.x);
        }
        if m.kind == MoveKind::Feed
            && (m.from.y - y).abs() < 1e-4
            && (m.to.y - y).abs() < 1e-4
            && (m.to.x - m.from.x).abs() > 30.0
        {
            feed_from.get_or_insert(m.from.x);
            feed_to = Some(m.to.x);
        }
    }
    (
        plunge_x.expect("plunge on row"),
        feed_from.expect("main cut start on row"),
        feed_to.expect("main cut end on row"),
    )
}

fn contour_with_lead(dir: OpenDirection) -> OpParams {
    let mut params = stock_contour_params();
    if let OpParams::Contour { lead, open_direction, .. } = &mut params {
        *lead = Lead::Linear { length: 8.0 };
        *open_direction = dir;
    }
    params
}

#[test]
fn opposite_drawn_open_lines_on_one_layer_cut_in_their_drawn_directions() {
    let (dir, world, mut history) = rows_world("5606-opposite", opposite_rows_dxf());
    let src = SrcRef::Selection(vec![GeoSel {
        entity: "rows".into(),
        feature: FeatureSel::SketchLayer("rows".into()),
    }]);

    // Legacy Climb default cuts both rows eastbound and plunges the right row over metal.
    let climb_params = contour_with_lead(OpenDirection::Climb);
    run(&world, &mut history, CreateOperation::new(&world, "Climb", TOOL, src.clone(), climb_params.clone()), "create climb");
    run(&world, &mut history, GenerateOperation::new(&world, "Climb"), "generate climb");
    let climb_path = &model::toolpath_of(&world, &model::find_by_name(&world, "Climb").expect("climb")).expect("cache").path;
    let (rp, rf, rt) = row_cut_span(&climb_path.moves, 45.0);
    assert!((rp - 52.0).abs() < 1e-4 && (rf - 60.0).abs() < 1e-4 && (rt - 100.0).abs() < 1e-4,
        "legacy Climb keeps canonical 60 -> 100 (plunge 52); got plunge={rp}, {rf} -> {rt}");
    assert!(climb_path.notes.iter().any(|n| n.contains("travels by climb from (60.000, 45.000) to (100.000, 45.000)")),
        "Climb mode still notes open chain direction: {:?}", climb_path.notes);

    // Non-centre-cutting tool is refused in Climb mode because right row plunges at X=52 over stock.
    run(&world, &mut history, CreateOperation::new(&world, "ClimbNonCC", "NonCC", src.clone(), climb_params), "create climb non-cc");
    assert!(GenerateOperation::new(&world, "ClimbNonCC").is_err(),
        "non-centre-cutting tool must refuse plunging over metal in Climb mode");
    assert!(history.undo(&world), "remove ungenerated ClimbNonCC before stock simulation");

    // Opt-in Drawn mode cuts each row in its drawn direction (both plunging in air outside stock).
    let drawn_params = contour_with_lead(OpenDirection::Drawn);
    run(&world, &mut history, CreateOperation::new(&world, "Drawn", "NonCC", src, drawn_params), "create drawn");
    run(&world, &mut history, GenerateOperation::new(&world, "Drawn"), "generate drawn");
    let drawn_e = model::find_by_name(&world, "Drawn").expect("drawn");
    assert_eq!(operation::status_of(&world, &drawn_e), OpStatus::Ok);
    let cache = model::toolpath_of(&world, &drawn_e).expect("drawn cache");
    assert!(!cache.warnings.iter().any(|w| w.blocks_post()), "drawn non-cc warnings: {:?}", cache.warnings);
    let (lp, lf, lt) = row_cut_span(&cache.path.moves, 15.0);
    let (rp, rf, rt) = row_cut_span(&cache.path.moves, 45.0);
    assert!((lp + 8.0).abs() < 1e-4 && (lf - 0.0).abs() < 1e-4 && (lt - 40.0).abs() < 1e-4,
        "left row must plunge in air at -8 and cut 0 -> 40; got plunge={lp}, {lf} -> {lt}");
    assert!((rp - 108.0).abs() < 1e-4 && (rf - 100.0).abs() < 1e-4 && (rt - 60.0).abs() < 1e-4,
        "right row must plunge in air at 108 and cut 100 -> 60; got plunge={rp}, {rf} -> {rt}");
    assert!(cache.path.notes.iter().any(|n| n.contains("follow their drawn direction")), "{:?}", cache.path.notes);
    assert!(cache.path.notes.iter().any(|n| n.contains("drawn direction from (0.000, 15.000) to (40.000, 15.000)")),
        "left row direction note missing: {:?}", cache.path.notes);
    assert!(cache.path.notes.iter().any(|n| n.contains("drawn direction from (100.000, 45.000) to (60.000, 45.000)")),
        "right row direction note missing: {:?}", cache.path.notes);

    // Stock simulation removes material cleanly with zero gouges.
    let sim = simulate_document(&world).expect("simulate drawn open rows");
    assert_eq!(sim.dev.gouge_cells, 0, "no gouges on drawn open rows");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn per_chain_reverse_flips_one_drawn_chain_and_climb_toggle_leaves_drawn_unchanged() {
    let (dir, world, mut history) = rows_world("5606-reverse", opposite_rows_dxf());
    let (_, sk) = sketch::find(&world, "rows").expect("sketch");
    let right_id = sk.data.chains().by_layer("rows").into_iter()
        .find(|c| c.authored_reversed()).expect("westbound right row").id();
    let src = SrcRef::Selection(vec![GeoSel {
        entity: "rows".into(),
        feature: FeatureSel::SketchLayer("rows".into()),
    }]);

    // `climb: false` must not flip unset Drawn chains.
    let mut conv_drawn = contour_with_lead(OpenDirection::Drawn);
    if let OpParams::Contour { climb, .. } = &mut conv_drawn { *climb = false; }
    run(&world, &mut history, CreateOperation::new(&world, "ConvDrawn", TOOL, src.clone(), conv_drawn), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "ConvDrawn"), "gen");
    let conv_path = &model::toolpath_of(&world, &model::find_by_name(&world, "ConvDrawn").expect("op")).expect("cache").path;
    let (_, lf, lt) = row_cut_span(&conv_path.moves, 15.0);
    let (_, rf, rt) = row_cut_span(&conv_path.moves, 45.0);
    assert!((lf - 0.0).abs() < 1e-4 && (lt - 40.0).abs() < 1e-4);
    assert!((rf - 100.0).abs() < 1e-4 && (rt - 60.0).abs() < 1e-4);

    // Per-chain `reverse: true` flips only the targeted row.
    let mut rev_drawn = contour_with_lead(OpenDirection::Drawn);
    if let OpParams::Contour { chain_overrides, .. } = &mut rev_drawn {
        *chain_overrides = vec![ChainOverride {
            entity: "rows".into(), chain: right_id, side: None, reverse: true,
        }];
    }
    run(&world, &mut history, CreateOperation::new(&world, "RevDrawn", TOOL, src, rev_drawn), "create rev");
    run(&world, &mut history, GenerateOperation::new(&world, "RevDrawn"), "gen rev");
    let rev_path = &model::toolpath_of(&world, &model::find_by_name(&world, "RevDrawn").expect("op")).expect("cache").path;
    let (_, lf, lt) = row_cut_span(&rev_path.moves, 15.0);
    let (rp, rf, rt) = row_cut_span(&rev_path.moves, 45.0);
    assert!((lf - 0.0).abs() < 1e-4 && (lt - 40.0).abs() < 1e-4, "unreversed row keeps drawn direction");
    assert!((rp - 52.0).abs() < 1e-4 && (rf - 60.0).abs() < 1e-4 && (rt - 100.0).abs() < 1e-4,
        "reversed row flips to 60 -> 100; got plunge={rp}, {rf} -> {rt}");
    assert!(rev_path.notes.iter().any(|n| n.contains("reversed drawn direction from (60.000, 45.000) to (100.000, 45.000)")),
        "reversed drawn note missing: {:?}", rev_path.notes);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn mixed_dxf_keeps_closed_and_sided_open_chain_laws_under_drawn() {
    let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
               0\nLWPOLYLINE\n8\nmix\n90\n4\n70\n1\n10\n0\n20\n0\n10\n120\n20\n0\n10\n120\n20\n80\n10\n0\n20\n80\n\
               0\nLINE\n8\nmix\n10\n90\n20\n20\n11\n30\n21\n20\n\
               0\nLINE\n8\nmix\n10\n10\n20\n40\n11\n50\n21\n40\n\
               0\nLINE\n8\nmix\n10\n110\n20\n60\n11\n70\n21\n60\n\
               0\nENDSEC\n0\nEOF\n";
    let dir = tmp_dir("5606-mixed");
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 160.0, dy: 120.0, dz: 10.0 };
    run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool), "tool");
    let path = write_dxf(&dir, "mix.dxf", dxf);
    run(&world, &mut history, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "import");

    let (_, sk) = sketch::find(&world, "mix").expect("mix sketch");
    let sided_id = sk.data.chains().all()
        .find(|c| !c.is_closed() && c.bounds().is_some_and(|(lo, _)| (lo.y - 20.0).abs() < 1e-4))
        .expect("sided open chain").id();
    let mut params = stock_contour_params();
    if let OpParams::Contour { open_direction, chain_overrides, .. } = &mut params {
        *open_direction = OpenDirection::Drawn;
        *chain_overrides = vec![ChainOverride {
            entity: "mix".into(), chain: sided_id, side: Some(ChainSide::Left), reverse: false,
        }];
    }
    run(&world, &mut history, CreateOperation::new(&world, "Mix", TOOL, SrcRef::Entity("mix".into()), params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Mix"), "gen");
    let cache = model::toolpath_of(&world, &model::find_by_name(&world, "Mix").expect("mix")).expect("cache");
    assert!(!cache.warnings.iter().any(|w| w.blocks_post()), "{:?}", cache.warnings);
    // Closed outer loop cuts Outside at X=-2..122, Y=-2..82.
    let outer_left = cache.path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.x).fold(f64::INFINITY, f64::min);
    assert!((outer_left - (-2.0)).abs() < 0.02, "closed outer loop offset outside: {outer_left}");
    // Sided Left of westbound (90,20)->(30,20) offsets south to Y=18.0 and travels climb (west: 90 -> 30).
    let sided_feed = cache.path.moves.iter().find(|m| m.kind == MoveKind::Feed && (m.from.y - 18.0).abs() < 1e-4 && (m.to.y - 18.0).abs() < 1e-4 && (m.to.x - m.from.x).abs() > 50.0).expect("sided feed");
    assert!(sided_feed.from.x > sided_feed.to.x, "Left sided westbound chain in climb travels west: {sided_feed:?}");
    // Both unset open chains cut in their opposite drawn directions.
    let (_, f1, t1) = row_cut_span(&cache.path.moves, 40.0);
    let (_, f2, t2) = row_cut_span(&cache.path.moves, 60.0);
    assert!((f1 - 10.0).abs() < 1e-4 && (t1 - 50.0).abs() < 1e-4, "unset row 1: {f1}->{t1}");
    assert!((f2 - 110.0).abs() < 1e-4 && (t2 - 70.0).abs() < 1e-4, "unset row 2: {f2}->{t2}");
    assert!(cache.path.notes.iter().any(|n| n.contains("left of the authored chain") && n.contains("climb from (90.000, 20.000) to (30.000, 20.000)")),
        "sided direction note missing: {:?}", cache.path.notes);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn orientation_only_dxf_replacement_stales_drawn_but_keeps_climb_fresh() {
    let (dir, world, mut history) = rows_world("5606-stale", &single_line_dxf(0.0, 15.0, 40.0, 15.0));
    let src = SrcRef::Entity("rows".into());
    for (name, mode) in [("ClimbOp", OpenDirection::Climb), ("DrawnOp", OpenDirection::Drawn)] {
        run(&world, &mut history, CreateOperation::new(&world, name, TOOL, src.clone(), contour_with_lead(mode)), "create");
        run(&world, &mut history, GenerateOperation::new(&world, name), "gen");
    }
    let climb_e = model::find_by_name(&world, "ClimbOp").expect("climb");
    let drawn_e = model::find_by_name(&world, "DrawnOp").expect("drawn");
    let climb_stamp_before = model::operation_of(&world, &climb_e).expect("op").stamp;
    let chain_before = sketch::find(&world, "rows").expect("sk").1.data.chains().all().next().expect("ch").id();

    // Replace drawing with exact same segment drawn in reverse (same canonical ChainId).
    let parsed = ImportDxf::from_bytes(&world, None, "rev.dxf", single_line_dxf(40.0, 15.0, 0.0, 15.0).as_bytes(), &DxfOptions::default()).expect("parse");
    let (sk_e, old) = sketch::find(&world, "rows").expect("sk");
    sk_e.entity_view(&world).set(camcraft_app::schema::Sketch { data: std::sync::Arc::new(parsed.data().clone()), ..old });
    let chain_after = sketch::find(&world, "rows").expect("sk").1.data.chains().all().next().expect("ch").id();
    assert_eq!(chain_before, chain_after, "orientation-only replacement preserves canonical ChainId");

    assert_eq!(operation::status_of(&world, &climb_e), OpStatus::Ok, "Climb stays fresh on orientation-only replacement");
    assert_eq!(model::operation_of(&world, &climb_e).expect("op").stamp, climb_stamp_before);
    assert_eq!(operation::status_of(&world, &drawn_e), OpStatus::Stale, "Drawn must go Stale when drawn direction flips");

    run(&world, &mut history, GenerateOperation::new(&world, "DrawnOp"), "regen drawn");
    let drawn_path = &model::toolpath_of(&world, &drawn_e).expect("cache").path;
    let (_, from_x, to_x) = row_cut_span(&drawn_path.moves, 15.0);
    assert!((from_x - 40.0).abs() < 1e-4 && (to_x - 0.0).abs() < 1e-4, "regenerated Drawn cuts 40 -> 0: {from_x}->{to_x}");
    assert!(drawn_path.notes.iter().any(|n| n.contains("drawn direction from (40.000, 15.000) to (0.000, 15.000)")),
        "regenerated note missing: {:?}", drawn_path.notes);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn drawn_start_pick_and_wcs_yaw_report_world_endpoints_and_refuse_wrong_end() {
    let (dir, world, mut history) = rows_world("5606-yaw", &single_line_dxf(100.0, 45.0, 60.0, 45.0));
    let wcs = Location { pos: Point3::new(10.0, 5.0, 0.0), rot: quat_from_euler(0.0, 0.0, 90f64.to_radians()) };
    run(&world, &mut history, SetWcsOrigin::new(&world, wcs), "set WCS yaw");
    let chain = sketch::find(&world, "rows").expect("sk").1.data.chains().all().next().expect("ch").id();
    let src = SrcRef::Selection(vec![GeoSel { entity: "rows".into(), feature: FeatureSel::SketchChain(chain) }]);

    let mut base = stock_contour_params();
    if let OpParams::Contour { open_direction, .. } = &mut base { *open_direction = OpenDirection::Drawn; }
    run(&world, &mut history, CreateOperation::new(&world, "AutoYaw", TOOL, src.clone(), base.clone()), "create auto");
    run(&world, &mut history, GenerateOperation::new(&world, "AutoYaw"), "gen auto");
    let auto_path = model::toolpath_of(&world, &model::find_by_name(&world, "AutoYaw").expect("op")).expect("cache").path;
    assert!(auto_path.notes.iter().any(|n| n.contains("drawn direction from (100.000, 45.000) to (60.000, 45.000)")),
        "note must keep world coordinates under WCS yaw: {:?}", auto_path.notes);

    let mut good = base.clone();
    if let OpParams::Contour { picks, .. } = &mut good { picks.start = vec![PathPick::xy(Point2::new(100.0, 45.0))]; }
    run(&world, &mut history, CreateOperation::new(&world, "GoodPick", TOOL, src.clone(), good), "create good");
    run(&world, &mut history, GenerateOperation::new(&world, "GoodPick"), "gen good");
    let good_path = model::toolpath_of(&world, &model::find_by_name(&world, "GoodPick").expect("op")).expect("cache").path;
    assert_eq!(good_path.moves, auto_path.moves, "drawn start pick matches automatic path under WCS yaw");

    let mut wrong = base;
    if let OpParams::Contour { picks, .. } = &mut wrong { picks.start = vec![PathPick::xy(Point2::new(60.0, 45.0))]; }
    run(&world, &mut history, CreateOperation::new(&world, "WrongPick", TOOL, src, wrong), "create wrong");
    let err = GenerateOperation::new(&world, "WrongPick").err().expect("wrong drawn end must refuse").to_string();
    assert!(err.contains("drawn start") && !err.contains("chosen by climb"), "refusal should name drawn start: {err}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn solid_contour_with_drawn_open_direction_emits_diagnostic_note() {
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 60.0, dy: 40.0, dz: 10.0 };
    run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool), "tool");
    let mut params = stock_contour_params();
    if let OpParams::Contour { open_direction, .. } = &mut params { *open_direction = OpenDirection::Drawn; }
    run(&world, &mut history, CreateOperation::new(&world, "SolidContour", TOOL, SrcRef::Stock, params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "SolidContour"), "gen");
    let path = &model::toolpath_of(&world, &model::find_by_name(&world, "SolidContour").expect("op")).expect("cache").path;
    assert!(path.notes.iter().any(|n| n.contains("open_direction 'drawn' applies to open DXF sketch chains only")),
        "solid contour must note that open_direction 'drawn' is DXF-only: {:?}", path.notes);
}

#[test]
fn drawn_arc_leads_are_rotationally_symmetric_for_opposite_lines() {
    let (dir, world, mut history) = rows_world("5606-arc-sym", opposite_rows_dxf());
    let src = SrcRef::Selection(vec![GeoSel {
        entity: "rows".into(),
        feature: FeatureSel::SketchLayer("rows".into()),
    }]);
    let mut params = stock_contour_params();
    if let OpParams::Contour { lead, open_direction, .. } = &mut params {
        *lead = Lead::Arc { radius: 4.0 };
        *open_direction = OpenDirection::Drawn;
    }
    run(&world, &mut history, CreateOperation::new(&world, "ArcDrawn", TOOL, src, params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "ArcDrawn"), "gen");
    let path = &model::toolpath_of(&world, &model::find_by_name(&world, "ArcDrawn").expect("op")).expect("cache").path;
    let plunges: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).collect();
    assert_eq!(plunges.len(), 2, "expected two row plunges: {plunges:?}");
    let left_p = plunges.iter().find(|m| m.to.x < 50.0).expect("left plunge").to;
    let right_p = plunges.iter().find(|m| m.to.x > 50.0).expect("right plunge").to;
    // Left row starts at (0, 15) traveling +X; right row starts at (100, 45) traveling -X.
    // 180-degree rotational symmetry puts their arc lead plunges at opposite offsets (dx, dy).
    let (ldx, ldy) = (left_p.x - 0.0, left_p.y - 15.0);
    let (rdx, rdy) = (right_p.x - 100.0, right_p.y - 45.0);
    assert!((ldx + rdx).abs() < 1e-4 && (ldy + rdy).abs() < 1e-4 && ldy.abs() > 1.0,
        "arc lead plunges must be 180-degree symmetric: left=({ldx},{ldy}) right=({rdx},{rdy})");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
