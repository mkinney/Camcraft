//! The scoped salt of #9231: about a center off the 1e-6 mm lattice, the helix
//! of a lower level of a Circular vault read as one that crosses the helix
//! above it on the same circle. It was fed straight down to the steep floor of
//! that helix and cut 2.76 mm with a 2 mm stepdown under `OpStatus::Ok`. A
//! cache made before reads Stale once.
//!
//! Scope: each helix that a vault with a set Pass start flies, by the entry or
//! by the transition. The path about a center on the lattice does not change,
//! but the ring points of most such vaults are off it, so the center is not
//! read. Pass start Auto and the flat disk keep their helix and their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9213
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::PassStart;
use crate::machining3d::Entry3D;

/// Whether #9231 can change the path of this operation.
fn applies(params: &OpParams) -> bool {
    let OpParams::Circular { vault, pass_start, entry, links, .. } = params else {
        return false;
    };
    *vault && *pass_start != PassStart::Auto && (*entry == Entry3D::Helix || links.arm(*entry) == Entry3D::Helix)
}

/// Write the #9231 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"circular-vault-helix-off-lattice-9231");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9231): digest as a document saved before the salt did.
    static SKIP_9231: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9231.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    const TOOL: &str = "EM-1000-4FL";

    fn circular(dome: bool, start: PassStart, e: Entry3D, transition: Option<Entry3D>) -> OpParams {
        let mut p = seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { vault, pass_start, entry, links, .. } = &mut p {
            (*vault, *pass_start, *entry, links.transition) = (dome, start, e, transition);
        }
        p
    }

    /// The operation's own stamp moves with the salt, and only in its scope.
    #[test]
    fn a_vault_with_a_set_pass_start_that_flies_a_helix_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9231.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_9231.set(false);
                s
            };
            digest(true) != digest(false)
        };
        let helix = Some(Entry3D::Helix);
        for start in [PassStart::Outside, PassStart::Inside] {
            for t in [None, helix, Some(Entry3D::Ramp)] {
                assert!(stale(&circular(true, start, Entry3D::Helix, t)), "{start:?}, {t:?}: a Helix entry");
            }
            for e in [Entry3D::Plunge, Entry3D::Ramp] {
                assert!(stale(&circular(true, start, e, helix)), "{start:?}, {e:?}: a Helix transition");
                assert!(!stale(&circular(true, start, e, None)), "{start:?}, {e:?}: no helix");
            }
            assert!(!stale(&circular(false, start, Entry3D::Helix, helix)), "{start:?}: the flat disk");
        }
        assert!(!stale(&circular(true, PassStart::Auto, Entry3D::Helix, helix)), "Auto keeps its helix");
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}
