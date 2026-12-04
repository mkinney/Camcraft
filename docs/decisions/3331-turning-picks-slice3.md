## #3331 - Turning start and exit points, slice 3: the blade kinds

**Decided.** Groove Rough and Groove Finish take a start and an exit pick.
The capability is `PickCapability::Meridian`, as for the nose kinds. Each
arm calls a new law, `turning::with_blade_picks`
(`crates/motion/src/turning/start_exit_blade.rs`), after its kernel. The
law reads:

- Groove Rough: the blade width, its `stock_to_leave`, the kind's tolerance.
- Groove Finish: the blade width, no stock to leave, the kind's tolerance.

The blade law has these tests, each refused by name:

- The pick is in air: outside the bar radius, or past the free end of the
  bar by half the blade width.
- The rapid to and from the pick does not cross that bar.
- The feed between the pick and the cut is tested as a band: all stations
  that the blade covers on the move, grown by half the width on each side.
  The part in that band, with the stock to leave, stays under the tip.
  Thus the two side faces of the blade are tested against the groove walls.
- That feed comes down onto the cut (and leaves it) along the length of
  the blade: the pick stands outward of the cut by a climb of about 6
  degrees or more. The blade is not dragged sideways along a floor.

**Why.** The nose law of slice 1 tests one circle at the middle of the tool.
A blade has a width, so a slanted move can take a side face through a
groove wall while the middle stays clear. The band test is the same boxcar
reading that the groove verdict uses (`revolve::span_max`), so the pick law
and the verdict agree. The shared `Bar` of slice 1 gets one constructor
(`Bar::grown`) with the growth in radius and in station given apart, and
its refusal names the growth.

**Dropped.**

- A pick on a blade path with an arc: refused by name. The band test
  reads straight moves only.
- Moving a bad pick to the nearest legal place: refused instead, as each
  pick law does.
- Part, Form Turning and Boring Turning keep the "owed" row (`PICK_OWED`).
  Part has the parting law; Form Turning has a form profile; Boring Turning
  approaches from inside the bore. Each needs its own law (later slices).

**Cost to change.** Small. Each arm has one call; the capability is one
row in `KindInfo::pick`; the law is one file.

## #3331 - slice 3 rework after the safety review of #5310

**Decided.** Three changes to the blade law, each with a pinning test:

- **The stock beside the groove.** The band test now also reads the bar.
  The groove window is the stretch of stations that the path's own feeds
  cover with the blade. Where the band of a pick's feed leaves that window
  below the bar's free end, the bar's radius must stay under the tip. If
  not, the pick is refused by name ("takes the side of the blade through
  the stock beside the groove"). Pin:
  `a_side_pick_on_a_bar_over_the_part_is_refused_by_name`.
- **A gap at the bar.** The bar is grown by the tolerance in radius and by
  half the width plus the tolerance past its free end. A pick on the bar's
  radius is no longer in air. Pin: `a_pick_on_the_bar_radius_is_refused_by_name`.
- **The far side of the axis.** A pick at X below zero is refused by name.
  It is not folded onto the near side. Pin:
  `a_pick_on_the_far_side_of_the_axis_is_refused_by_name`.

Start and exit picks go through the same checks (one `place` closure, one
band test).

**Why.** Option 1 of the review ("test the stock in the band") was taken
over option 2 ("hold the band to the window"). Option 2 would refuse a
slanted feed that leaves the window over a free end or over a bar that is
already under the tip; option 1 refuses only where stock stands. The bar
is read at its full radius (the largest radius of the part and the stock):
this is the stricter reading for a stock that is not a plain cylinder.
Without a stock the part is the bar, as for the rest of the law. The gap
is the kind's tolerance, the least gap that the review asked for.

**Dropped.**

- The stock's own silhouette in the band (a closer reading of a stepped
  stock): it adds a second silhouette that can fail on a stock mesh, and
  the full radius is safe.
- Refusal of a pick off the (Z, X) plane (Y not zero): the frame of a
  turned part need not lie along world X, so only the sign of X is read.
- The existing test of a 0.4 mm blade law on the 2 mm blade's path now
  takes the 0.4 mm blade's own path: on the 2 mm path, the thin blade's
  side would pass uncut stock beside the window, and the law now refuses
  that (pinned in the same test).
