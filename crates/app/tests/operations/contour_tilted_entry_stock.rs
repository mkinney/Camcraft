//! #9114: a tilted (3+2) whole-model 2D Contour with a box stock over Top Z:
//! the entry rapids of a Plunge entry stopped at Top + the plunge height,
//! inside the uncut stock, and the post was refused (`RapidInStock`). The
//! upright path is correct; the tilted frame reads the stock's own top for
//! its rapids (#4131, #9058). The second point of the issue: the tilted
//! operation under stock carries the note of the upright case.
//!
//! Gate map (#9114): covers app::operation (generate, top_stock),
//! motion::machining2d (axial_entry, contour_arc_lane).
//!
//! Provenance: our own stepped fixture (`common::solid_part`) and our own
//! height map; no vendor material consulted.

use super::common::solid_part::{cap, rect, walls};

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupWcsFromPivot,
    SetStock,
};
use camcraft_app::geometry::Mesh;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-1000-4FL";
const R: f64 = 5.0;
const TOP: f64 = 25.0;
const STEP: f64 = 5.0;
/// Half the side of the box stock.
const BOX: f64 = 45.0;

/// The issue's geometry: the path over a boss (to Top Z) on a base with its
/// step at Z 22, in a box stock to `stock`. `tilt` None is the upright
/// control of the same fixture.
fn generate(stock: f64, plunge_height: f64, tilt: Option<Tilt>) -> (camcraft_app::schema::Toolpath, World) {
    let world = new_world();
    let mut h = History::default();
    // The post reads the mounted machine: with no machine it sees the
    // default VMC, which states no tilting rotary, and the Fanuc dialect
    // refuses every tilted move before it reaches the rapids (#9114). The
    // mounted machine states A and B rotaries and tool-tip control, and it
    // names the Fanuc post itself (#6542).
    h.execute(
        &world,
        LoadMachine::builtin(&world, "Horizontal 5-axis A/B (G550-style, MMS2)").expect("machine"),
    );
    let (o, b) = (rect(-20.0, -20.0, 20.0, 20.0), rect(-10.0, -10.0, 10.0, 10.0));
    let mut f = Vec::new();
    walls(&o, 0.0, 22.0, true, &mut f);
    cap(&o, None, 0.0, false, &mut f);
    cap(&o, Some(&b), 22.0, true, &mut f);
    walls(&b, 22.0, TOP, true, &mut f);
    cap(&b, None, TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let shape = StockShape::Box { dx: 2.0 * BOX, dy: 2.0 * BOX, dz: stock };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    // #5455/#6522: the mounted machine turns the work on a level rotary
    // line, so the setup states where its WCS origin is from the pivot:
    // the part is centred on the origin, and [0, 0, 0] puts the origin
    // on the pivot. The index-swing clause then measures the sweep about
    // it, and the post is not refused for a pivot it cannot read.
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut links = Links { transition: None, ..Links::PLANAR };
    links.approach.plunge_height = plunge_height;
    let op = OpParams::Contour {
        stock_to_leave: 0.0,
        // The first X/Y traverse of the mounted machine runs at this
        // clearance while its work-turning rotaries stand at any pose
        // (#3084, #3100): the posed law reads the stock through every
        // pose, and the far stock corner stands on the sphere of radius
        // sqrt(2 * 45^2 + stock^2) about the pivot (70.36 at Z30, 72.63
        // at Z35), so the traverse must ride over it. stock + 10 stood
        // under the sphere, and the post was then refused for the
        // traverse - a machine-law reading, not the issue's rapids.
        clearance_z: Height::fixed(stock + 45.0),
        retract_z: Height::fixed(stock + 5.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(0.0),
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt,
        links,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    };
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    (tp, world)
}

/// The tilted frame of the issue's rows: B 10 degrees.
fn tilt() -> Tilt {
    Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0; 3] }
}

