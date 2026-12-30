## #10182 - An operation that comes to a setup asks when a jaw of another setup is in the stock there

**Decided.** When an operation comes to a setup, and a fixture of another setup is in the stock
that it cuts there, it asks for a review. The post is held until the review. This holds for a
move (`SetOperationSetup`), a paste (`PasteOperation`) and a new operation (`CreateOperation`).

**Why.** #10144 and #10166 read the steps that bring another stock to the operation. Here the stock
and the jaw were there before, and the operation comes to them. The gouge check reads no fixture,
and the strike check of a setup reads the fixtures of that setup only. So the program posted
through the jaw.

**Where the question is.** In the three commands, through `turn_places::comes_to`, and not in
`Places::place`. `Places` says how the places go along with the part. Each paste of the window, MCP
or a script ends in the command, so no caller can leave the question out.

**A new operation asks too.** The issue let the worker choose between a note here and #10170. The
fault is the same one, with the same post, and the call is the same function.

**The note of a new operation.** `LOOSE` says that the part was moved or is a different one. That is
wrong for a new operation, so it has the note `IN_STOCK`, which names the fixture. A move and a paste
keep `LOOSE`, as the other steps of this family do.

**The 5 older rows.** #8605 pinned that a move is silent there. The question of #8605 was only "which
body do the places belong to". Each row has a jaw of Setup1 in the box that the operation cuts in
Setup2, so each of them asks now.

| Test | Row | Why it asks |
|---|---|---|
| `a_place_goes_from_part_to_part_or_stays_and_asks` | none to none, not tilted and tilted | the jaw and the clamp of Setup1 are in the box of Setup2 |
| the same | part to none, not tilted and tilted | the same box |
| `a_new_setup_with_a_second_body_asks` | Setup1 turned, own stock, move | the jaw of Setup1 is in the own box of Setup2 |

The paste rows of these two tests call `Places` alone and not the command. They stay silent, and the
comments of the tests say so. A paste through the command asks, in the new tests.

**What stays silent.** A jaw that is not in that stock; a jaw of the new setup; a vise or a plate that
CamCraft made; an operation on the jaw, or a stock that is made from it; a move that keeps the
setup. The probe of "Probe work offset" also: it finds its target again at each generation, and the
other steps leave it out too (#8684). An inspection reference cuts nothing.

**A paste into the same setup asks too.** The jaw can have come after the copy, and the clipboard does
not say that the user reviewed the first operation with this jaw.

**Dropped.** The question in `Places::place`: a caller of the command that has no `Places` would leave
it out.

**Cost to change later.** Small: one function in `round.rs`, and one call in each of three commands.
