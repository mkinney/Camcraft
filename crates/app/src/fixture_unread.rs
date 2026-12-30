//! A fixture whose shape cannot be read is never taken as clear (#10199).
//! The post gate asks this live, so it does not matter which command, or which
//! saved project, brought the fixture to where it stands.
//!
//! Provenance: our own composition of the box law of the post gate
//! (`fixture_struck`) with the mesh reader of `fixture_clash`. No vendor
//! material consulted.
//!
//! ## The laws here
//!
//! - **One reader.** "Cannot be read" is [`Solid::why_unread`]: the same word as
//!   in the overlap check of the gate (#9034). A shell that is turned inside
//!   out, and closed shells that cross, can be read.
//! - **No shape at all holds the post.** Without facets, or with a number that
//!   is not finite, there is no box, or one that is too small. No check of any
//!   setup can say where that steel is.
//! - **The own setup judges the box.** The strike check reads an open mesh of its
//!   own setup by its box already (#9034), so nothing is added there. It has no box to
//!   hit in two cases, and these are judged here too: a flat shape, and a surface that
//!   is drawn on both sides, which that check takes for a closed solid.
//! - **Another setup: the box against the tool, in the stock.** The strike check
//!   reads the fixtures of its own setup only. A fixture of another setup that can
//!   be read asks when it comes into the stock (`turn_places`). One that cannot be
//!   read is no solid for that question. So its box is judged here, by the strike
//!   check itself. Outside the stock it says nothing, as each other fixture of
//!   another setup.
//! - **Only the shells with a gap are boxes.** A vise is often one mesh of several shells.
//!   The shells that are closed solids are read by their faces, as the strike check reads
//!   each closed mesh. All the others together are one box, because the steel between
//!   two open pieces is not known. So one gap in a jaw does not fill the opening of the vise.
//! - **A flat box has no thickness to trust.** One facet, or facets on a line, do not
//!   say how far the steel goes along the axis on which they are flat. Such a box
//!   is read without an end on that axis. A flat piece of a larger mesh ends where that
//!   mesh ends.
//! - **What is cut on purpose is no obstacle.** An operation on the fixture itself, or
//!   in a stock that is made from it, cuts it.

use flecs_ecs::prelude::{Entity, World};

use crate::cl::transform::copies;
use crate::fixture::{self, FixtureBox, MAX_FIXTURE_DIM, MeshedFixture};
use crate::fixture_clash::{PENETRATION_MM, Solid};
use crate::geometry::{Aabb, Point3, Triangle};
use crate::operation::SrcRef;
use crate::schema::Operation;
use crate::stock::StockShape;
use crate::{model, posting, setup, setup_stock};

/// What a refusal says of a fixture with an open mesh, or the like.
pub const UNREAD: &str = "its shape cannot be read";
/// What a refusal says of a fixture with no box: the words of the seat check for it.
pub const NO_SHAPE: &str = "has no shape that can be read";
/// What helps when the fixture has a shape with a gap.
const CLOSE_IT: &str = "close its mesh with Repair Model, import a closed shape over it, or move it out of the stock";
/// What helps when the fixture has no shape.
const IMPORT_IT: &str = "import the shape of that fixture again, or delete it if it is not on the machine";

/// One fixture of the document.
struct Steel {
    name: String,
    entity: Entity,
    /// Its setup, as the checks resolve it.
    setup: Option<String>,
    fixed: bool,
}

impl Steel {
    /// "fixture 'x' of setup 'y'".
    fn shown(&self) -> String {
        let of = self.setup.as_deref().map(|s| format!(" of setup '{s}'")).unwrap_or_default();
        format!("fixture '{}'{of}", self.name)
    }
}

fn all(world: &World) -> Vec<Steel> {
    let marked = model::model_entities(world).into_iter();
    marked
        .filter_map(|(name, entity)| {
            let def = fixture::def_of(world, &entity)?;
            Some(Steel { name, entity, setup: setup::effective(world, def.setup.as_deref()), fixed: def.fixed })
        })
        .collect()
}

