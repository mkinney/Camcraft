## #10299 - A Slot Undercut reads the metal that the slices of a model stock miss

**Decided.** `undercut_law` (`crates/sim/src/verify/undercut.rs`) also reads the thin stock that the 16 slices of the outline miss. `generate` gives it that zone (`air_stock::missed`), as it does for the 3D Pocket and the 2D area kinds (#5681, #5821). Beside the outline, the law takes the highest metal under the disc of the head, the neck or the holder (`top_in_disc.rs`), and not the top of the stock. A scoped salt (`stamp_10299.rs`) marks a saved path Stale one time, only for a Slot Undercut on a stock that has not one section at each height.

**Why.** A flange that is thinner than the distance between two slices is not in the outline. The head went down through it, no law named the move, and the program posted.

**What a user sees.** The move in Z is refused by name, as for a thick flange. A longer run-in, or an operation that cuts the flange away first, releases it.

**Considered and dropped.**

- The top of the stock in the missed zone, as inside the outline. A flange that is fully under the head would then refuse a job that is safe and posts today.
- More slices. Each number of slices leaves a thinner flange that it misses.
- The full silhouette in place of the outline. It would give the top of the stock to each low foot of a casting, for each law that reads the outline.

**Not changed.** Inside the outline the law still takes the top of the stock. The copies of a pattern are #10298.

**Cost to change later.** Small: one match arm in `generate`, one branch in the law, and the salt module.
