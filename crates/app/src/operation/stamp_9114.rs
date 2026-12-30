//! The scoped salt of #9114: the entry rapids of a tilted (3+2) 2D Contour
//! stopped at Top Z plus the plunge height, also in stock that stands higher.
//! They stop over the stock now, and a note gives the depth of the first cut.
//! A cache made before reads Stale once. The stock is not in the parameters,
//! so each Contour with a tilt takes the salt; an upright one, and each other
//! kind, keeps its stamp (only the contour's own path changed).
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9038
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9114 salt into `h` for a 2D Contour with a tilt.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Contour { tilt: Some(_), .. }) {
        h.write(b"contour-tilted-entry-stock-9114");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, Tilt, seed_params};

    const TILT: Tilt = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0; 3] };

    fn salted(p: &OpParams) -> bool {
        let mut h = std::hash::DefaultHasher::new();
        write(p, &mut h);
        h.finish() != std::hash::DefaultHasher::new().finish()
    }

    #[test]
    fn only_a_tilted_contour_takes_the_9114_salt() {
        let mut contour = seed_params(OpType::Contour.ordinal());
        assert!(!salted(&contour), "an upright contour keeps its stamp");
        if let OpParams::Contour { tilt, .. } = &mut contour {
            *tilt = Some(TILT);
        }
        assert!(salted(&contour), "an old path with the low rapid reads stale");
        let mut pocket = seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { tilt, .. } = &mut pocket {
            *tilt = Some(TILT);
        }
        assert!(!salted(&pocket), "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_9114_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9114::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
