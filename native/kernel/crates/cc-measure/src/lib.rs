//! cc-measure: facts computed from the document's data, with no page and nothing drawn (CONTRACT.md, "Facts" and
//! "Camera model"). Measure lane.
//!
//! The set is the document's interpreted objects as oriented boxes (a sculpt's plain box parts under the
//! object's place, turn and scale). A person is its box per posture (src/proxy-figure-shape.js) on its root
//! path (src/root-path.js). A camera is a shot's keys sampled at a frame (src/camera-move.js cameraMoveAt).
//! Facts are neutral measurements: no fact says what to do (rule 6), and what is not measured is said (rule 7).

use cc_doc::model::{CharacterRecord, Document, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

pub mod body;
pub mod camera;
pub mod drawn;
pub mod geom;
pub mod parts;
pub mod path;
pub mod person;
pub mod set;
pub mod shot;
pub mod travel;
// The page's measures of what the stage draws, on the viewport session (feature "page", crate cc-viewport)
#[cfg(feature = "page")]
pub mod page;
#[cfg(feature = "page")]
pub mod page_rig;
#[cfg(feature = "page")]
pub mod page_scene;
// The solid shape of a record for sight lines and contact (src/solid-shape.js)
#[cfg(feature = "page")]
pub mod page_solid;
// The page's facts made from what the glue gathers (src/studio-geometry-facts.js, sightline.js, solid-contact.js,
// studio-relations.js, studio-local-frame.js and the arithmetic of their callers; lane facts)
#[cfg(feature = "page")]
pub mod page_facts;
// Body collisions and the motion check of an installed take (src/motion/fix-collisions.js and its blockers through
// crate cc-pose; src/motion/physics-*.js, center-of-mass.js, ground.js, src/studio-agent-motion.js)
#[cfg(feature = "page")]
pub mod collisions;
#[cfg(feature = "page")]
pub mod physics;
// The placement solver's arithmetic (src/studio-agent-commands.js; lane solver)
#[cfg(feature = "page")]
pub mod placement;

pub use body::not_measured;
pub use set::Set;

/// The kinds of fact (CONTRACT.md lists each kind's fields and units).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactKind {
	/// What carries a person's box and how much of it, and the gap under the rest.
	Support,
	/// An object overlaps a person's box: how deep.
	Inside,
	/// A seated person's front against its seat's front, and its back's distance from the seat behind it.
	Facing,
	/// How far a person moves while sitting or lying.
	Travel,
	/// A person on the floor all along with no overlap.
	Clear,
	/// An object's own boxes: floating (touch nothing), hidden inside another, below the floor.
	Parts,
	/// How large a shot's subjects are in its frame (the size word the picture reads as, and the share).
	Size,
	/// A subject cut by the frame edge, or outside the frame.
	Cut,
	/// A subject hidden behind an object, as a share of its points.
	Hidden,
	/// A subject behind the camera.
	Behind,
	/// What a shot's camera shows of one person or named object at its sampled frames: in frame or not, the share
	/// of its outline in the frame, its height over the frame's, the edges that cut it, what hides it and how much.
	View,
	/// A record the kernel carries and did not measure, with the reason.
	NotMeasured,
	/// Where a rig figure's hips are and which way it faces at the frames its actions start (CONTRACT-HUMAN.md 5).
	Pose,
	/// A rig figure's foot or joint under the floor: how far, where, when.
	Floor,
	/// A hand, a foot or the seat of a rig figure on an object: where on it, over which frames.
	Contact,
}

impl FactKind {
	pub fn as_str(self) -> &'static str {
		match self {
			FactKind::Support => "support",
			FactKind::Inside => "inside",
			FactKind::Facing => "facing",
			FactKind::Travel => "travel",
			FactKind::Clear => "clear",
			FactKind::Parts => "parts",
			FactKind::Size => "size",
			FactKind::Cut => "cut",
			FactKind::Hidden => "hidden",
			FactKind::Behind => "behind",
			FactKind::View => "view",
			FactKind::NotMeasured => "notMeasured",
			FactKind::Pose => "pose",
			FactKind::Floor => "floor",
			FactKind::Contact => "contact",
		}
	}
}

