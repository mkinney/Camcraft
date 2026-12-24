//! #8528: a turn of the part marks each pattern folder that it can make
//! wrong. The folder does not say if its copies belong to the part or to the
//! table, so the direction stays and the post waits for the user.
//! Provenance: our own document model and rigid-body algebra.

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use crate::model;
use crate::pattern_folder::{folders, pattern_of};
use crate::schema::{Location, Operation, PatternDef};
use crate::setup_align::alignment;

/// Does this change turn what it moves? A plain shift keeps each direction.
pub(crate) fn turns(delta: Location) -> bool {
    let [x, y, z, _] = delta.rot;
    let sine = x.hypot(y).hypot(z);
    // A rotation that cannot be read counts as a turn.
    sine.is_nan() || sine > 1e-9
}

/// The folders that one command marks: key, before, after.
#[derive(Default)]
pub(crate) struct Marked(Vec<(String, PatternDef, PatternDef)>);

impl Marked {
    /// The folders of the setups in `reached` with a member that `turned`
    /// names. A folder with no members yet follows `empty`. A suppressed
    /// folder and one with a single copy are marked too: they can make
    /// copies later. Only the post asks if there are copies now.
    pub(crate) fn of(world: &World, empty: bool, reached: impl Fn(&PatternDef) -> bool, turned: impl Fn(&Operation) -> bool) -> Self {
        let hit = |def: &PatternDef| {
            if def.members.is_empty() {
                return empty;
            }
            def.members.iter().filter_map(|m| model::operation_of(world, &model::find_by_name(world, m)?)).any(|op| turned(&op))
        };
        Self(
            folders(world)
                .into_iter()
                .filter(|(_, def)| !def.turned && reached(def) && hit(def))
                .map(|(name, before)| {
                    let after = PatternDef { turned: true, ..before.clone() };
                    (name, before, after)
                })
                .collect(),
        )
    }

    pub(crate) fn write(&self, world: &World, forward: bool) {
        for (name, before, after) in &self.0 {
            if let Some(e) = model::find_by_name(world, name) {
                e.entity_view(world).set(if forward { after.clone() } else { before.clone() });
            }
        }
    }
}

/// Does the setup of this folder hold the part turned?
pub(crate) fn in_turned_setup(world: &World, def: &PatternDef) -> bool {
    alignment(world, def.setup.as_deref()).is_some_and(turns)
}

/// An older version turned the part and said nothing of the pattern. So a
/// folder of a turned setup whose file does not state its direction
/// (`stated`) waits for one look. Runs after all the setups have loaded.
pub(crate) fn check_loaded(world: &World, stated: &HashSet<String>) {
    for (name, e) in crate::pattern_folder::folder_rows(world) {
        let Some(mut def) = pattern_of(world, &e) else { continue };
        if !stated.contains(&name) && !def.turned && in_turned_setup(world, &def) {
            def.turned = true;
            e.entity_view(world).set(def);
        }
    }
}
