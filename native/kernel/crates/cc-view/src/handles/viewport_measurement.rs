//! Port of the listeners of `src/viewport-measurement.jsx` (62 lines at 251d40bb): with the measure tool on
//! (viewport-tools.js), a left press on the canvas drops a ruler point where the ray meets the first visible mesh on
//! layer 0 that is not marked `noMeasure` (else the floor plane y = 0); two points make a ruler, a third starts a new
//! one; Escape clears the points and turns the tool off. Turning the tool on clears the points. The JS is the
//! specification; its drawing is furniture/measurement.rs.
//!
//! Where the state lives: the JS keeps the tool toggles in a module (one per page) and the points in the component.
//! The session (`page::session::Studio`, lane bind-input's) has no field for them yet, so they are kept here per
//! thread, one viewport per page as the JS has (JOIN NOTE: move [`Measure`] into `Studio` and call [`on_press`] /
//! [`on_key`] from `Studio::input` before the handles' listeners, as the window capture listener runs after the
//! gizmo's).
use super::raycast::{intersect, Geometry, Mesh, Side};
use super::three::{Eye, Plane};
use super::viewport_tools::ViewportTools;
use crate::scene::SceneDraw;
use crate::types::{CamState, Rect};
use std::cell::RefCell;

pub type V3 = [f64; 3];

/// The measure tool's toggles and points (`useViewportTools().measure`, `points`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measure {
	pub tools: ViewportTools,
	pub points: Vec<V3>,
}

thread_local! {
	static MEASURE: RefCell<Measure> = RefCell::new(Measure::default());
}

/// The page's measure state now.
pub fn current() -> Measure {
	MEASURE.with(|m| m.borrow().clone())
}

/// Replaces the page's measure state (the session, or a check that seeds a show).
pub fn set_current(m: Measure) {
	MEASURE.with(|c| *c.borrow_mut() = m);
}

/// `setViewportTool(name, value)`; the measure tool turning on clears the points (the effect's `setPoints([])`).
pub fn set_tool(m: &mut Measure, name: &str, value: bool) {
	let was = m.tools.measure;
	m.tools.set(name, value);
	if m.tools.measure && !was {
		m.points.clear();
	}
	if !m.tools.measure {
		m.points.clear();
	}
}

fn is_mesh(kind: &str) -> bool {
	matches!(kind, "Mesh" | "SkinnedMesh" | "InstancedMesh")
}

/// `onPick(event)` for a left press at window pixel (x, y) on the canvas (`event.target === gl.domElement`): the
/// ray from `canvas`'s rect through `cam`, the first hit as above. Returns whether the press was taken (the JS stops
/// it: `preventDefault`, `stopImmediatePropagation`).
pub fn on_press(m: &mut Measure, draw: &SceneDraw, cam: &CamState, canvas: &Rect, x: f64, y: f64, left: bool) -> bool {
	if !m.tools.measure || !left {
		return false;
	}
	let ndc = [((x - canvas[0]) / canvas[2]) * 2.0 - 1.0, -((y - canvas[1]) / canvas[3]) * 2.0 + 1.0];
	let ray = Eye::of(cam).ray(ndc);
	let Some(point) = first_surface(&ray, draw).or_else(|| ray.intersect_plane(&Plane { normal: [0.0, 1.0, 0.0], constant: 0.0 })) else { return false };
	if m.points.len() == 1 {
		m.points.push(point);
	} else {
		m.points = vec![point];
	}
	true
}

/// `onKey(event)`: Escape clears the points and turns the tool off.
pub fn on_key(m: &mut Measure, key: &str) {
	if key == "Escape" {
		m.points.clear();
		m.tools.set("measure", false);
	}
}

/// `raycaster.intersectObjects(scene.children, true)` on layer 0, the first visible mesh not marked `noMeasure`
/// (the ruler's own marks carry it and sit on the gizmo layer; no item of the document's draw carries it).
fn first_surface(ray: &super::three::Ray, draw: &SceneDraw) -> Option<V3> {
	let mut meshes = Vec::new();
	for (i, info) in draw.info.iter().enumerate() {
		if info.layers & 1 == 0 || !is_mesh(&info.kind) {
			continue;
		}
		let item = &draw.list.items[i];
		let Some(mesh) = draw.list.meshes.get(item.mesh.0 as usize) else { continue };
		if !matches!(mesh.topology, None | Some(cc_gpu::frame::Topology::Triangles)) || mesh.positions.is_empty() {
			continue;
		}
		let positions: Vec<V3> = mesh.positions.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
		let index: Vec<usize> = if mesh.indices.is_empty() { (0..positions.len()).collect() } else { mesh.indices.iter().map(|i| *i as usize).collect() };
		let side = item.materials.first().and_then(|m| draw.list.materials.get(m.0 as usize)).map(side_of).unwrap_or(Side::Front);
		meshes.push(Mesh { geometry: std::rc::Rc::new(Geometry::new_exact(positions, index)), world: info.world, layers: 1, side, key: String::new() });
	}
	intersect(ray, &meshes, 1).first().map(|h| h.point)
}

fn side_of(m: &cc_gpu::frame::Material) -> Side {
	use cc_gpu::frame::{Material as M, Side as S};
	let base = match m {
		M::Standard { base, .. } | M::Physical { base, .. } | M::Basic { base, .. } | M::Normal { base, .. } | M::Matcap { base, .. } | M::Line { base, .. } | M::Sprite { base, .. } | M::Program { base, .. } => base,
	};
	if base.side == S::Double {
		Side::Double
	} else {
		Side::Front
	}
}
