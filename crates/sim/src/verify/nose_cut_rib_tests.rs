//! Upright ribs on every kind of move, against a walk that shares no code with the read (#10179).
//!
//! Provenance: our own numbers.

use super::*;

/// A small stream of numbers from 0 to 1.
struct Dice(u64);

impl Dice {
    fn from(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        lo + (hi - lo) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
}

/// How deep the nose goes into some ribs, by small steps in time over points of the ribs. It shares no code with the read.
fn walk(path: &Toolpath, ribs: &[[f64; 5]], foot: f64) -> f64 {
    let mut points: Vec<[f64; 3]> = Vec::new();
    for [x0, x1, y0, y1, top] in ribs {
        for (i, j) in
            (0..=6).flat_map(|i| (0..=12).map(move |j| (f64::from(i) / 6.0, f64::from(j) / 12.0)))
        {
            points.push([x0 + i * (x1 - x0), y0 + j * (y1 - y0), *top]);
        }
    }
    let mut deep = f64::NEG_INFINITY;
    for m in &path.moves {
        for (a, b) in m.segments3(0.01) {
            let long = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let n = (long / 0.5).ceil().max(1.0);
            for k in 0..=n as usize {
                let t = k as f64 / n;
                let tip = [
                    a.x + t * (b.x - a.x),
                    a.y + t * (b.y - a.y),
                    a.z + t * (b.z - a.z),
                ];
                for q in &mut points {
                    let off = (q[0] - tip[0]).hypot(q[1] - tip[1]);
                    // The steel of the cutter is there first.
                    if off < 5.0 && m.kind != MoveKind::Rapid {
                        q[2] = q[2].min(tip[2]);
                    }
                    if off < NOSE_R {
                        deep = deep.max(q[2] - tip[2] - foot);
                    }
                }
            }
        }
    }
    deep
}

/// Each kind of move with an upright tool over ribs that stand anywhere: level and sloped feeds, rapids, plunges, arcs, helices and arcs
/// in the vertical planes, in one path. A nose that a walk finds in a rib is never clear, and one that is far from each rib is.
#[test]
fn a_nose_in_a_rib_is_never_clear_on_each_kind_of_move() {
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let (mut hits, mut clear) = (0, 0);
    let mut kinds = [0; 6];
    for case in 0..260 {
        let ribs: Vec<[f64; 5]> = (0..1 + case % 3)
            .map(|_| {
                let (x, y) = (dice.from(-70.0, 70.0), dice.from(-70.0, 70.0));
                [
                    x,
                    x + dice.from(1.0, 12.0),
                    y,
                    y + dice.from(1.0, 60.0),
                    dice.from(60.0, 100.0),
                ]
            })
            .collect();
        let facets: Vec<_> = ribs
            .iter()
            .flat_map(|[x0, x1, y0, y1, z]| cube(p(*x0, *y0, 0.0), p(*x1, *y1, *z)).facets.to_vec())
            .collect();
        let (centre, cover) = (
            Dexel::from_facets(&facets, 0.5).expect("a field"),
            Dexel::covering(&facets, 0.5).expect("a field"),
        );
        let mut at = p(dice.from(-90.0, 90.0), dice.from(-90.0, 90.0), 101.0);
        let mut moves = vec![rapid(p(0.0, 0.0, 200.0), at)];
        let mut used = [false; 6];
        for _ in 0..4 {
            let kind = dice.from(0.0, 6.0) as usize;
            used[kind] = true;
            let to = p(
                dice.from(-90.0, 90.0),
                dice.from(-90.0, 90.0),
                dice.from(8.0, 60.0),
            );
            let middle =
                |a: (f64, f64), b: (f64, f64)| Point2::new(0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
            let m = match kind {
                0 => feed(at, p(to.x, to.y, at.z)),
                1 => feed(at, to),
                2 => rapid(at, to),
                3 => feed(at, p(at.x, at.y, to.z)),
                4 => feed(at, to).with_arc(middle((at.x, at.y), (to.x, to.y)), case % 2 == 0),
                // Down and up again in the XZ plane, 15 mm under its ends.
                _ => feed(at, p(at.x + 30.0, at.y, at.z)).with_arc_in(
                    Point2::new(at.x + 15.0, at.z),
                    case % 2 == 0,
                    ArcPlane::Xz,
                ),
            };
            at = m.to;
            moves.push(m);
        }
        let path = Toolpath::new(moves);
        let deep = walk(&path, &ribs, 70.0);
        let (seen, sure) = (
            read(nose(0.0), &path, &centre),
            nose(0.0).surely_clear(&path, Some(&OWN), &cover),
        );
        assert!(
            !sure || seen == NoseRead::Clear,
            "case {case}: a proof against a hit: {seen:?}"
        );
        if deep > 0.05 {
            hits += 1;
            assert!(
                !sure && seen != NoseRead::Clear,
                "case {case}: {deep} deep, {seen:?}: {path:?} {ribs:?}"
            );
        } else if sure {
            clear += 1;
            (0..6).filter(|k| used[*k]).for_each(|k| kinds[k] += 1);
        }
    }
    assert!(
        hits > 50 && clear > 100 && kinds.iter().all(|n| *n > 5),
        "{hits} hits, {clear} clear, {kinds:?}"
    );
}
