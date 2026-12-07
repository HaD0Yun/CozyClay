//! cc-measure: facts computed from the document's data, with no page and nothing drawn (CONTRACT.md, "Facts" and
//! "Camera model"). Measure lane.
//!
//! The set is the document's interpreted objects as oriented boxes (a sculpt's plain box parts under the
//! object's place, turn and scale). A person is its box per posture (src/proxy-figure-shape.js) on its root
//! path (src/root-path.js). A camera is a shot's keys sampled at a frame (src/camera-move.js cameraMoveAt).
//! Facts are neutral measurements: no fact says what to do (rule 6), and what is not measured is said (rule 7).

use cc_doc::model::{CharacterRecord, Document, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{KernelError, KernelResult, Value};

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
	/// A record the kernel carries and did not measure, with the reason.
	NotMeasured,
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
			FactKind::NotMeasured => "notMeasured",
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
}

/// src/box-person-path.js restHeight over the document's set.
pub fn rest_height(_doc: &Document, _posture: Posture, _x: f64, _z: f64, _heading_deg: f64, _scale: f64) -> KernelResult<Rest> {
	Err(KernelError::not_built("cc_measure::rest_height"))
}

/// src/root-path.js sampleRootPath (24 fps): the box person's placement at a frame; a fractional frame is
/// sampled as written. `ErrorCode::Unsupported` for a character that is no box person.
pub fn placement_at(_character: &CharacterRecord, _frame: f64) -> KernelResult<Placement> {
	Err(KernelError::not_built("cc_measure::placement_at"))
}

/// src/character-kind.js proxyFigureBounds at the placement of `frame`.
pub fn person_bounds(_character: &CharacterRecord, _frame: f64) -> KernelResult<Aabb> {
	Err(KernelError::not_built("cc_measure::person_bounds"))
}

/// The camera of shot `shot_id` at `frame` (clamped into the shot), from its camera keys
/// (src/sample-at.js over src/camera-move.js cameraMoveAt, anchored where the shot's subjects stand at each key:
/// src/camera-direction.js shotSubjectTrack). `ErrorCode::Unsupported` for a shot whose camera mode is not "keys",
/// `NotFound` for an unknown shot or one without a key.
pub fn camera_at(_doc: &Document, _shot_id: &str, _frame: f64) -> KernelResult<Camera> {
	Err(KernelError::not_built("cc_measure::camera_at"))
}

/// Every box person's whole path against the set, earliest first per person, people in document order
/// (src/box-person-path.js boxPersonFacts: same samples, same thresholds, same rounding).
pub fn person_facts(_doc: &Document) -> KernelResult<Vec<Fact>> {
	Err(KernelError::not_built("cc_measure::person_facts"))
}

/// Each interpreted object's own boxes (kind `parts`), objects in document order.
pub fn object_facts(_doc: &Document) -> KernelResult<Vec<Fact>> {
	Err(KernelError::not_built("cc_measure::object_facts"))
}

/// Each shot's subjects through its camera over its sampled frames (kinds `size`, `cut`, `hidden`, `behind`),
/// shots in document order.
pub fn shot_facts(_doc: &Document, _options: &MeasureOptions) -> KernelResult<Vec<Fact>> {
	Err(KernelError::not_built("cc_measure::shot_facts"))
}

/// Everything the kernel measures on the document, in a fixed order: person facts, object facts, shot facts,
/// then one `notMeasured` fact per entry of `Document::uninterpreted`.
pub fn facts(_doc: &Document, _options: &MeasureOptions) -> KernelResult<Vec<Fact>> {
	Err(KernelError::not_built("cc_measure::facts"))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::model::Form;
	use cc_doc::ErrorCode;

	#[test]
	fn a_fact_writes_its_fields_after_the_common_ones() {
		let fact = Fact { kind: FactKind::Inside, subject: "character-k1".into(), frames: (28, 35), text: "walking: overlaps sculpt-k1 \"wall\", up to 1.7 m of the box's height".into(), data: Value::obj(vec![("objectId", Value::str("sculpt-k1")), ("depthM", Value::num(1.7))]) };
		assert_eq!(fact.to_value().to_json(), r#"{"kind":"inside","subject":"character-k1","frames":[28,35],"text":"walking: overlaps sculpt-k1 \"wall\", up to 1.7 m of the box's height","objectId":"sculpt-k1","depthM":1.7}"#);
		assert_eq!(facts(&Document::new_project(Form::Box), &MeasureOptions::default()).unwrap_err().code, ErrorCode::NotBuilt);
	}
}
