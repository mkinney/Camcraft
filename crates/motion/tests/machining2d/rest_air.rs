//! The cleared-floor feed measure of the 2D rest tests (#1816, #2032).
//!
//! Gate map (#1446): covers camcraft_motion::machining2d (rest2d).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::machining2d::REST_REACH;

/// Measure total XY length of flat feed moves below `top_z` whose
/// sub-segments (sampled every 0.05 mm) lie outside `zone`. The ring
/// laps of #1816 are measured. A lead shorter than the rest reach,
/// straight after a plunge, is the cleared entry's approach (#2032) and
/// is not a ring lap: it is posted so the plunge disc stays in proved
/// clear stock, and it is not measured here.
pub(crate) fn cleared_floor_feed_len(path: &Toolpath, top_z: f64, zone: &Region) -> f64 {
    let mut air = 0.0;
    let mut after_plunge = false;
    for m in &path.moves {
        let plunge = (m.from.x - m.to.x).hypot(m.from.y - m.to.y) <= 1e-9 && m.to.z < m.from.z - 1e-9;
        let lead = after_plunge && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < REST_REACH;
        after_plunge = plunge;
        if lead || m.kind != MoveKind::Feed || (m.from.z - m.to.z).abs() >= 1e-9 || m.from.z >= top_z - 1e-9 {
            continue;
        }
        for (a, b) in m.chords(0.005) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            if len <= 1e-9 {
                continue;
            }
            let steps = (len / 0.05).ceil().max(1.0) as usize;
            let step = len / steps as f64;
            for k in 0..steps {
                let t = (k as f64 + 0.5) / steps as f64;
                let mid = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                if !zone.contains(mid) {
                    air += step;
                }
            }
        }
    }
    air
}
