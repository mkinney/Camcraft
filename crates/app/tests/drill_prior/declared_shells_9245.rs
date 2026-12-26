//! #9245: the job of `declared_under_9199` with a channel that lies on its side,
//! but Setup2 declares a model of several shells. Shells that overlap fill the
//! channel: verify must name the holder that goes in there, and the post must
//! refuse it. A model with the same open channel has nothing there.
//!
//! Provenance: our own synthetic fixture; no vendor material.
//!
//! Gate map (#9245): covers app::rest (declared_past), app::operation
//! (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{DeleteEntity, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::declared_gaps_9139::notes;
use super::declared_over_9073::{Doc, refused};
use super::declared_under_9199::{channel_mesh, disc_beside_the_channel, from_channel, lay};

/// One box for each span of X, in the frame of Setup1, from Z0 to `top`.
fn boxes(spans: &[(f64, f64)], top: f64) -> Vec<Triangle> {
    spans.iter().flat_map(|(a, b)| cube(Point3::new(*a, -20.0, 0.0), Point3::new(*b, 20.0, top)).facets.to_vec()).collect()
}

/// The job, with `facets` as the declared stock of Setup2. The source model is
/// deleted: it is judged as a finished part too, and a holder in it is named for
/// that part. The stock keeps its own facets, so only the stock is the question.
fn job(facets: Vec<Triangle>) -> Doc {
    let mut d = from_channel();
    lay(&mut d, "Setup2");
    let w = &d.world;
    d.history.execute(w, ImportModel::from_mesh("fill", Mesh::from_facets(facets)));
    d.history.execute(w, SetStock::new(w, StockShape::FromModel { source: "fill".into() }, Location::default()).expect("declared"));
    d.history.execute(w, DeleteEntity::new(w, "fill").expect("the source model"));
    disc_beside_the_channel(&mut d);
    d
}

/// Three boxes in a chain, and a plug that overlaps the two legs of the channel,
/// read with the hollow of the channel before.
#[test]
fn a_holder_in_a_declared_model_of_shells_that_overlap_holds_the_post() {
    let mut plugged = channel_mesh().facets.to_vec();
    plugged.extend(boxes(&[(-35.0, 35.0)], 30.0));
    for (what, facets) in [
        ("one box", boxes(&[(-50.0, 50.0)], 30.0)),
        ("three boxes that touch", boxes(&[(-50.0, -20.0), (-20.0, 20.0), (20.0, 50.0)], 30.0)),
        ("two boxes that overlap", boxes(&[(-50.0, 10.0), (-10.0, 50.0)], 30.0)),
        ("three boxes in a chain", boxes(&[(-50.0, -20.0), (-35.0, 35.0), (20.0, 50.0)], 30.0)),
        ("a channel and a plug", plugged),
    ] {
        let d = job(facets);
        refused(what, &d);
        assert_eq!(notes(&d).len(), 1, "{what}: the path says that the declared block is read");
    }
}

/// A body with no face where it sits in another body, and one body with an open
/// end: the material goes on to the missing face, so the post is refused.
#[test]
fn a_holder_in_a_declared_model_with_an_open_end_holds_the_post() {
    // One box without the two facets of the end at X`side`.
    let open_at = |span: (f64, f64), side: f64| {
        let mut b = boxes(&[span], 30.0);
        b.retain(|f| [f.a, f.b, f.c].iter().any(|p| (p.x - side).abs() > 1e-9));
        assert_eq!(b.len(), 10, "two facets at X{side}");
        b
    };
    for (what, facets) in [
        ("open at X25 in a closed box", [open_at((-50.0, 25.0), 25.0), boxes(&[(20.0, 50.0)], 30.0)].concat()),
        ("open at X-25 in a closed box", [boxes(&[(-50.0, -20.0)], 30.0), open_at((-25.0, 50.0), -25.0)].concat()),
        ("open at X25 round a small box", [open_at((-50.0, 25.0), 25.0), boxes(&[(-45.0, -40.0)], 30.0)].concat()),
        ("one box, open at X50", open_at((-50.0, 50.0), 50.0)),
        ("one box, open at X-50", open_at((-50.0, 50.0), -50.0)),
    ] {
        refused(what, &job(facets));
    }
}

/// The same open channel, as one shell, as two legs on a floor, and as five boxes
/// that share whole faces: the holder is in air, as with nothing declared.
#[test]
fn a_declared_model_with_the_same_channel_names_no_holder() {
    let mut parts = boxes(&[(-50.0, -20.0), (20.0, 50.0)], 30.0);
    parts.extend(boxes(&[(-20.0, 20.0)], 10.0));
    let mut five = boxes(&[(-50.0, -20.0), (-20.0, 20.0), (20.0, 50.0)], 10.0);
    for (a, b) in [(-50.0, -20.0), (20.0, 50.0)] {
        five.extend(cube(Point3::new(a, -20.0, 10.0), Point3::new(b, 20.0, 30.0)).facets.iter().copied());
    }
    for (what, facets) in [("one shell", channel_mesh().facets.to_vec()), ("three shells", parts), ("five boxes", five)] {
        let d = job(facets);
        let (feed, warns, _) = d.verdict();
        assert!(!feed, "{what}: {warns:?}");
        assert_eq!(notes(&d), Vec::<String>::new(), "{what}");
    }
}
