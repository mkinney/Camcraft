//! Scratch harness for #9505: random workholding jobs by seed, and what the seat check says.
//! The same file runs on two trees. `run <from> <to> <threads>` prints one line for each seed;
//! `geo <from> <to>` prints the geometry of each job and runs nothing of the program.
//! Provenance: our own fixtures.
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::accessory::{Accessory, chuck};
use camcraft_app::commands::{
    AccessoryPlacement, ActivateSetup, AddTool, AlignPartToSetup, ConfirmHang, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, InsertAccessory, InsertPlate,
    InsertVise, PlatePlacement, SetSetupStockSource, SetStock, VisePlacement,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, quat_from_axis_angle};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::seat_check;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseParams, ViseStyle};
use camcraft_app::world::new_world;
use camcraft_app::{plate, vise_grip};

type P2 = (f64, f64);

struct Dice(u64);
impl Dice {
    fn new(seed: u64) -> Self {
        let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66_D000_9505);
        d.next();
        d
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }
    fn mm(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    /// From `a` to `b`, as many small ones as large ones.
    fn log(&mut self, a: f64, b: f64) -> f64 {
        (a.ln() + (b.ln() - a.ln()) * self.unit()).exp()
    }
    fn roll(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn yes(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len() as u64) as usize]
    }
}

fn js(p: &[P2]) -> String {
    let all: Vec<String> = p.iter().map(|q| format!("[{:?},{:?}]", q.0, q.1)).collect();
    format!("[{}]", all.join(","))
}

/// The front of a contact: (along, how far behind the steel), from left to right. Its least depth is 0.
fn feature(d: &mut Dice) -> (String, Vec<P2>, f64) {
    let deep = d.of(&[0.06, 0.1, 0.3, 0.8, 1.2, 2.0, 4.0, 8.0]);
    let w = if d.yes(0.15) { d.of(&[0.9, 0.95, 0.98, 1.0, 1.02, 1.05, 1.1, 1.2, 0.5, 0.79375, 0.396875, 1.5875]) } else { d.log(0.04, 4.0) };
    let h = 0.5 * w;
    let mut kind = String::new();
    let side = |d: &mut Dice, k: u64| -> (String, Vec<P2>) {
        // What follows the flat to one side: (beyond it, how far back), to the depth `deep`.
        match k {
            0 => (String::new(), vec![(0.0, deep)]),
            1 => {
                let lean = d.of(&[2.0, 5.0, 10.0, 15.0, 20.0, 29.0, 30.0, 35.0, 45.0, 60.0, 75.0_f64]);
                let go = d.log(0.03, 3.0);
                let to = go * lean.to_radians().tan();
                if to >= deep { (format!("bevel{lean}"), vec![(deep / lean.to_radians().tan(), deep)]) } else { (format!("bevel{lean}"), vec![(go, to), (go, deep)]) }
            }
            _ => {
                let r = d.log(0.05, 6.0).min(deep * 0.98);
                let n = d.of(&[4_u32, 6, 8, 12, 24]);
                let mut all: Vec<P2> = (1..=n).map(|k| (std::f64::consts::FRAC_PI_2 * f64::from(k) / f64::from(n)).sin_cos()).map(|(s, c)| (r * s, r * (1.0 - c))).collect();
                all.push((r, deep));
                (format!("round"), all)
            }
        }
    };
    let join = |left: Vec<P2>, mid: Vec<P2>, right: Vec<P2>| {
        let (a, b) = (mid[0], mid[mid.len() - 1]);
        let mut out: Vec<P2> = left.iter().rev().map(|q| (a.0 - q.0, a.1.max(q.1))).collect();
        out.extend(mid);
        out.extend(right.iter().map(|q| (b.0 + q.0, b.1.max(q.1))));
        out
    };
    let pick = d.roll(13);
    let line = match pick {
        0 | 1 => {
            let (a, b) = (d.roll(3), d.roll(3));
            let (l, r) = (side(d, a), side(d, b));
            let _ = write!(kind, "flat {}/{}", l.0, r.0);
            join(l.1, vec![(-h, 0.0), (h, 0.0)], r.1)
        }
        2 => {
            let a = d.roll(3);
            let (l, r) = {
                let keep = d.0;
                let l = side(d, a);
                d.0 = keep;
                (l, side(d, a))
            };
            let _ = write!(kind, "flat2 {}", l.0);
            join(l.1, vec![(-h, 0.0), (h, 0.0)], r.1)
        }
        3 => {
            let t = d.log(0.01, 5.0);
            let back = (w * t.to_radians().tan()).min(0.9 * deep);
            let (a, b) = (d.roll(3), d.roll(3));
            let (l, r) = (side(d, a), side(d, b));
            kind = "tilted flat".into();
            join(l.1, vec![(-h, 0.0), (h, back)], r.1)
        }
        4 => {
            let (lip, up) = ((d.log(0.01, 0.6) * w).min(0.8 * w), d.log(0.0002, 0.05).min(0.8 * deep));
            let (a, b) = (d.roll(3), d.roll(3));
            let (l, r) = (side(d, a), side(d, b));
            kind = "proud lip".into();
            join(l.1, vec![(-h, 0.0), (-h + lip, 0.0), (-h + lip, up), (h, up)], r.1)
        }
        5 => {
            let hollow = d.log(0.0003, 0.05).min(0.8 * deep);
            kind = "hollow flat".into();
            let mid = (0..=10).map(|k| f64::from(k) / 5.0 - 1.0).map(|t| (h * t, hollow * (1.0 - t * t))).collect();
            let (a, b) = (d.roll(3), d.roll(3));
            join(side(d, a).1, mid, side(d, b).1)
        }
        6 | 7 => {
            // A rib that meets the jaw at an angle with its corner.
            let a = d.of(&[1.0, 3.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 45.0, 60.0, 75.0_f64]).to_radians();
            let t = w.min(3.0);
            let (sin, cos) = a.sin_cos();
            let p1 = (t * cos, t * sin);
            kind = "rib at an angle".into();
            if p1.1 >= 0.95 * deep {
                let reach = deep / a.tan();
                vec![(-deep * a.tan(), deep), (0.0, 0.0), (reach, deep)]
            } else {
                vec![(-deep * a.tan(), deep), (0.0, 0.0), p1, (p1.0 - (deep - p1.1) * a.tan(), deep)]
            }
        }
        8 => {
            let v = d.mm(8.0, 170.0);
            kind = format!("edge {}", if v < 30.0 { "<30" } else if v < 75.0 { "30-75" } else { ">75" });
            let lean = d.mm(-0.3, 0.3) * v;
            let (a, b) = ((0.5 * v + lean).to_radians().tan(), (0.5 * v - lean).to_radians().tan());
            let d2 = deep.min(6.0 / a.max(b));
            let mut l = vec![(-d2 * a, d2), (0.0, 0.0), (d2 * b, d2)];
            if d2 < deep {
                l.insert(0, (-d2 * a, deep));
                l.push((d2 * b, deep));
            }
            l
        }
        9 => {
            // A round nose of facets.
            let (r, n) = (d.log(0.1, 20.0), d.of(&[12_u32, 16, 24, 36, 64, 90]));
            kind = format!("nose {}", if r < 0.5 { "<1 mm" } else { ">1 mm" });
            let turn = d.unit();
            let step = std::f64::consts::TAU / f64::from(n);
            let mut all: Vec<P2> = (-(n as i32) / 4..=(n as i32) / 4).map(|k| (step * (f64::from(k) + turn)).sin_cos()).map(|(s, c)| (r * s, r * (1.0 - c))).collect();
            let least = all.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
            for q in &mut all {
                q.1 -= least;
            }
            all.retain(|q| q.1 < deep.min(0.95 * r));
            let (a, b) = (all[0], all[all.len() - 1]);
            all.insert(0, (a.0, deep));
            all.push((b.0, deep));
            all
        }
        10 | 11 => {
            // A comb or a serrated front.
            let n = 2 + d.roll(9) as usize;
            let (crest, gap) = (d.log(0.02, 0.8), d.log(0.05, 2.0));
            let (teeth, low) = (pick == 11, d.log(0.02, 2.0).min(deep));
            kind = if teeth { "serrated".into() } else { "comb".into() };
            let even = d.yes(0.5);
            let mut all = Vec::new();
            let mut x = 0.0;
            for k in 0..n {
                let c = if even { crest } else { crest * d.mm(0.4, 1.6) };
                if teeth {
                    all.extend([(x, 0.0), (x + c, 0.0)]);
                    if k + 1 < n {
                        all.push((x + c + 0.5 * gap, low));
                    }
                } else {
                    all.extend([(x, if k == 0 { deep } else { low }), (x, 0.0), (x + c, 0.0), (x + c, if k + 1 == n { deep } else { low })]);
                }
                x += c + gap;
            }
            if teeth {
                all.insert(0, (0.0, deep));
                let last = all[all.len() - 1];
                all.push((last.0, deep));
            }
            all
        }
        _ => {
            // Flat at two levels: a step beside the contact.
            let (up, wide) = (d.log(0.002, 0.5).min(0.9 * deep), d.log(0.1, 8.0));
            kind = format!("step {}", if up < 0.02 { "<0.02" } else if up < 0.05 { "<0.05" } else { ">0.05" });
            vec![(-h, deep), (-h, 0.0), (h, 0.0), (h, up), (h + wide, up), (h + wide, deep)]
        }
    };
    let line = if d.yes(0.5) { line.into_iter().rev().map(|q| (-q.0, q.1)).collect() } else { line };
    (kind, line, deep)
}

