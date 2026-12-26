## #9245 - Each closed shell of a declared stock is read on its own

**Decided.** The solid layers of a declared stock come from its closed shells, one
shell at a time (`stock_sim::declared_shells`). A shell is the set of facets that
hold together through edges with exactly two facets. The gap of a column is the
highest material of any shell that no layer of the carried stock holds. This
closes the known limit of #9199 for the declared stock.

**Why.** All the surfaces of a column were read as one list. Three shells in a
chain, each of which overlaps the next, read up, up, down, up, down, down. The
list closed the layer at the first underside and opened a new one under it, so a
full block had a hollow. That hollow can be the same as the channel of the carried
stock. Then no gap was found, and a holder went into the declared material with no
finding.

**What cannot be counted is solid.** The safe side is one layer from the highest
to the lowest surface. It is taken for:

- the facets that are in no closed shell: a torn mesh, or facets that do not meet
  at equal corners. They are read together, as one part;
- a column of a closed shell whose surfaces do not go up, down, up, down. This is
  a shell that crosses itself, or a point on the rim of a step.

A part that is not closed can miss its top or its bottom in a column. The column
then takes the highest and the lowest surface of the whole declared stock. Where
these are at one height, it goes through all of the declared stock. Without this
rule, a body with no face where it sits in another body was read with no material.

**Known limit.** Two closed shells that share a whole face are read as not closed:
no edge of that face has two facets only. A correct job over such a model can be
refused. It is the safe side.

A closed shell that faces inward (a sealed hollow in a model) is read as solid too.

**The same mesh has no gap.** Where the declared facets are the carried facets,
one by one and within 0.00001 mm, nothing is read. Without this, a model with
facets that do not meet at equal corners would be refused over its own hollow.

**Dropped.**

- One layer for each column of the declared stock, as the issue proposes. It
  refuses a correct job: a setup that declares the same channel as the carried one
  would hold the post. A pin of #9199 has this case.
- One count of all the surfaces of a column. A point on the edge between two
  facets meets the two, and two shells can have a top at the same height. The
  count cannot tell these two cases apart.

**The carried stock is read as before.** A hollow that is not there gives a
refusal that is not necessary, which is the safe side.

**Cost to change later.** Low: one function in `declared_layers` and one small
module.
