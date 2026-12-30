## #9337 - The R plane law credits a hole the program ahead opened to the tool width

**Decided (2026-12-29), corrected on the review of #9850 (2026-12-29).** A
dive whose whole tool disc lies inside a hole that the setup's earlier
program already opened is no longer refused by the R plane law. Where
every drill of the program ahead reached the R plane Z at the cycle
centre with an open radius at least the tool's body radius, the read is
lowered to the hole's **true full-width floor** - `tip + body * cot` for
a point, the tip for a flat - before `r_plane_clear` reads it
(`r_plane_open` in `crates/app/src/operation/drill_top.rs`, reading
`drilled_floor` in `bore_ahead.rs`). The credited read goes to the R
plane law **alone**: the entry, flute and holder laws keep the grid's
read.

**Why.** The prior grid pads the read disc by half a cell diagonal
(`PriorRead::surface`). A pad-ring cell whose centre falls outside the
previous hole but inside the tool disc reads the uncut stock top (Z 30
in the fixture), so the law refused the dive "R plane Z 12.000 is below
the stock top Z 30.000 over the hole" even though the whole disc lay
inside the open hole. The refusal also moved with the peck grid phase
(`deep`), which a cell-aligned reading cannot avoid. A drill that
reached the R plane Z at the centre with an open radius at least the
body radius cut the whole disc above that Z: the refused read was a
cell the tool's own earlier pass had already cut. The carrying
condition reads the hole's radius less the offset of the cycle's
centre from the hole's axis, inside the window where the two discs
overlap (`drilled_floor`): a centre 0.01 mm away is not the hole's
credit (#9850's third point), and a wider hole slightly off-centre
still carries the tool.

**The four points of #9850's review, as decided (unattended, per
Autonomous always):**

1. *The rows show the post.* `a_dive_into_a_hole_open_to_the_tool_width_posts`
   now asserts per row: no `Warning::RapidInStock`, the post gate
   (`posting::post_setup_unwritten`) open, and no false R plane note -
   with a `println!` per row, so a run records each row's state. The
   run on `main` at the recorded baseline sha is the record of which
   rows were red before the fix (in the PR body).
2. *No `unwrap()` in `r_plane_open`.* The function reads with a `match`
   and explicit guards; a missing prior is `None`, never a panic.