/// `p` without corners that are double or on a straight line, counter-clockwise.
fn clean(p: &[P2]) -> Vec<P2> {
    let mut p = p.to_vec();
    loop {
        let n = p.len();
        if n < 3 {
            return p;
        }
        let drop = (0..n).find(|&i| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            (a.0 - b.0).hypot(a.1 - b.1) < 1e-7 || ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() < 1e-12
        });
        match drop {
            Some(i) => {
                p.remove(i);
            }
            None => break,
        }
    }
    if area(&p) < 0.0 {
        p.reverse();
    }
    p
}

fn area(p: &[P2]) -> f64 {
    let n = p.len();
    0.5 * (0..n).map(|k| p[k].0 * p[(k + 1) % n].1 - p[(k + 1) % n].0 * p[k].1).sum::<f64>()
}

/// Ear clipping of a simple polygon; `None` when it is none.
fn ears(p: &[P2]) -> Option<Vec<[usize; 3]>> {
    let cross = |a: P2, b: P2, c: P2| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let mut best: Option<(f64, usize)> = None;
        for i in 0..n {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            let (pa, pb, pc) = (p[a], p[b], p[c]);
            let s = cross(pa, pb, pc);
            if s <= 1e-13 {
                continue;
            }
            let hit = left.iter().any(|&k| k != a && k != b && k != c && cross(pa, pb, p[k]) >= 0.0 && cross(pb, pc, p[k]) >= 0.0 && cross(pc, pa, p[k]) >= 0.0);
            if !hit {
                let long = (pa.0 - pb.0).hypot(pa.1 - pb.1).max((pb.0 - pc.0).hypot(pb.1 - pc.1)).max((pa.0 - pc.0).hypot(pa.1 - pc.1));
                let good = s / (long * long);
                if best.is_none_or(|b| good > b.0) {
                    best = Some((good, i));
                }
            }
        }
        let (_, i) = best?;
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    out.push([left[0], left[1], left[2]]);
    let sum: f64 = out.iter().map(|t| 0.5 * cross(p[t[0]], p[t[1]], p[t[2]])).sum();
    ((sum - area(p)).abs() < 1e-6).then_some(out)
}

/// The prism over `p` from `lo` to `hi`; `to` takes (a, b, height) to the world, and keeps the hand.
fn prism(p: &[P2], lo: f64, hi: f64, to: &dyn Fn(f64, f64, f64) -> Point3) -> Option<Vec<Triangle>> {
    let p = clean(p);
    if p.len() < 3 {
        return None;
    }
    let n = p.len();
    let at = |k: usize, z: f64| to(p[k % n].0, p[k % n].1, z);
    let mut t = Vec::new();
    for [a, b, c] in ears(&p)? {
        t.push(Triangle::new(at(a, hi), at(b, hi), at(c, hi)));
        t.push(Triangle::new(at(a, lo), at(c, lo), at(b, lo)));
    }
    for k in 0..n {
        t.push(Triangle::new(at(k, lo), at(k + 1, lo), at(k + 1, hi)));
        t.push(Triangle::new(at(k, lo), at(k + 1, hi), at(k, hi)));
    }
    Some(t)
}

/// The body of revolution of the closed outline `p` of (radius, height).
fn revolve(p: &[P2], n: u32, turn: f64) -> Vec<Triangle> {
    let p = clean(p);
    let at = |q: P2, k: u32| {
        let (s, c) = (std::f64::consts::TAU * (f64::from(k % n) + turn) / f64::from(n)).sin_cos();
        Point3::new(q.0 * c, q.0 * s, q.1)
    };
    let mut t = Vec::new();
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        for k in 0..n {
            if a.0 > 0.0 {
                t.push(Triangle::new(at(a, k), at(a, k + 1), at(b, k + 1)));
            }
            if b.0 > 0.0 {
                t.push(Triangle::new(at(a, k), at(b, k + 1), at(b, k)));
            }
        }
    }
    t
}

enum Put {
    Vise(ViseParams, Location),
    FitVise(ViseParams),
    Acc(Accessory, Location),
    Plate(Location),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum From {
    Own,
    Declared,
    Taken,
    Cut,
    Flipped,
}

struct Job {
    kind: String,
    stock: Vec<Triangle>,
    /// A cylinder stock in place of the model.
    plain: Option<StockShape>,
    puts: Vec<Put>,
    /// A place inside the stock, for the part.
    part: Point3,
    top: f64,
    from: From,
    geo: String,
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Default::default() }
}

fn turned_at(x: f64, y: f64, z: f64, rad: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: quat_from_axis_angle(2, rad) }
}

const STANDARD: [&str; 10] = ["3 in", "4 in", "5 in", "6 in", "8 in", "100 mm", "125 mm", "150 mm", "160 mm", "200 mm"];
const CENTRED: [&str; 3] = ["75 mm self-centering", "80 mm self-centering", "125 mm self-centering"];

