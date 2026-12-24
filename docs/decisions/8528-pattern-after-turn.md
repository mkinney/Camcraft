## #8528 - A pattern folder waits for one look after the part was turned

**Decided.** A turn of the part does not turn the directions of a pattern folder. It marks the folder, in the same undo step. A marked folder that makes a copy away from copy 1 refuses the post, by its label, until the user gives the pattern again or confirms it.

| Case | What occurs |
|---|---|
| A turn or a flip of the part in the setup, in a linked setup, or of the model itself, by any angle about any axis | The folder is marked when a member turns with the part |
| A plain shift | No mark: each copy goes along with its member |
| A member on a DXF profile | The folder is marked when the profile turns: with its stock, or by `MoveSketch`. A part that turns below a stock that stands still does not mark it |
| A suppressed folder, or one with copy 1 only | Marked, but not refused. It is refused when a different copy comes back |
| The pattern is given again, also the same one, or the folder is marked as reviewed | The mark goes away, as one undo step |
| A change of the order, the suppression, the members or one copy | The mark stays: it does not answer the question |

**Why.** The folder does not say what its copies are. The copies of one hole belong to the part and must turn with it. The copies of a whole part belong to the table and must stay. The numbers are the same in the two cases. A wrong guess cuts at a wrong place with no sign, so the user answers one time.

**The file.** The folder states `direction`: `turned` while it waits, `checked` when it does not wait and its setup holds the part turned. A folder of a turned setup with no statement comes from an older version, and waits for one look (the rule of #8412). A part that lies as modelled adds no key. There is no new file version.

**The same refusal in two places.** The post and the fixture clearance report read the same function, `pattern_folder::turn_hold`.

**MCP.** `mark_operation_reviewed` also takes a pattern folder, and `get_job` shows `needs_review` on a folder that waits. A new tool would do the same thing under a second name.

**Dropped.**
- To turn the directions with the part: it moves the copies of a whole part off their vises.
- A field "belongs to the part or to the table": it asks each user at each folder, also those who never turn a part. It can come later and use the same mark for older folders.
- A note that does not hold the post: the program is wrong with no sign on the machine.
- To see that a second turn took the first one back: undo does that. A turn back by a new command asks for one look.

**Not covered.**
- A project where an older version moved the model itself, with no alignment in the setup: the file has no sign of it (the same limit as #8412).
- A button in the app: pattern folders have no page yet (#3016). The refusal names the two ways, and both are MCP tools now.

**Cost to change later.** Small: one field of the folder and one key in the file.
