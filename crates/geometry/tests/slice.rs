//! Slicer tests: mesh-crossing cycles in, normalized regions out. Goldens
//! are hand-computable prisms; degenerate meshes must error, never panic
//! (Prime Directive).
//!
//! Gate map (M4.4): covers camcraft_geometry::geo2d,
//! camcraft_geometry::geometry.

use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::geometry::slice::{self, SliceError};
use camcraft_geometry::geometry::{cube, cylinder, Point3, Triangle};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * b.max(1.0).abs()
}

/// Vertical walls of an extruded closed polygon (XY ring, z in [z0, z1]).
/// Caps are irrelevant to an interior slice, so prisms are walls only.
fn prism(poly: &[(f64, f64)], z0: f64, z1: f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (x0, y0) = poly[i];
        let (x1, y1) = poly[(i + 1) % n];
        let (a, b) = (Point3::new(x0, y0, z0), Point3::new(x1, y1, z0));
        let (c, d) = (Point3::new(x1, y1, z1), Point3::new(x0, y0, z1));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
    f
}

#[test]
fn cube_mid_slice_yields_one_exact_loop() {
    let m = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0));
    let r = slice::slice(&m.facets, 2.5).expect("interior slice");
    assert_eq!(r.loops().len(), 1);
    assert!(close(r.area(), 100.0));
    assert!(r.contains(Point2::new(5.0, 5.0)));
    assert!(!r.contains(Point2::new(10.5, 5.0)));
}

#[test]
fn half_open_in_z_top_finds_the_outline_bottom_finds_nothing() {
    // The deliberate asymmetry of the straddle rule, pinned: z-max slices
    // hit (their vertices are "at-or-above"), z-min slices miss.
    let m = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0));
    let top = slice::slice(&m.facets, 5.0).expect("z-max is a closed outline");
    assert!(close(top.area(), 100.0));
    let bottom = slice::slice(&m.facets, 0.0).expect("z-min is empty");
    assert!(bottom.is_empty());
}

#[test]
fn plate_with_through_hole_slices_outer_and_hole() {
    let mut facets = prism(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)], 0.0, 3.0);
    facets.extend(prism(&[(8.0, 8.0), (12.0, 8.0), (12.0, 12.0), (8.0, 12.0)], 0.0, 3.0));
    let r = slice::slice(&facets, 1.5).expect("interior slice");
    assert_eq!(r.loops().len(), 2, "outer plus hole, orientation normalized");
    assert!(close(r.area(), 400.0 - 16.0));
    assert!(r.contains(Point2::new(1.0, 1.0)));
    assert!(!r.contains(Point2::new(10.0, 10.0)), "in the hole");
}

#[test]
fn open_sheet_slice_is_refused_not_half_used() {
    let facets = vec![Triangle::new(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(10.0, 0.0, 0.0),
        Point3::new(5.0, 5.0, 10.0),
    )];
    let e = slice::slice(&facets, 5.0);
    assert!(
        matches!(e, Err(SliceError::Open { dangling: 2, .. })),
        "one chord has two dangling ends: {e:?}"
    );
}

#[test]
fn cylinder_slice_is_the_inscribed_polygon() {
    // Same 32-gon the viewport renders and pick reads: chord at mid height.
    let m = cylinder(20.0, 6.0, 32);
    let r = slice::slice(&m.facets, 3.0).expect("interior slice");
    assert_eq!(r.loops().len(), 1);
    let exact = 0.5 * 10.0f64.powi(2) * 32.0 * (2.0 * std::f64::consts::PI / 32.0).sin();
    assert!(close(r.area(), exact), "{} vs {exact}", r.area());
    // Wall triangulation diagonals cross the plane too, but their
    // collinear crossings are stripped (#5356): only the 32 corners stay.
    assert_eq!(r.loops()[0].points().len(), 32);
    for p in r.loops()[0].points() {
        let rad = (p.x * p.x + p.y * p.y).sqrt();
        assert!((9.951..=10.001).contains(&rad), "vertex {p:?} radius {rad}");
    }
}

