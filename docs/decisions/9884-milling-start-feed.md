## #9884 - a new milling operation runs the feed of its tool

**Decided** (the five points of the coordinator on the issue, 2026-12-29). A new milling
operation whose feeds nobody gave runs the feeds of its tool, by the rule of a face to size
(#9636, `open_feeds.rs`):

- **The feed** is that of the row that names the material, also above 1200. Without such a
  row it is the feed that the tool states, 1200 at most.
- **The plunge feed** is a quarter of the feed, 300 at most, also with a row.
- **Another tool, another material and an edit of the tool** move the two, because what runs
  is worked out where the operation is read. **A typed feed stays**, also when it is 1200.
  One rule of before is not changed: a new tool with a row that names the material sets
  the feed of the operation, also a typed one (#890).
- **A tool that states no feed** leaves 1200 and 300, and the operation says so: on the page,
  in the status line and in the MCP answer.
- Slot Undercut takes the row and the feed of the tool as each other kind.

**How.** The marks of #9636 (`OpenFeeds`: nobody gave this feed) stand on each kind that
mills, 30 kinds. Each door that makes an operation from the start values sets them for the
feeds that the user did not name: the ribbon, the pocket finder, MCP `add_operation`,
`detect_pockets`, `add_hole_pattern` and `add_quick_op`, and the quick op of the Sketch page.
The stored numbers are those of before, so a build that does not know the marks runs as
before. A project without marks keeps its numbers.

**What this changes of #9636.** It said that only a Face has marks, and that a change of kind
drops them. Now a change between two kinds that mill keeps them: a face to size on a tool of
F400 that becomes a pocket runs F400, not F1200. A kind with one feed for the two (a laser
cut) or with its own rule (a Drill, a Thread, a turning kind) still has none. A face to size
also has the new limit: a feed of the tool above 1200 that no row for the material states
runs 1200.

**A limit that stays.** What runs is never above the stored number, and a row that names the
material sets that number (#890). So after a row of F410, another tool of F600 without a row
runs F410, not F600. That is slower and never faster.

**Dropped.** To store the feed of the tool as the start value, and to lower it at a change of
tool when it still equals a start value: a typed 1200 looks the same, and went down too. The
full feed of a tool above 1200, as a Drill takes it: nobody chose that number for the
material. A refusal above the feed of the tool: the stepover and the chip thinning move a
milling feed. The return feed of a Trochoidal slot: it is no cutting feed.

**Cost to change later.** The rule is in `open_feeds.rs`. #9497 has marks for more numbers and
can take its place; the stored numbers need no change then.
