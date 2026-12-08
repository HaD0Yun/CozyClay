//! Port of `src/stage-editor-gizmos.jsx` (1227 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Ported: `KeyLightPuck`'s press, drag and pick surfaces (the sun every editor view shows), and the gizmo-layer
//! press claims of App.jsx's editor handles (`dotClaims`). Not ported (stubs below): `ShotCameraGhost` (a pick target
//! the recorded pick answers), `CameraRailScenePreview`, `GizmoLabel` (drawn only), `ObjectPathHandles` and
//! `CraneHandles` (routes and crane marks: no case reaches them), `ShotPathPreview` (drawn only).
#![allow(dead_code, unused_imports)]

use super::object_gizmo::{to_ndc, GIZMO_MASK};
use super::raycast::{intersect, Geometry, Mesh, Side};
use super::three::*;
use super::HandleCtx;
use cc_doc::json::Value;
use cc_doc::math;
use std::rc::Rc;

thread_local! {
	static PUCK: Vec<Rc<Geometry>> = vec![
		Rc::new(Geometry::sphere(0.16, 20, 16)),
		Rc::new(Geometry::cylinder(0.014, 0.014, 0.1, 6)),
		Rc::new(Geometry::sphere(0.42, 12, 10)),
	];
}

/// The sun's pick surfaces (all marked `keyLightPick`), in the group at the key light.
fn puck_meshes(key: V3) -> Vec<Mesh> {
	PUCK.with(|g| {
		let group = compose(key, QI, [1.0, 1.0, 1.0]);
		let m = |geo: &Rc<Geometry>, local: M4| Mesh { geometry: geo.clone(), world: mul(&group, &local), layers: GIZMO_MASK, side: Side::Front, key: "keyLightPick".into() };
		let mut out = vec![m(&g[0], IDENTITY)];
		for i in 0..8 {
			let angle = (i as f64 / 8.0) * math::PI * 2.0;
			let local = compose([math::cos(angle) * 0.27, math::sin(angle) * 0.27, 0.0], quat_from_euler([0.0, 0.0, angle + math::PI / 2.0], "XYZ"), [1.0, 1.0, 1.0]);
			out.push(m(&g[1], local));
		}
		out.push(m(&g[2], IDENTITY));
		out
	})
}

/// Whether the sun is drawn: `visible={!preview && !lookThroughShot && !sculptMode}` (the editor view).
fn puck_visible(ctx: &HandleCtx) -> bool {
	!ctx.setup.look_through_shot
}

fn key_light_of(ctx: &HandleCtx) -> Option<V3> {
	let kl = super::edits::key_light(ctx.doc)?;
	let n = |k: &str| super::edits::num(kl, k).unwrap_or(f64::NAN);
	Some([n("x"), n("y"), n("z")])
}

/// The nearest sun surface under a window pixel, through the pane (the puck's own `rayFrom`): the hit point.
pub fn puck_hit(ctx: &HandleCtx, x: f64, y: f64) -> Option<V3> {
	if !puck_visible(ctx) {
		return None;
	}
	let key = key_light_of(ctx)?;
	let ndc = to_ndc(&ctx.setup.main_pane, x, y)?;
	let ray = Eye::of(ctx.view).ray(ndc);
	intersect(&ray, &puck_meshes(key), GIZMO_MASK).first().map(|h| h.point)
}

/// object-gizmo.jsx `dotClaims`: a press on the sun (or a route or crane dot: not ported) outranks a gizmo handle.
pub fn dot_claims(ctx: &HandleCtx, x: f64, y: f64) -> bool {
	puck_hit(ctx, x, y).is_some()
}

/// The sun's drag (`dragRef.current`): where it started, the camera-facing plane through it, the first hit.
#[derive(Debug, Clone)]
pub struct PuckDrag {
	pub start: V3,
	pub plane: Plane,
	pub hit_start: V3,
	pub moved: bool,
}

/// `KeyLightPuck` onDown: a press on the sun selects the light and starts a free drag on the camera-facing plane.
pub fn puck_down(ctx: &HandleCtx, x: f64, y: f64) -> Option<PuckDrag> {
	puck_hit(ctx, x, y)?;
	let start = key_light_of(ctx)?;
	let eye = Eye::of(ctx.view);
	let plane = Plane::from_normal_and_point(eye.direction(), start);
	let ray = eye.ray(to_ndc(&ctx.setup.main_pane, x, y)?);
	let hit_start = ray.intersect_plane(&plane)?;
	Some(PuckDrag { start, plane, hit_start, moved: false })
}

/// `KeyLightPuck` onMove: the key light's new place, `{ x, y, z }`.
pub fn puck_move(drag: &mut PuckDrag, ctx: &HandleCtx, x: f64, y: f64) -> Option<Vec<(String, f64)>> {
	let ray = Eye::of(ctx.view).ray(to_ndc(&ctx.setup.main_pane, x, y)?);
	let world = ray.intersect_plane(&drag.plane)?;
	drag.moved = true;
	Some(vec![
		("x".into(), drag.start[0] + (world[0] - drag.hit_start[0])),
		("y".into(), drag.start[1] + (world[1] - drag.hit_start[1])),
		("z".into(), drag.start[2] + (world[2] - drag.hit_start[2])),
	])
}

/// JS component `ShotCameraGhost`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn shot_camera_ghost(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ShotCameraGhost")
}

/// JS component `CameraRailScenePreview`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn camera_rail_scene_preview(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx CameraRailScenePreview")
}

/// JS component `GizmoLabel`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn gizmo_label(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx GizmoLabel")
}

/// JS component `ObjectPathHandles`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn object_path_handles(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ObjectPathHandles")
}

/// JS component `CraneHandles`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn crane_handles(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx CraneHandles")
}

/// JS component `ShotPathPreview`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn shot_path_preview(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ShotPathPreview")
}
