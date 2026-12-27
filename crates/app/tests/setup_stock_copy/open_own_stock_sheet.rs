//! #9414: the stock is five blocks, and the one in the middle has no top but
//! two sides. The closed blocks beside it hid the gap from the edge count, so a
//! Drill went at rapid into the block there and the job posted.
//!
//! Provenance: the job of the issue, our own synthetic meshes; no vendor
//! material.
//!
//! Gate map (#9414): covers app::setup_stock_open, app::pick (winding),
//! app::posting.

use super::*;

fn block(x: f64, y: f64) -> Vec<Triangle> {
    cube(Point3::new(x, y, 0.0), Point3::new(x + 20.0, y + 20.0, 12.0)).facets.to_vec()
}

fn other_side(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect()
}

/// `middle` at X10..30 Y-10..10, with a closed block against each side.
fn five(middle: &[Vec<Triangle>]) -> Vec<Triangle> {
    let around = [(-10.0, -10.0), (30.0, -10.0), (10.0, -30.0), (10.0, 10.0)];
    around.iter().flat_map(|(x, y)| block(*x, *y)).chain(middle.concat()).collect()
}

/// The rows of the issue, and a closed block that also has two sides.
fn rows() -> [(&'static str, Vec<Triangle>, bool); 4] {
    let whole = block(10.0, -10.0);
    let no_top: Vec<Triangle> = whole.iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z < 12.0)).copied().collect();
    [
        ("closed", five(std::slice::from_ref(&whole)), false),
        ("closed, two sides", five(&[whole.clone(), other_side(&whole)]), false),
        ("no top, one side", five(std::slice::from_ref(&no_top)), true),
        ("no top, two sides", five(&[no_top.clone(), other_side(&no_top)]), true),
    ]
}

#[test]
fn a_drill_into_a_sheet_between_closed_blocks_does_not_post() {
    for (what, facets, is_open) in rows() {
        let mut j = Job::new(facets, 1);
        j.drill("First", 13.0, &[(20.0, 20.0)]);
        j.drill("Last", 9.0, &[(20.0, 0.0)]);
        j.h.execute(&j.world, RegenerateProgram::new(&j.world));
        let (posted, lines) = (j.post(), named(&j.world));
        assert!(posted.is_err(), "{what}");
        assert_eq!(lines.len(), usize::from(is_open), "{what}: {lines:?}");
        assert!(lines.iter().all(|l| l.contains("setup 'Setup1'") && l.contains("'blank'")), "{what}: {lines:?}");
    }
}

/// The two holes start over the stock, so only the mesh can hold the job.
#[test]
fn a_right_job_on_closed_blocks_still_posts() {
    for (what, facets, is_open) in rows() {
        let mut j = Job::new(facets, 1);
        j.drill("First", 13.0, &[(20.0, 20.0)]);
        j.drill("Last", 13.0, &[(20.0, 0.0)]);
        j.h.execute(&j.world, RegenerateProgram::new(&j.world));
        let posted = j.post();
        assert_eq!(posted.is_err(), is_open, "{what}: {posted:?}");
    }
}