/// One measured fact.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
	pub kind: FactKind,
	/// The id of the record the fact is about: a character, an object or a shot.
	pub subject: String,
	/// First and last frame the fact holds for (inclusive); a fact with no time span holds [0, last frame].
	pub frames: (u32, u32),
	/// The fact as one neutral sentence with record ids, without the subject's own id and without frames
	/// (`sitting at y 0.45: base on sculpt-k2 "bench" 100%`). The kernel writes names and frames around it.
	pub text: String,
	/// The kind's fields (CONTRACT.md, "Facts"): numbers in metres, degrees, frames or shares 0..1.
	pub data: Value,
}

impl Fact {
	/// `{ "kind", "subject", "frames": [first, last], "text", ...data fields }`.
	pub fn to_value(&self) -> Value {
		let mut fields = vec![
			("kind".to_string(), Value::str(self.kind.as_str())),
			("subject".to_string(), Value::str(self.subject.clone())),
			("frames".to_string(), Value::Arr(vec![Value::num(self.frames.0 as f64), Value::num(self.frames.1 as f64)])),
			("text".to_string(), Value::str(self.text.clone())),
		];
		if let Some(extra) = self.data.as_obj() {
			fields.extend(extra.iter().cloned());
		}
		Value::Obj(fields)
	}
	/// What makes two facts the same fact between two observations: kind, subject, frames and text.
	pub fn identity(&self) -> String {
		format!("{}|{}|{}-{}|{}", self.kind.as_str(), self.subject, self.frames.0, self.frames.1, self.text)
	}
}

/// A camera at one frame, in the Studio's convention (cc_doc::model::Framing): it looks along
/// (-sin yaw cos pitch, sin pitch, -cos yaw cos pitch); `fov_deg` is the vertical field of view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
	pub position: [f64; 3],
	/// Radians.
	pub yaw: f64,
	/// Radians.
	pub pitch: f64,
	pub fov_deg: f64,
	pub roll_deg: f64,
	/// Width over height of the frame.
	pub aspect: f64,
}

/// Which frames a measurement samples.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct MeasureOptions {
	/// Extra frames to sample for shot facts, beside the kernel's own (CONTRACT.md, "Sampled frames").
	pub frames: Vec<u32>,
}

/// The implementation of `SceneProbe` the kernel hands to the scene language.
pub struct Probe;

impl SceneProbe for Probe {
	fn rest_height(&self, doc: &Document, posture: Posture, x: f64, z: f64, heading_deg: f64, scale: f64) -> KernelResult<Rest> {
		rest_height(doc, posture, x, z, heading_deg, scale)
	}
	fn placement_at(&self, character: &CharacterRecord, frame: f64) -> KernelResult<Placement> {
		placement_at(character, frame)
	}
	fn person_bounds(&self, character: &CharacterRecord, frame: f64) -> KernelResult<Aabb> {
		person_bounds(character, frame)
	}
	fn figure_bounds(&self, doc: &Document, character: &CharacterRecord, frame: f64) -> KernelResult<Aabb> {
		if character.is_rig_model() && doc.form() == cc_doc::model::Form::Human {
			return body::body_bounds(doc, &character.id, frame);
		}
		person_bounds(character, frame)
	}
}

/// src/box-person-path.js restHeight over the document's set: the height a figure in `posture` rests at over
/// (x, z) facing `heading_deg`, and the object that carries most of it. A standing figure rests on the floor.
pub fn rest_height(doc: &Document, posture: Posture, x: f64, z: f64, heading_deg: f64, scale: f64) -> KernelResult<Rest> {
	Ok(person::rest_height(&Set::of(doc), posture, x, z, heading_deg, scale))
}

fn box_person(character: &CharacterRecord) -> KernelResult<()> {
	if character.is_box_person() {
		Ok(())
	} else {
		Err(KernelError::new(ErrorCode::Unsupported, format!("{} is a {} character: only a box person's place and box are read from its row", character.id, character.model)))
	}
}

/// src/root-path.js sampleRootPath (24 fps): the box person's placement at a frame; a fractional frame is
/// sampled as written. `ErrorCode::Unsupported` for a character that is no box person.
pub fn placement_at(character: &CharacterRecord, frame: f64) -> KernelResult<Placement> {
	box_person(character)?;
	Ok(path::root_path(character, frame))
}

