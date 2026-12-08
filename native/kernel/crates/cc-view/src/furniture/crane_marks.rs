//! Furniture slot `crane_marks` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: stage-editor-gizmos.jsx `CraneHandles` (`craneIndex`) and crane-turn-rings.jsx `CraneTurnRings`
//! (`craneRing`): the active rail shot's crane marks as dots (and invisible grab halos) on the lifted rail, the move
//! arrows on the selected mark (not under the rotate tool), and under the rotate tool the selected mark's pan and
//! tilt rings with a line the way the shot camera looks there. App.jsx mounts both with `enabled={!preview &&
//! !lookThroughShot && !ikMode && !posing && !!railCurve && !!activeCamera.craneHeight}` (the rings also need
//! `gizmoMode === "rotate"`), the rings first.
use super::route_handles::{axis_arrows, gizmo_scale};
use super::shot_ghost::stage_ctx::StageCtx;
use super::shot_ghost::stage_graph::*;
use super::{Ctx, Furniture};
use crate::page::session::Studio;
use crate::camera::camera_follow::{rail_point, Rail};
use crate::scene::three_geometry as tg;
use crate::scene::three_object::{Graph, Node, V3};
use cc_doc::math;

const RING_R: f64 = 0.42;
const RINGS: [(&str, &str, V3); 2] = [("yawDeg", "#54e05c", [math::PI / 2.0, 0.0, 0.0]), ("pitchDeg", "#ff5340", [0.0, math::PI / 2.0, 0.0])];

/// A crane mark `(t, height, yawDeg, pitchDeg)`.
pub type CraneMark = (f64, f64, f64, f64);

/// `CraneTurnRings`: `view` is `railViewAt(...)` (the shot camera's heading and pitch there) when known.
pub fn turn_rings(rail: Option<&Rail>, crane: Option<&[CraneMark]>, selected_index: Option<usize>, enabled: bool, view: Option<(f64, f64)>, lit: Option<&str>) -> Stage {
	let mut st = Stage::new();
	let (Some(rail), Some(si)) = (rail.filter(|_| enabled), selected_index) else { return st };
	let Some(&(pt, height, _, _)) = crane.and_then(|c| c.get(si)) else { return st };
	let base = rail_point(rail, pt * rail.length);
	let heading = view.map(|v| v.0).unwrap_or_else(|| {
		let ahead = rail_point(rail, rail.length.min(pt * rail.length + 0.05));
		let behind = rail_point(rail, 0f64.max(pt * rail.length - 0.05));
		math::atan2(-(ahead.0 - behind.0), -(ahead.1 - behind.1))
	});
	let pitch = view.map_or(0.0, |v| v.1);
	let look = [-math::sin(heading) * math::cos(pitch), math::sin(pitch), -math::cos(heading) * math::cos(pitch)];
	let outer = st.add(Graph::ROOT, Node::group());
	let g = st.add(outer, Node::group().at([base.0, height, base.1]));
	let turn = st.add(g, Node::group().rot([0.0, heading, 0.0]));
	for (key, color, rotation) in RINGS {
		let r = st.add(turn, Node::group().rot(rotation));
		let on = lit == Some(key);
		let ring = st.mesh(r, torus_geometry(RING_R, if on { 0.03 } else { 0.022 }, 8, 48), mat("MeshBasicMaterial", vec![("color", s(if on { "#ffd23d" } else { color })), ("depthTest", b(false)), ("depthWrite", b(false)), ("transparent", b(true)), ("opacity", n(0.95)), ("toneMapped", b(false))]));
		st.add(r, order(ring, 999));
		let band = st.mesh(r, torus_geometry(RING_R, 0.07, 6, 32), hidden());
		st.add(r, band.mark("craneRing", s(key)));
	}
	let q = quat_up_to(look);
	let white = || mat("MeshBasicMaterial", vec![("color", s("#ffffff")), ("depthTest", b(false)), ("depthWrite", b(false)), ("transparent", b(true)), ("opacity", n(0.9))]);
	let shaft = st.mesh(g, tg::cylinder_geometry(0.012, 0.012, 0.66, 6, "CylinderGeometry"), white());
	st.add(g, order(with_quat(shaft.at(look.map(|v| v * 0.33)), q), 999));
	let head = st.mesh(g, tg::cone_geometry(0.045, 0.12, 12), white());
	st.add(g, order(with_quat(head.at(look.map(|v| v * 0.72)), q), 999));
	st.set_layers(GIZMO_MASK);
	st
}