3. *The limits of the credit stay refused* (`the_limits_of_the_credit_stay_refused`):
   a hole narrower than the tool (5.9 mm under a 6 mm drill), a first
   hole that stops over the R plane (floor Z 15 against R plane Z 12),
   a pointed drill whose full width does not reach it (floor Z 11: at
   Z 12 the hole is 1.66 mm wide against the 6 mm disc), a centre
   0.01 mm away (not the same hole; the disc overhangs), and a pattern
   folder with one copy without a first hole (the second place stands
   in virgin stock). The refusal mechanism: where a hole of the program
   ahead stands under the tool disc (`hole_ahead`, the two discs
   overlap) but does not carry it, the row is refused **by the R plane
   law itself** - `r_plane_open` returns the error (a `GenError` whose
   text starts `R plane Z ...`), and no read reaches `r_plane_clear`.
   In a pattern folder, every place must show its own carrying hole
   (#9212): a place list with no hole in the window, or none readable,
   refuses the row too. Where no hole stands anywhere in the program
   ahead, nothing is invented and the grid's read stands; a drill far
   from the disc says nothing about it.

   The first design of #9850 returned `None` (no read credited) for a
   present-but-not-carrying hole. A probe run on the limits fixture
   proved that this did not refuse: `r_plane_open` returned `None` on
   both reach attempts of every limit row, yet all five rows posted.
   The laundering path is `r_plane_clear`'s part branch: with `None` as
   the read, it takes the hole's own mouth (entry Z 12) as the material
   top, and at the rim the stock facets do not reach the read disc (the
   rim chord sags below the 0.05 mm sliver the disc overlaps, so the
   stock side reads `None` or below the mouth) - the branch returned
   `Ok` at the mouth. A refusal that is a missing read cannot survive
   that branch; the refusal is now the law's own error, returned before
   any read is built. The baseline run on `main` at `49f7cc4c57` showed
   all five rows **posting** there as well: at the rim the read disc
   lies mostly in air outside the round stock, so the grid's read there
   is at or below the R plane and the row passes - the air hides the
   uncut ring the wider tool would cross. The credit is **the round
   stock's**: it fires only when the stock is a `StockShape::Cylinder`
   (`round_stock`, read in `job.rs`); a box or model stock keeps the
   grid's read, because the grid is the only sound floor for a shape it
   does not model.
4. *The note about the R plane tells the true floor.* The credited read
   is the floor, so `r_plane_clear` returns the floor and the #5613
   note fires only when the R plane truly sits on it
   (`the_r_plane_note_tells_the_true_floor`: a flat-bottom first hole
   to Z 10 under an R plane of Z 10 posts with the note naming Z 10.000).
   The first design credited `min(pb, r_z)`, which made the note fire
   on every credited row and name the R plane as the top - a false
   alarm; the floor corrects it.

**Considered and dropped.**

- *The 0.10 mm `BORE_MARGIN` of the open-bore credit (#7454).* Dropped:
  the rapid crosses the whole disc, so the hole must cover it. A drill
  of the same diameter covers exactly (a 6 mm hole under a 6 mm tool
  gives open radius 3.0 = the body radius); `Z_SLACK` (1e-6) carries
  the equality. A margin would pass a hole slightly narrower than the
  rapid it feeds.
- *Keeping a prior read at or below `r_z + TOL` uncredited.* Dropped
  on the second correction of #9850: the first design passed such a
  read through, and on the rim fixture the grid's read at the five
  limit rows is at or below the R plane (the air outside the round
  stock hides the uncut ring), so the limits test posted all five rows
  instead of refusing them. The round stock now always runs the credit
  check: a carrying hole lowers the read to its proved floor, a
  present-but-not-carrying hole refuses the row, and no hole keeps the
  grid's read - which is the pass-through for every row the credit does
  not name.
- *The credited read reaching the entry, flute and holder laws too.*
  Dropped (#9850): those laws read the material that stands, and the
  grid's read is their sound floor; the credit is the R plane law's,
  where the hole's floor is the truth. Loosening the flute law on a
  credited read would let a dive deeper than its flute post.
- *The credit on a lathe's prior.* Dropped (#1631): a revolved read is
  the meridian, this credit is the mill's XY. Where the grid could not
  be read at the disc (`None`), the credit still stands on the hole's
  own proved floor - the floor comes from the drills' moves, not from
  the grid - and with no hole nothing is invented.
- *A change to the band law (#842).* Not needed: the holder band face
  stands `bottom_z + flute + shank` above the tip (at least Z 72 in
  the fixture against the stock top Z 30), so the band law never fires
  there. A wider holder over a narrower hole is a genuine refusal, and
  the credit must not paper over it.
- *Part-source operations.* Out of scope, not fixed: `r_plane_clear`
  lowers only the stock side by the prior, never a part facet that
  stands above the R plane. This issue's fixture is stock-source (#7436:
  a stock source comes as stock with no part). A part-side gap would
  need its own issue with its own repro.

**Cost to change later.** The credit is one private function in
`drill_top.rs` plus `drilled_floor` in `bore_ahead.rs`; removing either
restores the refusal. The `round_stock` flag rides `GenJob` from
`job.rs`; dropping it widens the credit to every stock shape, which
the grid cannot prove sound.

## #9850 gate re-run - the refusal fires only where the rapid crosses material

**Fixed (2026-12-29), found by the quick gate of the first design.** The
first design's refusal fired for every present-but-not-carrying hole, at
every R plane. Its quick gate was red on one test:
`f0_thread_entry::a_tap_after_a_shallow_drill_in_a_lying_bar_is_refused`
(`crates/app/tests/thread_entry.rs`) - an M8 tap (disc radius 4) over a
shallow tap-drill hole (radius 3.4) in a lying D40 bar, R plane Z 20 =
the bar top. The credit's refusal replaced the tap's own pilot law
("not drilled yet ... above the tap's lowest point",
`crates/app/src/operation/tap_entry.rs`), and its message named Z 20.000
- the value the test's #8212 guard keeps out of the refusal. Both are
refusals, but the pinned diagnostic changed: the tap law owns the pilot
sufficiency of a tap, and at R = the material top the rapid stops on the
surface - it crosses no stock.

**The fix.** `r_plane_open` takes `crosses: bool`, proved at the call
site (`drill_reach.rs`): the raw material top over the tool disc -
`top_over(part, stock, ..., None)`, the facets as they stand, before the
prior - disproves the crossing when it stands at or below the R plane
(`r_z >= t - TOL`, the same tolerance `r_plane_clear` passes at), for
then the rapid stops on the surface and the cycle's own laws judge the
hole. Where the top cannot be read - the rim, air around the disc, the
stock facets do not reach the read disc - the refusal stands: the safe
side of the Prime Directive, and the grid's read there is exactly the
read that cannot be trusted. Both refusals (the hole that does not
carry, the folder place without a hole) take the gate; the credit itself
is unchanged.

**Why the gate is the raw top and not the grid's read.** The grid read
(`prior`) cannot prove the absence of a crossing: at the rim it reads air
at or below the R plane while the uncut ring stands at Z 30 (the
laundering path of point 3 above), and the five limit rows refuse with
the grid read at or below the R plane. The facet read proves the top
only where the facets reach the disc - an interior hole - which is
exactly where the tap fixture stands and the rim rows do not. The gate
is pinned from both sides by existing tests: the fixture (interior, R =
top: the refusal must step aside) and the five limit rows (rim: the
refusal must stand); dropping or inverting the gate turns one of them
red.

**Considered and dropped.**

- *Excluding the tap cycle kinds from the credit.* Dropped: a tap with
  the R plane under the stock top has a real rapid crossing (its disc
  rim sweeps the uncut annulus), and dropping the credit for taps would
  refuse it with the grid's padded read - the false refusal #9337 fixes.
- *Gating the refusal on the grid's read (`r_z >= prior`).* Dropped: the
  limit rows sit at the rim, where the grid read is at or below the R
  plane (point 3) - that gate would let all five rows post.
- *Moving the tap pilot law ahead of the R plane law.* Dropped: the tap
  law reads the stock the program ahead leaves with its own read, and
  the law order is the generation order; the crossing proof keeps the R
  plane law out of the tap's business exactly where it is wrong.
- *A new pinning test for the gate.* Not needed: the fixture and the
  limit rows pin both sides of it, and both mutations (gate removed,
  gate inverted) turn one of them red.

**Cost to change later.** `crosses` is one parameter of `r_plane_open`
and three lines at the call site; dropping the parameter restores the
unconditional refusal.

## #9850 rework after the review - exact crossing proofs on the upright round, and the folder's true floor

**Fixed (2026-12-29), per the review of head `3c0b4865c3` (four blockers,
one should-fix, two nits) and the author's own three gaps (comment
8200977615).** The credit's crossing gate moved from the mesh's facet
normals to the stock's exact geometry, the folder credit got its true
gate, and the module split keeps the 400-line law.

**The round stock is exact and upright-only (blocker 1).** `round_stock`
is no longer a flag on any `StockShape::Cylinder`: `job.rs` reads the
stock entity's placement (`transform_of`) and shape (`stock_def_of`) and
builds a `RoundCyl` (`drill_r_plane.rs`) - its XY centre and true radius -
only when the cylinder stands upright (its local Z axis rotated by the
placement parallel to the setup Z). A bar lying on its side is not an
upright rim-hole round: the credit and the exact proofs are the upright
round's, and a lying stock keeps the grid's read, as a box does. Pins:
`the_lying_bar_keeps_the_grid_read` (P2a P2c P2d - the review's lying
rows, which the unqualified flag had refused).

**The three exact proofs (blocker 1), in `drill_r_plane.rs`.** The
mesh-wall test (`disc_inside_round`) is replaced by analytic geometry on
the exact cylinder, cheapest first (`disc_clears_round`):

- (b) `disc_outside_round`: the whole tool disc stands at or beyond the
  wall (`wall_dist(q) >= body - TOL`) - no stock stands under the disc,
  the rapid travels in air outside the round. Pins: P4c2 (the disc
  wholly in air outside the cylinder) and the new sixth limit row (a rim
  sliver: the disc's centre stands outside the round but the disc
  straddles the wall, and the uncut ring over it keeps metal over R -
  the row posts if the whole-disc reading is loosened to the centre
  alone).
- (c) `read_at_or_under` on the disc-local read `pb`, ungated: the
  prior grid's padded read under the disc stands at or under R. The
  padded read is the highest material over the disc
  (`PriorRead::surface`), the over-estimate of the material under it
  (`drill_prior`'s own law), so a read at or under R proves the rapid's
  descent meets nothing over R there. No insideness clause: the folder
  grid's final cell is `min(base-after-retain, highest-across-copies)`
  and the per-copy grids are computed before the retain, so they hold
  every cutting op; if any copy stands raw at the disc, `highest` keeps
  the raw read and the min keeps it, so `pb` reads at or under R only
  when every copy cut to at or under R under the disc. A posed cut can
  never make `pb` read low: the column engine refuses posed moves
  before they enter any grid (`POSED_REFUSAL`, `check_ops`). Pins: P1f
  (the disc at X 46.8, where the head's mesh-chord reading - the 32-gon
  apothem - had rejected it) and P1g (the folder row, below).
- (a) `grid_peak_under`: every finite cell of the prior grid stands at
  or below R - nothing stands over R anywhere, the rim included (the
  grid over-estimates the stock, `drill_prior`'s own law). Pin: P1a (a
  Face below R clears the rim row; the folder row's whole-grid scan is
  defeated by its far over-estimate strip and clears via (c), below).

`nothing_stands_over` (the mesh roof) stays: it is the proof for a
stock with no prior grid (a stock-source drill, #7436).

**The (c) parenthetical, corrected by measurement.** The review's (c)
read "if the tool disc lies inside the exact cylinder (or where `pb`
covers every point of the disc intersecting the cylinder) and
`pb <= r_z + TOL`". This file first recorded that the parenthetical was
vacuous as stated, and that read substantively it would clear the
crossing at the pattern-folder limit row 5 (`pb` = 0 over a 10 mm
through hole), suppress the #9212 folded refusal and break the
review's own "limits stay refused" table - so the implemented condition
was the disc-inside clause alone, recorded as the one deviation from
the review's wording. **The `pb` = 0 reading was wrong; the P1g fix
section below measured the rows.** With the insideness gate removed
(the ungated disc-local read), the suite measures at row 5: the refusal
is the #9212 folder law ("stands over place 2 ... which shows no
hole"), emitted with `verify_prior.get() -> None` - its raw-path
refusal is final (`None => return Err(raw)` in the retry block), so no
prior-grid `pb` is ever read at row 5 and no `pb` = 0 reading exists in
the suite. Rows 1, 4 and 6 measure `pb` = 30.0, row 2 measures 16.95,
row 3 measures 12.95 - all over R 12 - and the ungated proof fires at
no limits row; all six stay refused. The deviation is withdrawn: the
implementation follows the review's wording (the disc-local `pb` at or
under R, no insideness clause), its soundness is the grid-law argument
in (c) above, and the measurement above is its evidence.

**NIT 7 applied.** `read_at_or_under` follows `cut_by`'s convention:
the #9103 air sentinel `NEG_INFINITY` reads "no material here" and
stands under every R; a NaN or +inf reads unknown and blocks. The
insideness gate used to make the sentinel unreachable at (c); under the
ungated read it is reachable as a contributing cell where the disc
straddles the wall, and the convention stays sound: the read is the
highest material over the padded disc (`PriorRead::surface`), so an air
cell contributes nothing to the max, and the sentinel can clear (c)
only when every covered cell is air or at or under R - no material
stands over R under the disc. The rim sliver row pins it: its disc
straddles the wall and measures `pb` = 30.0 (the raw ring over the
disc wins the max), and the row stays refused.

**The folder credit gate (blocker 2).** `r_plane_open` tracks
`all_covered` across `drills.each()`: `floor` starts at
`NEG_INFINITY` and takes `floor.max(f)` on each covered place, and the
credit returns only when `all_covered && floor.is_finite()` - else the
grid's read stands. One place without a carrying hole now blocks the
credit for the whole row, instead of one covered place's floor being
credited for the whole folder (the #9212 folder law judges the row's
refusals, not the credit). Pins: P3b P3c
(`the_folder_note_names_the_true_floor_for_every_place` - the note names
the grid's true floor, Z 10.000 and Z 20.000, not one place's hole
floor). NIT 6 applied with it: the folder refusal names `place {i + 1}`
(1-based, beside the 1-based `copy N`).

**The module split (blocker 3).** `drill_reach.rs` (566 lines) keeps
the axial laws; the crossing proofs moved to `drill_r_plane.rs` and the
cross holes' holder sweep (`band_r`, `cross_holder`,
`cross_holder_excess`, `Swept`, `band_clear`) to `drill_holder.rs` -
pure code motion, the same law, the same readings, the same words,
re-exported so callers and tests are unchanged. `drill_reach.rs` is
360 lines, under the 400-line law. The test file's growth (the review's
soft note on its 632 lines) was kept in one file: the helpers stay
compact and the rows are data; a split would move fixtures without
shortening the law.