fn a_vise(d: &mut Dice) -> ViseParams {
    let centred = d.yes(0.25);
    let name = if centred { d.of(&CENTRED) } else { d.of(&STANDARD) };
    let mut p = vise::size(name).expect("size").half_open();
    if d.yes(0.4) {
        p.jaw_height = d.mm(4.0, 45.0);
        p.housing_height = p.housing_height.min(p.jaw_height);
    }
    if let ViseStyle::SelfCentering(sc) = &mut p.style {
        match d.roll(4) {
            0 => (sc.lip_height, sc.lip_depth) = (d.mm(0.5, 2.0), d.mm(1.0, 4.0)),
            1 | 2 => (sc.grip_depth, sc.grip_width) = (d.log(0.3, 0.9 * p.jaw_height.min(8.0)), d.mm(0.8, 4.0)),
            _ => {}
        }
    }
    p
}

/// A vise round a stock that is `wide` across Y and stands from Z 0 on, on a pair when `over` says
/// how much of the height of the stock the jaws must hold. With small faults.
fn vise_round(d: &mut Dice, wide: f64, over: Option<f64>, kind: &mut String) -> (Vec<Put>, String) {
    let p = a_vise(d);
    let mut p = p.with_opening(wide);
    let centred = matches!(p.style, ViseStyle::SelfCentering(_));
    let lip = matches!(&p.style, ViseStyle::SelfCentering(s) if s.lip_height > 0.0);
    let reach = vise_grip::jaw_reach(&p);
    let mut up = 0.0;
    let mut puts = Vec::new();
    let mut x = if d.yes(0.3) { d.mm(-10.0, 10.0) } else { 0.0 };
    if let Some(high) = over.filter(|h| *h < reach - 1.0) {
        up = reach - high;
        let thick = d.of(&[3.175, 4.7625, 6.35_f64]).min(0.3 * wide);
        let gap = if d.yes(0.5) { wide - 2.0 * thick } else { (wide - 2.0 * thick) * d.mm(0.3, 1.0) };
        let y = if centred { 0.0 } else { 0.0 };
        puts.push(Put::Acc(Accessory::Parallels { height: up, thickness: thick, length: 152.4, spacing: gap }, at(x, y, -up)));
    }
    let (mut z, mut y, mut yaw) = (-up, if centred { 0.0 } else { 0.5 * wide }, 0.0);
    if d.yes(0.14) {
        match d.roll(6) {
            0 => z -= d.log(0.005, 3.0),
            1 => z += d.log(0.005, 3.0),
            2 => y += d.mm(-0.06, 0.06),
            3 => yaw = d.mm(-0.3, 0.3_f64).to_radians(),
            4 => p = p.with_opening(wide + d.mm(-0.05, 0.05)),
            _ => x += d.of(&[-1.0, 1.0]) * 0.5 * p.jaw_width,
        }
        kind.push_str(" +fault");
    }
    if d.yes(0.06) {
        puts.push(Put::Acc(Accessory::Block { length: 20.0, width: 20.0, height: 20.0 }, at(d.mm(40.0, 60.0), d.mm(-10.0, 10.0), -d.of(&[0.0, 20.0]))));
    }
    let geo = format!("\"jaw_x\":[{:?},{:?}],\"jaw_z\":[{:?},{:?}],\"yaw\":{yaw:?},\"lip\":{lip},\"vise\":{:?},\"open\":{:?},\"at\":[{x:?},{y:?},{z:?}]", x - 0.5 * p.jaw_width, x + 0.5 * p.jaw_width, z, z + reach, p.size, p.opening);
    puts.insert(0, Put::Vise(p, turned_at(x, y, z, yaw)));
    (puts, geo)
}

/// The outline of a body `long` x `wide` whose front and back have these contacts.
fn outline(long: f64, wide: f64, front: &Option<(Vec<P2>, f64)>, back: &Option<(Vec<P2>, f64)>) -> Vec<P2> {
    let (x, y) = (0.5 * long, 0.5 * wide);
    let mut p = Vec::new();
    match front {
        Some((line, deep)) => {
            p.push((-x, -y + deep));
            p.extend(line.iter().map(|q| (q.0, -y + q.1)));
            p.push((x, -y + deep));
        }
        None => p.extend([(-x, -y), (x, -y)]),
    }
    match back {
        Some((line, deep)) => {
            p.push((x, y - deep));
            p.extend(line.iter().rev().map(|q| (q.0, y - q.1)));
            p.push((-x, y - deep));
        }
        None => p.extend([(x, y), (-x, y)]),
    }
    p
}

fn placed(f: &(String, Vec<P2>, f64), d: &mut Dice, long: f64) -> Option<(Vec<P2>, f64)> {
    let (lo, hi) = f.1.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o, q| (o.0.min(q.0), o.1.max(q.0)));
    let room = 0.5 * long - 0.3;
    (hi - lo < 2.0 * room).then(|| {
        let x = d.mm(-room - lo, room - hi);
        (f.1.iter().map(|q| (q.0 + x, q.1)).collect(), f.2)
    })
}

/// A contact in plan: a leg, a rib, a comb, a nose at one jaw or at both.
fn plan_job(d: &mut Dice) -> Option<Job> {
    let (long, tall) = (d.mm(14.0, 50.0), d.mm(5.0, 28.0));
    let wide = d.mm(24.0, 60.0);
    let f = feature(d);
    let front = placed(&f, d, long)?;
    let both = d.yes(0.25);
    let g = feature(d);
    let back = if both { placed(&g, d, long) } else { None };
    let mut kind = format!("plan: {}", f.0);
    if back.is_some() {
        kind.push_str(" + both");
    }
    let mut p = outline(long, wide, &Some(front), &back);
    if d.yes(0.5) {
        p = p.iter().map(|q| (-q.0, -q.1)).collect();
    }
    let stock = prism(&p, 0.0, tall, &|a, b, z| Point3::new(a, b, z))?;
    let (puts, geo) = vise_round(d, wide, None, &mut kind);
    let geo = format!("{{\"f\":\"plan\",\"poly\":{},\"z\":[0.0,{tall:?}],{geo}}}", js(&clean(&p)));
    Some(Job { kind, stock, plain: None, puts, part: Point3::new(0.0, 0.0, 0.5 * tall), top: tall, from: From::Own, geo })
}

/// How the side of the stock goes up from its bottom: (height, how far behind the steel).
fn side_up(d: &mut Dice, tall: f64) -> (String, Vec<P2>) {
    let h = if d.yes(0.2) { d.of(&[0.05, 0.5, 0.8, 0.95, 1.0, 1.05, 1.2, 1.5, 2.0]) } else { d.log(0.02, 5.0) };
    let deep = d.of(&[0.03, 0.05, 0.1, 0.3, 1.0, 3.0]);
    let mut p = Vec::new();
    let mut z = 0.0;
    let mut kind = String::from("height:");
    match d.roll(4) {
        0 => {
            let (c, lean) = (d.log(0.05, 1.5), d.of(&[10.0, 30.0, 45.0, 60.0_f64]));
            p.push((0.0, (c * lean.to_radians().tan()).min(5.0)));
            z = c;
            kind.push_str(" chamfer,");
        }
        1 => {
            // The contact is a band over the bottom.
            z = d.log(0.1, 6.0);
            let under = d.of(&[0.03, 0.1, 1.0]);
            p.extend([(0.0, under), (z, under)]);
            kind.push_str(" band,");
        }
        _ => {}
    }
    p.push((z, 0.0));
    let draft = if d.yes(0.25) { h * d.log(0.01, 3.0).to_radians().tan() } else { 0.0 };
    if draft > 0.0 {
        kind.push_str(" draft,");
    }
    z += h;
    p.push((z, draft));
    match d.roll(4) {
        0 | 1 => {
            p.push((z, draft.max(deep)));
            kind.push_str(" step");
        }
        2 => {
            let lean = d.of(&[1.0, 3.0, 5.0, 10.0, 30.0, 45.0, 60.0_f64]);
            let go = (deep / lean.to_radians().tan()).min(6.0);
            p.push((z + go, draft + go * lean.to_radians().tan()));
            kind.push_str(" chamfer");
        }
        _ => {
            let r = deep.max(d.log(0.1, 5.0));
            let n = 8;
            let most = (1.0 - deep / r).clamp(-1.0, 1.0).acos();
            p.extend((1..=n).map(|k| (most * f64::from(k) / f64::from(n)).sin_cos()).map(|(s, c)| (z + r * s, draft + r * (1.0 - c))));
            kind.push_str(" fillet");
        }
    }
    let last = p[p.len() - 1];
    if last.0 < tall - 0.2 {
        p.push((tall, last.1));
    }
    (kind, p)
}

