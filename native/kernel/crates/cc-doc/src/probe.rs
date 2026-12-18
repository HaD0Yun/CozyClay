//! What the scene language needs measured while it writes a document: where a figure rests, where it is at a
//! frame, and the box it fills. The trait lives here so cc-lang (which calls it) and cc-measure (which
//! implements it) do not depend on each other; cc-kernel hands the implementation to the language.

use crate::error::KernelResult;
use crate::model::{CharacterRecord, Document, Posture};

/// A box person at one frame, as the Studio draws it (src/root-path.js placementAt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
	pub x: f64,
	/// Height of the pin over the floor, metres.
	pub y: f64,
	pub z: f64,
	/// Yaw in degrees: 0 faces +z, positive toward +x.
	pub heading: f64,
	pub posture: Posture,
}

/// An axis-aligned box in world metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
	pub min: [f64; 3],
	pub max: [f64; 3],
}

/// Where a figure rests when no height is given.
#[derive(Clone, Debug, PartialEq)]
pub struct Rest {
	/// The height, rounded to 0.01 m.
	pub y: f64,
	/// The id of the object that carries most of the figure; none for the floor.
	pub on: Option<String>,
}

pub trait SceneProbe {
	/// The height a figure in `posture` rests at over (x, z) facing `heading_deg`, against the document's set
	/// (src/box-person-path.js restHeight). A standing figure rests on the floor (0).
	fn rest_height(&self, doc: &Document, posture: Posture, x: f64, z: f64, heading_deg: f64, scale: f64) -> KernelResult<Rest>;
	/// The figure's placement at `frame` from its start spot and pins (src/root-path.js sampleRootPath).
	fn placement_at(&self, character: &CharacterRecord, frame: f64) -> KernelResult<Placement>;
	/// The world box the figure fills at `frame` (src/character-kind.js proxyFigureBounds).
	fn person_bounds(&self, character: &CharacterRecord, frame: f64) -> KernelResult<Aabb>;
	/// The world box any figure of `doc` fills at `frame`: a box person as `person_bounds`, a rig figure of a human
	/// project round its drawn parts at that frame (cc_body::bounds_at; CONTRACT-HUMAN.md 3.5). The default answers
	/// `person_bounds`, so a probe that knows no rig figure is unchanged.
	fn figure_bounds(&self, doc: &Document, character: &CharacterRecord, frame: f64) -> KernelResult<Aabb> {
		let _ = doc;
		self.person_bounds(character, frame)
	}
}