/// Why the fixture has no shape at all, if so.
fn lost(world: &World, e: &Entity) -> Option<&'static str> {
    let tris = model::world_facets(world, e).unwrap_or_default();
    if tris.is_empty() {
        return Some("it has no facets");
    }
    let finite = tris.iter().all(|t| t.a.is_finite() && t.b.is_finite() && t.c.is_finite());
    (!finite).then_some("it has a coordinate that is not a finite number")
}

/// Do the two share space, by more than contact?
fn meet(a: &FixtureBox, b: &Aabb, shift: [f64; 3]) -> bool {
    let (lo, hi) = ([a.min.x, a.min.y, a.min.z], [a.max.x, a.max.y, a.max.z]);
    let (from, to) = ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]);
    (0..3).all(|i| lo[i] + PENETRATION_MM < to[i] + shift[i] && from[i] + shift[i] + PENETRATION_MM < hi[i])
}

/// Has the box no thickness on this axis?
fn flat(lo: f64, hi: f64) -> bool {
    hi - lo <= PENETRATION_MM
}

/// The box, with `other` in place of each side on which it is flat.
fn thick(b: &FixtureBox, other: &FixtureBox) -> FixtureBox {
    let axis = |lo: f64, hi: f64, from: f64, to: f64| if flat(lo, hi) { (from, to) } else { (lo, hi) };
    let x = axis(b.min.x, b.max.x, other.min.x, other.max.x);
    let y = axis(b.min.y, b.max.y, other.min.y, other.max.y);
    let z = axis(b.min.z, b.max.z, other.min.z, other.max.z);
    FixtureBox { min: Point3::new(x.0, y.0, z.0), max: Point3::new(x.1, y.1, z.1) }
}

/// The box of the facets, if there are any.
fn boxed(tris: &[Triangle]) -> Option<FixtureBox> {
    let first = tris.first()?.a;
    let mut b = FixtureBox { min: first, max: first };
    for p in tris.iter().flat_map(|t| [t.a, t.b, t.c]) {
        b.min = Point3::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z));
        b.max = Point3::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z));
    }
    Some(b)
}

/// A mesh that cannot be read, in the pieces that are judged.
struct Unread {
    steel: Steel,
    why: String,
    /// The box of the shells that are no closed solids. A flat one goes as far as the mesh.
    open: FixtureBox,
    /// The shells that are.
    closed: Option<MeshedFixture>,
    /// Does the strike check of its own setup miss it?
    own: bool,
}

impl Unread {
    /// `None`: the mesh is one that the other checks read.
    fn of(world: &World, steel: Steel) -> Option<Self> {
        let tris = model::world_facets(world, &steel.entity)?;
        let solid = Solid::new(&tris);
        let why = solid.why_unread()?;
        let whole = fixture::steel_box(world, &steel.entity)?;
        let own = own_check_misses(&solid, &whole);
        // The faces of a mesh with an import error are not trusted (#864).
        let exact = boxed(&tris) == Some(whole) && crate::model_fidelity::chord_of(world, &steel.entity).is_none();
        let (mut open, mut closed) = (Vec::new(), Vec::new());
        for shell in if exact { crate::held_stock::shells(&tris) } else { Vec::new() } {
            let to = if Solid::new(&shell).why_unread().is_some() { &mut open } else { &mut closed };
            to.extend(shell);
        }
        let closed = boxed(&closed).map(|b| MeshedFixture::new(steel.name.clone(), b, closed.into()));
        let open = boxed(&open).map_or(whole, |b| thick(&b, &whole));
        Some(Self { steel, why, open, closed, own })
    }
}

/// Does the strike check of the own setup miss the box of this unread shape?
fn own_check_misses(solid: &Solid, b: &FixtureBox) -> bool {
    solid.builds() || flat(b.min.x, b.max.x) || flat(b.min.y, b.max.y) || flat(b.min.z, b.max.z)
}

