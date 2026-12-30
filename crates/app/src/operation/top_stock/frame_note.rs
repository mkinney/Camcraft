//! #9114: the note of a tilted (3+2) operation whose Top is under the declared
//! stock, read along the tool axis: how high that stock stands where the tool
//! goes, and how much of it the first cut can take. The plunge depth law reads
//! world-Z descents and is silent in a tilted plane (#3679), so this text is
//! the one place that gives the depth.
//! Provenance: our own shop-rule diagnostic (#104) over the region read of
//! `top_stock`; no vendor material consulted.

use super::{Region, TOP_STOCK_WARNING, Triangle, Z_TOL, raw_top};
use crate::cl::{MoveKind, Toolpath};

/// The declared stock in the plane's frame.
pub(in crate::operation) struct FrameStock<'a> {
    /// Its facets. `None`: the stock is not known well enough to read.
    pub solid: Option<&'a [Triangle]>,
    /// The highest corner of the stock and the part: never under the stock.
    pub cap: Option<f64>,
}

/// The note of `path` (in the plane's frame), or `None` where no stock stands
/// over `top` in `reach`. The cuts of the operations ahead are not read in a
/// tilted plane, and the text says so. A stock that cannot be read gives its
/// highest corner: more than the real stock, never less.
pub(in crate::operation) fn note_frame(path: &Toolpath, top: Option<f64>, reach: &Region, stock: &FrameStock) -> Option<String> {
    let top = top.filter(|z| z.is_finite())?;
    let over = match stock.solid.filter(|_| !reach.is_empty()).map(|s| raw_top(reach, s)) {
        Some(Ok(z)) => z?,
        Some(Err(_)) | None => stock.cap?,
    };
    // A height that no number can read is no proof of air.
    if over <= top + Z_TOL {
        return None;
    }
    let first = match first_cut(path, over) {
        Some(z) => format!("the first cut at Z{z:.3} can engage up to {:.3} mm", over - z),
        None => String::from("the first cut can engage all of it"),
    };
    Some(format!(
        "{TOP_STOCK_WARNING} the operation's top Z{top:.3} is below the stock top Z{over:.3} over its region, along the tool axis \
         and without the cuts ahead - {first}; raise Top or face first"
    ))
}

/// The height of the first level feed of `path` under the stock top.
fn first_cut(path: &Toolpath, over: f64) -> Option<f64> {
    path.moves
        .iter()
        .find(|m| {
            m.kind != MoveKind::Rapid
                && (m.to.z - m.from.z).abs() <= Z_TOL
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > Z_TOL
                && m.to.z < over - Z_TOL
        })
        .map(|m| m.to.z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::PathBuilder;
    use crate::geo2d::{Loop, Point2};
    use crate::geometry::{Point3, cube};

    fn patch(x0: f64, x1: f64) -> Region {
        let pts = [(x0, 1.0), (x1, 1.0), (x1, 3.0), (x0, 3.0)].map(|(x, y)| Point2::new(x, y)).to_vec();
        Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
    }

    /// A plunge onto `z`, then a level feed.
    fn path(z: f64) -> Toolpath {
        let mut b = PathBuilder::new(Point3::new(1.0, 2.0, 50.0));
        b.push(MoveKind::Plunge, Point3::new(1.0, 2.0, z), Some(300.0));
        b.push(MoveKind::Feed, Point3::new(3.0, 2.0, z), Some(1000.0));
        b.finish()
    }

    /// A low slab, and a tall block beside it.
    fn stock() -> Vec<Triangle> {
        let mut s = cube(Point3::ZERO, Point3::new(5.0, 5.0, 10.0)).facets.to_vec();
        s.extend(cube(Point3::new(10.0, 0.0, 0.0), Point3::new(15.0, 5.0, 20.0)).facets.iter().copied());
        s
    }

    #[test]
    fn the_note_gives_the_depth_of_the_first_cut_in_the_stock_of_the_region() {
        let s = stock();
        let st = FrameStock { solid: Some(&s), cap: Some(33.0) };
        let low = note_frame(&path(4.0), Some(5.0), &patch(1.0, 3.0), &st).expect("stock over Top");
        assert!(low.contains("stock top Z10.000") && low.contains("first cut at Z4.000 can engage up to 6.000 mm"), "{low}");
        let tall = note_frame(&path(4.0), Some(5.0), &patch(11.0, 13.0), &st).expect("stock over Top");
        assert!(tall.contains("up to 16.000 mm"), "{tall}");
    }

    #[test]
    fn no_stock_over_top_in_the_region_gives_no_note() {
        let s = stock();
        let st = FrameStock { solid: Some(&s), cap: Some(33.0) };
        assert_eq!(note_frame(&path(4.0), Some(10.0), &patch(1.0, 3.0), &st), None, "the tall block is not in the region");
        assert_eq!(note_frame(&path(4.0), Some(5.0), &patch(30.0, 32.0), &st), None, "no stock in the region");
    }

    #[test]
    fn a_stock_that_cannot_be_read_gives_its_highest_corner() {
        let blind = FrameStock { solid: None, cap: Some(33.0) };
        let n = note_frame(&path(4.0), Some(5.0), &patch(1.0, 3.0), &blind).expect("the cap");
        assert!(n.contains("up to 29.000 mm"), "{n}");
        let s = stock();
        let n = note_frame(&path(4.0), Some(5.0), &Region::empty(), &FrameStock { solid: Some(&s), cap: Some(33.0) }).expect("the cap");
        assert!(n.contains("up to 29.000 mm"), "{n}");
        let n = note_frame(&Toolpath::new(Vec::new()), Some(5.0), &patch(1.0, 3.0), &blind).expect("the cap");
        assert!(n.contains("can engage all of it"), "{n}");
    }
}