/// A contact over the height: a flange, a band, a dovetail, or a straight side on high parallels.
fn height_job(d: &mut Dice) -> Option<Job> {
    let (long, tall, wide) = (d.mm(8.0, 90.0), d.mm(14.0, 28.0), d.mm(24.0, 60.0));
    let y = 0.5 * wide;
    let what = d.roll(10);
    let (mut kind, front, back, over) = match what {
        0..=2 => {
            // Plain sides, and the jaws reach a little.
            let h = if d.yes(0.3) { d.of(&[0.05, 0.5, 0.95, 1.0, 1.05, 1.5, 3.0]) } else { d.log(0.03, 6.0) };
            let flat = vec![(0.0, 0.0), (tall, 0.0)];
            (format!("height: low jaws"), flat.clone(), flat, Some(h))
        }
        3 => {
            // A dovetail foot.
            let (h, lean) = (d.mm(1.5, 4.0), d.of(&[45.0, 60.0_f64]));
            let neck = h / lean.to_radians().tan();
            let foot = vec![(0.0, 0.0), (h, neck), (h, 0.0), (tall, 0.0)];
            let foot = if d.yes(0.5) { foot } else { vec![(0.0, 0.0), (h, neck), (tall, neck)] };
            ("height: dovetail".into(), foot.clone(), foot, None)
        }
        4..=6 => {
            let (k, p) = side_up(d, tall);
            (k, p.clone(), p, None)
        }
        _ => {
            let (k, p) = side_up(d, tall);
            (format!("{k}, one side"), p, vec![(0.0, 0.0), (tall, 0.0)], None)
        }
    };
    let over = over.or_else(|| d.yes(0.3).then(|| d.log(0.1, 12.0)));
    let ends = |p: &[P2]| p[p.len() - 1].0;
    if ends(&front) < tall - 0.3 || ends(&back) < tall - 0.3 || ends(&front) > tall + 1e-9 || ends(&back) > tall + 1e-9 {
        return None;
    }
    // (y, z): the front side down is the left of the section.
    let mut p: Vec<P2> = front.iter().rev().map(|q| (-y + q.1, q.0)).collect();
    p.extend(back.iter().map(|q| (y - q.1, q.0)));
    if d.yes(0.5) {
        p = p.iter().map(|q| (-q.0, q.1)).collect();
    }
    let stock = prism(&p, -0.5 * long, 0.5 * long, &|a, b, c| Point3::new(c, a, b))?;
    let (puts, geo) = vise_round(d, wide, over, &mut kind);
    let geo = format!("{{\"f\":\"height\",\"poly\":{},\"x\":[{:?},{:?}],{geo}}}", js(&clean(&p)), -0.5 * long, 0.5 * long);
    Some(Job { kind, stock, plain: None, puts, part: Point3::new(0.0, 0.0, 0.5 * tall), top: tall, from: From::Own, geo })
}

/// Whole bodies: rounds, rings, ovals, pins, blocks on their corners or a hair out of true.
fn body_job(d: &mut Dice) -> Option<Job> {
    let tall = d.mm(5.0, 28.0);
    let size = if d.yes(0.5) { d.of(&[3.175, 6.35, 12.7, 19.05, 25.4, 38.1, 3.0, 5.0, 6.0, 10.0, 20.0, 50.0]) } else { d.log(1.5, 80.0) };
    let (mut kind, p) = match d.roll(5) {
        0 | 1 => {
            let n = d.of(&[12_u32, 16, 24, 32, 48, 64, 90, 180]);
            let turn = d.of(&[0.0, 0.5, d.0 as f64 / u64::MAX as f64]);
            let p: Vec<P2> = (0..n).map(|k| (std::f64::consts::TAU * (f64::from(k) + turn) / f64::from(n)).sin_cos()).map(|(s, c)| (0.5 * size * c, 0.5 * size * s)).collect();
            (format!("body: round {}", if size < 3.0 { "<3" } else { ">3" }), p)
        }
        2 => {
            let (n, flat) = (d.of(&[24_u32, 48, 86, 120]), d.mm(0.2, 0.95));
            let deg = d.of(&[0.0, 90.0, 30.0_f64]).to_radians();
            let size = size.max(8.0);
            let p = (0..n).map(|k| (std::f64::consts::TAU * f64::from(k) / f64::from(n)).sin_cos()).map(|(s, c)| (0.5 * size * c, 0.5 * size * flat * s)).map(|q| (q.0 * deg.cos() - q.1 * deg.sin(), q.0 * deg.sin() + q.1 * deg.cos())).collect();
            ("body: oval".into(), p)
        }
        k => {
            let (w, h) = (d.mm(6.0, 50.0), d.mm(6.0, 40.0));
            let deg = if k == 3 { d.log(0.01, 1.5) } else { d.mm(1.0, 89.0) }.to_radians();
            let p = [(-w, -h), (w, -h), (w, h), (-w, h)].iter().map(|q| (0.5 * q.0, 0.5 * q.1)).map(|q| (q.0 * deg.cos() - q.1 * deg.sin(), q.0 * deg.sin() + q.1 * deg.cos())).collect();
            (if k == 3 { "body: block a hair turned".into() } else { "body: block on its corners".into() }, p)
        }
    };
    let (lo, hi) = p.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o, q| (o.0.min(q.1), o.1.max(q.1)));
    let p: Vec<P2> = p.iter().map(|q| (q.0, q.1 - 0.5 * (lo + hi))).collect();
    let stock = prism(&p, 0.0, tall, &|a, b, z| Point3::new(a, b, z))?;
    let over = d.yes(0.2).then(|| d.log(0.1, 12.0));
    let (puts, geo) = vise_round(d, hi - lo, over, &mut kind);
    let geo = format!("{{\"f\":\"plan\",\"poly\":{},\"z\":[0.0,{tall:?}],{geo}}}", js(&clean(&p)));
    Some(Job { kind, stock, plain: None, puts, part: Point3::new(0.0, 0.0, 0.5 * tall), top: tall, from: From::Own, geo })
}