/// The deepest bite of a feed in the box stock, and the deepest point
/// below the stock at which a rapid ENDS. The feed is read on a 0.4 mm
/// grid 0.05 mm inside the tool radius (the probe of #9058's test). The
/// rapid pin is the issue's own law - a rapid ends at or over the stock:
/// an ascending retraction that ends over the stock travels through the
/// kerf its earlier cuts cleared, and the cut-aware verify law acquits it
/// (the warnings and post asserts below pin that), so a pass-through of
/// one is not this pin's subject. Each reading carries the move that
/// produced it: its index and its endpoints, so a refusal names the move
/// instead of only its depth.
fn bites(t: &Toolpath, stock: f64) -> [(f64, String); 2] {
    let (cell, r, n) = (0.4, R - 0.05, (2.0 * BOX / 0.4) as usize);
    let mut top = vec![stock; n * n];
    let mut worst = [(0.0_f64, String::new()), (0.0_f64, String::new())];
    let span = |c: f64| (((c - r + BOX) / cell).floor().max(0.0) as usize)..((((c + r + BOX) / cell).ceil().max(0.0) as usize).min(n));
    for (mi, m) in t.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            // The issue's symptom is a rapid that ENDS in stock; its depth
            // is how far the end stands below the stock top.
            if m.to.z < stock {
                let bite = stock - m.to.z;
                if bite > worst[1].0 {
                    worst[1] = (
                        bite,
                        format!(
                            "Rapid ends at Z{:.2} under the stock - move #{mi} ({:.2},{:.2},{:.2})->({:.2},{:.2},{:.2})",
                            m.to.z,
                            m.from.x,
                            m.from.y,
                            m.from.z,
                            m.to.x,
                            m.to.y,
                            m.to.z
                        ),
                    );
                }
            }
            continue;
        }
        for (a, b) in m.segments3(0.0002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= stock {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - BOX, (j as f64 + 0.5) * cell - BOX);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            let bite = *h - pz;
                            if bite > worst[0].0 {
                                worst[0] = (
                                    bite,
                                    format!(
                                        "{:?} at ({px:.2}, {py:.2}, {pz:.2}) - move #{mi} ({:.2},{:.2},{:.2})->({:.2},{:.2},{:.2})",
                                        m.kind,
                                        m.from.x,
                                        m.from.y,
                                        m.from.z,
                                        m.to.x,
                                        m.to.y,
                                        m.to.z
                                    ),
                                );
                            }
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// The depth that a note gives for the first cut, in mm.
fn first_cut_depth(tp: &camcraft_app::schema::Toolpath) -> Option<f64> {
    let words = ["the first cut at Z25.000 can engage up to ", "the first level engages "];
    tp.path.notes.iter().find_map(|n| {
        let rest = words.iter().find_map(|w| n.split(w).nth(1))?;
        rest.split(" mm").next()?.parse().ok()
    })
}

/// The words of the note of the upright case (#104, #1559).
fn noted(tp: &camcraft_app::schema::Toolpath) -> bool {
    tp.path.notes.iter().any(|n| n.starts_with("Top below stock") || n.starts_with("Carried stock"))
}

/// #9114, the refused Plunge rows: the entry rapid ends at or over the
/// stock, no rapid is convicted, and the post is not refused. On main the
/// rapid stopped at Top + the plunge height along the tool axis instead of
/// reading the stock over Top Z; the baseline reading of this pin is a
/// rapid that ends 7.637 mm in stock, at world Z 22.36 (move #745), and
/// the issue reports the post refuses it. The first
/// level takes all the stock over Top in one cut, as the upright one does; its
/// depth is in the note, which the next two tests pin. The world-Z probe of
/// this file cannot measure it: it also reads the bottom level of a tilted
/// ring under the box's bottom face.
/// The rapid pin is the issue's own law - a rapid ENDS at or over the stock:
/// the band-start retraction that lifts a tilted ring back to clearance ends
/// over the stock and travels through the kerf its earlier cuts cleared, which
/// the cut-aware verify law acquits (the warnings and post asserts pin that),
/// so a pass-through of that ascending retraction is not a conviction here.
#[test]
fn the_tilted_entry_rapid_ends_over_the_stock_and_the_post_is_not_held() {
    for stock in [30.0, 35.0] {
        let (tp, world) = generate(stock, 2.0, Some(tilt()));
        let t = &tp.path;
        let [(feed, feed_at), (rapid, rapid_at)] = bites(t, stock);
        let label = format!("stock Z{stock}");
        // Sanity: the operation still cuts its stock (the fix must not turn
        // the path into no-cut). It says nothing about the first cut: the
        // world-Z probe also reads the bottom level of the tilted ring,
        // which leaves the box under its bottom face.
        assert!(feed > 1.0, "{label}: the path cuts the stock; {feed_at}; notes {:?}", t.notes);
        assert!(
            rapid <= 1e-3,
            "{label}: a rapid ends {rapid:.3} mm in stock; {rapid_at}; notes {:?}",
            t.notes
        );
        assert!(
            !tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
            "{label}: a rapid in stock is convicted: {:?}",
            tp.warnings
        );
        posting::post_setup_unwritten(&world).expect("the post must not be refused");
    }
}

/// #9114, the second point: the tilted operation with Top Z under the stock
/// carries the note of the upright case. The upright run of the same
/// fixture is the control.
#[test]
fn the_tilted_operation_under_stock_carries_the_note_of_the_upright_case() {
    for stock in [30.0, 35.0] {
        let (up, _) = generate(stock, 2.0, None);
        assert!(noted(&up), "upright stock Z{stock}: the control carries no note; notes {:?}", up.path.notes);
        let (tp, _) = generate(stock, 2.0, Some(tilt()));
        assert!(noted(&tp), "stock Z{stock}: no note of the stock over Top; notes {:?}", tp.path.notes);
    }
}

/// Review 6552538081: the first level takes the stock over Top in one cut. The
/// upright job says how much; the tilted one was refused before, and must not
/// post without that number. The stock stands 10 mm over Top at Z35; along an
/// axis that leans by 10 degrees the box is up to `45 sin 10` higher at its
/// edge, and never lower than its top at the axis.
#[test]
fn the_tilted_note_gives_the_depth_of_the_first_cut() {
    let (sin, cos) = 10.0_f64.to_radians().sin_cos();
    for stock in [30.0, 35.0] {
        let (up, _) = generate(stock, 2.0, None);
        let depth = first_cut_depth(&up).unwrap_or_else(|| panic!("upright stock Z{stock}: {:?}", up.path.notes));
        assert!((depth - (stock - TOP)).abs() < 1e-3, "upright stock Z{stock}: {depth}");
        let (tp, _) = generate(stock, 2.0, Some(tilt()));
        let depth = first_cut_depth(&tp).unwrap_or_else(|| panic!("tilted stock Z{stock}: no depth in {:?}", tp.path.notes));
        assert!(depth >= stock - TOP, "tilted stock Z{stock}: {depth} is under the stock over Top");
        let corner = BOX * sin + stock * cos - TOP;
        assert!(depth <= corner + 1e-3, "tilted stock Z{stock}: {depth} is over the highest corner, {corner}");
    }
}
