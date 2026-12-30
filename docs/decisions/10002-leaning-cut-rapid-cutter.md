## #10002 - The cutter on a rapid after a leaning cut

**Decided.** Law (d) "rapid in stock" reads each earlier cut as an upright disc: all metal over the line of the tip is gone. A leaning tool leaves the metal on the side that it leans away from. A later rapid went through that metal with no finding, and the program posted. A new reading (`crates/sim/src/verify/rapid_stack_lean_cutter.rs`) puts the cutter itself on the stock lattice of law (d7), for each rapid that has a leaning cut before it. An upright rapid is read too. A finding is a `RapidInStock`, as in law (d).

**Why.** Law (d7) reads the shank and the holder against the place of the flutes of each leaning cut since #9769. The cutter had no such reading.

**Choices.**

1. **It only adds findings.** The engine of law (d) is not changed, and what it names stays named. *Dropped:* a change of `Rest`, which many other laws read as upright columns.
2. **It names only what is sure to be metal.** The cutter goes back through its own cuts all the time, and a correct program must post. Thus each doubt about a cut makes the cut larger, the other way round from the shank and the holder:
   - the tip is a stack of 8 slices. The rapid has the slices inside the tip, less the tolerance that law (d) grants a leaning rapid. The cut has the slices round the tip. A ball that cuts is exact;
   - a piece of an arc or of a turn is larger by the most that the real tool stands off it;
   - each cut is larger by the gouge tolerance. A cusp that is thinner is no metal.
3. **The grid of the program ahead is read as the lowest of a cell and the eight round it.** The grid bounds each cell from above, so a line where two cuts meet stands there as a wall one cell wide. The first version read the cell alone, and it refused the correct program of `leaning_leave_9418::an_edge_after_two_cuts_that_only_meet_posts`.
4. **A turn that a machine can make either way round clears the tool at its two ends alone,** as in #9769. This is the one doubt that makes a cut smaller. A rapid through the middle of such a turn can be named when it is clear. *Dropped:* the two ways as cut, which hides metal that stands.
5. **A rapid that can not be read is named.** A long rapid is read in parts of 40 places, so that its length alone is no reason.
6. **Stale stamp `leaning-cut-rapid-cutter-10002`,** with the scope of #9056. Saved leaning operations are checked again one time. The span of #10017 changes verdicts in the same scope and in the same PR, so this stamp is for the two.

**Not seen.** Metal in the rapid that is thinner than a slice of the tip, or than half a step of a turn (0.25 mm at the far end of the flutes); the outer cell of what the program ahead left; a sliver between the lines of the lattice.

**Cost to change later.** Low: one module, one call in `crates/app/src/operation/rapid_stack.rs`, one stamp.

## #10017 - The span of a band on a line, and the pins of its proof

**Decided.** `cylinder_t_range` (`crates/sim/src/verify/rapid_stack_lean_sweep.rs`) cuts the half plane of each end cap to the strip of the line before it takes the hull with the cap. Three tests pin the margins that the proof of `Upright::sure` stands on: the half cell round an upright cut, the growth of the bands in a turn, and the exact sweep of a held rapid.

**Why.** The hull with a part past the strip holds places where no tool is on the line. The search then stopped short of the span, and a holder could go through metal at the end of its travel with no finding. The three margins were correct, but no test went red without them.

**Dropped.** A finer search over the hull that is too large. It costs more for each line and proves nothing.

**Cost to change later.** Low: one line of code.
