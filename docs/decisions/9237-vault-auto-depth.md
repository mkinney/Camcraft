## #9237 - Circular vault, Pass start Auto: step the core the outer ring left

**What was decided.** With Pass start Auto, an inner vault ring still cuts the
floor of its outer neighbor as one of its levels. It no longer opens on that
floor. From Top Z down to that floor it takes the same stepdown ladder as the
rest of the ring, then the ladder it already cut from the floor to its own
band. A Helix whose diameter fits in the stepover drops at most one stepdown
per turn: `approach.helix_pitch` and `links.helix_pitch` are capped at the
stepdown, and a steeper `helix_angle` is cleared so the angle cannot ignore
the cap. A pitch the user already set finer than the stepdown stays. A Helix
whose diameter is at most the stepover keeps its arc. A wider Helix would
cross the next ring, because every ring now enters near Top Z. A tool that
cuts at its centre is fed straight down, and the path says so. A tool that
does not cut at its centre is refused by name and posts no path: that
plunge would enter standing stock. Plunge
and Ramp read the stepped ladder. A saved Auto vault reads Stale once. A
flat Circular, and a vault with Pass start Inside or Outside, keep their
stamps, their pitches and their ladders.

**Why.** The outer ring's floor is the stock only at the outer side of the
inner tool. The core inside that floor still stands at Top Z. Opening on the
floor feeds through that core: 4.32 mm at the R7 ring and 7.68 mm at the R3
ring of the reported job (R20, D10, stepover 4, Top Z 20, Bottom Z 8), at a
2, 3 or 4 mm stepdown. After that ladder, the posted Helix of radius 4 still
bit 3.971 mm at stock radius 19.160 (tool center 14.217, Z 14.867, stock
there still at 18.839). That point is the rim the skipped outer ring never
stepped, and it is below the bowl (about 19.02). The default entry pitch is
0, which means one turn drops two helix radii (8 mm at radius 4). The same
XY is visited once per turn, so the bite is that drop. The entry helix reads
`Approach::entry_pitch`, not `links.helix_pitch` (that field is the
transition). Capping the entry pitch at one stepdown caps the bite. The end
of each ring is still its own band floor, so the bowl is the same shape.

**Dropped.**

- Giving Auto the full ladder Pass start Outside already uses, and flying
  its helices the way a forced order does. That drops the opening plane when
  it is off the step grid, and it walks the same entries as #9231, which is
  still open. The opening plane stays a level.
- Refusing the job, or only naming the depth in a note, when the opening
  bite can be stepped. A posted path that is still too deep would remain
  wrong output. This is not the wide helix of a tool that cannot cut at
  its centre: that plunge is refused by name.
- Stepping stock that stands above Top Z on the inner rings. The rim ring
  already ladders that stock. The reported jobs have no stock above Top Z.
- A flat circle outward of the ring, at an inner ring's level. The bowl at
  the rim is Top Z, so that circle would gouge it.
- A flat circle inward, at `rho - helix radius`, between levels. It did
  not change the rim bite. The pitch cap keeps a helix that fits the gap
  to one stepdown, because the same XY is visited once per turn.
- Keeping a helix wider than the stepover on that ladder. On the reported
  helix of radius 4 the arcs of two rings cross above Top Z (feed moves
  at about (7, 0, 21) and (3, 0, 21.5)). A centre-cutting tool plunges,
  and the path says so. A tool that does not cut at its centre is refused
  by name (`entry refused: the tool is not centre-cutting`). The smallest
  stepover that still holds the helix is its diameter.
- Pulling the helix in with `Cert::RingDisk` or the local helix flag. That
  is the #9231 path, and it can refuse or cross. The pitch cap leaves the
  helix where the planner put it and limits the drop.

**Cost to change later.** `steps_down_to` in `circular_levels.rs`, the
pitch cap in `circular.rs`, and the Auto vault salt. Putting the inner
rings back on the opening plane is deleting that call and the cap.
