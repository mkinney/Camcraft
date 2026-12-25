+++
title = "Surface finish and tolerance"
description = "Stepover and scallop height, finish allowance, tolerance settings and holding size across setups."
weight = 6
+++

## The principles

**Scallop height.** A ball or round-nosed tool that steps across a curved
surface leaves a ridge between passes. For a ball of radius `R` and a stepover
`s`, the ridge height is `h = R - sqrt(R^2 - (s/2)^2)`, about `s^2 / (8R)`. To
get a target height, the stepover is about `sqrt(8 R h)`. Half the stepover
reduces the ridge to a quarter, at twice the cutting time. On a flat floor
with a flat end mill the stepover leaves no ridge, but the passes must still
overlap.

**Finish allowance.** Leave a small, even layer for the finish pass and mill
it with a light, constant load. With too little, the finish tool rubs on
uneven roughing. With too much, it deflects.

**Tolerance on the model against the toolpath.** The model has dimensional
tolerances (what the drawing allows). The toolpath has a tolerance of its own:
the largest error from approximating curves with short moves. Keep the
toolpath tolerance well inside the part tolerance, for example a fraction of
it. A smaller value makes bigger programs and slower motion on the machine.

**Holding tolerance across setups.** Each re-clamp adds position error. Some
features must hold a tight relationship to each other. It is best to machine
them in the same setup, or to locate them from a shared datum. A bored hole or
a machined face can be such a datum.

## What CamCraft does

- **Cusp height** is a setting on the milling operations. In the 3D finish
  kinds it is the finish budget: the spacing of the lines and levels is based
  on it. The cusp is thus about the cusp height (a little more at a coarse
  cusp height). Where the stepover is **Auto**, CamCraft computes it from the
  cusp height and the tool by the scallop law. A stated stepover overrides it.
- **Chord tolerance** is available on the 3D finish patterns that offer
  fitted lines and arcs. It limits the chord error when those moves follow
  the model. **Auto** uses a quarter of the cusp height. This controls curve
  approximation, separately from the ridge height between passes.
- **A scallop check** on the 3D finish reports a ridge that is outside the
  tolerance. The ridge is shown and named on the operation, but it is a
  quality note. It never blocks the post (it is neither a gouge nor a
  collision).
- **Stock to leave** is the finish allowance.
- **Setups** carry stock and the work offset between setups (**Carry stock and
  WCS over**). A later setup can see the material that an earlier one left.
  See [Setups](@/guide/set-up/setups.md).

CamCraft does not read tolerances from the model, and it does not check a
programmed size against a drawing. The program is a path toward the model's
geometry. Only a measurement of the part shows whether it meets the drawing.
The setup accuracy across re-clamps comes from your workholding and touch-off.
CamCraft cannot verify it.
