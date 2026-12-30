# docs/decisions - #9114: the entry rapids of a tilted 2D Contour read the stock's own top

## #9114 - Tilted 2D Contour: entry rapids into stock over Top Z, and the post is refused

**Changed after review 6552538081:** items 4 and 5 below are replaced by
items 10 to 12 at the end of this file. The rest stands.

**What was decided.** Nine choices, taken unattended while the issue was
worked (repro-first: the baseline readings are in the PR body).

1. The dive paths stop their rapid over the stock's own top at the
   contour's own sites, not in the shared dive: the graze at the
   lead-in's start (`graze`, `crates/motion/src/machining2d/
   contour_step.rs`) reads `contour_arc_lane::rapid_top` for the stop
   it hands to `feed_down_over`. This is the job's first entry rapid -
   the reported symptom - because the wall-side branch of the level
   walk pushes the Rapid and then grazes at the lead-in's start. The
   shared `feed_down_over` (`descent_dive.rs`) keeps the base law and
   the scalar material top: a first edit lifted the gate there, and
   the measurement showed it moved four suites that are not contours
   (dropped, with the reading, below). An upright frame keeps the
   material top it is given: the application finds the carried stock
   by the dive of that rapid (#1559).
2. `plunge_contour_auto` (`crates/motion/src/machining2d/axial_entry.rs`)
   reads `contour_arc_lane::rapid_top` for its stop too: the ring-to-ring
   closed-ring stops take the same law the arc entry has used since.
3. A row whose stock stands exactly the plunge height over Top Z (the rows
   that post today) changes its stop: it ended at the stock top, it now ends
   at the stock ceiling plus the plunge height, over the stock. The bite stays
   zero; the change is the PR body's record for Done-means item 2.
4. The tilted note (#104's "Top below stock") is read along the tool axis:
   a new `top_stock::note_frame` compares the frame's Top with the frame's
   stock cap (`lk.approach.stock_top`, the same read the entry rapids take),
   and it is called in the tilted arm of `generate.rs`'s `match &frame`. The
   upright arm's note pipeline (facet read, `carried_note`) is not run for a
   tilted frame at all - that is the issue's second point: the tilted row
   carried no note. The upright arm is untouched.
5. The app pin drops the world-Z stepdown assertion the #9058 probe gives.
   (Not right in the first version: "the stepdown law of the first cut stays
   pinned at the motion level". The motion probe leaves out the level at Top
   Z, which takes the carried stock in one cut.)
6. The `contour_band_start_stock.rs` workaround rows retire: their
   `all=false` (the first rapid of a tilted job is not read) existed for
   #9114 alone, and the fix removes it, so every rapid of every row is read
   from move 0.
7. The fresh band of `wall_ramp` (`crates/motion/src/machining2d/
   contour_wall_ramp.rs`) reads `contour_arc_lane::rapid_top` for its stop
   too, instead of `p.entry_top()`: a Ramp first band over stock is the
   same stop law at another site (measured on the #9114 baseline: the fresh
   band's rapid ended at Z 27 = Top + plunge inside the stock at Z 30).
   Upright keeps `entry_top()` byte for byte, because `rapid_top` returns
   `entry_top()` when `rapid_at_stock_cap` is false.
8. The app pin's rapid assertion is the issue's own law - a rapid does not
   END in stock (an endpoint read: `m.to.z < stock`, the bite is how far the
   end stands below the stock top) - and not a pass-through conviction. The
   verify law's own reads stay in the pin as its safety assertions: no
   `RapidInStock` warning, and the post is not refused. The probe's first
   draft convicted the ascending band-start retraction (the tilted ring's
   lift back to clearance, world move #111: Z 20.90 to Z 35.67): the
   repository's verify law (`crates/sim/src/verify/rapids.rs`) acquits it -
   its `surface_before` read is cut-aware, the kerf of the earlier ring cuts
   clears the footprint, and the measured fixed path runs with
   `warnings []` and a post that is not refused - while the probe's own
   heightmap under-clears that footprint and convicted a move the safety
   authority acquits.
9. The app pin's post assertion mounts the shipped A/B trunnion machine,
   states the pivot, and lifts the clearance over the posed-traverse sphere.
   The post reads the mounted machine: with none, it sees the default VMC,
   which states no tilting rotary, and the Fanuc dialect refuses every
   tilted move before it reaches the rapids - the pin must post on a machine
   that accepts the tilted moves at all. The only shipped machine with
   tool-tip control is the horizontal A/B (G550-style) machine, and it names
   the Fanuc post itself (#6542), so the same script that refuses the
   baseline's rapids posts the fixed path. A mounted machine that turns the
   work makes the setup state its WCS origin from the pivot (#5455, #6522,
   #3127): the test states `[0, 0, 0]`, the part centred on the origin. And
   the posed first-traverse law (#3084, #3100) then reads the work through
   every pose of the two work-turning rotaries: the far stock corner stands
   on the sphere of radius sqrt(2 * 45^2 + stock^2) about the pivot (70.36
   at stock Z30, 72.63 at Z35), and the first X/Y traverse - which the post
   runs at the clearance height while the rotaries stand at any pose - must
   ride over that sphere. The fixture's clearance was stock + 10, under the
   sphere, and the post was refused for the traverse: a machine-law reading,
   not the issue's rapids. The clearance is now stock + 45, over both rows.
   The stop law is unchanged by it: `stock_ceiling` reads
   `min(stock_top, clearance_z)`, and the stock tops (30, 35) stand under
   either clearance, so the rapid end - the pin's subject - is the same
   value at both clearances.

**Why.** (1) A tilted frame never carries: `LevelStock::carried` returns
`None` when the frame is not upright, so `material_top` stays empty and
`entry_top()` is the scalar Top Z - under a stock that is higher, the rapid
ends in uncut stock and verify refuses the post (`RapidInStock`). Threading a
carried top through the frame would re-open the upright carry law (#1559)
for a frame that must not carry; `stock_ceiling` is the law the codebase
already applies to the arc entry and the later-band leads
(`contour_band_start.rs`'s raised clone, #4131), so the dives now agree with
it. The wiring was already there: `stock_top_in_frame` sets the frame's cap
into `lk.approach.stock_top`, and `LevelStock::remaining`/`carried` are
upright-gated, so the cap survives to the generator in a tilted frame - the
dive simply never read it. (2) One stop law, read at the contour's sites
that stop a rapid over material in a tilted frame: the graze, the auto
plunge and the fresh band of a Ramp entry (decisions 1, 2 and 7). The
shared dive keeps the scalar top, because the measurement showed the
gate there moves the non-contour suites (dropped, with the reading,
below). (3) The stop law is one law: `stock_ceiling` raises the
entry top to `min(stock_top, clearance_z)`; a row at exactly Top + plunge had
been stopping at the stock top by arithmetic coincidence, not by law.
(4) The declared box stock has no facets (`stock_facets` is `None`), so the
upright note's facet read falls back to the part's own facets and never sees
the stock; and a world-Z top is not a tilted frame's top (#104's own comment
at the call site). The frame cap is the stock's own top for this operation,
read along the tool axis - the same value the fixed rapids stop over. It is
the maximum over the stock and part bounds projected through the frame, so
for a stock larger than the part it can read higher than the stock directly
over the part's footprint; the note is advisory and the issue names the
upright case's note. (5) The #9058 probe measures per-cell penetration
against the world stock top; in a tilted frame the bottom-level ring leaves
the box under its bottom face (measured: world Z -4.38 on the B 10
fixture), so a blanket "first cut <= stepdown" assertion on the world path
measures a fixture artifact, not the reported behaviour. Repro-first: a pin
must assert the reported behaviour. The motion level pins the stop law
exactly (`contour_band_arc_lane.rs`) and the stepdown law of the tilted
Plunge row (the existing test in the same file). (7) One stop law, read at
the contour's sites: the fresh band of a Ramp entry is that site for the
Ramp rows, and the issue's repro table names Ramp too.
The !fresh bands of `wall_ramp` (the later-band lift, `lifted_from`) were
measured and left unchanged: their stop can also read under a stock on
later bands, but the probe of the failing rows masks it (an earlier feed at
the same station already lowered the cell top), it is outside the rows the
issue names, and changing it would move rows that pass today. It is
recorded here as a measured observation, not a fix. (8) The issue's Done
means names an endpoint property - "the rapid ends at or over the stock".
The ascending retraction is legitimate and necessary: a lift from under
stock cannot avoid traversing the stock region, and traversing at cut
level instead would be a lateral rapid in stock, which the law convicts.
The probe's pass-through draft measured that traverse against a heightmap
that never saw the earlier cuts' kerf, so it convicted what the cut-aware
law acquits (measured: `stock Z30 warnings []`, the post not refused). The
pin keeps the law's own reads as its safety assertions, so nothing is
weakened: the endpoint pin catches the reported defect (on the baseline the
entry rapid ends 7.637 mm under stock Z 30, at world Z 22.36, move #745),
and the warning and
post assertions catch any rapid the law does convict. (9) The refusal chain
of the fixture proves each step: with no machine the script refuses the
tilted move ("tilted move on a machine without a tilting rotary"); without
the pivot statement the post is refused ("rotary pivot not stated"); with
the stock + 10 clearance the posed law refuses the traverse under the
sphere at 70.36. Each refusal was answered by the next statement, and the
final fixture posts the fixed path. The sphere is a true law, not an
artifact: a user who runs this tilted operation on a two-rotary trunnion
machine faces the same traverse requirement, so the fixture satisfies it.

**What was considered and dropped.** Lifting the stop gate in the
shared `feed_down_over` for every dive (dropped after measurement: the
quick gate came back red on four steps that are not contours - the
no-stock plunge run of #9441, the area controls, the drill prior of
#9001 and the catalog multiaxis index; with the shared edit reverted
all four were green and the catalog goldens restored byte for byte, so
the lift moved to the contour's own sites, where the pin and the
entry_links suite measure it); passing `material_top` into the tilted
frame (dropped: the frame must not carry, #1559 is upright-only); reading
the stock per region in the frame for the note (dropped: a regional frame
read is a larger change than the issue asks, and the cap is the read the
operation's own rapids use); keeping the world-Z feed assertion in the app
pin (dropped: it asserts the artifact); putting the note branch in the
upright arm's call site (dropped after measurement: `match &frame`'s `None`
arm cannot run with `rapid_at_stock_cap` true - frame `None` sets the flag
false - so the branch was dead code there; the tilted `Some(f)` arm holds
it); leaving the `contour_band_start_stock` workaround rows at `all=false`
(dropped: their comment names #9114 as the reason, and the fix removes it);
extending the stop law to the !fresh bands of `wall_ramp` (dropped for this
issue: measured, masked by the probe, outside the issue's rows, and it
would move rows that pass today - recorded above as an observation); fixing
the emitter so the band-start retraction does not traverse the stock region
(dropped: an ascending lift from under stock cannot avoid the traverse, and
traversing at cut level would be convicted as lateral travel in stock);
keeping the probe's pass-through rapid pin (dropped: it is stricter than
the issue's law and the verify law, and it convicted the ascending
retraction that the law acquits); mounting no machine and asserting the
post refusal does not name the issue's rapid (dropped: the post is still
refused, for a machine-configuration reason, and the pin's claim weakens
from "the post is not refused" to "the post is refused for another reason");
dodging the posed law with another machine or post combination (dropped:
the only shipped machine with tool-tip control is the A/B trunnion, and
the sphere is the machine's true law - dodging it would prove less);
shrinking the stock so the sphere falls under stock + 10 (dropped: the
stock must surround the part, and a smaller stock changes the issue's own
geometry).

**What it would cost to change later.** (1) Three reads at the contour
sites: the graze, `plunge_contour_auto` and the fresh band of
`wall_ramp` each read `contour_arc_lane::rapid_top`, which is
`entry_top()` in an upright frame; a revert removes the three reads and
the old stops come back with them. The shared `feed_down_over` is
untouched, so no other operation's dives move with the decision. (2) One call site in `plunge_contour_auto`. (3) The stop of
the row-1-type rows moves up by the plunge height; a revert restores the old
stop and the post refusal comes back with it. (4) `note_frame` is additive;
the call in the tilted arm is a four-line gate. (5) The dropped assertion is
test-only; restoring it needs a frame-aware probe, which the motion level
already is. (6) Restoring the workaround rows is three `false` values and
the comment line. (7) Two reads in the fresh band of `wall_ramp`; an
upright revert is the same `rapid_top` gate the other sites carry, and the
!fresh bands keep today's law whatever that decision is. (8) The rapid pin
is one endpoint read in the probe; restoring a pass-through pin needs a
cut-aware heightmap - the law's Rest - which the motion-level stop pins
already cover. (9) The fixture chain is three statements and one clearance
value in the test file; a revert to the machine-less pin restores the
refusal-text assertion and loses the proof that the post is not refused.

## After review 6552538081

**What was decided.**

10. **The tilted note gives the depth of the first cut.** The first level is at
    Top Z and takes all the stock over it, as in the upright case. The plunge
    depth law (#3679) is silent in a tilted plane, and `RapidInStock` held
    these jobs before by accident. So the job would post a first cut far over
    the stepdown with no number. The note now says at which height the first
    cut runs and how much stock it can engage
    (`top_stock/frame_note.rs`).
11. **The note reads the stock where the tool goes**, on the stock's own facets
    in the plane's frame, not the highest corner of the box. For a 2D Contour
    that is the band beside the wall and the sweep of the leads
    (`contour_travel::reach`). A job with no stock over Top there gets no note.
    Only a stock that cannot be read gives its highest corner, which is never
    too low. The text no longer says that rapids may enter the stock.
12. **A scoped salt** (`stamp_9114.rs`): each 2D Contour with a tilt that was
    saved before reads Stale one time. Other kinds keep their stamp, because
    their paths did not change. They get the new note when they are generated
    again.

**What was dropped.** The finding `PlungeTooDeep` in a tilted plane: it needs
the law to read a descent along the tool axis against the stock in that frame.
With the corner cap as the stock top it would report too much, and #3679 made
it silent there on purpose. The note is the smaller of the two repairs that the
review names. A cut of the first level in steps was dropped too: the upright
case does not do it.

**Known limits.** The cuts of the operations ahead are not read in a tilted
plane, so after a Face the note can name stock that is gone. The text says
that it reads the stock without the cuts ahead. The depth is an upper bound.

**What it would cost to change later.** The note is one function and one call.
Without the salt, an old path keeps its low rapid until the next Generate, and
its post stays held by `RapidInStock`.