**The gaps of comment 8200977615, as settled.**

1. *Gap 1 (the probe rim row pins nothing) - withdrawn.* The review's
   mutation M4 disproves it: the 32-gon sagitta at `spot(0.05)` makes
   `top_over` return `None`, so the row does pin `nothing_stands_over`
   at runtime. Under the new proofs the row also clears via (a) (peak 30
   at or under R 32), so bypassing `nothing_stands_over` no longer
   turns it red: the row's runtime pin moves to `grid_peak_under`, and
   `nothing_stands_over` stays for the gridless stock-source drill. No
   row is reshaped for it.
2. *Gap 2 (the folder row is not the probe's folder job) - fixed.*
   Probe row 4 now starts the cycle at X-20 (over the pilot) with
   spacing 30, so the folder's places are X-20 and X10 as its name
   says: the base place carries its hole, the copy does not.
3. *Gap 3 (the decision file has no entry for the new rule) - this
   section is the entry.*

**Pin status, honestly (M3, M4).** The old `disc_inside_round` was not
runtime-pinned (M3: bypassing it left all 5 PR tests green) while it
caused P1a and P2a. The exact proofs are pinned from both sides: P1a
P1f P1g P4c2 (the upright rows), P2a P2c P2d (the lying rows: `None`
keeps the grid's read), and the sixth limit row (the sliver: no proof
clears a rim sliver with uncut material).

**Cost to change later.** The proofs are one module (`drill_r_plane.rs`)
behind one call (`disc_clears_round` at the crossing site); returning
the mesh-wall test restores the old refusals. The `all_covered` gate is
two lines in `r_plane_open`; dropping it credits one covered place's
floor for the whole folder again.

## The P1g fix - the ungated disc-local read, measured (2026-12-30)

**The failure at head `3c0b4865c3`.** P1g
(`the_upright_rim_holes_post_what_main_posts` - the upright rim holes
over a Face below R, in a pattern folder) was falsely refused: "R plane
Z 12.000 stands over place 1 of the pattern folder, which shows no
hole" (#9212), wrapped by the copy gap. The whole-grid proof (a) could
not clear it, and the grid's far strip defeats it by law: the folder
grid's final cell is `min(base-after-retain, highest-across-copies)`
(`at_each_copy`); the base reads 30 because the retain (`copies.rs`)
drops the upright Face cut (it cuts, it lacks at place 2, `first_posed`
is None - the retain keeps posed cuts and drops the upright cuts that
lack), and `highest` keeps the moved-Face 30 strip where no copy's Face
reaches. Peak 30 over the whole grid, `on_grid` false, `crosses` true,
the folder refusal fires. The disc itself is cut to Z 10 by both
copies' Faces (`highest` at the disc reads 10 in both): the refusal was
a false positive of the grid's far over-estimate strip.

**The fix.** `disc_inside_round_exact` removed; proof (c) is now the
ungated disc-local read: after (b) (the whole disc outside), a finite
`pb` at or under R clears the crossing, then (a) the whole-grid scan.
No expectation, golden or refusal text changed; the suite runs whole.

**The measurement.** `RIM_DIAG=1 cargo test -p camcraft-app --test
drill_prior`: 497 passed, 0 failed. P1g: `pb` = `Some(10.0)` at the rim
disc (q 5.190, 52.695), `on_grid` true via (c), `crosses` false, the op
posts. The six limits rows, all refused: row 5 by the #9212 folder law
with no prior grid (`verify_prior.get() -> None`; the raw refusal is
final, no `pb` is read at the row), rows 1, 4 and 6 `pb` = 30.0, row 2
16.95, row 3 12.95 - the ungated proof fires at no row that must
refuse. The rim sliver row measures `pb` = 30.0: the uncut ring over
the straddling disc keeps the read raw, as its name says.

**Why the ungated read is sound (the argument in one place).** `pb` is
the highest material over the padded disc, so it over-estimates. It
reads at or under R only when every copy's per-copy grid (computed
before the retain, so it holds every cutting op) shows at or under R
under the disc: the final cell is the min of the base-after-retain and
the element-wise max across copies, so a raw copy keeps the raw read
under the disc and the proof does not fire. A posed cut can never hide
material in `pb`: the column engine refuses posed moves before they
enter any grid (`POSED_REFUSAL` at `check_ops` and the simulate paths).
NaN blocks (the safe side); the #9103 air sentinel reads "no material"
(NIT 7's convention, reachable now and sound by the max).

**The diagnostics.** The `RIM_DIAG` prints that gave these measurements
are removed from the source. They changed no reading.

## The frame of the round (2026-12-30)

**The failure at head `4adfc2ba01`.** The round of the credit stayed at
the place where its own setup put it. A WCS yaw turns the mesh, the holes
and the grid about the work offset, and a carried stock moves with its
setup. The round did neither. Two results: a drill in open air was
refused, and a drill on the uncut rim was taken for one in air. The check
of the finished path (`RapidInStock`) still held the second one.

**The rule.** The round is read in the frame in which the operation is
generated, or it is not read.

- `RoundCyl::of_setup` moves a carried round as `effective_stock_facets`
  moves its mesh, and only then asks if it stands upright.
- `RoundCyl::moved` takes the round into the frame of a WCS yaw, beside the
  carried dive cover in `generate.rs`.
- `job.rs` gives no round on a tilted plane, for declared stock past a
  carried grid, or where the carried stock is judged as its box. The grid's
  read stands there, as for a box.
- A lean is read from the XY part of the axis (`LEAN`). The Z part hides
  it: 0.05 degrees changes Z by 4e-7 and moves the top of 30 mm by 0.026 mm.

**A pattern folder.** Proof (b), the disc outside the round, reads the
first place only. In a folder it is not used. The grid's read over the disc
has the highest stock of all places, so a folder that is all in air still
posts. Dropped: a check of the round at each place. It needs the placement
of each copy in the law. The cost of the choice: a folder in air whose
padded disc touches the rim is refused.

**Unknown cells.** A +inf cell blocks the whole-grid proof, as a NaN does.
A round with a centre that is not finite is no round.

**Known limit, not changed.** Where a disc stands in the gap between a chord
of the mesh and the true rim, no facet of the stock is over it. A low part
under R there reads as the raw top (`on_raw`), and this law does not refuse.
The check of the finished path holds it (`RapidInStock` and `Gouge`).

**Pins.** `rim_hole_frames_9850.rs`: the yaw, the carried setup and the
folder, each with rows in air and rows on the rim. `drill_r_plane_tests.rs`:
the lean, the numbers that are not finite, the folder gate. P3c now has its
hole at place 1, so it is red when the `all_covered` gate is removed.
