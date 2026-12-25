//! Probe, not for merge: a whole-model 2D Contour of two bodies, no "Do not
//! touch" item. Body A is a plain tower. Body B has a wider base, so its base
//! ring takes levels above the tower's levels of that band (`reach_up`).
//! The probe measures the axial bite of each move on a height grid.
//! Provenance: our own meshes and axial check; no vendor material consulted.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geometry::{Point3, Triangle, slice};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_whole_bodies};

const TOP: f64 = 25.0;
const STEP: f64 = 5.0;
const R: f64 = 5.0;

fn quad(f: &mut Vec<Triangle>, p: [Point3; 4]) {
    f.push(Triangle::new(p[0], p[1], p[2]));
    f.push(Triangle::new(p[0], p[2], p[3]));
}

fn sq(cx: f64, h: f64, z: f64) -> [Point3; 4] {
    [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point3::new(cx + x, y, z))
}

/// A stack of square steps around `(cx, 0)`: `(half width, top Z)`, bottom up.
fn stepped(cx: f64, steps: &[(f64, f64)]) -> Vec<Triangle> {
    let mut f = Vec::new();
    let b = sq(cx, steps[0].0, 0.0);
    quad(&mut f, [b[0], b[3], b[2], b[1]]);
    let mut z0 = 0.0;
    for (k, &(h, top)) in steps.iter().enumerate() {
        let (lo, hi) = (sq(cx, h, z0), sq(cx, h, top));
        for i in 0..4 {
            let n = (i + 1) % 4;
            quad(&mut f, [lo[i], lo[n], hi[n], hi[i]]);
        }
        match steps.get(k + 1) {
            Some(&(inner, _)) => {
                let q = sq(cx, inner, top);
                for i in 0..4 {
                    let n = (i + 1) % 4;
                    quad(&mut f, [hi[i], hi[n], q[n], q[i]]);
                }
            }
            None => quad(&mut f, hi),
        }
        z0 = top;
    }
    f
}

fn params(height: f64, pass: Link, transition: Option<Entry3D>) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: TOP + 10.0,
        retract_z: TOP + 5.0,
        top_z: TOP,
        bottom_z: 0.0,
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Clearance,
            pass,
            transition,
            approach: Approach { center_cutting: true, lead_height: height, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The deepest bite, its place and its move kind.
fn worst(t: &Toolpath) -> (f64, String) {
    let (cell, r) = (0.4, R - 0.05);
    let (x0, y0, nx, ny) = (-100.0, -45.0, 420_usize, 225_usize);
    let mut top = vec![TOP; nx * ny];
    let mut out = (0.0_f64, String::new());
    for m in &t.moves {
        for (a, b) in m.segments3(0.0002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= TOP {
                    continue;
                }
                let span = |c: f64, o: f64, n: usize| (((c - r - o) / cell).floor().max(0.0) as usize)..((((c + r - o) / cell).ceil() as usize).min(n));
                for j in span(py, y0, ny) {
                    for i in span(px, x0, nx) {
                        let (cx, cy) = (x0 + (i as f64 + 0.5) * cell, y0 + (j as f64 + 0.5) * cell);
                        let h = &mut top[j * nx + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            if *h - pz > out.0 {
                                out = (*h - pz, format!("{:?} at ({px:.2}, {py:.2}, {pz:.2})", m.kind));
                            }
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    out
}

#[test]
fn probe() {
    let mut red = Vec::new();
    for tower_x in [-60.0, 120.0] {
        let base_x = tower_x + 90.0 * if tower_x < 0.0 { 1.0 } else { -1.0 };
        let shift = if tower_x < 0.0 { 0.0 } else { -90.0 };
        let mut f = stepped(tower_x + shift, &[(10.0, 25.0)]);
        let n = f.len();
        f.extend(stepped(base_x + shift, &[(20.0, 10.0), (10.0, 25.0)]));
        let bodies = [0..n, n..f.len()];
        let top = slice::slice(&f, TOP - 1e-3).expect("top slice");
        for pass in [Link::Retract, Link::Clearance, Link::KeepDown] {
            for transition in [None, Some(Entry3D::Plunge)] {
                for height in [0.0, 2.0, 4.0] {
                    let label = format!("tower X{:.0}, base X{:.0}, {pass:?}, {transition:?}, height {height}", tower_x + shift, base_x + shift);
                    match contour_whole_bodies(&top, &f, &bodies, &params(height, pass, transition)) {
                        Ok(t) => {
                            let (d, at) = worst(&t);
                            let dives: Vec<String> = t
                                .moves
                                .iter()
                                .filter(|m| m.kind == MoveKind::Plunge)
                                .map(|m| format!("({:.0},{:.0})Z{:.1}", m.to.x, m.to.y, m.to.z))
                                .collect();
                            println!("{label}: {d:.3} mm, {at}; dives {}", dives.join(" "));
                            if d > STEP + 1e-3 {
                                red.push(format!("{label}: {d:.3} mm, {at}; notes {:?}", t.notes));
                            }
                        }
                        Err(e) => println!("{label}: refused: {e}"),
                    }
                }
            }
        }
    }
    assert!(red.is_empty(), "{} cases deeper than one stepdown:\n{}", red.len(), red.join("\n"));
}
