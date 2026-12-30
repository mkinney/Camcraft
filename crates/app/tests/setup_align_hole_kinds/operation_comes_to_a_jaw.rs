//! #10182: an operation comes to a setup, and a jaw of another setup stands in the stock there.
//! It comes by a move, by a paste, or as a new one. The gouge check reads no fixture, and the
//! strike check of a setup reads the fixtures of that setup only.
//! Provenance: the steps of the issue, over the jobs of `casting_round_a_jaw`.
use super::casting_round_a_jaw::{jaw_at, job, turn};
use super::import_into_casting::source;
use super::new_stock_round_a_jaw::activate;
use super::turn_casting::reviewed;
use super::turn_fixture_casting::program;
use super::turn_into_casting::carried;
use super::version_places::own_notes;
use super::*;
use camcraft_app::commands::turn_places::{IN_STOCK, LOOSE, Places};
use camcraft_app::commands::{CreateSetup, DeleteEntity, PasteOperation, SetOperationSetup, SetSetupProbeWorkOffset};
use camcraft_app::schema::Operation;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Move,
    Paste,
    New,
}

const WAYS: [Way; 3] = [Way::Move, Way::Paste, Way::New];

fn go_to(world: &World, h: &mut History, setup: &str) {
    h.execute(world, SetOperationSetup::new(world, "Slot", Some(setup)).expect("the other setup"));
}

/// The notes of the Slot, or `None` with no Slot.
fn notes(world: &World) -> Option<Vec<String>> {
    model::find_by_name(world, "Slot").map(|_| own_notes(world, "Slot"))
}

/// The Slot is in another setup, or on the clipboard, or not there yet.
struct Waiting(Way, Operation, Places);

impl Waiting {
    fn of(world: &World, h: &mut History, way: Way) -> Self {
        let op = model::operation_of(world, &model::find_by_name(world, "Slot").expect("the slot")).expect("params");
        let places = Places::copy(world, &op);
        if way != Way::Move {
            h.execute(world, DeleteEntity::new(world, "Slot").expect("delete"));
        }
        Self(way, op, places)
    }

    /// The step of the user. The paste is the one of the window (`state_paste`).
    fn comes(&self, world: &World, h: &mut History, setup: &str) {
        let Self(way, op, places) = self;
        match way {
            Way::Move => go_to(world, h, setup),
            Way::Paste => {
                let (mut op, mut said) = (Operation { setup: Some(setup.to_owned()), ..op.clone() }, Vec::new());
                places.place(world, "Slot", &mut op, &mut said).expect("the places");
                h.execute(world, PasteOperation::new(world, "Slot", op, said).expect("the paste"));
            }
            Way::New => {
                activate(world, h, setup);
                h.execute(world, CreateOperation::new(world, "Slot", &op.tool, op.src.clone(), op.params.clone()).expect("a new slot"));
            }
        }
    }

    /// The Slot comes and asks or not. The undo takes the note away with the step, and the redo
    /// writes it again.
    fn wrong(&self, world: &World, h: &mut History, setup: &str, asks: bool) -> Option<String> {
        let note = if self.0 == Way::New { IN_STOCK } else { LOOSE };
        let by = Some(if asks { vec![note.to_owned()] } else { Vec::new() });
        let before = notes(world);
        self.comes(world, h, setup);
        let said = notes(world);
        let undone = h.undo(world) && notes(world) == before;
        let redone = h.redo(world) && notes(world) == by;
        (said != by || !undone || !redone).then(|| format!("{:?} to {setup}: {said:?}, undo={undone}, redo={redone}", self.0))
    }
}

