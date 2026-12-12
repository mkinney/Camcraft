//! #6582: the viewport wire draws the boundary between two source faces of
//! an import, also where they are tangent, and exactly the seams the pick
//! graph adds for them; a model with no record draws today's wire.
//! Gate map: ui::viewport::upload (feature_edges), ui::egui_app::world
//! (collect_parts).
//! Provenance: our own pins over `testdata/models/filleted_block.step`.

use std::path::Path;

use camcraft_app::commands::ImportModel;
use camcraft_app::pick;

use super::feature_edges;
use crate::egui_app::world;
use crate::state::State;

fn imported(cmd: ImportModel) -> State {
    let mut state = State::new();
    state.history.execute(&state.world, cmd.renamed("part"));
    state
}

fn step() -> ImportModel {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/filleted_block.step");
    ImportModel::new(&path).expect("filleted_block.step imports")
}

/// Wire edges of the scene's one model part: with its source faces, and
/// without them.
fn wire(state: &State) -> (usize, usize, bool) {
    let scene = world::collect(state);
    let part = scene.parts.iter().find(|p| !p.stock && !p.fill && !p.verts.is_empty()).expect("the model part");
    let with = feature_edges(&part.verts, part.source.as_ref()).len() / 2;
    let bare = feature_edges(&part.verts, None).len() / 2;
    (with, bare, part.source.is_some())
}

#[test]
fn a_step_model_draws_the_tangent_seams_its_pick_graph_adds() {
    let state = imported(step());
    let (with, bare, sourced) = wire(&state);
    assert!(sourced, "the model part carries its B-rep faces");
    let g = pick::graph_of(&state.world, "part").expect("graph");
    let e = camcraft_app::model::find_by_name(&state.world, "part").expect("part");
    let tris = camcraft_app::model::facets_of(&state.world, &e).expect("facets");
    let plain = pick::feature_graph(&tris);
    assert!(with > bare, "the fillet's tangent boundaries draw: {with} vs {bare}");
    assert_eq!(with - bare, g.edges.len() - plain.edges.len(), "the wire adds the seams the pick adds, no more");
}

#[test]
fn the_same_mesh_with_no_record_draws_todays_wire() {
    let mesh = step().mesh;
    let state = imported(ImportModel::from_mesh("part", mesh));
    let (with, bare, sourced) = wire(&state);
    assert!(!sourced, "a mesh handed in has no source faces");
    assert_eq!(with, bare);
}
