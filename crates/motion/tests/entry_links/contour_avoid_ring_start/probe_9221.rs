//! Review probe of #9221 (scratch, never committed): each other operation that
//! flies `helix_about`: as on `main` (snapped turns), and with closed turns.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::{Entry3D, PROBE_CLOSE};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::load::DEFAULT_OPTIMAL_LOAD;
use camcraft_motion::machining2d::{
    CircularParams, CornerRelief, PassStart, PocketParams, PocketStrategy, circular, pocket_started,
};
use camcraft_motion::machining3d::{Pocket3DParams, pocket3d};
use std::sync::atomic::Ordering;

use super::deepest_in;

fn poly(points: &[(f64, f64)], deg: f64) -> Region {
    let (sn, cs) = deg.to_radians().sin_cos();
    let p = points.iter().map(|&(x, y)| Point2::new(x * cs - y * sn, x * sn + y * cs)).collect();
    Region::new(vec![Loop::new(p).unwrap()]).unwrap()
}

const SQUARE: [(f64, f64); 4] = [(-15.0, -15.0), (15.0, -15.0), (15.0, 15.0), (-15.0, 15.0)];
const PENTAGON: [(f64, f64); 5] = [(-14.0, -11.0), (9.0, -15.0), (16.0, 2.0), (3.0, 15.0), (-13.0, 9.0)];

#[derive(Default)]
struct Tally {
    jobs: usize,
    refused: usize,
    differ: usize,
    structure: usize,
    notes: usize,
    text3: usize,
    deep_old: f64,
    deep_new: f64,
    over_old: usize,
    over_new: usize,
    rapid_new: f64,
    lines: Vec<String>,
}

fn at3(t: &Toolpath) -> Vec<String> {
    t.moves.iter().map(|m| format!("{:.3} {:.3} {:.3}", m.to.x, m.to.y, m.to.z)).collect()
}

impl Tally {
    fn row(&mut self, name: String, top: f64, r: f64, step: f64, go: impl Fn() -> Option<Toolpath>) {
        self.jobs += 1;
        PROBE_CLOSE.store(false, Ordering::SeqCst);
        let old = go();
        PROBE_CLOSE.store(true, Ordering::SeqCst);
        let new = go();
        let (Some(old), Some(new)) = (old, new) else {
            self.refused += 1;
            return;
        };
        let same = old.moves.len() == new.moves.len()
            && old.moves.iter().zip(&new.moves).all(|(a, b)| a.to.x == b.to.x && a.to.y == b.to.y && a.to.z == b.to.z);
        if same && old.notes == new.notes {
            return;
        }
        self.differ += 1;
        self.notes += usize::from(old.notes != new.notes);
        self.text3 += usize::from(at3(&old) != at3(&new));
        let other = old.moves.len() != new.moves.len()
            || old.moves.iter().zip(&new.moves).any(|(a, b)| {
                (a.to.x - b.to.x).abs().max((a.to.y - b.to.y).abs()).max((a.to.z - b.to.z).abs()) > 2e-6
            });
        if !other {
            return;
        }
        self.structure += 1;
        let [(a, _), _] = deepest_in(&old, top, r, 0);
        let [(b, _), (rapid, _)] = deepest_in(&new, top, r, 0);
        self.deep_old = self.deep_old.max(a);
        self.deep_new = self.deep_new.max(b);
        self.over_old += usize::from(a > step + 1e-3);
        self.over_new += usize::from(b > step + 1e-3);
        self.rapid_new = self.rapid_new.max(rapid);
        if self.lines.len() < 12 || a > step + 1e-3 && self.lines.len() < 40 {
            self.lines.push(format!("  {name}: moves {} -> {}, feed {a:.3} -> {b:.3}, rapid {rapid:.3}", old.moves.len(), new.moves.len()));
        }
    }

    fn say(&self, name: &str) {
        println!(
            "PROBE {name}: jobs {} refused {} differ {} structure {} notes {} text3 {} | over one stepdown {} -> {} | deepest {:.3} -> {:.3} | rapid {:.3}",
            self.jobs, self.refused, self.differ, self.structure, self.notes, self.text3, self.over_old, self.over_new,
            self.deep_old, self.deep_new, self.rapid_new
        );
        for l in &self.lines {
            println!("{l}");
        }
    }
}

fn links(level: Link, pitch: f64, transition: bool, top: f64, base: Links) -> Links {
    let mut l = Links { level, ..base };
    l.approach.center_cutting = true;
    l.approach.plunge_height = 5.0;
    if transition {
        l.transition = Some(Entry3D::Helix);
        l.helix_pitch = pitch;
    }
    if top > 0.0 {
        l.approach.stock_top = Some(top);
        l.approach.material_top = Some(top);
    }
    l
}

const STEPS: [(f64, f64, f64); 3] = [(2.0, 4.0, 0.0), (4.0, 0.0, 0.0), (4.0, 0.0, 3.0)];