/// The casting of Setup1 ends at X-50. The jaw at X-35 is from X-39 to X-31, with its top at Z7.
/// The Slot goes from X-37 to X-23, down to Z6. Before the note each of the rows that ask
/// posted. The strike check of Setup1 reads a jaw of Setup1, so that one gets no note.
#[test]
fn an_operation_asks_when_it_comes_to_a_setup_with_a_jaw_in_the_stock() {
    let rows = [("Setup3", -35.0, true), ("Setup2", -35.0, true), ("Setup1", -35.0, false), ("Setup3", -80.0, false)];
    let mut bad = Vec::new();
    for ((tag, x, asks), way) in rows.into_iter().flat_map(|r| WAYS.map(|w| (r, w))) {
        let (world, mut h) = job(OpType::Slot);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        activate(&world, &mut h, "Setup1");
        let clear = program(&world, &mut h).expect("posts with no jaw");
        go_to(&world, &mut h, "Setup2");
        let slot = Waiting::of(&world, &mut h, way);
        jaw_at(&world, &mut h, x, 0.0, tag);
        if way == Way::Move {
            reviewed(&world, &mut h);
        }
        let row = format!("a jaw of {tag} at X{x}, {way:?}");
        if let Some(why) = slot.wrong(&world, &mut h, "Setup1", asks) {
            bad.push(format!("{row}: {why}"));
        }
        activate(&world, &mut h, "Setup1");
        let end = program(&world, &mut h);
        let held = end.as_ref().is_err_and(|why| why.contains("Slot") && (why.contains(LOOSE) || why.contains(IN_STOCK)));
        let right = if asks { held } else { tag == "Setup1" || end.as_deref() == Ok(clear.as_str()) };
        reviewed(&world, &mut h);
        let last = program(&world, &mut h);
        if !right || (tag != "Setup1" && last.as_deref() != Ok(clear.as_str())) {
            bad.push(format!("{row}: the post {end:?}, after the review {:?}", last.map(|p| p.len())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Setup2 takes the casting of Setup1 and holds it turned by 90 degrees. The casting is 100 mm
/// in X and 60 mm in Y, so there it is 100 mm in Y. The jaw of Setup3 stands still.
#[test]
fn an_operation_that_comes_to_a_turned_casting_reads_the_jaw_there() {
    let mut bad = Vec::new();
    for ((x, y, asks), way) in [(0.0, -40.0, true), (-40.0, 0.0, false)].into_iter().flat_map(|r| WAYS.map(|w| (r, w))) {
        let (world, mut h, _) = carried(0.0, 6.0);
        turn(&world, &mut h, "Setup2", 90.0);
        source(&world, "next part");
        go_to(&world, &mut h, "Setup1");
        let slot = Waiting::of(&world, &mut h, way);
        jaw_at(&world, &mut h, x, y, "Setup3");
        if way == Way::Move {
            reviewed(&world, &mut h);
        }
        if let Some(why) = slot.wrong(&world, &mut h, "Setup2", asks) {
            bad.push(format!("the jaw at X{x} Y{y}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The probe that the setup makes finds its target again at each generation, so no step asks for
/// it. The same probe made by the user asks.
#[test]
fn a_new_probe_of_the_user_asks_and_that_of_the_setup_does_not() {
    let (world, mut h) = job(OpType::Slot);
    h.execute(&world, AddTool::new(&world, "PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0)).expect("probe"));
    jaw_at(&world, &mut h, -35.0, 0.0, "Setup2");
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("probe the work offset"));
    let is_managed = |e: &_| model::operation_meta_of(&world, e).setup_work_offset_probe;
    let (managed, e) = camcraft_app::setup::operation_order(&world).into_iter().find(|(_, e)| is_managed(e)).expect("the probe of the setup");
    let op = model::operation_of(&world, &e).expect("params");
    h.execute(&world, CreateOperation::new(&world, "Mine", &op.tool, op.src.clone(), op.params.clone()).expect("the probe of the user"));
    assert!(own_notes(&world, &managed).is_empty(), "the probe of the setup");
    assert_eq!(own_notes(&world, "Mine"), [IN_STOCK], "the probe of the user");
}
