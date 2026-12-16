## #7374 - The helix entry keeps its typed angle

**Decided.** A planar helix entry (the 2D ladder of Pocket, Adaptive, Slot
and Offset, flat Circular, and the Contour Bore side) now turns whole turns of
exactly the typed pitch (the helix angle at the radius flown, a stated
pitch, or the entry's law of one helix diameter). The turns count up from
the floor to the first plane over the material top: at most one turn over
it, never on it (`links::typed_turns`). The tool rapids, as before, to the
plunge height over the material top. Then it feeds straight down through air
to that plane, at the helix's own feed, and the helix starts there. On the
issue's input (D8 tool, helix D6 at 3 deg, top Z0, floor Z-4) the helix is
5 turns of 0.9879 mm from Z0.9397. It was 7 turns of 0.8571 mm (2.60 deg)
from Z2.

Two cases keep the old helix. The first is a helix whose descent plane
already gives the typed pitch (a drop of whole pitches). The second is a
helix that has no room under its descent plane (a later level that keeps
down on the floor above, or no plunge height). There the turns stay rounded
up over the whole drop, so the helix is never steeper than typed.

**Why.** The issue measured 2.60 deg for a typed 3.0 deg on the shipped
default planner. The old count rounded the turns up over a drop that began at
the plunge height (2 mm of air), so the angle was always at or under the
typed one. Whole turns keep the orbit closing on the pass start, so the
placement and room proofs of each planner are unchanged. Only the Z of the
start and the count of turns change. A straight feed through air under the
plunge height respects the user's plunge height: no rapid goes under it.

**The helix feed.** The helix uses `approach.ramp_feed` when the operation
states one (`Approach::descent_feed`, unchanged), else the cut feed. The
default stays as it is. A lower default would change every posted helix and
the cycle time of every operation with a helix entry, and the operation
already has the field for it. Changing the default is a separate decision.

**Dropped.**
- A part last turn at the typed angle from the old start plane: it needs a
  helix that starts off the pass start's ray. That changes the placement of
  every planner and keeps the 2 mm of air that the issue names.
- Starting on the material top itself (the reference's lowest plane) when
  the drop is whole pitches: the tool would arrive at the surface at feed
  with no lead. One turn over it is the issue's "one part turn above it".
- Lowering the start on a later level whose descent plane is the floor
  above. There is no room under it without a lift. That helix stays as
  before (never steeper than typed).

**Not changed.** The trochoidal Adaptive bore (`trochoid_bore`) and the 3D
helix ladders keep their own helix counts. This issue covers the planar
entries.

**Cost to change later.** One function (`links::typed_turns`) and the
emitter's approach (`descent_helix::approach`, `contour_bore::helix_onto`).
The moved goldens are listed in the PR.