/// Round work in a chuck: collars, shanks, tapers, sleeves, rings held from the inside.
fn chuck_job(d: &mut Dice) -> Option<Job> {
    let inside = d.yes(0.15);
    let r = d.of(&[19.0, 15.0, 12.7, 10.0, 9.525, 6.35, 19.05]);
    let low = d.of(&[0.0, 79.5, 40.0]);
    let (kind, line) = side_up(d, 24.0);
    // (height over the end of the jaws, radius).
    let mut kind = kind.replace("height:", if inside { "chuck inside:" } else { "chuck:" });
    let mut line: Vec<P2> = line.iter().map(|q| (q.0, q.1)).collect();
    if line[line.len() - 1].0 < 23.0 {
        return None;
    }
    let n = d.of(&[72_u32, 90, 120, 180]);
    let turn = d.of(&[0.0, 0.5, 0.27]);
    let through = !inside && d.yes(0.5);
    let sleeve = !inside && d.yes(0.2);
    let mut p: Vec<P2> = Vec::new();
    if inside {
        let (out, step) = (r + d.mm(3.0, 12.0), 1.0);
        line.iter_mut().for_each(|q| q.1 = r + step * q.1);
        p.extend([(out, low), (out, low + 24.0)]);
        p.extend(line.iter().rev().map(|q| (q.1, low + q.0)));
    } else {
        let wall = d.mm(0.3, 3.0);
        let most = line.iter().map(|q| q.1).fold(0.0, f64::max);
        if most > r - 2.0 {
            return None;
        }
        let end = low + 24.0;
        if sleeve {
            let bore = r - most - wall;
            p.extend([(bore, end), (bore, low)]);
            kind.push_str(", sleeve");
        } else if through {
            // The bar goes on down the bore.
            let first = r - line[0].1;
            p.extend([(0.0, end), (0.0, low - 9.0), (first, low - 9.0)]);
            kind.push_str(", through");
        } else {
            p.extend([(0.0, end), (0.0, low)]);
        }
        p.extend(line.iter().map(|q| (r - q.1, low + q.0)));
    }
    let stock = revolve(&p, n, turn);
    let four = d.yes(0.3);
    let name = if inside { d.of(&["three_jaw_chuck", "four_jaw_chuck"]) } else if four { "four_jaw_chuck" } else { d.of(&["three_jaw_chuck", "three_jaw_chuck", "collet_chuck"]) };
    let (a, seat, deep) = match Accessory::default_of(name)? {
        Accessory::ThreeJawChuck(mut c) => {
            c.jaw_width = c.jaw_width.min(r);
            (c.bore_diameter, c.grip_diameter) = (2.0 * r + 1.0, 2.0 * r);
            if inside {
                c.grip = chuck::Grip::Inside;
                c.bore_diameter = r.min(8.0);
                c.jaw_length = 0.6 * r;
                c.jaw_width = 0.4 * r;
            }
            (Accessory::ThreeJawChuck(c), low, c.jaw_height)
        }
        Accessory::FourJawChuck(mut c) => {
            c.jaw_width = 0.9 * r;
            (c.bore_diameter, c.grip_diameter) = (2.0 * r + 1.0, 2.0 * r);
            if inside {
                c.grip = chuck::Grip::Inside;
                c.bore_diameter = r.min(8.0);
                c.jaw_length = 0.6 * r;
                c.jaw_width = 0.3 * r;
            }
            (Accessory::FourJawChuck(c), low, c.jaw_height)
        }
        Accessory::ColletChuck(c) => {
            let c = c.gripping(2.0 * r);
            (Accessory::ColletChuck(c), low + c.nose_length, c.nose_length)
        }
        _ => return None,
    };
    let fault = if d.yes(0.1) { d.of(&[-1.0, 1.0]) * d.log(0.005, 2.0) } else { 0.0 };
    if fault != 0.0 {
        kind.push_str(" +fault");
    }
    let yaw = if d.yes(0.5) { d.mm(0.0, 6.28) } else { 0.0 };
    let geo = format!("{{\"f\":\"chuck\",\"line\":{},\"r\":{r:?},\"n\":{n},\"turn\":{turn:?},\"yaw\":{yaw:?},\"inside\":{inside},\"chuck\":\"{name}\",\"low\":{low:?},\"deep\":{deep:?},\"fault\":{fault:?}}}", js(&line.iter().map(|q| (q.0, if inside { q.1 - r } else { q.1 })).collect::<Vec<_>>()));
    let part = if inside { Point3::new(r + 1.5, 0.0, low + 20.0) } else if sleeve { Point3::new(0.0, 0.0, low + 12.0) } else { Point3::new(0.0, 0.0, low + 12.0) };
    Some(Job { kind, stock, plain: None, puts: vec![Put::Acc(a, turned_at(0.0, 0.0, seat + fault, yaw))], part, top: low + 24.0, from: From::Own, geo })
}

fn rect(l: f64, w: f64, deg: f64, x: f64, y: f64) -> Vec<P2> {
    let (s, c) = deg.to_radians().sin_cos();
    [(-l, -w), (l, -w), (l, w), (-l, w)].iter().map(|q| (0.5 * q.0, 0.5 * q.1)).map(|q| (x + q.0 * c - q.1 * s, y + q.0 * s + q.1 * c)).collect()
}

