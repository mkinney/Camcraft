## #5607 - 2D Pocket over separate regions: pins only, no code change

**What was decided.** The branch adds tests and changes no generator or
verifier code. The reported defect did not reproduce on `main`
`69bc6b5d2`, at the generator, through the application commands, or in
the verifier. The commit says `Refs #5607`, not `Fixes #5607`: the
issue stays open until its reporter confirms on a build of `main`
without their open pull requests.

**What was measured** (four 20 x 20 squares, D10 bull nose r 0.8, Top
Z 2, Bottom Z -27.5, eight equal levels of 3.6875, Offset rings, helix
entry radius 2, level link keep down, retract 5):

- Generator (`machining2d::pocket`) and application (DXF layer pick, box
  stock, `GenerateOperation`): at each level below the first, the level's
  first square starts with a rapid down to the floor of the level above
  (for level 2: Z -1.688) and the three later squares with a rapid down to
  2 mm above that floor (Z 0.312), then the helix. No rapid ends under the
  stock left in its square: 0 of 21 later-square entries. The report's
  reading (2 mm above the level's own floor, Z -3.375 for level 2) is
  where level 3 starts, one level later.
- Verifier: on the generator's path with each of the 21 later-square
  entry rapids lowered by one level (to 2 mm above its own floor, 1.6875
  mm under the floor above), `verify` names all 21 and no other move. A
  hand-built two-square path gives the same verdict, and a rapid 0.01 mm
  under that floor is named too.
- The pins were run against a planted defect (the ladder's material top
  read as the level's own floor): the generator pins and the application
  pin went red with 24 rapids under stock, and the application's verify
  named all 24. The plant was reverted.

**Why.** AGENTS.md and the `repro-first` skill: no fix for a defect that
is not shown on current `main`. The report says it was seen on a build
of `9c23ff954` with open pull requests and that its steps were not run.
The pins hold the law the report asks for, so a later regression is red.

**Considered and dropped.**

- Raising the first square's level entry from the floor of the level
  above to that floor plus the plunge height. It is the helix entry's
  own start height at each level change (`descent_from`), it ends on the
  floor and not under it, and the issue does not report it. A change
  there moves every planar ladder's posted path.
- A wider variant sweep in the kept tests (Adaptive over four squares
  and eight levels). It runs for minutes in a debug build; the kept sweep
  is Offset rings over two squares and three levels (432 variants, about
  2 s), and each other strategy runs once per level link.

**One finding for the reporter.** The verifier reads a rapid against the
stock's footprint. A box stock is centred on its origin in X/Y, and a
DXF profile lands at that origin. A square that lies outside the stock
footprint has no stock under it, so a rapid down in it gets no finding.
A first version of this fixture had three squares off the stock; with a
planted defect verify named 8 of 24 rapids there. That is one way to see
"verify gives no finding" on a made-up part.

**Cost to change later.** None in code. If the reporter shows the defect
on `main`, the pins in `crates/motion/tests/adaptive2d/pocket_region_entry.rs`
take the reporter's parameters as one more case.