/// Does the operation cut the fixture itself?
fn cuts_it(world: &World, op: &Operation, name: &str) -> bool {
    let named = match &op.src {
        SrcRef::Stock => false,
        SrcRef::Entity(n) => n == name,
        SrcRef::Selection(picks) => picks.iter().any(|p| p.entity == name),
    };
    let stock = || setup_stock::effective_stock_entity(world, op.setup.as_deref()).and_then(|e| model::stock_def_of(world, &e));
    named || matches!(stock(), Some(StockShape::FromModel { source }) if source == name)
}

/// The gate's clause: one line for each fixture with no shape, and one for each operation
/// that goes into the box of an unread fixture in its stock, where no other check reads it. `joints` is
/// that of the script that writes the program.
pub(crate) fn problems(world: &World, joints: &crate::pole_swing::JointsOf<'_>) -> Vec<String> {
    let steel = all(world);
    if steel.is_empty() {
        return Vec::new();
    }
    let Ok(ops) = posting::program_ops(world) else { return Vec::new() }; // the program's own refusal speaks first
    if ops.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut unread = Vec::new();
    for s in steel {
        if let Some(why) = lost(world, &s.entity) {
            out.push(format!("{} {NO_SHAPE} ({why}), so no check knows where its steel stands - {IMPORT_IT}", s.shown()));
        } else {
            unread.extend(Unread::of(world, s));
        }
    }
    if unread.is_empty() {
        return out;
    }
    for (name, e, shifts) in posting::pattern::placed_sections(world, &ops) {
        let (Some(op), Some(cache)) = (model::operation_of(world, &e), model::toolpath_of(world, &e)) else { continue };
        let here = setup::effective(world, op.setup.as_deref());
        let stock = setup_stock::effective_stock_aabb(world, op.setup.as_deref());
        for u in unread.iter().filter(|u| (u.own || u.steel.setup != here) && !cuts_it(world, &op, &u.steel.name)) {
            // A copy of a pattern folder can stand in a blank of its own.
            let in_stock = |b: &FixtureBox, shift: [f64; 3]| stock.as_ref().is_none_or(|stock| meet(b, stock, [0.0; 3]) || meet(b, stock, shift));
            let hit = shifts.iter().find_map(|shift| {
                let mut boxes: Vec<FixtureBox> = Vec::new();
                if in_stock(&u.open, *shift) {
                    boxes.push(thick(&u.open, &crate::fixture_struck::grown(&u.open, MAX_FIXTURE_DIM)));
                }
                let closed = u.closed.as_ref().filter(|m| u.steel.setup != here && in_stock(&m.aabb, *shift));
                boxes.extend(closed.map(|m| m.aabb));
                if boxes.is_empty() {
                    return None;
                }
                let steel: (&[FixtureBox], &[FixtureBox]) = if u.steel.fixed { (&[], &boxes) } else { (&boxes, &[]) };
                let meshes = closed.map_or(&[][..], std::slice::from_ref);
                let moved = if *shift == [0.0; 3] { Ok(None) } else { copies(&cache.path, &[*shift], 0.0).map(Some).map_err(|e| e.to_string()) };
                let hits = moved.and_then(|path| {
                    crate::fixture_struck::op_hits_by(world, Some(&e), &op, path.as_ref().unwrap_or(&cache.path), steel, meshes, joints(op.setup.as_deref()))
                });
                let of = posting::pattern::copy_name(world, &name, *shift).map(|c| format!("{c}: ")).unwrap_or_default();
                match hits {
                    Ok(hits) => hits.first().map(|hit| format!("{of}{hit}")),
                    Err(why) => Some(format!("{of}{why}")),
                }
            });
            if let Some(hit) = hit {
                let held = here.as_deref().map_or_else(|| "the stock".into(), |s| format!("the stock of setup '{s}'"));
                let (shown, why) = (u.steel.shown(), &u.why);
                out.push(format!("{name}: {hit} - it is {shown}, which stands in {held}; {UNREAD} ({why}), so its box counts where the mesh has a gap - {CLOSE_IT}"));
            }
        }
    }
    out
}
