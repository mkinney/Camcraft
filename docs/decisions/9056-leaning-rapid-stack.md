## #9056 - A leaning rapid is read with its shank and holder, whatever the tip's height

**Decided.**

- A new verify law (d7), `sim::verify::rapid_stack_lean`, reads each shank and
  holder band of a rapid whose tool leans, at each pose that the rapid holds. It
  names the rapid with `ShankHit`, the word that law (c) has for a feed at that
  place, and the post refuses it.
- The band is the exact capped cylinder (`tilt_band::line_meets`). It is read on
  a lattice, and the lowest point of its rim is read at its own place.
- The stock that stands is the reading of law (d6) (#9001): what the program
  ahead left, else the raw solid, less what this path cut before the rapid.
- Each leaning rapid is read, not the lateral ones alone. A rapid straight up its
  own axis goes back through the place where the stack stood, but the far end of
  the holder goes into new space. There the law reads that new space alone: each
  far end, drawn out by the length of the run.
- Each multi-axis operation that is not a rotary one is stale one time
  (`stamp_9056`). The five-axis example is rebuilt: its NC file is the same.

**Why.** Law (d) stands down where the tip is at or over the stock top. The rim
of a leaning holder stands under the tip: 8.2 mm in the issue's first row. A band
no wider than the cutter is read too, because it stands beside the cutter's
column under a lean. Law (c) does the same.

**Dropped.**

- Law (d) without its stand-down: it reads the cutter's disc only, so the holder
  stays unread.
- The enclosing column of the band (`tilt_band::lean`): it is wider than the
  band, and a holder beside a wall would be refused.
- No reading of a run up the own axis, as the first head of the PR had it: a
  holder went 6.9 mm deep through a wall with no finding.
- That run read as each other rapid when the stack is clear at its start: a run
  that starts in stock and then meets more stock has no finding.
- Stock under an overhang of the part read as solid until a cut goes below it: a
  stock with the shape of a casting has real air there, and the height of a cell
  can not show it. A correct first approach would be refused.
- A salt that asks for the lowest rim: the poses are in the path, not in the
  parameters.

**Not covered.** The rim of the cutter itself on a leaning rapid. A cut of this
path is read as a vertical disc about its tip, also where the feed leaned, as law
(c) reads it. A sliver of stock thinner than half a cell (0.25 mm at most on raw
stock) can pass between the points of the lattice. Raw stock under an overhang of the
part is read as air, also where nothing cut it. Law (d) has the same limit
(`rapids_posed`), so no law names a holder in that stock.

**Measured.** A Multi-Axis Contour from an edge to the opposite one was refused
before this change, with a clear link too: law (c3) reads the whole turn of the
pose on the second plunge. So that job was held, by a finding on a different
move.

**Cost to change.** Small: one module in `sim`, one call in `rapid_stack::judge`,
and one stamp.
