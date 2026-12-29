## #9884 - a new milling operation takes the feed of its tool

**Decided.** The start feeds of a new milling operation come from its tool:

- **With a row that names the material**, the feed of that row, as before (#890). It can
  be above 1200.
- **Without such a row**, the feed that the tool states (`feed_rating::rated_feed`, the
  rule of a Drill), and at most the 1200 of before. So no program feeds faster than
  before this change. "Face to size" (#9636) and the turning kinds (#9631) have this limit too.
- **The plunge feed** is a quarter of the feed, 300 at most: the rule of "Face to size"
  (`open_feeds::plunge_of`). It holds with a row too, because a row did not move the
  plunge feed before, and a row under 300 gave a plunge feed above the cutting feed.
- **A tool that states no usable feed** (0, or not a number) leaves 1200 and 300. One that
  states less than 1 mm/min gives 1, because a post can write less as F0.
- Slot Undercut takes the row of the material now. It took no feed of its tool before.

**Why.** A 2D Pocket with a tool of F600 posted F1200 and F300, and nothing named it.

**Dropped.** A lower feed when the user chooses another tool later: the document does not
say who typed a number, so a typed 1200 would go down too, and #9636 pins that a given
feed stays. That is an issue of its own. The full feed of a tool above 1200, as a Drill takes it: the feed of a tool
that nobody checked for the material would make a program faster. The user types it, or
gives the tool a row. A refusal or a warning above the feed of the tool: the issue asks
for none, because the stepover and the chip thinning move a milling feed. The return feed
of a Trochoidal slot: it is no cutting feed. A change of the plunge feed when the material
changes later: the feed follows by the rule of #890, the plunge feed stays as it did.

**Cost to change later.** The rule is in one file, `crates/app/src/mill_feed.rs`. Nothing is
stored, so no project file changes.
