//! Port of `src/object-gizmo-parts.js` (115 lines at 251d40bb), lane screen-handles: the ObjectGizmo's fixed parts
//! (handle layout, sizes) and the two placement rules (where the gizmo stands, which way its rings face). The JS is the
//! specification (PORT-screen.md). Colours are the drawing's (screen-scene draws the gizmo); only what picking and
//! dragging read is here.

use super::object_size;
use super::three::{V3, Q};
use cc_doc::json::Value;

/// `AXES`: the three world axes the arrows and rings drive.
pub const AXES: [(&str, V3); 3] = [("x", [1.0, 0.0, 0.0]), ("y", [0.0, 1.0, 0.0]), ("z", [0.0, 0.0, 1.0])];

/// `AXIS_VECTORS[axis]`.
pub fn axis_vector(axis: &str) -> V3 {
	match axis {
		"x" => [1.0, 0.0, 0.0],
		"y" => [0.0, 1.0, 0.0],
		_ => [0.0, 0.0, 1.0],
	}
}

/// A move-tool plane handle: `id`, the two loose axes, the pinned (normal) axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneHandle {
	pub id: &'static str,
	pub axes: [&'static str; 2],
	pub normal: &'static str,
}
/// `PLANES`.
pub const PLANES: [PlaneHandle; 3] = [
	PlaneHandle { id: "xz", axes: ["x", "z"], normal: "y" },
	PlaneHandle { id: "xy", axes: ["x", "y"], normal: "z" },
	PlaneHandle { id: "yz", axes: ["y", "z"], normal: "x" },
];
pub const PLANE_OFFSET: f64 = 0.26;
pub const PLANE_SIZE: f64 = 0.2;
pub const ARROW_LEN: f64 = 0.62;
pub const SHAFT_R: f64 = 0.016;
pub const TIP_R: f64 = 0.05;
pub const TIP_LEN: f64 = 0.14;
pub const RING_R: f64 = 0.52;
pub const FAR_HALF_ALPHA: f64 = 0.28;
pub const SCREEN_RING_R: f64 = 0.68;
pub const ACTIVE_COLOR: &str = "#ffd23d";
pub const RING_TUBE: f64 = 0.022;
pub const BOX_SIZE: f64 = 0.09;
pub const CENTRE_BOX: f64 = 0.11;
pub const PICK_SHAFT_R: f64 = 0.09;
pub const PICK_TUBE_R: f64 = 0.07;
pub const PICK_CENTRE_R: f64 = 0.16;
pub const SCREEN_SCALE: f64 = 0.12;

/// A cutout card's corner: which way it lies from the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
	pub id: &'static str,
	pub sx: f64,
	pub sy: f64,
}
/// `CARD_CORNERS`.
pub const CARD_CORNERS: [Corner; 4] = [
	Corner { id: "tr", sx: 1.0, sy: 1.0 },
	Corner { id: "tl", sx: -1.0, sy: 1.0 },
	Corner { id: "br", sx: 1.0, sy: -1.0 },
	Corner { id: "bl", sx: -1.0, sy: -1.0 },
];
pub const CORNER_BOX: f64 = 0.085;
pub const PICK_CORNER_R: f64 = 0.13;

/// What a pick entry was registered with: an axis (or the screen ring), a plane square, a corner, or the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Entry {
	Axis(&'static str),
	Screen,
	Plane(PlaneHandle),
	Corner(Corner),
	Centre,
}

/// `handleKey(entry)`.
pub fn handle_key(entry: &Entry) -> String {
	match entry {
		Entry::Corner(c) => format!("corner:{}", c.id),
		Entry::Axis(a) => a.to_string(),
		Entry::Screen => "screen".into(),
		Entry::Plane(p) => format!("plane:{}", p.id),
		Entry::Centre => "centre".into(),
	}
}

fn num(o: &Value, k: &str) -> Option<f64> {
	o.get(k).and_then(Value::as_f64)
}

/// `gizmoHeight(object)`: the object's own centre height.
fn gizmo_height(object: &Value) -> f64 {
	num(object, "y").unwrap_or(0.0) + (object_size(object)[1] / 2.0).max(0.25)
}

/// What a take draws a held object at (`held.pose`, held-object-edit.jsx): its centre and rotation, and whether a
/// drag may edit it.
#[derive(Debug, Clone)]
pub struct Held {
	pub centre: V3,
	pub quat: Q,
	pub editable: bool,
	pub hinge: bool,
}

/// `gizmoOrigin(object, held)`.
pub fn gizmo_origin(object: &Value, held: Option<&Held>) -> V3 {
	match held {
		Some(h) => h.centre,
		None => [num(object, "x").unwrap_or(f64::NAN), gizmo_height(object), num(object, "z").unwrap_or(f64::NAN)],
	}
}

/// `gizmoTurn(held, mode)`.
pub fn gizmo_turn(held: Option<&Held>, mode: &str) -> Option<Q> {
	match held {
		Some(h) if mode == "rotate" && h.editable => Some(h.quat),
		_ => None,
	}
}
