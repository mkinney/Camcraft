+++
title = "Feeds and speeds"
description = "Surface speed, chip load, engagement and chip thinning, and where CamCraft stores and limits them."
weight = 1
+++

Feeds and speeds are two numbers: how fast the tool spins, and how fast it
moves. They decide whether a cut is fast and clean, and whether the tool, the
part and the machine survive it.

## The principles

**Surface speed** is how fast the cutting edge travels through the material at
the tool's outer diameter. It depends on the work material and the tool
material, not on the tool size. **Chip load** (feed per tooth, `fz`) is how
much material each flute takes per revolution. With too little chip load, the
edge rubs instead of cutting, and it wears. Too much chip load overloads the
edge.

Two formulas turn them into machine settings:

- spindle speed: `n = Vc x 1000 / (pi x D)`, with `Vc` in m/min, `D` in mm and
  `n` in rpm (in inch units, `n = Vc x 12 / (pi x D)` with `Vc` in feet per
  minute and `D` in inches);
- feed rate: `vf = fz x z x n`, with `z` the number of flutes.

**Engagement.** Radial engagement (`ae`, the stepover) is how much of the tool
diameter is in the material sideways. Axial engagement (`ap`, the stepdown) is
how deep the cut is along the tool axis. The usual way to use the full flute
length is a large axial depth with a small radial engagement.

**Chip thinning.** When the radial engagement is less than half the diameter,
each flute leaves the material before it has taken a full-thickness chip. The
real chip is thinner than `fz`. For a square-shouldered cut the ratio is `2 x
sqrt(r - r^2)`, with `r = ae / D`. To keep the intended chip thickness at
small stepovers, raise the programmed feed by the inverse of that ratio. The
compensation has a limit. At very small stepovers the factor becomes extremely
large, so it is held at a maximum.

**Plunge and ramp feeds.** Plunging loads the tool axially. An end mill is
weakest in that direction, and chips cannot escape. Plunge feed is thus much
lower than cutting feed. A ramp or helix entry spreads the descent over a
longer path.

**Judging the cut.** A steady, even sound is right. A scream or chatter means
speed or engagement is wrong. Chips should come off as clean, uniformly
coloured curls. Blue or dark chips in steel, or melted, welded chips in
aluminium, mean too much heat for the feed. These sounds and chips are signs
for the first cuts, not numbers.

**A less rigid machine** needs less engagement and a lower feed before it
needs a lower speed. A smaller radial engagement is usually the first change.

## What CamCraft does

On an operation's **Feeds** tab:

- **Spindle speed** is shown and editable as rpm, or as surface speed through
  the tool's diameter. The surface speed is in m/min in a millimetre document,
  and in surface feet per minute (SFM) in an inch document. The tool stores
  the speed.
- **Feed** and **Plunge feed** are separate numbers on the operation.
- **Climb milling** is a check box (see
  [Toolpath strategy](@/guide/fundamentals/toolpath-strategy.md)).
- The **Cutting data** group holds the document's workpiece material, the
  tool's edge material (HSS or carbide) and flute count. When all three are
  stated, **Suggested** shows a starting rpm and feed from the formulas above.
  Nothing changes until you click **Apply suggestion**. The change is one
  undoable step.
- `camcraft-tools speeds` refuses a tool diameter that is zero, negative, not
  finite or above 1000 mm. It also refuses a diameter so small that the
  spindle speed or the feed overflows. It prints no figure then, in any of
  these cases. The refusal names the tool material and the diameter. The
  command takes a diameter above 0 and up to 1000 mm. The tool library's
  **Suggest feeds and speeds** also refuses a diameter that is not above zero.
- The suggestion's numbers come from a small built-in table of workpiece
  groups, including metals, plastics and wood-based router materials. The
  values are conservative. They are a starting point, not a limit. The
  suggestion stays within the spindle limit of the setup's machine. With no
  machine mounted, it stays within the limit of the default machine file. In
  that case, the post checks the setup against the same file, so the suggested
  rpm posts. The notes then say so ("no machine is mounted on this setup: the
  post checks it against the default machine file"). The table does not cover
  every tool kind: it says so by name when it cannot suggest.
- Chip thinning compensation is applied only where the operation states an
  optimal engagement load. Adaptive clearing states one.
- Lathe tools can state a constant surface speed and a feed per revolution.
  The post then writes constant surface speed with a maximum-rpm limit.

**Limits CamCraft enforces.** CamCraft limits the suggestion to the mounted
machine's stated spindle range and feed ceiling. When a limit changes a value,
the suggestion names that limit. Independently, the program gate refuses to
post an operation in each of these cases:

- The tool runs above or below the machine's stated rpm.
- The estimated spindle power exceeds the machine's stated power. This check
  runs only when the machine, material, flutes and engagement are all stated.
  CamCraft makes no claim from an unstated number.

A setup that turns the workpiece can also state a **workholding rpm limit**
(the chuck or collet rating). Under constant surface speed the rpm ceiling
becomes the lowest of the machine's, the tool's and the workholding's. Under
constant rpm, an operation over that limit is refused by name. CamCraft does
not reduce the rpm, because the cut was planned at that speed. This includes
part-in-spindle turning on a mill, which requires the collet rating. Ordinary
milling does not turn the workpiece. See [Setups](@/guide/set-up/setups.md)
and [Workholding](@/guide/set-up/workholding.md).

CamCraft does not measure sound or chip colour and does not model machine
rigidity. The first cut shows you whether the numbers fit.
