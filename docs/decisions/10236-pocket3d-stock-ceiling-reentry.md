# Issue #10236: Check setup `stock_top` for 3D Pocket pass restarts and plunges without altering `Approach::material_top`

## Context

When setup stock stands above a 3D Pocket's `top_z` by no more than `plunge_height` (e.g. `stock_top = 7.7`, `top_z = 6.0`, `plunge_height = 2.0`), every vertical rapid stops at `>= top_z + plunge_height = 8.0 > 7.7`. Because `top_stock::dives_into` (`crates/app/src/operation/top_stock.rs`) checks only `MoveKind::Rapid`, `Approach::material_top` stays `None` and `Pocket3DParams::material_top()` returns `top_z` (`6.0`). Inside `crates/motion/src/machining3d/`, `descent::mat_top` previously read only `material_top()`, causing `reentry::reenter`, `plunge_law::guard`, crossing hops, and HSM microlift landings on the first cut level (`prev_cut == None`) to treat `Z = 6.0` as the solid surface and silently plunge straight down 1.7 mm into `Z = 7.7` uncut stock.

## Decision

Keep `Approach::material_top` and `top_stock::dives_into` rapid-only, and add `Pocket3DParams::stock_ceiling()` (`material_top().max(stock_top)` when finite) plus `descent::solid_top()` inside `crates/motion/src/machining3d/`:
- Use `solid_top` / `stock_ceiling` strictly for solid-intersection checks and plunge-law guards (`reentry::reenter`, `descent::feed_down`'s `plunge_law::guard`, `descent::descend`'s sweep-capped `Arc` check, `level_ctx`'s `hop_over_leg` and `plunge_from_top`, `ladder`'s microlift landing, and `hsm`'s non-wrap landing) plus `troch::Run`.
- Keep rapid traverse / plunge-height clearance calculations on `mat_top` / `material_top()`.
- Clear `links.approach.stock_top = None` inside `developed_entry::level_params` whenever `seam.is_some()` (and guard `hsm::plan_level`'s landing with `if seam.is_some() { p.material_top() } else { p.stock_ceiling() }`), because `RotaryOffset` converts `top_z` into radial `rho` coordinates while `links.approach.stock_top` remains in world Z.
- Salt `stamp_10236` for `Pocket3D` and `MultiAxisRough` caches when setup `stock_top` stands strictly above the resolved `top_z` (`stock_top > top_z + 1e-6`), leaving `top_z >= stock_top` caches unchanged.

## Alternatives Considered

- **Changing `top_stock::dives_into` to also scan `MoveKind::Plunge` or `Feed` moves:** Rejected because four existing tests in `crates/app/tests/operations/` (`contour_carried_arc`, `contour_arc_thin_dive`, `contour_carried_bore`) explicitly assert that `material_top` is NOT carried when only non-rapid moves descend below `stock_top` (issues `#9038`, `#9115`). Changing `dives_into` would break that contract.
- **Replacing `material_top()` globally in `descent::mat_top`:** Rejected because `mat_top` also controls rapid start heights (`hz = top + plunge_height`); raising `mat_top` to `stock_top` for rapid heights would alter rapid/ramp heights even when rapid dives were not carried, whereas scoping `solid_top`/`stock_ceiling` to solid-detection and plunge guards fixes #10236 without shifting unrelated rapid/ramp elevations.

## Consequences

- First-level pass restarts, crossing hops, and non-centre-cutting plunges in 3D roughing now respect setup `stock_top` even when `top_z < stock_top <= top_z + plunge_height`.
- `RotaryOffset` cylindrical wrap coordinates remain isolated from world-Z `stock_top`.
- Saved `Pocket3D` and `MultiAxisRough` caches read Stale once via `stamp_10236` so unsafe prior toolpaths cannot post.