/// Stock on a block, a plate or a pair: what is under it is a rib, a rim, a post, a cross, a ring.
fn top_job(d: &mut Dice) -> Option<Job> {
    let w = if d.yes(0.2) { d.of(&[0.5, 0.8, 0.95, 1.0, 1.05, 1.1, 1.2, 1.28, 1.5, 3.0]) } else { d.log(0.05, 4.0) };
    let deg = if d.yes(0.4) { d.of(&[0.0, 90.0, 45.0]) } else { d.mm(0.0, 180.0) };
    let long = d.log(1.2, 40.0).max(1.2 * w);
    let mut pieces: Vec<Vec<P2>> = Vec::new();
    let kind = match d.roll(10) {
        0 | 1 => {
            pieces.push(rect(long, w, deg, 0.0, 0.0));
            "top: bar"
        }
        2 => {
            pieces.extend([rect(long, w, deg, 0.0, 0.0), rect(long, w, deg + 90.0, 0.0, 0.0)]);
            "top: cross"
        }
        3 | 4 => {
            let b = d.mm(8.0, 40.0);
            let (x, y) = (0.5 * (long - w), 0.5 * (b - w));
            for (l, t, x, y) in [(long, w, 0.0, y), (long, w, 0.0, -y), (w, b, x, 0.0), (w, b, -x, 0.0)] {
                let c = rect(l, t, 0.0, x, y);
                let (s, k) = deg.to_radians().sin_cos();
                pieces.push(c.iter().map(|q| (q.0 * k - q.1 * s, q.0 * s + q.1 * k)).collect());
            }
            "top: tube"
        }
        5 => {
            pieces.push(rect(w, w, deg, 0.0, 0.0));
            "top: square post"
        }
        6 => {
            let n = d.of(&[12_u32, 24, 48]);
            pieces.push((0..n).map(|k| (std::f64::consts::TAU * f64::from(k) / f64::from(n)).sin_cos()).map(|(s, c)| (0.5 * w * c, 0.5 * w * s)).collect());
            "top: round post"
        }
        7 => {
            let (r, n) = (d.mm(3.0, 18.0), d.of(&[24_u32, 48]));
            let inner = (r - w).max(0.1);
            let on = |r: f64, k: u32| (std::f64::consts::TAU * f64::from(k) / f64::from(n)).sin_cos();
            let _ = on(r, 0);
            for k in 0..n {
                // Each piece goes a hair into the next one, so that the ring is one body.
                let (a, b) = (on(r, k), (std::f64::consts::TAU * (f64::from(k) + 1.02) / f64::from(n)).sin_cos());
                pieces.push(vec![(inner * a.1, inner * a.0), (r * a.1, r * a.0), (r * b.1, r * b.0), (inner * b.1, inner * b.0)]);
            }
            "top: ring"
        }
        8 => {
            let n = 2 + d.roll(6);
            let gap = d.log(0.1, 4.0);
            let (s, c) = deg.to_radians().sin_cos();
            for k in 0..n {
                let o = (w + gap) * k as f64;
                pieces.push(rect(long, w, deg, -s * o, c * o));
            }
            "top: comb"
        }
        _ => {
            pieces.push(rect(d.mm(10.0, 60.0), d.mm(10.0, 40.0), deg, 0.0, 0.0));
            "top: wide face"
        }
    };
    let mut kind = String::from(kind);
    let high = d.of(&[0.06, 0.3, 1.5, 4.0]);
    let all: Vec<P2> = pieces.iter().flatten().copied().collect();
    let (x0, x1) = all.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o, q| (o.0.min(q.0), o.1.max(q.0)));
    let (y0, y1) = all.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o, q| (o.0.min(q.1), o.1.max(q.1)));
    let mut stock = Vec::new();
    for p in &pieces {
        stock.extend(prism(p, 0.0, high + 1.0, &|a, b, z| Point3::new(a, b, z))?);
    }
    let (px, py) = (d.mm(1.0, 8.0), d.mm(1.0, 8.0));
    stock.extend(cube(Point3::new(x0 - px, y0 - py, high), Point3::new(x1 + px, y1 + py, high + 8.0)).facets.iter().copied());
    // The steel: its middle where the contact is, or so that it has the edge of it.
    let (l, b) = (d.of(&[12.0, 20.0, 25.4, 50.8, 76.2, 105.0, 120.0]), d.of(&[12.0, 20.0, 25.4, 50.8, 110.0]));
    let yaw = if d.yes(0.5) { 0.0 } else if d.yes(0.5) { 0.5 * std::f64::consts::FRAC_PI_2 } else { d.mm(0.0, 3.14) };
    let corner = d.of(&all);
    let (x, y) = match d.roll(3) {
        0 => (d.mm(-2.0, 2.0), d.mm(-2.0, 2.0)),
        1 => (corner.0 + d.mm(-0.4, 0.4) * l, corner.1 + d.mm(-0.4, 0.4) * b),
        _ => (corner.0 + d.of(&[-1.0, 1.0]) * (0.5 * l - d.log(0.05, 3.0)), corner.1 + d.mm(-0.45, 0.45) * b),
    };
    let mut z = 0.0;
    if d.yes(0.08) {
        z = d.of(&[-1.0, 1.0]) * d.log(0.004, 2.0);
        kind.push_str(" +fault");
    }
    let mut puts = Vec::new();
    let mut feet = Vec::new();
    match d.roll(8) {
        0 => {
            puts.push(Put::Plate(at(x - 150.0, y - 150.0, z)));
            feet.push(rect(304.8, 304.8, 0.0, x - 150.0 + 152.4, y - 150.0 + 152.4));
            kind.push_str(", plate");
        }
        1 => {
            let (t, gap) = (d.of(&[3.175, 6.35, 12.7]), d.mm(2.0, 30.0));
            puts.push(Put::Acc(Accessory::Parallels { height: 20.0, thickness: t, length: 152.4, spacing: gap }, turned_at(x, y, z - 20.0, yaw)));
            let (s, c) = yaw.sin_cos();
            for side in [-1.0, 1.0] {
                let o = side * 0.5 * (gap + t);
                feet.push(rect(152.4, t, yaw.to_degrees(), x - s * o, y + c * o));
            }
            kind.push_str(", parallels");
        }
        k => {
            puts.push(Put::Acc(Accessory::Block { length: l, width: b, height: 20.0 }, turned_at(x, y, z - 20.0, yaw)));
            feet.push(rect(l, b, yaw.to_degrees(), x, y));
            if k == 2 {
                let (x, y) = (x - d.mm(10.0, 60.0), y + d.mm(-10.0, 10.0));
                puts.push(Put::Acc(Accessory::Block { length: 12.0, width: 12.0, height: 20.0 }, at(x, y, z - 20.0)));
                feet.push(rect(12.0, 12.0, 0.0, x, y));
                kind.push_str(", two blocks");
            }
        }
    }
    let list = |all: &[Vec<P2>]| all.iter().map(|p| js(p)).collect::<Vec<_>>().join(",");
    let geo = format!("{{\"f\":\"top\",\"pieces\":[{}],\"feet\":[{}],\"high\":{high:?},\"z\":{z:?}}}", list(&pieces), list(&feet));
    let part = Point3::new(0.5 * (x0 + x1), 0.5 * (y0 + y1), high + 4.0);
    Some(Job { kind, stock, plain: None, puts, part, top: high + 8.0, from: From::Own, geo })
}

/// A bar that lies on a block or on a plate.
fn lying_job(d: &mut Dice) -> Option<Job> {
    let size = if d.yes(0.5) { d.of(&[3.175, 6.35, 12.7, 25.4, 3.0, 6.0, 10.0, 20.0, 50.0]) } else { d.log(1.5, 60.0) };
    let n = d.of(&[12_u32, 16, 24, 48, 90]);
    let turn = d.of(&[0.0, 0.5, 0.49, 0.3]);
    let ring: Vec<P2> = (0..n).map(|k| (std::f64::consts::TAU * (f64::from(k) + turn) / f64::from(n)).sin_cos()).map(|(s, c)| (0.5 * size * c, 0.5 * size * s)).collect();
    let low = ring.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
    let (long, up) = (d.mm(4.0, 60.0), d.of(&[0.0, 0.0, 0.01, 0.019]));
    let deg = if d.yes(0.5) { 0.0 } else { d.mm(0.0, 90.0_f64) }.to_radians();
    let stock = prism(&ring, -0.5 * long, 0.5 * long, &|a, b, c| Point3::new(c * deg.cos() - a * deg.sin(), c * deg.sin() + a * deg.cos(), b - low + up))?;
    let (l, x) = (d.of(&[12.0, 20.0, 50.8, 120.0]), d.mm(-0.5, 0.5) * long);
    let geo = format!("{{\"f\":\"lying\",\"ring\":{},\"long\":{long:?},\"deg\":{:?},\"up\":{up:?},\"block\":[{l:?},20.0],\"x\":{x:?}}}", js(&ring), deg.to_degrees());
    let puts = vec![Put::Acc(Accessory::Block { length: l, width: 20.0, height: 20.0 }, at(x, 0.0, -20.0))];
    Some(Job { kind: format!("lying round {}", if size < 3.0 { "<3" } else { ">3" }), stock, plain: None, puts, part: Point3::new(0.0, 0.0, 0.5 * size), top: size, from: From::Own, geo })
}

