## #9219 - a blend fillet's level drop feeds through the corner it left

**Chosen.** When offset rings blend the corners, the fillets leave stock
in the corners. A level change can start over that stock. The generator
reads the stock at the start point and does this:
- The rapid stops at the plunge height over the stock that stands there,
  not over the previous floor. This holds for each feed start, not only
  for Auto.
- The descent (helix, ramp, arc or plunge) is planned again from over
  that stock.
- A feed goes straight down only when the tool is centre-cutting. That
  bite can be deeper than the stepdown: 9 mm at a stepdown of 3 mm in the
  job of the issue. The verifier names it (`PlungeTooDeep`, a warning)
  on an upright plane.
- A tool that is not centre-cutting gets the helix or the ramp from over
  the stock top, or the operation is refused by name.

A pocket with a "Do not touch" item reads the same stock.

**Why.** The reported move rapided from the hop (Z27) to Z18 at the
fillet point. The corner there still stood to the top, and the verifier
named the rapid. A feed in its place is a new cut, so the centre-cutting
law must see it. The verifier asks that law on an upright plane only
(#9159), so the generator asks it: then the frame of the plane does not
matter.

**Dropped.**
- To raise every blend plunge to the stock top. A usual load with
  blend already posts, and a column the cuts have cleared can still
  rapid.
- To use the core reading of `plunge_law` for this feed. It misses stock
  that is under the rim only, and the verifier counts that stock.
- To raise the stop that the later-rapid check reads. That throws
  away the fed plan and keeps the rapid.
- To cut the deep bite in steps of the stepdown. The bite is one column,
  and the warning names it.

**Not covered.** The corner that the fillet leaves is not cut: the cut
area is not the area with Blend turns off. Rest machining passes read no
blend stock. A plunge of one level with only the rim of a tool that is not
centre-cutting over stock is the same with Blend turns off; the verifier
holds it on an upright plane only (#9159).

**Cost to change later.** Low: `machining2d/blend_rest.rs`, its calls in
`ladder_links.rs` and `descent_dive.rs`, and the pins
`machining2d::pocket_blend_level` and `operations::blend_level_drop`.