#[test]
fn l_prism_footprint_unions_its_slices() {
    let l = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (4.0, 4.0), (4.0, 10.0), (0.0, 10.0)];
    let facets = prism(&l, 0.0, 2.0);
    let r = slice::project(&facets, 8).expect("prism projects");
    assert_eq!(r.loops().len(), 1);
    assert!(close(r.area(), 100.0 - 36.0));
    assert!(r.contains(Point2::new(8.0, 2.0)));
    assert!(!r.contains(Point2::new(7.0, 7.0)), "cutout corner");
}

#[test]
fn repeated_projection_tracks_changed_placement_and_flat_errors() {
    let a = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0));
    let moved = cube(Point3::new(20.0, 0.0, 0.0), Point3::new(30.0, 10.0, 5.0));
    let first = slice::project(&a.facets, 16).expect("first footprint");
    assert_eq!(slice::project(&a.facets, 16).expect("repeat"), first);
    let second = slice::project(&moved.facets, 16).expect("moved footprint");
    assert!(!second.contains(Point2::new(5.0, 5.0)));
    assert!(second.contains(Point2::new(25.0, 5.0)));
    let flat = [Triangle::new(
        Point3::new(0.0, 0.0, 2.0),
        Point3::new(1.0, 0.0, 2.0),
        Point3::new(0.0, 1.0, 2.0),
    )];
    assert_eq!(slice::project(&flat, 16), slice::project(&flat, 16));
}

#[test]
fn figure_eight_section_decomposes_into_lobes() {
    // Two lobes touching along a vertical line: a real (non-manifold
    // contact) solid. Slicing must keep both lobes - the even-odd reading
    // of the crossing - where sketch input would be refused.
    let facets = prism(&[(0.0, 0.0), (2.0, 2.0), (2.0, 0.0), (0.0, 2.0)], 0.0, 3.0);
    let r = slice::project(&facets, 4).expect("lobes project");
    assert_eq!(r.loops().len(), 2, "the crossing splits into two lobes");
    assert!(close(r.area(), 2.0), "{}", r.area());
    assert!(r.contains(Point2::new(0.5, 1.0)));
    assert!(r.contains(Point2::new(1.5, 1.0)));
    assert!(!r.contains(Point2::new(1.0, 0.2)), "outside both lobes");
}

#[test]
fn flat_model_and_garbage_are_refused() {
    let sheet = vec![Triangle::new(
        Point3::new(0.0, 0.0, 2.0),
        Point3::new(1.0, 0.0, 2.0),
        Point3::new(0.0, 1.0, 2.0),
    )];
    assert!(matches!(
        slice::project(&sheet, 4),
        Err(SliceError::Flat { .. })
    ));
    assert!(slice::project(&[], 4).map(|r| r.is_empty()).unwrap_or(false));
    assert!(matches!(
        slice::slice(&sheet, f64::NAN),
        Err(SliceError::Invalid(_))
    ));
    let huge = vec![Triangle::new(
        Point3::new(1e13, 0.0, 0.0),
        Point3::new(0.0, 1.0, 1.0),
        Point3::new(1.0, 0.0, 1.0),
    )];
    assert!(matches!(
        slice::slice(&huge, 0.5),
        Err(SliceError::Geo(camcraft_geometry::geo2d::GeoError::OutOfRange))
    ));
    assert!(matches!(
        slice::slice(&[sheet[0], huge[0]][..], 0.5),
        Err(SliceError::Geo(_))
    ));
}

