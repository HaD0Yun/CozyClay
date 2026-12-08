//! Furniture slot `shot_ghost` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: stage-editor-gizmos.jsx `ShotCameraGhost` (`shotCameraPick`): the shot camera drawn as an object
//! in the editor view, a body and a lens (both pick surfaces) and a short frustum wireframe, on GIZMO_LAYER, at the
//! live shot camera's pose. App.jsx mounts it with `fovDeg` (the shots domain's scene lens), the output aspect
//! (`SHOT_ASPECT_PRESETS[shotAspect].aspect`), `visible={!preview && !lookThroughShot && !ikMode && !posing}` and
//! `selected` (the hierarchy's `camera` row).
//!
//! The stage furniture's shared parts are declared here (the map's `furniture/mod.rs` names only the slots; the join
//! moves these declarations there): `stage_graph` (the nodes of a component as meshes and oracle records),
//! `stage_ctx` (what the stage furniture reads of a session), `stage_oracle` (the lane's measure, tests only).
use super::{Ctx, Furniture};
use crate::page::session::Studio;
use crate::scene::three_geometry as tg;
use crate::scene::three_object::{Graph, Node};
use cc_doc::math;

#[path = "stage_graph.rs"]
pub mod stage_graph;
#[path = "stage_ctx.rs"]
pub mod stage_ctx;
#[cfg(test)]
#[path = "stage_oracle.rs"]
mod stage_oracle;

use stage_graph::*;

/// What the ghost is drawn from.
#[derive(Debug, Clone)]
pub struct GhostProps {
	pub position: [f64; 3],
	pub quaternion: [f64; 4],
	pub fov_deg: f64,
	pub aspect: f64,
	pub visible: bool,
	pub selected: bool,
}

/// `useMemo` frustum: four rays from the eye to the far corners at 0.62 m, then the far rectangle.
fn frustum(fov_deg: f64, aspect: f64) -> Vec<f64> {
	let depth = 0.62;
	let h = math::tan(fov_deg * (math::PI / 180.0) / 2.0) * depth;
	let w = h * aspect;
	let corners = [[-w, h], [w, h], [w, -h], [-w, -h]];
	let mut points = Vec::new();
	for [x, y] in corners {
		points.extend_from_slice(&[0.0, 0.0, 0.0, x, y, -depth]);
	}
	for i in 0..4 {
		let [ax, ay] = corners[i];
		let [bx, by] = corners[(i + 1) % 4];
		points.extend_from_slice(&[ax, ay, -depth, bx, by, -depth]);
	}
	points
}

/// The component's nodes for its props (nothing when not visible).
pub fn ghost(p: &GhostProps) -> Stage {
	let mut st = Stage::new();
	if !p.visible {
		return st;
	}
	let mut root = Node::group();
	root.position = p.position;
	root.quaternion = p.quaternion;
	let group = st.add(Graph::ROOT, root);
	let body = st.mesh(group, tg::box_geometry(0.15, 0.11, 0.2), mat("MeshBasicMaterial", vec![("color", s(if p.selected { "#ffb454" } else { "#3b6ea5" }))]));
	st.add(group, body.mark("shotCameraPick", b(true)).at([0.0, 0.0, 0.06]));
	let lens = st.mesh(group, open_cone(0.052, 0.09, 20), mat("MeshBasicMaterial", vec![("color", s(if p.selected { "#e09a3e" } else { "#2f5a8a" })), ("side", n(2.0))]));
	st.add(group, lens.mark("shotCameraPick", b(true)).rot([-math::PI / 2.0, 0.0, 0.0]).at([0.0, 0.0, -0.075]));
	let gid = st.g.geometry(tg::buffer_geometry(&frustum(p.fov_deg, p.aspect), None));
	let lines = Node::item("LineSegments", gid, vec![mat("LineBasicMaterial", vec![("color", s(if p.selected { "#ffb454" } else { "#6f9cc9" })), ("transparent", b(true)), ("opacity", n(0.85))])]);
	st.add(group, lines);
	st.set_layers(GIZMO_MASK);
	st
}

/// The ghost's props in a session: the shot camera the page holds, the scene lens and output aspect, visible in
/// the editor view.
pub fn props(studio: &Studio) -> GhostProps {
	let cam = studio.shot_camera();
	let sc = stage_ctx::StageCtx::of(studio);
	GhostProps { position: cam.position, quaternion: cam.quaternion, fov_deg: sc.fov_deg, aspect: sc.shot_aspect, visible: !studio.look_through_shot, selected: sc.shot_camera_selected }
}

pub fn draw(ctx: &Ctx) -> Furniture {
	ghost(&props(ctx.studio)).finish().0
}
