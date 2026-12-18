//! `src/physics-overlay.jsx` (PhysicsOverlayLayer, 54 lines at 251d40bb) and the meshes of `src/physics-overlay.js`
//! (PhysicsOverlay), lane page-overlays: the overlay posed for the session's frame (`physics_overlay::overlay_update`)
//! as the viewport draws it and as the oracle reads it (page.js DRAW). The group `physics-overlay` holds the body group
//! (the placement from where the take was compiled to where the character stands: `placementOf`) with the centre of
//! mass ball, its drop line, the support polygon and the air arcs, then the world group with the spring trails. Each
//! tube or dot set is one InstancedMesh (the shared 8-sided cylinder or 12 x 8 sphere), on SHOT_LAYER, drawn over the
//! body (no depth test) at render order 70 (the hips path and its dots 71), taking no ray.
//!
//! The numbers (`comAt`, `supportAt`, `airArcs`, `tipTrails`) are motion3 QA's, ported in crate cc-viewport
//! (physics_view.rs, over cc-pose's motion3 skeleton): a binder hands them over ([`set_physics_source`]). Drawn
//! differently, by the policy: each instance is one draw item (cc-gpu has no instancing); the picture is the same.
//! Not drawn here: the overlay in captures, contact sheets and exports (SHOT_LAYER puts it there in the JS; the
//! session's picture is the viewport's).
use super::physics_overlay::{OverlayDraw, OverlayFrame, OverlaySettings, Tubes, ORDER};
use crate::scene::character_playback::Take;
use crate::scene::three_geometry::{cylinder_geometry, sphere_geometry};
use crate::scene::three_object::{self as t, M4};
use cc_doc::json::Value;
use cc_gpu::fragment::Fragment;
use cc_gpu::frame as f;

/// SHOT_LAYER (dualview.jsx) as a layers mask.
pub const SHOT_MASK: u32 = 1 << 3;

/// The overlay's numbers at a frame and `overlay.last` (what it drew), from a compiled take, its saved source, the
/// authored records, the take's rate, the timeline frame and the parts asked for; None for a take motion3 cannot drive.
pub type PhysicsSource = fn(take: &Take, source: &Value, objects: &[Value], fps: f64, frame: f64, settings: OverlaySettings) -> Option<(OverlayFrame, Value)>;

thread_local! {
	static SOURCE: std::cell::Cell<Option<PhysicsSource>> = const { std::cell::Cell::new(None) };
}

/// Gives (or takes away) the physics overlay's numbers on this thread.
pub fn set_physics_source(source: Option<PhysicsSource>) {
	SOURCE.with(|s| s.set(source));
}

pub fn physics_of(take: &Take, source: &Value, objects: &[Value], fps: f64, frame: f64, settings: OverlaySettings) -> Option<(OverlayFrame, Value)> {
	SOURCE.with(|s| s.get()).and_then(|f| f(take, source, objects, fps, frame, settings))
}

/// physics-overlay.jsx `placementOf(rig, take)`: the rig's parent in the world times the inverse of where the take was
/// compiled (`makeRotationY(yaw).setPosition(position)`).
pub fn placement_of(group_world: &M4, source: &Value) -> M4 {
	let p = source.get("placement");
	let at = p.and_then(|p| p.get("position")).and_then(Value::as_arr);
	let n = |i: usize| at.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(0.0);
	let yaw = p.and_then(|p| p.get("yaw")).and_then(Value::as_f64).unwrap_or(0.0) * cc_doc::math::PI / 180.0;
	let (c, s) = (cc_doc::math::cos(yaw), cc_doc::math::sin(yaw));
	let compiled: M4 = [c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, n(0), n(1), n(2), 1.0];
	t::mul(group_world, &t::invert(&compiled))
}

fn material_record(color: &str) -> Value {
	Value::obj(vec![
		("type", Value::str("MeshBasicMaterial")),
		("color", Value::str(crate::furniture::gizmo::edit_build::hex_of_style(color))),
		("emissive", Value::Null),
		("opacity", Value::Num(0.95)),
		("transparent", Value::Bool(true)),
		("visible", Value::Bool(true)),
		("side", Value::Num(0.0)),
		("depthTest", Value::Bool(false)),
		("depthWrite", Value::Bool(false)),
		("vertexColors", Value::Bool(false)),
		("map", Value::Bool(false)),
		("wireframe", Value::Bool(false)),
		("roughness", Value::Null),
		("metalness", Value::Null),
		("linewidth", Value::Null),
	])
}