/// A pair of soft jaws in a vise, plain or with a pocket, and the stock on their floor or on nothing.
fn soft_job(d: &mut Dice) -> Option<Job> {
    let (wide, long, tall) = (d.mm(30.0, 56.0), d.mm(14.0, 60.0), d.mm(8.0, 26.0));
    let f = feature(d);
    let front = if d.yes(0.6) { placed(&f, d, long) } else { None };
    let p = outline(long, wide, &front, &None);
    let stock = prism(&p, 0.0, tall, &|a, b, z| Point3::new(a, b, z))?;
    let pocket = d.yes(0.5);
    let (height, deep) = (d.mm(20.0, 40.0), d.log(0.3, 10.0));
    let face = if pocket { 0.5 * wide - d.mm(2.0, 10.0) } else { 0.5 * wide };
    let low = if d.yes(0.12) { -d.log(0.01, 2.0) } else { 0.0 };
    let floor = if pocket { deep - height } else { 0.0 } + low;
    let p125 = vise::size("150 mm")?.half_open().with_opening(2.0 * (face + 25.0));
    let nest = pocket.then(|| {
        let (x, y0, y1) = (0.5 * long, -face - 0.5 * wide, 0.5 * wide - face);
        Nest { shape: NestShape::Outline { loops: vec![vec![[-x, y0], [x, y0], [x, y1], [-x, y1]]] }, depth: deep, clearance: 0.0 }
    });
    let jaw = Accessory::SoftJaw { width: 100.0, height, thickness: 25.0, spec: JawSpec { nest, ..JawSpec::default() } };
    let puts = vec![
        Put::Vise(p125, at(0.0, face + 25.0, floor)),
        Put::Acc(jaw.clone(), at(0.0, face, floor)),
        Put::Acc(jaw, turned_at(0.0, -face, floor, std::f64::consts::PI)),
    ];
    let kind = format!("soft jaws, {}{}", if pocket { "pocket" } else { "plain" }, if low != 0.0 { " +fault" } else { "" });
    let geo = format!("{{\"f\":\"soft\",\"poly\":{},\"deep\":{deep:?},\"floor\":{floor:?}}}", js(&clean(&p)));
    Some(Job { kind, stock, plain: None, puts, part: Point3::new(0.0, 0.0, 0.5 * tall), top: tall, from: From::Own, geo })
}

fn a_job(seed: u64) -> Option<Job> {
    let mut d = Dice::new(seed);
    let mut job = match d.roll(20) {
        0..=6 => plan_job(&mut d),
        7..=10 => height_job(&mut d),
        11 => body_job(&mut d),
        12..=14 => chuck_job(&mut d),
        15..=17 => top_job(&mut d),
        18 => lying_job(&mut d),
        _ => soft_job(&mut d),
    }?;
    // The whole setup turned and moved.
    let yaw = match d.roll(4) {
        0 | 1 => 0.0,
        2 => f64::from(d.roll(4) as u32) * std::f64::consts::FRAC_PI_2,
        _ => d.mm(0.0, 6.28),
    };
    let (dx, dy) = if d.yes(0.3) { (d.mm(-200.0, 200.0), d.mm(-200.0, 200.0)) } else { (0.0, 0.0) };
    job.from = match d.roll(40) {
        0..=3 => From::Declared,
        4..=6 => From::Taken,
        7 if dx == 0.0 && job.top < 30.0 && !job.kind.starts_with("top") => From::Cut,
        8 | 9 if job.kind.starts_with("plan") || job.kind.starts_with("body") => From::Flipped,
        _ => From::Own,
    };
    if job.from == From::Flipped {
        // The stock turned over, and the vise fitted by the program.
        let fitted = job.puts.iter().find_map(|p| if let Put::Vise(v, _) = p { Some(v.clone()) } else { None })?;
        job.puts = vec![Put::FitVise(fitted)];
    } else {
        let (s, c) = yaw.sin_cos();
        let to = |q: Point3| Point3::new(q.x * c - q.y * s + dx, q.x * s + q.y * c + dy, q.z);
        for t in &mut job.stock {
            *t = Triangle::new(to(t.a), to(t.b), to(t.c));
        }
        job.part = to(job.part);
        for p in &mut job.puts {
            if let Put::Vise(_, l) | Put::Acc(_, l) | Put::Plate(l) = p {
                let was = 2.0 * l.rot[2].atan2(l.rot[3]);
                *l = Location { pos: to(l.pos), rot: quat_from_axis_angle(2, was + yaw) };
            }
        }
    }
    let mut extra = String::new();
    if seed >= 30_000 && job.from != From::Flipped {
        if job.from == From::Cut {
            job.from = From::Own;
        }
        let way = match d.roll(30) {
            0 => 0,
            k if k % 2 == 0 => 2,
            _ => 3,
        };
        if way == 3 {
            // A stop at the +X end of the stock.
            let end = job.stock.iter().flat_map(|t| [t.a, t.b, t.c]).fold(Point3::new(f64::NEG_INFINITY, 0.0, 0.0), |o, q| if q.x > o.x { q } else { o });
            let off = d.of(&[0.0, 0.0, 0.01, 0.5]);
            job.puts.push(Put::Acc(Accessory::Block { length: 10.0, width: 10.0, height: 12.0 }, at(end.x + 5.0 + off, job.part.y, job.part.z - 6.0)));
            job.kind.push_str(" +stop");
            extra = "\"extra\":\"stop\",".into();
        } else {
            // The steel tilted, alone or with the stock.
            let both = way < 2;
            let deg = if both { d.of(&[1.0, 5.0, 15.0, 30.0, 45.0, 90.0]) } else { d.log(0.003, 5.0) } * d.of(&[-1.0, 1.0]);
            let axis = d.roll(2) as usize;
            let (s, c) = deg.to_radians().sin_cos();
            let drop = if both || d.yes(0.4) { 0.0 } else { d.log(0.001, 1.0) };
            let (px, py) = (job.part.x, job.part.y);
            let tip = |q: Point3| {
                let (x, y, z) = (q.x - px, q.y - py, q.z);
                let (x, y, z) = if axis == 0 { (x, y * c - z * s, y * s + z * c) } else { (x * c + z * s, y, z * c - x * s) };
                Point3::new(x + px, y + py, z)
            };
            let r = quat_from_axis_angle(axis, deg.to_radians());
            for p in &mut job.puts {
                if let Put::Vise(_, l) | Put::Acc(_, l) | Put::Plate(l) = p {
                    let (a, b) = (r, l.rot);
                    let rot = [
                        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
                        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
                        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
                        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
                    ];
                    let to = tip(l.pos);
                    *l = Location { pos: Point3::new(to.x, to.y, to.z - drop), rot };
                }
            }
            if both {
                for t in &mut job.stock {
                    *t = Triangle::new(tip(t.a), tip(t.b), tip(t.c));
                }
                job.part = tip(job.part);
            }
            job.kind.push_str(if both { " +all tilted" } else { " +steel tilted" });
            extra = format!("\"extra\":\"{}\",\"tilt\":{deg:?},\"axis\":{axis},\"drop\":{drop:?},", if both { "all" } else { "steel" });
        }
    }
    if job.from != From::Own {
        let _ = write!(job.kind, " [{:?}]", job.from);
    }
    job.geo.insert_str(1, &format!("\"seed\":{seed},\"turn_all\":{:?},\"from\":\"{:?}\",", yaw.to_degrees(), job.from));
    let first = job.geo.find(',').map_or(1, |k| k + 1);
    job.geo.insert_str(first, &extra);
    Some(job)
}

