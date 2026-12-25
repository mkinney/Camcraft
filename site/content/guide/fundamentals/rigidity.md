+++
title = "Rigidity, chatter and deflection"
description = "Why long tools, thin walls and loose setups cut badly, and what to change."
weight = 4
+++

## The principles

**Tool length to diameter.** A tool bends like a cantilever: deflection grows
with the cube of its stick-out and falls with the fourth power of its
diameter. Beyond roughly four times its diameter in stick-out, a tool needs
lighter cuts. Beyond six or so, it needs much lighter ones. A deflected tool
mills a tapered wall. The part is then wider at the bottom than at the top.

**Thin walls and floors.** A thin wall flexes away from the tool and springs
back, and the tool then mills it again. This gives chatter, poor size and a
rough surface. A thin floor does the same under axial load.

**Leave stock for stiffness, and finish it last.** Rough while the part is
still a thick, stiff block. Leave a finishing allowance, and mill the thin
features to size in a final light pass. It is best to divide this final pass
into several shallow passes, so that uncut material below the tool supports
the wall.

**Part movement.** Machining releases stress in the material, and clamping can
distort a thin part. Common ways to let the part settle are:

- roughing both sides before you finish either side;
- loosening the clamps and re-clamping lightly before a finish pass.

**When it chatters.** Chatter is a self-excited vibration: a regular pitch and
a wavy surface. Change one thing at a time:

1. Reduce the radial engagement.
2. Shorten the stick-out.
3. Check the workholding.
4. Shift the spindle speed up or down a little. You find the speed that avoids
   a resonance by trying.

Lower feed with the same speed usually makes chatter worse because the chip
gets too thin.

## What CamCraft does

- **Stock to leave** on the Passes tab is the finishing allowance: roughing
  stops short of the model by that amount, and a later operation finishes it.
  Put the finish operation last; see [Order of
  operations](@/guide/check-and-post/order-of-operations.md).
- **Contour tabs** (tab count, width and height) keep a profiled part attached
  to the stock while its outline is milled.
- **Stepover, stepdown and engagement** are set for each operation, so a light
  finish pass on a thin wall is a separate operation with its own settings.
- **Holders and stick-out** are stored on the tool, and collisions with them
  are checked ([Tool selection](@/guide/fundamentals/tool-selection.md)).
- **Workholding** and fixtures belong to the setup, and fixture collisions are
  checked; see
  [Workholding](@/guide/set-up/workholding.md).

CamCraft does not model tool deflection, part flex or chatter. It cannot warn
you that a wall is too thin or a tool too long for a cut. You are responsible
for that judgement, and for the first-cut check.