/// src/character-kind.js proxyFigureBounds at the placement of `frame`.
pub fn person_bounds(character: &CharacterRecord, frame: f64) -> KernelResult<Aabb> {
	box_person(character)?;
	Ok(path::bounds_at(&path::root_path(character, frame), path::scale_of(character)))
}

/// The camera of shot `shot_id` at `frame` (clamped into the timeline), from its camera keys
/// (src/sample-at.js over src/camera-move.js cameraMoveAt, anchored where the shot's subjects stand at each key:
/// src/camera-direction.js shotSubjectTrack). `ErrorCode::Unsupported` for a shot whose camera mode is not "keys",
/// `NotFound` for an unknown shot or one without a key.
pub fn camera_at(doc: &Document, shot_id: &str, frame: f64) -> KernelResult<Camera> {
	camera::camera_at(doc, shot_id, frame)
}

/// Every box person's whole path against the set, earliest first per person, people in document order
/// (src/box-person-path.js boxPersonFacts: same samples, same thresholds, same rounding). Hidden people are left out.
pub fn person_facts(doc: &Document) -> KernelResult<Vec<Fact>> {
	let set = Set::of(doc);
	let frame_count = doc.frame_count();
	Ok(doc.characters().iter().filter(|c| c.is_box_person() && !c.hidden).flat_map(|c| person::figure_facts(c, frame_count, &set)).collect())
}

/// Each interpreted object's own boxes (kind `parts`; a hidden object's recipe too, as the base's box check reads
/// the recipe alone), objects in document order.
pub fn object_facts(doc: &Document) -> KernelResult<Vec<Fact>> {
	let last = doc.frame_count().max(1) - 1;
	Ok(doc.objects().iter().filter(|o| o.interpreted()).filter_map(|o| parts::object_fact(o, last)).collect())
}

/// Each shot's camera over its sampled frames (kinds `size`, `cut`, `behind`, `hidden`, `view`), shots in document
/// order. A shot whose camera is not keyed, or that has no camera key, is left to `notMeasured`
/// (`Document::uninterpreted` names both).
pub fn shot_facts(doc: &Document, options: &MeasureOptions) -> KernelResult<Vec<Fact>> {
	let set = Set::of(doc);
	Ok(doc.shots().iter().filter(|s| s.camera_mode == "keys" && !s.camera_keys.is_empty()).flat_map(|s| shot::shot_facts(doc, &set, s, &options.frames)).collect())
}

/// Everything the kernel measures on the document, in a fixed order: body facts (a human project's rig figures,
/// CONTRACT-HUMAN.md 5), person facts, object facts, shot facts, then one `notMeasured` fact per entry of
/// `not_measured` (`Document::uninterpreted`, with a human project's rig figures and bounding boxes answered).
pub fn facts(doc: &Document, options: &MeasureOptions) -> KernelResult<Vec<Fact>> {
	let mut out = body::body_facts(doc)?;
	out.extend(person_facts(doc)?);
	out.extend(object_facts(doc)?);
	out.extend(shot_facts(doc, options)?);
	out.extend(travel::travel_facts(doc));
	let last = doc.frame_count().max(1) - 1;
	for u in not_measured(doc) {
		out.push(Fact { kind: FactKind::NotMeasured, subject: u.id, frames: (0, last), text: u.reason, data: Value::obj(vec![("what", Value::str(u.what))]) });
	}
	Ok(out)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::model::Form;

	#[test]
	fn a_fact_writes_its_fields_after_the_common_ones() {
		let fact = Fact { kind: FactKind::Inside, subject: "character-k1".into(), frames: (28, 35), text: "walking: overlaps sculpt-k1 \"wall\", up to 1.7 m of the box's height".into(), data: Value::obj(vec![("objectId", Value::str("sculpt-k1")), ("depthM", Value::num(1.7))]) };
		assert_eq!(fact.to_value().to_json(), r#"{"kind":"inside","subject":"character-k1","frames":[28,35],"text":"walking: overlaps sculpt-k1 \"wall\", up to 1.7 m of the box's height","objectId":"sculpt-k1","depthM":1.7}"#);
		assert!(facts(&Document::new_project(Form::Box), &MeasureOptions::default()).unwrap().is_empty());
	}
}
