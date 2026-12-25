+++
title = "Workholding and fixtures"
description = "Vises, plates, accessories, chucks and imported fixtures, and what the checks do with them."
weight = 2
aliases = ["guide/workholding/"]
+++

A fixture is steel the machine must not hit. CamCraft keeps it in the
collision checks. The post gate reads the fixtures live. A tool or holder that
would hit a vise jaw or a clamp is refused by name before anything posts.
Model the workholding: this makes a verify worth trusting. A fixture is never
machined. An operation whose source is a fixture is refused.

Everything below is added on the setup's {{ <icon name="tree-fixture" /> }}
**Fixtures** node in the browser. Each setup holds its own fixtures. Every
placement or edit is one undo step. Each action also has an MCP tool, named
under each kind.

## Built-in vises

**Add built-in vise…** opens a dialog with a size (jaw width) list and a
**5-axis self-centering** list. A standard vise has a fixed jaw and a moving
jaw. A self-centering vise closes both jaws on its centre, so the stock is
centred. **Place** puts the vise on the machine, fitted to the setup's stock.
Before you place it, the dialog shows where the vise will be and how far the
jaws open. If the setup has no stock yet, the dialog says so and offers **Open
the Stock page**. With **Fit to the stock** ticked, **Turn about Z (yaw)**
accepts quarter turns (`0`, `90`, `180` or `270` degrees) so the jaws clamp
across Y or X. If the stock is too wide at the current turn and a 90 degree
turn would fit, the refusal names that turn.

On the vise's row, **Jaw opening** with **Set opening** edits the opening,
and **Open to stock** closes the moving jaw against the stock. MCP:
`add_builtin_vise` (with optional `turn_deg` when `fit_to_stock` is true),
`set_vise`.

## Accessories

**Add accessory…** adds parallels, a 1-2-3 block, a step block, a strap clamp
or a soft jaw. CamCraft makes each one from a few dimensions that you can edit
later. MCP: `add_accessory`, `set_accessory`.

A soft jaw can start from one of nine stock presets (ready-made sizes). The
sizes are length x height x thickness, in inches:

- 4 in jaws of 4 x 2 x 1 and 4 x 1.5 x 1;
- a 5 in jaw of 5.2 x 2 x 1;
- 6 in jaws of 6 x 2 x 0.75, 6 x 2 x 1, 6 x 2 x 1.5 and 6 x 2.5 x 1;
- 8 in jaws of 8 x 3 x 1 and 8 x 3 x 1.5.

The list is a convenience, not a vendor catalog. A jaw also records its bolt
centres, its screw (plain text of at most 40 characters) and its material,
`aluminum` or `steel`. The bolt centres must be positive and smaller than the
jaw width. Nothing reads the material yet. MCP `add_accessory` takes `preset`;
`add_accessory` and `set_accessory` take `bolt_centres`, `screw` and
`material`. Older projects load unchanged.

![Built-in six inch vise holding stock on parallels, with face and contour toolpaths that stay clear of the jaws](../../../images/guide/workholding-vise-toolpath.png)

The same dialog adds a lathe chuck: a 3-jaw chuck, a 4-jaw chuck or a collet
chuck. With **Fit to the stock** ticked, the chuck closes on the setup's round
stock, with its face at the stock's underside. If the stock is round, the box
is already ticked when the dialog opens. A jaw chuck has two more choices:

- **Grip**: **Outside** or **Inside (in a bore)**. With **Outside**, the jaws
  close on the work. With **Inside (in a bore)**, the jaws open into the
  work's bore. The grip diameter is that bore, and the jaws run inward from
  it. An inside grip is placed by position, because the stock does not state
  its bore.
- **Step height** and **Step depth**: stepped jaws. The work sits on the step,
  so a fitted chuck's face is the step height below the stock. Leave both at 0
  for plain jaws.

## Fixture plates and mod vises

