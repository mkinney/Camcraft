## #9272 - A first rapid on the top of the standing stock is held

**Decided.** The live first-traverse law holds a start that is at the top of the
stock that an earlier setup left standing, or less than 0.002 mm over it. The
finding is `FirstTraverseLow`, with words of its own: the start is "on" the top,
and the raise is a step of 0.01 mm over it.

**Why.** The first X/Y move goes over all of that stock at rapid. At the exact
height the tool slides on it. A posted number is rounded too: a program in inches
states 0.0001 in, so it can be 0.00127 mm under the height of the document. The
"equal" of the document is then "under" in the program. #9127 uses the same 0.002
for the setup probe.

**Details.**

- The same laws run a second time, on the standing stock alone and with the start
  0.002 lower. So the upright read, a 3+2 plane, a rotary kind and a table that
  turns the work all have the same step, and no law gets a new parameter.
- "Standing stock" is what `operation/standing_top.rs` reads. It includes the
  stock that a setup carries from the one before it.
- A start on the setup's own new block, or on a fixture, is judged as before: at
  the top it passes.
- Only the live law changes, as in #9164. No stamp changes, and a path that was
  generated before is held with no new generation.

**Considered and dropped.**

- The step for each stock and each fixture. It holds programs that start on the
  top of their own block, which is a choice of the user in one setup. The issue is
  about stock that the operation does not show.
- A larger step, for example 1 mm. It refuses a clearance that is clear.
- The top in the finding raised by the step, with the old words. The number would
  not be the height of the stock.

**Cost to change.** Small: one module, `operation/on_standing_top.rs`, one line in
`operation/first_traverse_live.rs`, and two constants in `verify/first_traverse.rs`.
