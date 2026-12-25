+++
title = "Toolpath strategy"
description = "Adaptive and conventional roughing, climb and conventional milling, finishing strategies and rest machining."
weight = 3
+++

## The principles

**Conventional roughing** removes the material in a pocket in offset rings or
a raster. At corners and when a ring closes, the tool suddenly engages more
material, so the load has a sudden peak. Feed and depth must be set for the
worst point.

**Adaptive (constant engagement) roughing** shapes the path so the tool's
engagement stays near a set limit everywhere, with arcs instead of sharp
turns. Because the load is steady, it allows a larger axial depth and a higher
feed, and spreads wear along the whole flute length.

**Climb versus conventional milling.** In climb milling the tool rotates with
the feed at the contact point: the chip starts thick and ends thin. It usually
gives a better surface finish and less rubbing. It also pulls the tool into
the material, so it needs a machine without backlash. In conventional milling
the chip starts thin and ends thick, and the tool is pushed away. Conventional
milling is sometimes better for roughing a hard surface scale. Climb milling
is the usual default.

**Choosing a finishing strategy by surface.** Steep walls suit passes that
follow constant Z levels (waterline). Shallow and flat areas suit passes that
follow the surface in a raster, because the spacing of waterline passes grows
as the surface flattens. Floors suit a single flat pass. Most 3D parts need
both waterline and raster passes. Split the surface by slope, so that each
strategy mills the surfaces that suit it.

**Rest machining.** After a large tool, material stays in corners and narrow
areas. A later operation with a smaller tool can be limited to those areas. It
then does not mill everything again.

## What CamCraft does

- **Adaptive** is an operation kind (2D). Its **Method** chooses **Spiral**
  or **Trochoidal**, with **Optimal load** and **Stock to leave** on the
  Passes tab. The Trochoidal method also offers **Max engagement**, **Loop
  width** and **Return** (**Auto**, **Microlift** or **Retract**).
  **Forward step** belongs to the separate Trochoidal Slot operation.
  The 3D pocket also has an adaptive strategy per level.
- **Climb milling** is a check box on the Feeds tab of the milling kinds.
- **3D Finish** offers Waterline, Parallel, Parallel - multi, Scallop, Radial,
  Spiral, Contour, Project, **Steep and shallow**, Flat, Pencil, Corner, Ramp,
  Morphed spiral, Geodesic, Blend, Morph and Flow. **Steep and shallow**
  splits the surface by slope, with a setting for each side.
- **Rest roughing** is a check box on the 3D pocket. When it is ticked, a
  closing ladder mills the material that the levels leave standing. Across
  setups, the stock can be carried from the previous setup, so later checks
  see what the earlier one left.
- Pencil finishing follows the concave corners where a larger reference ball
  leaves material.

The full list of kinds and their settings is on the
[Operations](@/guide/operations/_index.md) page; ordering them is covered by
[Order of operations](@/guide/check-and-post/order-of-operations.md).