**Add fixture plate…** adds a grid (tooling) plate: size, hole pitch, first
hole offset and thread. Locations on the grid are named like a spreadsheet
cell. A plate row offers **Add mod vise pair…**, with **Place pair**. The pair
is a fixed jaw block and an adjustable jaw block, bolted to the grid holes
that you choose. **Edit jaw block…** has **Set figures** and **Re-fit to
stock**. CamCraft can detect the grid of an imported plate. Built-in plates
are drawn solid (holes filled), which is the safe side for the checks. MCP:
`add_fixture_plate`, `set_fixture_plate`, `add_mod_vise_pair`,
`place_on_plate`, `detect_plate_grid`, `get_plate_grid`.

## Imported fixtures and the library

**Import fixture…** reads a mesh or STEP file as a fixture. The steps for a
vendor model (units check, orientation, placement) are in the
[vendor fixtures page](https://github.com/NeoTech/Camcraft/blob/main/docs/user-guide/vendor-fixtures.md).
**Save fixture to library…** keeps a fixture (it asks before it replaces a
same-named entry). **Insert from library…** places a saved one in another
setup or document. MCP: `add_fixture`.

The library windows show the library file at the top and keep their buttons in
a fixed footer. **Save fixture to library** has a check box for each fixture
of the setup, a **Placed by** choice (**Model origin** or **Bottom centre**)
and an optional **Note**. **Insert from library** lists the saved fixtures
with their facet count and note. It also takes the datum: the position (X, Y,
Z and three turns) where the fixture goes in the setup. The **Replace in the
library** and **Delete from the library** questions open over the window. A
delete edits the library file and cannot be undone. Enter answers neither
question; click **Replace** or **Delete**. Cancel or Escape closes only the
question and keeps the window.

Place a fixture on its row with **Place…** (X, Y, Z and yaw) or **Locate
part…**. **Locate part…** mates a part face or vertex to a fixture face or
vertex (one to three mates, such as a floor, a jaw and a stop). A placement
that puts the part, or the stock, inside the fixture gives a warning. The
warning names both and a point near the overlap. It is a warning, not a
refusal, because a vise is often drawn closed on a nominal part.

## Turning workholding

A chuck is a built-in accessory (above) or an imported or library fixture.
Leave **Fixed (does not turn with the part)** off for a chuck, which turns
with the part. Tick it for a tailstock or a table. These stand still while a
rotary axis turns the part, and they are checked in the machine frame.

A lathe or mill-turn (live tooling) setup also has **Workholding max rpm** on
the Setups page (**Apply rpm** / **Clear rpm**). This is the rated maximum of
the chuck or collet. CamCraft applies it this way:

- Constant surface speed (G96) is limited to the lowest of the machine's, the
  tool's and the workholding's maximum.
- A constant-rpm (G97) operation over it is refused at the post. CamCraft
  never reduces the rpm silently. The cut was planned at that rpm, so you must
  decide on the fix.
- For turning the work on the C axis (live tooling), the machine's C rate is
  checked against the limit.

MCP: `set_workholding_max_rpm`.

A lathe holder body is also judged against the setup's workholding. The
workholding here is chuck jaws, which turn with the part, and steel that
stands still. A tailstock or a steady rest is such steel.

When a 4th axis that turns the work about X indexes, the post checks the
turning work. The work must stay clear of the face that the rotary is bolted
to and of the fixed fixtures along it. A collision refuses the post by name.
Fixed steel that the swing check cannot read is named as not judged.

## Router and plasma

CamCraft has no vacuum table or slat model. For a flat sheet on a router,
[Sheet job](@/guide/check-and-post/machines.md) states:

- the sheet;
- where Z zero is (the sheet top or the spoilboard);
- the through-cut allowance (how deep a through cut goes into the spoilboard);
- the clamp clearance.

Fixtures are steel to avoid, so a screw or a clamp can be modelled as an
imported or accessory fixture. Nothing holds the sheet for you.

## Second setups

**New setup** with **Carry stock and WCS over** ticked copies the stock and
work offset. Then change the position of the copy to describe the re-clamp.
The stock source of a setup can be what the earlier setup left. Such a setup
reads its fixtures against that carried body. A vise jaw or clamp inside
material that the earlier setup left standing is refused: the setup's fixture
"stands inside the stock carried from" the earlier setup. Move the fixture or
re-check the hold.

**Fit to the stock**, **Open to stock** and the parallels, chuck and mod vise
fits use that carried body too. Take a first setup that faced the top and a
second one that turns the part over. In that case the vise stands under the
faced side, and the jaws close on the material between them. If an operation
of the earlier setup is out of date, the fit is refused by name. Generate the
operation first, or place the vise by position.

A built-in vise in such a setup must stand at that stock. The part must lie on
the vise floor, or on parallels that stand on the floor, and both jaws must
touch it. If not, the Issues card says what is wrong and by how much. The
Fixture check does not pass, and the post is blocked. There are two answers:

- **Seat on the stock** moves the vise with its parallels and closes the
  jaws, in one undo step. Nothing moves before you press it.
- **Part hangs here** says that nothing carries the part and the jaws hold it
  at this height. One reason can be that you took the parallels out. The
  answer covers the height only. When the stock, the jaws, the parallels or
  the vise change, CamCraft asks again.

A part that lies on a plate, a block or parallels without a vise must touch
one of them. A clamp or a stop on the plate does not change that. The nest
floor of a soft jaw counts too. CamCraft does not check yet what the fixtures
stand on. When a vise or a block stands over a plate with a gap, the post
tells you to check those heights.

When the earlier setup separated the part from its frame, only the piece with
the part is held. The frame is still in the stock of the setup. To clamp where
the frame stood, give the setup its own stock. The seat of an imported vise is
not checked, and the post says so. Compare the model with the machine and
press **I checked the seat**. The line then goes away until the stock, a part
or a fixture changes. A round bar that lies down and was machined in an
earlier setup has the same answer. The reason is that its round sides are
known to about half a millimetre only. What is further off blocks the post,
with its distance. MCP: `seat_fixture`.

Soft jaws for op 2 are an accessory in the second setup. See
[Setups](@/guide/set-up/setups.md).

## Common refusals

| You did | You see | Fix |
|---|---|---|
| A tool or holder reaches a fixture | the gate's problem line `<operation>: <hit>`, which names the move and the steel that was hit | move the fixture, or change the toolpath or tool |
| A fixture cannot be judged (an open mesh) | the fixture is judged by its bounding box, which errs on the safe side: it can report a hit where there is none | repair the mesh, or accept the box |
| Placed a fixture inside the part or stock | warning: the part "would sit inside the fixture", or the stock "would sink into the fixture" | place it again or mate it again |
| Chuck jaw inside a carried setup's stock | fixture "stands inside the stock carried from" the earlier setup | move the fixture |
| Vise fitted before the earlier setup faced its seat side | "the stock that 'NAME' leaves starts N mm over its floor" | **Seat on the stock** on its row in Issues |
| Fit in a setup whose earlier operations are out of date | the stock that the earlier setup leaves "is not known" | generate that operation, then fit again |
| G97 over the chuck's rating | "turns the work at N rpm (G97), over setup 'NAME''s workholding maximum of M rpm" | lower the tool's rpm, or state the chuck's real rating |
| C-axis turning over the rating, or no C rate stated | "turns the work on the C axis ... over setup 'NAME''s workholding maximum", or "the machine states no C rate" | state the chuck's real rating or the machine's C rate |
| Edited the opening of an imported fixture | "is not a built-in vise (an imported fixture has a fixed shape)" | model the opening you will use, or use a built-in vise |
| A limit under 1 rpm or above the highest rpm that CamCraft accepts | "a workholding maximum must be at least 1 rpm" | type a real rating |

## Left out

CamCraft has no model of its own for the machining of soft jaws or for
tailstock centres. A stick-out shorter than a vise's depth shows up only as
the holder or tool hitting the jaw. It has no message of its own.
