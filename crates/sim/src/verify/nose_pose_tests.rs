//! The posed nose against points of the nose cylinder. The points share no code with the frame or the height field.

use super::*;
use crate::geometry::{Aabb, Point3, cube};

const LEN: f64 = 110.0;

fn tip_at(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn nose() -> Nose {
    Nose {
        radius: 45.0,
        foot: 70.0,
        allow: 0.01,
    }
}

fn own() -> OwnCut {
    OwnCut {
        radius: 5.0,
        ball: false,
        cone: None,
        corner: None,
        lift: 0.0,
    }
}

fn block() -> (Aabb, Vec<Triangle>) {
    let min = tip_at(-50.0, -60.0, 0.0);
    let max = tip_at(50.0, 60.0, 100.0);
    let mesh = cube(min, max);
    (Aabb { min, max }, mesh.facets.iter().copied().collect())
}

fn go(kind: MoveKind, a: Point3, b: Point3, axis: [f64; 3]) -> Move {
    Move::new(kind, a, b, None).with_axis(axis)
}

fn path_of(moves: Vec<Move>) -> Toolpath {
    Toolpath::new(moves)
}

/// A basis that is not [`TiltedFrame`]: one cross product, then another.
fn side(axis: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let seed = if axis[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = cross(axis, seed);
    let u = scale(u, 1.0 / len3(u));
    (u, cross(axis, u))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn add(p: Point3, d: [f64; 3]) -> Point3 {
    Point3::new(p.x + d[0], p.y + d[1], p.z + d[2])
}

fn len3(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

fn inside(p: Point3, b: &Aabb, margin: f64) -> bool {
    p.x > b.min.x + margin
        && p.x < b.max.x - margin
        && p.y > b.min.y + margin
        && p.y < b.max.y - margin
        && p.z > b.min.z + margin
        && p.z < b.max.z - margin
}

/// A point of the nose cylinder, `margin` mm inside the block. No frame and no field.
fn sampler_hits(tip: Point3, axis: [f64; 3], b: &Aabb, margin: f64) -> bool {
    let (u, v) = side(axis);
    let n = nose();
    for h in [0.0_f64, 0.1, 0.4, 1.0] {
        let c = add(tip, scale(axis, n.foot + LEN * h));
        for k in 0..24 {
            let ang = k as f64 * std::f64::consts::TAU / 24.0;
            for s in [0.0_f64, 0.5, 1.0] {
                let p = add(
                    c,
                    scale(
                        add_dir(scale(u, ang.cos()), scale(v, ang.sin())),
                        n.radius * s,
                    ),
                );
                if inside(p, b, margin) {
                    return true;
                }
            }
        }
    }
    false
}

fn add_dir(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The tip travels along Y. The tool axis is +X, so the nose stands 70 mm toward +X.
fn along_y(x: f64, axis: [f64; 3]) -> Toolpath {
    let z = 50.0;
    path_of(vec![go(
        MoveKind::Feed,
        tip_at(x, -10.0, z),
        tip_at(x, 10.0, z),
        axis,
    )])
}

#[test]
fn a_changing_axis_is_not_read() {
    let axis = [1.0, 0.0, 0.0];
    let other = [0.0, 1.0, 0.0];
    let path = path_of(vec![
        go(
            MoveKind::Feed,
            tip_at(-40.0, -10.0, 50.0),
            tip_at(-40.0, 0.0, 50.0),
            axis,
        ),
        go(
            MoveKind::Feed,
            tip_at(-40.0, 0.0, 50.0),
            tip_at(-40.0, 10.0, 50.0),
            other,
        ),
    ]);
    assert!(constant_axis(&path).is_none());
    let (_, stock) = block();
    assert!(read_posed(&nose(), &path, Some(&own()), &stock, &[], 5.0).is_none());
}

#[test]
fn a_turning_part_is_not_read() {
    let mut m = go(
        MoveKind::Feed,
        tip_at(-40.0, -10.0, 50.0),
        tip_at(-40.0, 10.0, 50.0),
        [1.0, 0.0, 0.0],
    );
    m.rotary = Some(20.0);
    let path = path_of(vec![m]);
    let (_, stock) = block();
    assert!(read_posed(&nose(), &path, Some(&own()), &stock, &[], 5.0).is_none());
}

#[test]
fn a_nose_in_the_block_is_held_and_one_past_it_is_not() {
    let axis = [1.0, 0.0, 0.0];
    let (b, stock) = block();
    // The face is at X 30, 20 mm inside a block that ends at X 50. The sampler sees that point.
    let into = along_y(-40.0, axis);
    assert!(
        sampler_hits(tip_at(-40.0, 0.0, 50.0), axis, &b, 8.0),
        "the face centre is deep in the block"
    );
    let seen = read_posed(&nose(), &into, Some(&own()), &stock, &[], 5.0).expect("one axis");
    assert!(matches!(seen, PoseSeen::Hit(_, false)), "{seen:?}");
    assert!(sampler_hits(tip_at(-40.0, 0.0, 50.0), axis, &b, 0.05));

    // The face is at X 110, past the block. No point of the nose is inside it.
    let past = along_y(40.0, axis);
    assert!(!sampler_hits(tip_at(40.0, 0.0, 50.0), axis, &b, 0.05));
    let seen = read_posed(&nose(), &past, Some(&own()), &stock, &[], 5.0).expect("one axis");
    assert!(!matches!(seen, PoseSeen::Hit(..)), "{seen:?}");
}

#[test]
fn a_cut_ahead_that_takes_the_wall_clears_the_nose() {
    let axis = [1.0, 0.0, 0.0];
    let (_, stock) = block();
    let path = along_y(-40.0, axis);
    let prior = along_y(-40.0, axis);
    let wide = [PriorCut {
        moves: &prior.moves,
        radius: 50.0,
    }];
    let seen = read_posed(&nose(), &path, Some(&own()), &stock, &wide, 5.0).expect("one axis");
    assert!(
        !matches!(seen, PoseSeen::Hit(..)),
        "the nose stands in metal the earlier tool took: {seen:?}"
    );
}

#[test]
fn a_sampler_and_the_read_agree_where_the_margin_is_larger_than_a_cell() {
    let (b, stock) = block();
    let face = tip_at(0.0, 0.0, 50.0);
    for deg in [90.0_f64, 60.0, 45.0, 30.0] {
        let (s, c) = deg.to_radians().sin_cos();
        let axis = [s, 0.0, c];
        let tip = add(face, scale(axis, -nose().foot));
        assert!(
            sampler_hits(tip, axis, &b, 8.0),
            "{deg}: the face is in the middle of the block"
        );
        let path = path_of(vec![go(
            MoveKind::Feed,
            tip,
            tip_at(tip.x, tip.y + 8.0, tip.z),
            axis,
        )]);
        let seen = read_posed(&nose(), &path, Some(&own()), &stock, &[], 5.0);
        assert!(
            matches!(seen, Some(PoseSeen::Hit(_, false))),
            "{deg} {seen:?}"
        );
        assert!(sampler_hits(tip, axis, &b, 0.05), "{deg}");
    }
}