/// `CraneHandles`. `eye`: the editor camera's world position (the arrows' size).
pub fn crane_handles(rail: Option<&Rail>, crane: Option<&[CraneMark]>, selected_index: Option<usize>, enabled: bool, mode: &str, eye: V3) -> Stage {
	let mut st = Stage::new();
	let (Some(rail), Some(crane)) = (rail.filter(|_| enabled), crane) else { return st };
	let root = st.add(Graph::ROOT, Node::group());
	if let Some(&(pt, height, _, _)) = selected_index.and_then(|i| crane.get(i)) {
		if mode != "rotate" {
			let base = rail_point(rail, pt * rail.length);
			let at = [base.0, height, base.1];
			let gizmo = st.add(root, order(scaled(Node::group().at(at), gizmo_scale(eye, at)), 999));
			axis_arrows(&mut st, gizmo, "craneAxis");
		}
	}
	for (index, &(pt, height, _, _)) in crane.iter().enumerate() {
		let base = rail_point(rail, pt * rail.length);
		let g = st.add(root, Node::group().at([base.0, height, base.1]));
		let dot = st.mesh(g, tg::sphere_geometry(0.085, 16, 12), mat("MeshBasicMaterial", vec![("color", s(if Some(index) == selected_index { "#ffb454" } else { "#a78bfa" })), ("depthTest", b(false)), ("transparent", b(true)), ("opacity", n(0.95))]));
		st.add(g, order(dot.mark("craneIndex", n(index as f64)), 998));
		let halo = st.mesh(g, tg::sphere_geometry(0.24, 10, 8), hidden());
		st.add(g, halo.mark("craneIndex", n(index as f64)));
	}
	st.set_layers(GIZMO_MASK);
	st
}

/// Both components in App.jsx's order (the rings, then the marks), as one stage.
pub fn stages(studio: &Studio) -> Vec<Stage> {
	let sc = StageCtx::of(studio);
	let crane = sc.camera.crane_height.clone();
	let on = !sc.preview && !sc.look_through && sc.rail.is_some() && crane.is_some();
	vec![
		turn_rings(sc.rail.as_ref(), crane.as_deref(), sc.crane_selected_index, sc.mode == "rotate" && on, None, None),
		crane_handles(sc.rail.as_ref(), crane.as_deref(), sc.crane_selected_index, on, &sc.mode, studio.eye.cam.position),
	]
}

pub fn draw(ctx: &Ctx) -> Furniture {
	join(stages(ctx.studio).iter().map(|s| s.finish().0).collect())
}

/// Several components' furniture as one (meshes and materials renumbered).
pub fn join(parts: Vec<Furniture>) -> Furniture {
	let mut out = Furniture::default();
	for p in parts {
		let (m0, a0, t0) = (out.fragment.meshes.len() as u32, out.fragment.materials.len() as u32, out.fragment.textures.len() as u32);
		let _ = t0;
		out.fragment.meshes.extend(p.fragment.meshes);
		out.fragment.materials.extend(p.fragment.materials);
		out.fragment.textures.extend(p.fragment.textures);
		for mut it in p.fragment.items {
			it.mesh = cc_gpu::frame::MeshId(it.mesh.0 + m0);
			it.materials = it.materials.iter().map(|m| cc_gpu::frame::MaterialId(m.0 + a0)).collect();
			out.fragment.items.push(it);
		}
		out.fragment.lights.extend(p.fragment.lights);
		out.overlays.extend(p.overlays);
	}
	out
}