struct Builder {
	frag: Fragment,
	records: Vec<Value>,
	tube: u32,
	dot: u32,
	tube_summary: Value,
	dot_summary: Value,
}

impl Builder {
	fn material(&mut self, color: &str) -> f::MaterialId {
		let c = t::color_style(color).unwrap_or([1.0; 3]);
		self.frag.materials.push(f::Material::Basic {
			base: f::MaterialBase { opacity: 0.95, transparent: true, side: f::Side::Front, blend: f::Blend::Normal, depth_test: false, depth_write: false, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: false, fog: false },
			color: [c[0] as f32, c[1] as f32, c[2] as f32],
			map: None,
		});
		f::MaterialId((self.frag.materials.len() - 1) as u32)
	}
	fn item(&mut self, mesh: u32, m: f::MaterialId, transform: M4, order: f64) {
		self.frag.items.push(f::Item { mesh: f::MeshId(mesh), transform: transform.map(|v| v as f32), materials: vec![m], pick: f::PickId(0), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: false, render_order: order as i32, layer: f::Layer::ViewOnly });
	}
	fn record(&mut self, kind: &str, world: &M4, geometry: Value, color: &str, order: f64, instances: Option<usize>) {
		self.records.push(Value::obj(vec![
			("kind", Value::str(kind)),
			("name", Value::str("")),
			("layers", Value::Num(SHOT_MASK as f64)),
			("owner", Value::Obj(Vec::new())),
			("world", Value::Arr(world.iter().map(|v| Value::Num(*v)).collect())),
			("geometry", geometry),
			("materials", Value::Arr(vec![material_record(color)])),
			("castShadow", Value::Bool(false)),
			("receiveShadow", Value::Bool(false)),
			("renderOrder", Value::Num(order)),
			("instances", instances.map_or(Value::Null, |n| Value::Num(n as f64))),
		]));
	}
	/// One InstancedMesh of the tube or the dot geometry: its record and one item per instance.
	fn instanced(&mut self, dots: bool, world: &M4, matrices: &[[f64; 16]], color: &str, order: f64) {
		let (mesh, summary) = if dots { (self.dot, self.dot_summary.clone()) } else { (self.tube, self.tube_summary.clone()) };
		self.record("InstancedMesh", world, summary, color, order, Some(matrices.len()));
		let m = self.material(color);
		for inst in matrices {
			self.item(mesh, m, t::mul(world, inst), order);
		}
	}
	fn tubes(&mut self, world: &M4, tubes: &Tubes, order: f64) {
		if tubes.visible {
			self.instanced(false, world, &tubes.matrices, tubes.color, order);
		}
	}
}

/// The overlay as drawn items and the oracle's records, in the scene's traverse order.
pub fn draw(d: &OverlayDraw) -> (Fragment, Vec<Value>) {
	let tube = cylinder_geometry(1.0, 1.0, 1.0, 8, "CylinderGeometry");
	let dot = sphere_geometry(1.0, 12, 8);
	let ball = sphere_geometry(0.02, 20, 14);
	let mut b = Builder { frag: Fragment::default(), records: Vec::new(), tube: 0, dot: 1, tube_summary: tube.summary(), dot_summary: dot.summary() };
	b.frag.meshes.push(tube.mesh(f::Topology::Triangles));
	b.frag.meshes.push(dot.mesh(f::Topology::Triangles));
	b.frag.meshes.push(ball.mesh(f::Topology::Triangles));
	let body = d.body.unwrap_or(t::IDENTITY);
	if d.ball_visible {
		let world = t::mul(&body, &t::compose(d.ball_position, [0.0, 0.0, 0.0, 1.0], [1.0; 3]));
		b.record("Mesh", &world, ball.summary(), d.ball_color, ORDER, None);
		let m = b.material(d.ball_color);
		b.item(2, m, world, ORDER);
		// the drop line shares the ball's material
		let mut drop = d.drop.clone();
		drop.color = d.ball_color;
		b.tubes(&body, &drop, ORDER);
	}
	b.tubes(&body, &d.support, ORDER);
	if d.arcs_visible {
		for (fit, fit_dots, path, path_dots) in &d.arcs {
			b.tubes(&body, fit, ORDER);
			b.instanced(true, &body, &fit_dots.matrices, fit_dots.color, ORDER);
			b.tubes(&body, path, ORDER + 1.0);
			b.instanced(true, &body, &path_dots.matrices, path_dots.color, ORDER + 1.0);
		}
	}
	for trail in &d.trails {
		b.tubes(&t::IDENTITY, trail, ORDER);
	}
	(b.frag, b.records)
}
