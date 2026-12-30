## #10199 - A fixture whose shape cannot be read is judged by its box, and one with no shape holds the post

**Decided.**

1. The post gate asks a new question, live, in `fixture_unread.rs`. It reads the fixtures as they
   stand now. Thus the step does not matter: an import, a move, a new version, an import over it, a tag, or a
   saved project that is opened. The old path is held too.
2. "Cannot be read" is what the overlap check of the gate says (#9034): the mesh is not a closed
   solid, or its surface is drawn on both sides. There is no second law. A shell that is turned
   inside out, and closed shells that cross, can be read. They keep the review note of the step.
3. A fixture with no facets, or with a coordinate that is not a finite number, has no box or one that is too
   small. It holds the post of each program, with the words of the seat check: "has no shape
   that can be read".
4. An unread fixture of another setup is judged by its box against the tool, where it comes into the
   stock of the setup. The strike check itself does it, with all its bands. The refusal names
   the operation, the move, the fixture, its setup and the reason.
5. A mesh is often several shells, as the two jaws of a vise. The closed shells are read by their faces.
   All the others together are one box. A gap in one jaw then does not fill the opening of the vise.
6. A flat shape (one facet, or facets on a line) does not say how thick the steel is. Its box has no end
   on that axis. A flat piece of a larger mesh ends where the mesh ends.
7. The own setup has the strike check with the box already (#9034, point 7), so nothing is added. There are two
   exceptions, where that check has no box to hit: a flat shape, and a surface drawn on both
   sides. These are judged as in point 4. Point 7 of #9034 stays for each other open mesh.
8. An operation on the fixture itself, or in a stock that is made from it, cuts it on purpose.
9. A review does not release the refusal: nobody can confirm a shape that nobody can read. The ways out are
   Repair Model, a closed shape over it, a move out of the stock, or its delete.

**Why.** The question of a jaw that comes into the casting (#10060, #10111) needs a solid. For an open
mesh it was silent, the strike check reads the fixtures of its own setup only, and the job posted.
The Prime Directive wants a visible refusal. An answer at each command would need one more reader in each
of them, and a saved project would pass.

**Measured on the base** `68f08f2ff5`, one Slot in a casting, 12 shapes, 5 ways in, both sources:

- Fixture of Setup2: one facet, a shell without one facet, a facet with no area, a facet on two points,
  one bad number and no facets posted with no word in each way. A closed solid, an inside-out
  shell and crossed shells asked for a review.
- Fixture of Setup1: an open shell was held by its box. One facet, a facet with no area and a facet on two points posted,
  with the "not judged" line only. No facets posted with no word.
- `UpdateModel` refuses an empty mesh, and a project with a number that is not finite does not open.

**Newly held right jobs.** 3200 random jobs: 40 slots, and 80 fixtures for each, in which one facet is
missing. The truth is the strike check on the closed shape.

| Shape | Crossed, held | Crossed, posts | Clear, posts | Clear, newly held |
|---|---|---|---|---|
| block | 63 | 0 | 737 | 0 |
| L of two blocks | 110 | 0 | 690 | 0 |
| two jaws in one mesh | 33 | 0 | 767 | 0 |
| vise in one piece | 115 | 0 | 244 | 441 |

The last number is the price: one shell, with the opening of the vise inside its box. With one
box for each mesh, the two jaws had 482 of 800 too, so point 5 was added. The 29 shipped examples have
no newly held job. Only one of them has fixtures (`guide-workholding`), so they say little here.

**Dropped.**

- A refusal of each unread fixture, wherever it stands: a right job with an imported vise would stop.
- A refusal at the import: a user repairs the mesh after the import.
- A warning only: the issue is about a job that posts.
- A box for each open shell: a mesh that is torn in two has steel between the two pieces.
- A guess of the inside from most of the rays: a gap can be where the ray goes.

**Limits.**

- An open vise in one piece holds a right job when the tool goes into its opening. Repair Model
  closes a small gap.
- Steel that is missing outside the drawn box is not known, unless the shape is flat.
- The turn to the first pose (#9993) and the index swing read the fixtures of their own setup only.
- Outside the stock a fixture of another setup says nothing, as each closed one.

**Cost to change later.** Small: one file, one line in the gate and one in `fixture_findings`. One check of
all solids at the post (#10170) can take it in.
