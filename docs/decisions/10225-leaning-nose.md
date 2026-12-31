## #10225 - a leaning spindle nose on one axis

**What was decided**

- A cut whose tool keeps one axis (a 3+2 index, and no rotary) is read by the upright nose law
  after the path, the stock and the end-mill cuts ahead are turned into the frame whose +Z is
  that axis (`verify::read_posed`, `operation::nose_in_stock_pose`). A hit holds the post as
  `Warning::NoseInStock`, with the same text and the same way out.
- Where the axis changes, the part turns, a cut ahead does not share the axis, the machine is a
  mill-turn, the nose is unstated, or the solid cannot be read, the job stays named
  ("the tool leans or the part turns"). It is not cleared and it is not held.
- The upright read is unchanged.

**Why.** The channel of #10179 tilted 90 degrees took the nose into the walls, and the job posted
with the nose only named.

**Limits.** A continuous 4 or 5 axis cut is still named. Pattern copies, carried stock and a tool
that is not a square end mill are still named.

**Cost to change later:** low. One module in `sim`, one in `app`.