#[test]
fn degenerate_soup_never_panics() {
    // Deterministic LCG soup: zero-area, collinear, dust-scale, grazing
    // heights. Every Ok/Err is fine; a hang or panic fails the run.
    let mut state = 0xDEADBEEFCAFEBABEu64;
    let mut rnd = move || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 40) as f64 / (1u64 << 24) as f64) - 0.5
    };
    for case in 0..200 {
        let span = match case % 3 {
            0 => 5.0,
            1 => 1e-6,
            _ => 400.0,
        };
        let mut facets = Vec::new();
        for _ in 0..(3 + case % 5) {
            facets.push(Triangle::new(
                Point3::new(rnd() * span, rnd() * span, rnd() * span),
                Point3::new(rnd() * span, rnd() * span, rnd() * span),
                Point3::new(rnd() * span, rnd() * span, rnd() * span),
            ));
        }
        let _ = slice::slice(&facets, 0.0);
        let _ = slice::slice(&facets, span * 0.5);
        let _ = slice::slice(&facets, -span);
        let _ = slice::project(&facets, 6);
    }
}

/// #241: a closed box whose shared corners are not bit-identical - one
/// wall carries a corner column at x = 10.0000005, its neighbour at
/// 10.0000004 (an imported mesh's sub-micrometre scatter). The two
/// crossing points straddle the 1 um rounding boundary; they are one
/// point, and the slice is the box, not an "open mesh" refusal.
#[test]
fn sub_micrometre_corner_scatter_still_welds_into_a_closed_slice() {
    let (xa, xb) = (10.000_000_5, 10.000_000_4);
    let wall = |p: (f64, f64), q: (f64, f64)| {
        let (a, b) = (Point3::new(p.0, p.1, 0.0), Point3::new(q.0, q.1, 0.0));
        let (c, d) = (Point3::new(q.0, q.1, 5.0), Point3::new(p.0, p.1, 5.0));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    let mut f = Vec::new();
    f.extend(wall((0.0, 0.0), (xa, 0.0)));
    f.extend(wall((xb, 0.0), (10.0, 10.0)));
    f.extend(wall((10.0, 10.0), (0.0, 10.0)));
    f.extend(wall((0.0, 10.0), (0.0, 0.0)));
    let r = slice::slice(&f, 2.5).expect("a closed box slices closed");
    assert_eq!(r.loops().len(), 1);
    assert!(close(r.area(), 100.0), "area {}", r.area());
    let sil = slice::project(&f, 8).expect("and projects");
    assert!(close(sil.area(), 100.0), "area {}", sil.area());
}

/// The walls of a faceted cylinder standing at the fig8 waist's place: 48
/// planar quads, each split by one diagonal. `seed` 0 is the plain mesh;
/// any other seed is the same solid as a second platform's tessellator
/// would hand it over - each vertex moved by up to 2 ULP, each quad's
/// diagonal picked the other way on a coin flip. Built with + - * / only
/// (a rational circle parametrization, no libm), so every host computes
/// bit-identical input.
fn waist_walls(seed: u64) -> (Vec<Triangle>, Vec<(f64, f64)>) {
    const HALF: usize = 24;
    let (cx, cy, r) = (-43.5, 100.3, 13.37);
    let mut ring: Vec<(f64, f64)> = Vec::new();
    for side in [1.0, -1.0] {
        for j in 0..HALF {
            let t = -1.0 + 2.0 * j as f64 / HALF as f64;
            let d = 1.0 + t * t;
            ring.push((cx + side * r * (1.0 - t * t) / d, cy + side * 2.0 * r * t / d));
        }
    }
    let mut state = seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03;
    let mut next = move || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as i64
    };
    let mut nudge = |v: f64| {
        if seed == 0 {
            return v;
        }
        f64::from_bits((v.to_bits() as i64 + (next() % 5 - 2)) as u64)
    };
    let n = ring.len();
    let bottom: Vec<Point3> = ring.iter().map(|&(x, y)| Point3::new(nudge(x), nudge(y), -4.0)).collect();
    let top: Vec<Point3> = ring.iter().map(|&(x, y)| Point3::new(nudge(x), nudge(y), nudge(6.0))).collect();
    let mut flip = move || seed != 0 && next() % 2 == 0;
    let mut f = Vec::new();
    for i in 0..n {
        let (a, b, c, d) = (bottom[i], bottom[(i + 1) % n], top[(i + 1) % n], top[i]);
        if flip() {
            f.push(Triangle::new(a, b, d));
            f.push(Triangle::new(b, c, d));
        } else {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    (f, ring)
}

/// Every vertex of a region on the 1 nm lattice, sorted: the loop set
/// without its start vertex or loop order.
fn lattice(r: &camcraft_geometry::geo2d::Region) -> Vec<(i64, i64)> {
    let mut v: Vec<(i64, i64)> = r
        .loops()
        .iter()
        .flat_map(|l| l.points().iter())
        .map(|p| ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64))
        .collect();
    v.sort_unstable();
    v
}

/// #5356: the slice of a faceted wall must not depend on input noise far
/// below the 1 nm lattice - the last bits of a vertex, or which diagonal
/// splits a planar quad. Those are what differ between the x86_64 and the
/// arm64 tessellation of `fig8.step`'s waist cylinder, and each used to
/// leave a different near-collinear vertex on every wall chord (the
/// diagonal's crossing, snapped up to 0.7 nm off the chord), which the
/// later unions and offsets then cut at platform-dependent points. The
/// region must hold the wall-edge crossings and nothing else, and be the
/// same vertex set for every such mesh of the one solid.
#[test]
fn waist_slice_ignores_sub_lattice_mesh_noise() {
    let (plain, ring) = waist_walls(0);
    let z = 1.7;
    let base = slice::slice(&plain, z).expect("the plain mesh slices");
    assert_eq!(base.loops().len(), 1);
    let expect: Vec<(i64, i64)> = {
        let mut v: Vec<(i64, i64)> =
            ring.iter().map(|&(x, y)| ((x * 1e6).round() as i64, (y * 1e6).round() as i64)).collect();
        v.sort_unstable();
        v
    };
    assert_eq!(
        lattice(&base),
        expect,
        "the slice is the 48 wall-edge crossings: no diagonal crossing survives"
    );
    for seed in 1..=16u64 {
        let (noisy, _) = waist_walls(seed);
        assert_ne!(noisy, plain, "seed {seed} must change the mesh");
        let got = slice::slice(&noisy, z).expect("the noisy mesh slices");
        assert_eq!(lattice(&got), expect, "seed {seed}: sub-lattice noise moved the region");
        // The consumer's view: united with a neighbour, as the boundary
        // context unites sections, the two meshes still give one region.
        let block = slice::slice(&prism(&[(-50.0, 95.0), (-40.0, 95.0), (-40.0, 105.0), (-50.0, 105.0)], -4.0, 6.0), z)
            .expect("block");
        assert_eq!(
            lattice(&got.union(&block).expect("union")),
            lattice(&base.union(&block).expect("union")),
            "seed {seed}: the union with a neighbour differs"
        );
    }
}

/// The weld tolerance stays a micrometre-scale law: a real 0.1 mm gap in
/// a wall is still an open mesh, refused by name.
#[test]
fn a_tenth_of_a_millimetre_gap_is_still_open() {
    let wall = |p: (f64, f64), q: (f64, f64)| {
        let (a, b) = (Point3::new(p.0, p.1, 0.0), Point3::new(q.0, q.1, 0.0));
        let (c, d) = (Point3::new(q.0, q.1, 5.0), Point3::new(p.0, p.1, 5.0));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    let mut f = Vec::new();
    f.extend(wall((0.0, 0.0), (9.9, 0.0)));
    f.extend(wall((10.0, 0.0), (10.0, 10.0)));
    f.extend(wall((10.0, 10.0), (0.0, 10.0)));
    f.extend(wall((0.0, 10.0), (0.0, 0.0)));
    assert!(matches!(slice::slice(&f, 2.5), Err(SliceError::Open { .. })));
}
