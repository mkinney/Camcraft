//! #9769: the shape that a leaning cut clears with, for [`super`] (split from it by #10002). Provenance: our own reading of the cutter's stack; no vendor material consulted.

use super::super::probe::Cutter;
use super::super::types::{Mode, VerifyContext};

#[derive(Clone, Copy)]
pub(in crate::verify) struct CutShape {
    pub(in crate::verify) r: f64,
    pub(in crate::verify) s0: f64,
    pub(in crate::verify) s1: f64,
    /// The place of the ball's centre up the axis, and its radius.
    pub(in crate::verify) ball: Option<(f64, f64)>,
    /// Where the place of the real tool is known to a tolerance only (a piece of an arc
    /// or of a turn): larger by that much and not smaller. For the law that names only
    /// what is sure to be metal ([`super::super::rapid_stack_lean`], the cutter).
    pub(in crate::verify) outer: bool,
}

impl CutShape {
    /// `None` for a tool whose cutting shape is not known. The square cylinder that
    /// [`Cutter::judged`] puts in the place of a cutter it can not read is larger
    /// than the real one: safe where steel must not hit, wrong where it clears. A
    /// drawn outline is an outer bound too.
    pub(in crate::verify) fn from_context(cx: &VerifyContext<'_>) -> Option<Self> {
        if cx.mode == Mode::Undercut {
            return None;
        }
        let real = cx.cutter?;
        let c = Cutter::judged(cx.tool, Some(real));
        let cutting = |c: Cutter| Cutter { body: None, neck: None, ..c };
        if cutting(c) != cutting(real) || c.outline.is_some() || c.undercut.is_some() || !c.radius.is_finite() || c.radius <= 0.0 || !c.flute_len.is_finite() || c.flute_len <= 0.0 {
            return None;
        }
        let r = c.radius;
        let is_ball = c.pilot.is_none()
            && c.tip_angle == 0.0
            && (c.corner_r - r).abs() <= 1e-6
            && c.flute_len >= 2.0 * r;
        let tip_h = if is_ball { r } else { c.tip_height() };
        if !tip_h.is_finite() || tip_h < 0.0 {
            return None;
        }
        let s1 = c.flute_len;
        if s1 <= tip_h && !is_ball {
            return None;
        }
        Some(Self { r, s0: tip_h, s1, ball: is_ball.then_some((r, r)), outer: false })
    }

    /// This cutter without all that is `round` mm or less from its skin. Under the
    /// flutes of a ball there is no skin, so their low end stays.
    pub(in crate::verify) fn less(self, round: f64) -> Self {
        let s0 = if self.ball.is_some() { self.s0 } else { self.s0 + round };
        Self { r: self.r - round, s0, s1: self.s1 - round, ball: self.ball.map(|(up, r)| (up, r - round)), outer: self.outer }
    }
}