fn face_to(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 6.0,
        clearance_z: Height::fixed(50.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

const TOOL: &str = "EM-1000-4FL";

/// The line of this job: milliseconds of the first check, and each finding.
fn run(job: &Job) -> Result<(f64, String), String> {
    let (w, mut h) = (new_world(), History::default());
    let e = |e: &dyn std::fmt::Display| format!("REFUSED {e}");
    let c = job.part;
    let part = if job.from == From::Flipped { Point3::new(c.x, c.y, c.z) } else { c };
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(part.x - 0.2, part.y - 0.2, part.z - 0.5), Point3::new(part.x + 0.2, part.y + 0.2, part.z + 0.5))));
    h.execute(&w, ImportModel::from_mesh("billet", Mesh::from_facets(job.stock.clone())));
    let shape = job.plain.clone().unwrap_or(StockShape::FromModel { source: "billet".into() });
    let two = matches!(job.from, From::Taken | From::Cut | From::Flipped);
    if job.from != From::Own {
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).map_err(|x| e(&x))?);
        h.execute(&w, ActivateSetup::new(&w, Some("Setup1")).map_err(|x| e(&x))?);
    }
    h.execute(&w, SetStock::new(&w, shape, Location::default()).map_err(|x| e(&x))?);
    if job.from == From::Cut {
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).ok_or("no tool")?;
        h.execute(&w, AddTool::new(&w, TOOL, tool).map_err(|x| e(&x))?);
        h.execute(&w, CreateOperation::new(&w, "Top", TOOL, SrcRef::Stock, face_to(job.top - 0.4)).map_err(|x| e(&x))?);
        h.execute(&w, GenerateOperation::new(&w, "Top").map_err(|x| e(&x))?);
    }
    let mut setup = (job.from != From::Own).then_some("Setup1");
    if two {
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).map_err(|x| e(&x))?);
        if job.from == From::Flipped {
            h.execute(&w, AlignPartToSetup::preset(&w, "Setup2", AlignPreset::FlipX).map_err(|x| e(&x))?);
        }
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).map_err(|x| e(&x))?);
        if setup_stock::effective(&w, "Setup2") != Some(StockSource::FromPrevious) {
            h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).map_err(|x| e(&x))?);
        }
        setup = Some("Setup2");
    }
    for p in &job.puts {
        match p {
            Put::Vise(v, l) => h.execute(&w, InsertVise::new(&w, v, setup, VisePlacement::At(*l)).map_err(|x| e(&x))?),
            Put::FitVise(v) => h.execute(&w, InsertVise::new(&w, v, setup, VisePlacement::FitStock).map_err(|x| e(&x))?),
            Put::Acc(a, l) => h.execute(&w, InsertAccessory::new(&w, a, setup, AccessoryPlacement::At(*l)).map_err(|x| e(&x))?),
            Put::Plate(l) => {
                let params = plate::preset("12 x 12 in").ok_or("no plate")?.params();
                h.execute(&w, InsertPlate::new(&w, &params, setup, PlatePlacement::At(*l)).map_err(|x| e(&x))?);
            }
        }
    }
    let words = |all: &[seat_check::Finding]| {
        let mut out: Vec<String> = all.iter().map(|f| format!("{:?}|{}|{}|{}|up={:.3}|seats={}", f.level, f.kind, f.fixture, f.what.replace(['\t', '\n'], " "), f.up, f.seats())).collect();
        out.sort();
        out.join(" || ")
    };
    let start = Instant::now();
    let all = seat_check::findings(&w);
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut said = words(&all);
    // The word of the user, where one is enough: then the small grip is asked another way.
    if let Some(f) = all.iter().find(|f| f.hang.is_some())
        && let Ok(word) = ConfirmHang::new(&w, &f.fixture)
    {
        h.execute(&w, word);
        let _ = write!(said, " ## {}", words(&seat_check::findings(&w)));
    }
    Ok((ms, said))
}

/// One line of JSON: each facet of the stock in the world, and the box of each vise and soft jaw
/// with its place. The figures of a vise are its jaws (across), its reach and its jaw width.
fn mesh_line(seed: u64, job: &Job) -> String {
    let p = |q: Point3| format!("[{:?},{:?},{:?}]", q.x, q.y, q.z);
    let place = |l: &Location| format!("\"at\":{},\"rot\":[{:?},{:?},{:?},{:?}]", p(l.pos), l.rot[0], l.rot[1], l.rot[2], l.rot[3]);
    let facets: Vec<String> = job.stock.iter().map(|t| format!("[{},{},{}]", p(t.a), p(t.b), p(t.c))).collect();
    let steel: Vec<String> = job
        .puts
        .iter()
        .filter_map(|s| match s {
            Put::Vise(v, l) => {
                let (lo, hi) = vise_grip::jaws(v);
                Some(format!("{{\"is\":\"vise\",\"jaws\":[{lo:?},{hi:?}],\"reach\":{:?},\"width\":{:?},{}}}", vise_grip::jaw_reach(v), v.jaw_width, place(l)))
            }
            Put::Acc(Accessory::SoftJaw { width, height, thickness, spec }, l) => {
                Some(format!("{{\"is\":\"soft\",\"width\":{width:?},\"height\":{height:?},\"thick\":{thickness:?},\"nest\":{},{}}}", spec.nest.is_some(), place(l)))
            }
            _ => None,
        })
        .collect();
    format!("{{\"seed\":{seed},\"kind\":\"{}\",\"from\":\"{:?}\",\"steel\":[{}],\"facets\":[{}]}}", job.kind, job.from, steel.join(","), facets.join(","))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--")).collect();
    let num = |k: usize, or: u64| args.get(k).and_then(|a| a.parse().ok()).unwrap_or(or);
    let (what, from, to, threads) = (args.first().map_or("run", String::as_str), num(1, 0), num(2, 20), num(3, 1));
    if what == "geo" {
        for seed in from..to {
            if let Some(j) = a_job(seed) {
                println!("{}", j.geo);
            }
        }
        return;
    }
    if what == "mesh" {
        // The facets of the stock and the steel, for a reckoning that runs nothing of the check.
        for seed in from..to {
            if let Some(j) = a_job(seed) {
                println!("{}", mesh_line(seed, &j));
            }
        }
        return;
    }
    std::panic::set_hook(Box::new(|i| eprintln!("PANIC {i}")));
    let next = AtomicU64::new(from);
    let now: Mutex<std::collections::BTreeMap<u64, Instant>> = Mutex::default();
    let left = AtomicU64::new(threads);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= to {
                        break;
                    }
                    now.lock().expect("lock").insert(seed, Instant::now());
                    let line = match std::panic::catch_unwind(|| a_job(seed)) {
                        Ok(None) => format!("{seed}\t-\t0\tSKIP"),
                        Err(_) => format!("{seed}\t-\t0\tHARNESS PANIC"),
                        Ok(Some(j)) => match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&j))) {
                            Ok(Ok((ms, said))) => format!("{seed}\t{}\t{ms:.2}\t{said}", j.kind),
                            Ok(Err(why)) => format!("{seed}\t{}\t0\t{}", j.kind, why.replace(['\t', '\n'], " ")),
                            Err(_) => format!("{seed}\t{}\t0\tCRASH", j.kind),
                        },
                    };
                    println!("{line}");
                    now.lock().expect("lock").remove(&seed);
                }
                left.fetch_sub(1, Ordering::Relaxed);
            });
        }
        s.spawn(|| {
            // A job that runs for over two minutes is named while it runs.
            let mut named = std::collections::BTreeSet::new();
            while left.load(Ordering::Relaxed) > 0 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                for (seed, at) in now.lock().expect("lock").iter() {
                    if at.elapsed().as_secs() > 120 && named.insert(*seed) {
                        eprintln!("LONG {seed}");
                    }
                }
            }
        });
    });
}
