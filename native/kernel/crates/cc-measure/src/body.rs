//! Body facts: what the installed takes put where, measured from the document's data through cc-body
//! (CONTRACT-HUMAN.md, section 5). Body lane. Each constant names the JavaScript line whose meaning it keeps.
//!
//! Contract skeleton: the signatures are fixed; a body answers `NOT_BUILT` until the body lane writes it, and
//! `crate::facts` does not call `body_facts` before then.

use cc_doc::model::Document;
use cc_doc::probe::Aabb;
use cc_doc::{KernelError, KernelResult};

use crate::Fact;

pub use cc_body::{Body, PartBox, Pose};

/// A body part this near a box, or in it, meets it: metres times the body's size (src/lowvis/studio/contacts.js:30).
pub const TOUCH_M: f64 = 0.03;
/// A part only near a box is a contact from this many frames in a row (contacts.js:31).
pub const CONTACT_MIN_FRAMES: u32 = 3;
/// A contact whose place moves farther than this from its row's mean place starts a new row: metres, times the
/// body's size when that is larger than 1 (contacts.js:33).
pub const CONTACT_MOVE_M: f64 = 0.1;
/// The Hips joint over a seat top at body size 1, metres (contacts.js:34).
pub const SEAT_UP_M: f64 = 0.13;
/// A drawn part deeper than this inside an object is told: metres times the body's size
/// (src/lowvis/pi/inside.mjs:58).
pub const INSIDE_LIMIT_M: f64 = 0.025;
/// A foot point or a joint lower than this under the floor is told, metres (src/lowvis/pi/measure.mjs:89-90).
pub const UNDER_FLOOR_M: f64 = 0.01;
/// The Hips joint travels while it moves faster than this on the floor plane, metres a second (measure.mjs:293).
pub const TRAVEL_MIN_SPEED: f64 = 0.05;
/// At most this many frames of a body's `pose` fact (bin/agent/motion-facts.mjs:8).
pub const POSE_MAX_FRAMES: usize = 8;
/// Under this level share of its forward direction a body faces up or down, not a way round (motion-facts.mjs:9).
pub const FACING_UPRIGHT: f64 = 0.5;

/// Every body fact of the active scene: per rig figure in cast order `pose`, `travel`, `floor`, `inside`,
/// `contact`, each earliest first; a figure the kernel does not read gives none (it is in `notMeasured`).
pub fn body_facts(_doc: &Document) -> KernelResult<Vec<Fact>> {
	Err(KernelError::not_built("cc_measure::body::body_facts"))
}

/// The world box a rig figure fills at `frame` (cc_body::bounds_at): what a shot is framed from and what the
/// shot facts read as its corners.
pub fn body_bounds(_doc: &Document, _character_id: &str, _frame: f64) -> KernelResult<Aabb> {
	Err(KernelError::not_built("cc_measure::body::body_bounds"))
}
