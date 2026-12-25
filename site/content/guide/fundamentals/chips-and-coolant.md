+++
title = "Chip evacuation and coolant"
description = "Getting chips out of deep cuts, and the coolant settings CamCraft writes."
weight = 5
+++

## The principles

**Chips must leave the cut.** The tool cuts a chip again when the chip stays
in a deep pocket or slot. That heats the edge, scars the surface and can jam
the tool. The risk grows with depth, with narrow slots (where chips have
nowhere to go) and with sticky materials.

**Deep pockets and slots.** Mill in steps of limited depth, not at the full
flute length. In a slot, chips can escape only along the flutes of the tool.
For a slot, thus use a lighter cut, a lower stepdown or a tool with fewer
flutes.

**Peck drilling.** In a deep hole, the drill goes down in steps (pecks). It
retracts part way, or fully, between pecks. This removes chips and lets
coolant reach the tip. A hole deeper than a few diameters usually needs peck
drilling.

**Air, mist or flood.** Flood coolant cools and flushes chips, and suits steel
and deep cuts. Mist is lighter. A blast of air removes chips. It also avoids
the thermal shock of intermittent coolant on carbide. Air is a common choice
for aluminium and plastics. Through-tool coolant delivers fluid at the tip of
a deep hole.

## What CamCraft does

- **Peck drilling.** The drill operation's **Cycle** offers **Peck** for chip
  breaking and **Deep peck (full retract)** for full withdrawal between pecks.
  It also offers drilling, tapping and boring cycles. **Peck depth** sets the
  increment. **Dwell at bottom** applies to cycles that support it.
- **Stepdown** limits depth per level in pockets and slots.
- **Coolant** is a choice for each operation: **Off**, **Flood**, **Mist**,
  **Air** or **Through tool**. The post writes the machine's own code to
  switch the coolant on for the operation. **Air** is an air blast that
  removes chips without a fluid. Some machines state no code for a choice.
  Examples are air on a machine whose file does not list air, or through-tool
  coolant on a machine without it. Such a choice blocks the post by name.
  CamCraft does not write a guess. The machine file declares the coolant
  modes; see [Machine types](@/guide/check-and-post/machines.md). A machine
  whose only coolant is air starts new operations on **Air**.
- **The default comes from the machine.** A new operation starts on the
  coolant that its machine file states as its default. The Grbl, grblHAL,
  TinyG and Sienci AltMill routers start new operations on **Off**. The reason
  is that most hobby routers have no flood coolant, and their M8 pin is often
  not connected or drives something else. You can still choose Flood and Mist
  for a router that has them. A machine file that states no default starts new
  operations on **Flood**, or on its first coolant when it states no flood. An
  operation keeps the coolant that it stores, so an existing document posts as
  before.
- **A document keeps its own copy of the machine.** A document saved
  before this default existed still starts new operations on **Flood**.
  Choose the machine again in the machine picker to get its default.

CamCraft does not model chips, so it cannot tell you that chips will block a
slot. Watch the first cut, and check that the chips come out.
