+++
title = "Tool selection and reach"
description = "Choosing the shortest tool that reaches, and how CamCraft checks reach and holders."
weight = 2
+++

## The principles

**Shortest tool that reaches.** A tool's stiffness falls with the cube of its
unsupported length. Use the shortest tool and the least stick-out that reaches
the deepest feature with clearance for the holder. The stick-out is the length
from the holder face to the tip. See
[Rigidity](@/guide/fundamentals/rigidity.md).

**Diameter against the part.** A tool cannot mill an inside corner sharper
than its own radius. The smallest inside corner radius thus limits the largest
tool for finishing that corner. Roughing can use a bigger tool. A smaller tool
then removes the material that is left (rest machining, see [Toolpath
strategy](@/guide/fundamentals/toolpath-strategy.md)). In a narrow pocket the
tool must also fit the narrowest width with room to move.

**Flutes and material.** Fewer flutes leave more room for chips, which suits
soft, gummy material and deep slots. More flutes allow a higher feed at the
same chip load and give a finer surface finish in harder material. A carbide
tool runs faster and is stiffer than an HSS tool, but small pieces break off
its edge more easily under shock.

**Holder clearance.** The holder is wider than the cutting tool. When the tool
reaches down a wall or into a pocket, the holder or shank can hit the part or
a clamp before the tip does.

## What CamCraft does

A tool stores:

- its diameter and flute length;
- its shank diameter and length;
- its holder diameter and length;
- its flute count and edge material;
- whether it cuts to centre.

A holder can also be a modelled body, a mesh or a drawn profile. The checks
then read that body instead of a plain cylinder.

- **Reach is checked at generate time for drilling.** A drill must not go
  deeper into material than its usable flute length. Its holder must stay
  clear of the stock along every move. Both checks refuse by name, before the
  path can reach the post.
- **Milling reach notes** identify a pocket, Adaptive, Offset or 2D contour
  that mills deeper than the tool's flute length. The note does not block the
  post by itself. The shank and holder collision checks decide that.
- **Collisions are checked on the simulated program.** The simulation flags
  these moves:
  - a move where the shank or holder goes through material;
  - a move that runs the tool through a fixture;
  - a rapid that goes through stock.

  The flagged moves are marked in the viewport, and a flagged program does not
  post. A move is checked at the height of each of its points, arcs and
  helices included. For example, a helical retract or a thread mill can climb
  from the bottom of a hole. That move is named where its shank or holder
  passes a wall below the wall's top. An arc that comes down past a wall only
  after it is clear of the wall is not named.
- **Machine tool limits** (tool length and diameter the magazine accepts)
  are checked against the mounted machine when it states them.

CamCraft has no separate report of "the smallest inside radius in this part
against your tool." A tool that is too large for a corner leaves material
there. **Deviate** shows the material left, and rest machining with a smaller
tool can remove it.

See [Operations](@/guide/operations/_index.md) and the
[glossary](@/guide/reference/glossary.md) for holder and stick-out terms.
