+++
title = "Post and machine quirks"
description = "The start block, units, tool-centre-point output and checking the first program on a new machine."
weight = 8
+++

## The principles

**A post is a dialect.** The same toolpath is written differently for
different controls. Controls differ in:

- how a tool change is called;
- how a canned cycle is written;
- which words a control accepts on one line.

**A safe start block.** A program should not depend on anything that the last
program left behind. The first block states the modes explicitly:

- absolute positioning (G90);
- cutter compensation off (G40);
- tool length compensation cancelled (G49);
- canned cycles cancelled (G80);
- the work offset (G54 or one of the other work offset codes);
- the plane.

The tool change and length offset come after that.

**Inch or millimetre.** If the last program left the control in inch, the
control reads millimetre numbers as inches. That is a 25-times error. G20
(inch) or G21 (millimetre) states the unit, in a block of its own before any
motion, per RS-274.

**Tool centre point (TCP) or not.** On a machine with tilting axes, there are
two possibilities:

- The control can hold the tool tip at the programmed point while the axes
  tilt. This is TCP, also called RTCP or TCPM, with a word such as G43.4.
- The program can be written in terms of the axis positions.

A three-axis machine has neither.

**A new machine's first program.** First run the program in the air, where the
tool removes no material. Check:

- the units;
- the work offset and tool length numbers against what the machine holds;
- the spindle direction;
- how the machine handles a tool change.

Then proceed to [proving out](@/guide/fundamentals/proving-out.md).

## What CamCraft does

- **Built-in posts** are scripts. Examples include Fanuc, Haas, Siemens 840D,
  Heidenhain, Mazak, Tormach PathPilot, Makera Carvera and Fanuc Lathe.
  You can also load your own. The setup chooses its post and machine; see
  [Setups](@/guide/set-up/setups.md) and
  [Machine types](@/guide/check-and-post/machines.md).
- **Start blocks.** At each operation the Fanuc-family post first writes
  absolute mode, the work offset, cutter compensation off, length offset
  cancelled and canned cycles cancelled. Then it writes the tool change and
  length offset. Both the Fanuc and Haas posts state the XY plane.
- **Units.** The document's **Program units** setting chooses millimetres or inches
  for the display and posted program. The machine file does not choose it.
  The Fanuc and Haas posts write G21 (millimetres) or G20 (inches) in a block
  of its own before any motion. The Carvera post refuses an inch document
  because its firmware accepts millimetres only. Check the first block
  against the units your control expects.
- **Tilted output.** The Fanuc post switches on its tool-centre-point mode
  (G43.4) when the path tilts the tool. The specification of the intermediate
  stream has a rule for a post that keeps the machine prismatic (no tilt).
  Such a post must refuse a tilted record and must not reinterpret it ([the
  stream
  spec](https://github.com/NeoTech/Camcraft/blob/main/docs/CNC-INTERMEDIATE.md)).
  See [Machine types](@/guide/check-and-post/machines.md) and [Multi-axis
  operations](@/guide/multi-axis/operations-multiaxis.md).
- **Machine files** state facts (axis travel, spindle range, tool changer,
  rigid tapping, coolant codes). The program is checked against the facts
  stated. A machine file is not a guarantee that a real machine is safe: check
  its numbers against the manual. The [machine onboarding
  guide](https://github.com/NeoTech/Camcraft/blob/main/docs/MACHINE-ONBOARDING.md)
  covers how to document a new machine.

Post output is always a first draft. Read the first program line by line
against your control's manual before running it. See
[Posting](@/guide/check-and-post/posting.md).
