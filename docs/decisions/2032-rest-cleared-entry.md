## #2032 - Prove the full cutter on a 2D rest entry

**What was decided:** A 2D rest pass that still has cleared stock plunges
only where the whole cutter disc, inset by the rest margin, lies in stock
the previous cut proved clear, then feeds in a straight line into the rest
pass. The line stays in the pocket's legal cutter-center area, so a wall
or an island blocks it. The nearest such point to each pass is the plunge.
A clear tool axis is not accepted. Unknown, missing, and stale stock stay
occupied, and a cut depth no floor proves is refused by name. No entry
hole is assumed.

The entered previous tool's opening is that proof at every depth of this
operation: the tool is still trusted to have cut the pocket to the same
floor. Previous-operations rest reads the proved floors, one depth at a
time, and refuses an unreadable grid before it cuts. When the previous
tool fits nowhere, or no earlier operation cut, the whole pocket is still
cut by the ordinary pocket entry. That path is not a cleared-space entry
and is not changed.

**Why:** PR #1817 measured corner plunges whose axis stood on cleared
floor while the rim met the cusp. Issue #1490 is that gouge. The rest
rings (#1816) stay as they are; only the plunge that starts them moves.

**Considered and dropped:** Reusing the adaptive rest entry module would
couple waterline rest to a planner it does not run. Treating `cleared_links`
as the entry would change pass links, not the plunge. Prepending the
cleared point onto every ring of a corner would put the cutting leg back
over cleared floor, which #1816 removed. A plunge anywhere the axis is
clear leaves the rim in the cusp.

**Cost to change:** The plunge point is the nearest proved center, not a
search over curved approaches. A closed ring rotates its seam so that
feed cuts neither the ring nor a neighbour. A pass that does not start
in proved clear stock and has no such feed is refused by name, with its
start point: keeping its own dive would plunge with no proof (review of
PR #6024). The pocket is also refused by name when no cleared room exists
at all (missing, stale, unproved, or smaller than the cutter). Dropped:
keeping that dive, and narrowing the PR to part of #2032. The ladder certifies a cleared plunge against the legal
centers, widened by the dive's wall margin, so a plunge on that
boundary is accepted. The plunge stays inside the legal centers. The
approach is posted as a straight feed, because folding it into the
ring's arc fit bows that arc across the ring. A feed shorter than the
rest reach and outside that reach is not posted: it would be a
cleared-floor lap (#1816). It is posted after all when the pass start
is not itself proved clear, because a dive there could meet the rest
material by up to that short distance. A helix or a ramp needs a radius of floor
the cleared band beside a corner ring does not have, and swinging one
there cuts the wall, so those entries keep the rest center's own dive.
Replacing the straight feed with a path inside the clear region would
be a new planner.

**Narrowed refusal (review of PR #6024 at `2c397a7f9`):** The refusal
failed four existing tests. One cause was narrowed: an open chain that
opens with a closed corner piece starts at that piece's far tip, and the
piece's own arc hides the tip from the cleared room. That piece now runs
as its own closed pass and rotates its seam to a vertex the room can
feed. The rest of the chain starts at its next piece and is seated in
turn; the join feed between the two becomes an ordinary link. The bull
nose case of `the_rest_path_cuts_what_was_left_and_keeps_the_walls` now
plans with the cleared plunge. Dropped: counting stock that an earlier
pass of the same level cut as proved clear. A blended or arc-fitted
earlier pass does not run through its polyline's vertices, so that
proof would not hold.

Three cases still have no straight proved feed, and the refusal is
correct for each. Each test now asserts the named refusal for the
plunge, then cuts with the helix entry, the ordinary entry that #2032
keeps as an explicit separate choice:

- `previous_stock_to_leave_drops_cleared_floor_hole_lap`, 5.8 mm left:
  a full rest ring of the band stands between the cleared room and the
  corner pieces, so every straight feed crosses that ring.
- `the_rest_path_cuts_what_was_left_and_keeps_the_walls`, mixed tools:
  a second rest pass stands between the cleared room and a corner piece.
- `fig8_rest_pocket_says_pass_start_is_not_used`: no straight feed to
  the waist pieces stays inside the legal centers.

The short lead posted when the pass start is not proved clear lies on
cleared floor by less than the rest reach. The rest tests' cleared-floor
measure counted it as a ring lap (0.13 mm in
`deep_corner_and_filleted_turns_clear_residue_without_cleared_floor_laps`).
#2032 changes the entry, not the ring legs of #1816, so that measure now
skips a lead shorter than the rest reach straight after a plunge, and
still counts every ring leg. Dropped: dropping the lead, which lets the
plunge disc meet the rest by up to that distance.
