+++
title = "Proving out a program"
description = "Simulation, verify and what its refusals mean, a dry run, single block and the first-article check."
weight = 7
+++

## The principles

A program is a claim that a path is safe and removes the right material. Prove
it in stages, each one cheaper than a crash:

1. **Simulate** the machining of the stock, and compare the result with the
   model.
2. **Dry run** at the machine with the spindle off and the tool well above the
   part (for example with Z offset raised). Watch the whole path for anything
   unexpected.
3. **Single block** the first cuts. Run one line at a time, with the feed and
   rapid overrides turned down and a hand on the stop. Watch the distance to
   go.
4. **First article.** Machine one part, measure it, and only then run the
   batch.

Software checks the model, stock, tool and machine facts it was given. It
cannot see a clamp that you forgot to enter or a wrong tool length.

## What CamCraft does

- **Simulate** plays the program against the stock. **Deviate** colours where
  material is left or where the program gouged the part. **Frame rest** and
  **Frame gouge** go to the worst spot of each. **Paths** shows the cached
  toolpaths together.
- **Verify** runs at **Post**. It writes the program only when all of these
  are true:
  - Every operation is generated and current.
  - No operation carries a blocking warning.
  - The whole program passes: no gouge into the part, no move that hits a
    fixture, no rapid through stock, and no move that exceeds a limit the
    mounted machine states.

  See [Posting](@/guide/check-and-post/posting.md).
- **What a refusal means.** The message names the operation and the problem. A
  gouge refusal means the simulated cutter removed model material. A warning
  refusal names the flagged moves, which are marked in the viewport. The table
  of common messages is in [Reading a refusal](@/guide/reference/refusals.md)
  and [Troubleshooting](@/guide/reference/troubleshooting.md).
- **Why refuse rather than warn.** People click past a warning in a dialog,
  and the program is posted anyway. Where the output could drive the tool into
  the part or a fixture, CamCraft writes nothing, and leaves any existing file
  untouched. Advisory notes show on the operation and do not block the post.
  Examples include scallop quality, probe search distance, the reach of the
  tool's flutes, entry choice and engagement. Read these notes before
  machining. A note does not replace the collision checks.
- **"Not judged" is not "fine".** A scan for hidden material has a limit on
  its computing work. A scan that hits this limit is reported as not judged
  and blocks the post. It never counts as zero remaining material. If the
  program stock simulation cannot complete, it reports the reason. Posting can
  then continue only when current operation checks cover the program and the
  other required checks succeed. Otherwise it is refused.

  In Envelope mode, a straight, upright flat end mill or bull-nose cutting
  move is checked for gouges against the model solid. For safety, any arc or
  tilted cutting move with those tools is refused as a gouge. For a 3D Finish
  Waterline with those tools, Envelope then measures the remaining stock. Step
  marks between levels show as a scallop note. Stock in a corner tighter than
  the tool is named (MCP kind `rest_unformed`) and blocks the post.

  For any other cut with a flat end mill or bull-nose, Envelope does not
  measure remaining stock. After the upright geometry check completes, it
  reports `flat or bull-nose rest unmeasured from move <n>` (MCP kind
  `rest_unjudged`) and holds the post (blocks it). It does not treat remaining
  stock as zero. An arc or tilted cutting move that cannot be judged reports a
  gouge instead, without this rest warning. 3D Finish takes a flat end mill or
  bull-nose in its Waterline pattern only. The other milling Envelope
  operations still require ball-nose tools.
- **Stock a ball cannot reach.** On an upright pass with a ball-nose tool,
  stock can be hidden under the part's own material. Examples are a closed
  cross bore and an undercut. Some of this stock cannot be touched by any
  top-down pose of the ball without a gouge in the part above it. CamCraft
  names such stock with its depth and place (MCP kind `beyond_reach`), and
  this stock does not block the post. Another setup or an undercut cutter must
  remove it. On a tilted pass, that stock counts as the remaining stock of the
  pass and blocks the post. On a necked ball, the reach ends at the neck.
  Stock under a roof that the neck could pass under thus also blocks the post.
- **Setup sheets** list each setup's tools in change order, with estimated
  time, for the operator.

A gate that passes is not a guarantee. Run the dry run, single block and
first-article steps above on any new program.

## Stock simulation in CamCraft

These points describe what the stock simulation does in this release:

- When the Stock row of the active setup is hidden in the Browser, the
  line under the simulation transport says: "The stock is hidden, so the
  material removal is not shown. Show the Stock row in the Browser to see
  it."
- When the program has more than one setup, the simulation shows the uncut
  stock. This is for display only. The playback card says "Uncut stock shown
  (display only)". The line above the view names the stock that the operations
  use, for example "the operations of Setup2 use what Setup1 leaves behind".
  The settings page of such a setup says it too.
- The field engine divides long passes and deep plunges of a wide tool and
  simulates them in pieces. A short move of a wide tool also removes stock.
  Before, the field engine refused moves that the column engine simulated.
- A stock side a few float steps longer than a whole number of cells gets
  no extra column, slab or verdict cell.
- A machined floor that lies on the sample lattice meshes to a valid closed
  solid by marching tetrahedra, also when its samples read tiny values of both
  signs.
- The closed-mesh check refuses an edge on four or more facets, not only
  an odd count. Such a mesh falls back to marching tetrahedra.
- Stock export writes a machined stock mesh as a closed solid, also where
  its corners are closer than the float precision of the STL file. It
  welds and checks the corners that merge in the file before it writes.
- A vertical milling rapid that crosses the finished part is blocked.
  Older finish caches must be generated again.