fn pockets(strategy: PocketStrategy) -> Tally {
    let mut t = Tally::default();
    for (shape, points) in [("square", &SQUARE[..]), ("pentagon", &PENTAGON[..])] {
        for deg in [0.0, 17.3, 33.7, 63.1] {
            let region = poly(points, deg);
            for radius in [2.0, 3.0] {
                for (step, pitch, top) in STEPS {
                    for transition in [false, true] {
                        let p = PocketParams {
                            tool_diameter: 6.0,
                            stepover: 2.4,
                            stock_to_leave: 0.0,
                            clearance_z: 15.0,
                            retract_z: Some(5.0),
                            top_z: 0.0,
                            bottom_z: -step * 3.0,
                            stepdown: step,
                            feed: 800.0,
                            plunge_feed: 200.0,
                            climb: true,
                            strategy,
                            entry: Entry3D::Helix,
                            helix_radius: radius,
                            optimal_load: DEFAULT_OPTIMAL_LOAD,
                            blend_turns: false,
                            blend_radius: None,
                            links: links(Link::Clearance, pitch, transition, top, Links::PLANAR),
                        };
                        let name = format!("{shape} {deg} r{radius} step{step} top{top} tr{transition}");
                        t.row(name, top, 3.0, step, || {
                            pocket_started(&region, &p, &[], &CornerRelief::default(), PassStart::Auto).ok()
                        });
                    }
                }
            }
        }
    }
    t
}

#[test]
fn probe_pocket_waterline() {
    pockets(PocketStrategy::Waterline).say("pocket waterline");
    pockets(PocketStrategy::OffsetRings).say("pocket rings");
    pockets(PocketStrategy::Zigzag).say("pocket zigzag");
    pockets(PocketStrategy::Adaptive).say("pocket adaptive");
    circulars(false).say("circular");
    circulars(true).say("circular vault");
    pockets3d().say("pocket3d");
}

fn circulars(vault: bool) -> Tally {
    let mut t = Tally::default();
    let reg = poly(&[(-24.0, -24.0), (24.0, -24.0), (24.0, 24.0), (-24.0, 24.0)], 0.0);
    for (cx, cy) in [(0.0, 0.0), (0.0, 10.0 / 3.0), (1.234_567_8, -2.345_678_9), (1.0 / 3.0, 2.0 / 7.0)] {
        for hole in [15.0, 20.0] {
            for radius in [1.0, 2.0, 3.0] {
                for start in [PassStart::Auto, PassStart::Inside, PassStart::Outside] {
                    for climb in [true, false] {
                        for (step, pitch, top) in STEPS {
                            for transition in [false, true] {
                                let p = CircularParams {
                                    pass_start: start,
                                    links: links(Link::Clearance, pitch, transition, top, Links::PLANAR),
                                    center: Point2::new(cx, cy),
                                    radius: hole,
                                    vault,
                                    bottom_z: -step * 3.0,
                                    top_z: 0.0,
                                    tool_diameter: 6.0,
                                    stock_to_leave: 0.0,
                                    stepover: 2.4,
                                    stepdown: step,
                                    clearance_z: 15.0,
                                    retract_z: Some(5.0),
                                    feed: 800.0,
                                    plunge_feed: 200.0,
                                    climb,
                                    entry: Entry3D::Helix,
                                    helix_radius: radius,
                                };
                                let name = format!("c({cx:.3},{cy:.3}) R{hole} r{radius} {start:?} climb{climb} step{step} top{top} tr{transition}");
                                t.row(name, top, 3.0, step, || circular(&reg, &p).ok());
                            }
                        }
                    }
                }
            }
        }
    }
    t
}

fn plate() -> Vec<Triangle> {
    let v = |x: f64, y: f64| Point3::new(x, y, -13.0);
    vec![
        Triangle::new(v(-40.0, -40.0), v(40.0, -40.0), v(40.0, 40.0)),
        Triangle::new(v(-40.0, -40.0), v(40.0, 40.0), v(-40.0, 40.0)),
    ]
}

fn pockets3d() -> Tally {
    let mut t = Tally::default();
    let floor = plate();
    for (shape, points) in [("square", &SQUARE[..]), ("pentagon", &PENTAGON[..])] {
        for deg in [0.0, 17.3, 33.7, 63.1] {
            let region = poly(points, deg);
            for strategy in [PocketStrategy::Waterline, PocketStrategy::OffsetRings, PocketStrategy::Adaptive] {
                for radius in [2.0, 3.0] {
                    for (step, pitch, top) in STEPS {
                        let p = Pocket3DParams {
                            links: links(Link::Clearance, pitch, pitch > 0.0, top, Links::ROUGH3D),
                            tool_diameter: 6.0,
                            stepover: 2.4,
                            stock_to_leave: 0.0,
                            clearance_z: 20.0,
                            top_z: 0.0,
                            bottom_z: -step * 3.0,
                            stepdown: step,
                            feed: 500.0,
                            plunge_feed: 100.0,
                            climb: true,
                            strategy,
                            retract_z: Some(5.0),
                            entry: Entry3D::Helix,
                            helix_radius: radius,
                            optimal_load: DEFAULT_OPTIMAL_LOAD,
                            pass_start: PassStart::Auto,
                        };
                        let name = format!("{shape} {deg} {strategy:?} r{radius} step{step} top{top}");
                        t.row(name, top, 3.0, step, || pocket3d(&floor, &region, &p).ok());
                    }
                }
            }
        }
    }
    t
}
