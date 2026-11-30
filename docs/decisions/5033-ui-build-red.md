# 5033 - main red: ui build and Stock page names

## Chosen

- `fields.rs` `combo_with_missing` returns `()`. `name_by_row` now returns a
  `Response`, so the tail call got a `;`. This fixes the build error E0308.
- `tool_cutting_rows.rs`: drop the unused `named` import (clippy `-D warnings`).
- `stock_face_to_size.rs`: the Tool combo is named by its row label with
  `named_by`. Before, the census test `layout_page_stock` found it unnamed.
- The row label is now "Facing tool". The quick-op row on the same page is
  "Tool". With two combos called "Tool", `stock_quick_op` could not find one.

## Why

The build error hid two UI test failures. They showed after the build was green.

## Dropped

- Scoping the quick-op test query instead of renaming. A scoped query would
  leave two combos with one accessible name on one page.
