//! Nearest keyed poses on the editor-only layer. Only the active character's
//! skinned meshes are needed. No second editor, camera, scene, or undo entry.
use super::PoseMode;
use cc_doc::json::Value;
use cc_gpu::frame as f;
use cc_pose::m::pose_key_ghosts::{ghost_frames, ghost_material_of, ghosts_enabled, GHOST_RENDER_ORDER};
use cc_view::page::{session::Studio, view_ghosts_draw as skin};
use cc_view::scene::{figure, stage_characters as cast, three_object as t};

pub(super) struct Ghosts {
	shown: bool,
	pub(super) hidden: bool,
	cached: Vec<(f64, Vec<f::Mesh>)>,
	drawn: Vec<f64>,
}

impl Ghosts {
	pub(super) fn new(params: &Value) -> Self {
		let mut out = Self { shown: true, hidden: false, cached: Vec::new(), drawn: Vec::new() };
		out.set(params);
		out
	}

	pub(super) fn set(&mut self, params: &Value) {
		self.shown = params.get("ghosts").and_then(Value::as_bool).unwrap_or(true);
		self.hidden = params.get("hidden").and_then(Value::as_bool).unwrap_or(false);
		if !self.shown || self.hidden {
			self.clear();
		}
	}

	pub(super) fn clear(&mut self) {
		self.cached.clear();
		self.drawn.clear();
	}

	pub(super) fn drawn(&self) -> Value {
		Value::Arr(self.drawn.iter().copied().map(Value::Num).collect())
	}

	pub(super) fn draw(&mut self, mode: &PoseMode, s: &Studio, list: &mut f::DrawList) {
		self.drawn.clear();
		let Some(id) = mode.setup().active.as_deref() else { return };
		let scene = s.scene();
		let Some(stage) = scene.get("stage") else { return };
		let Some(row) = stage.get("characters").and_then(Value::as_arr).and_then(|rows| rows.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id))) else { return };
		let Some(keys) = row.path(&["ikEdits", "keys"]) else { return };
		let frames = crate::motion::keyframes(keys);
		let hidden = s.look_through_shot || self.hidden || row.get("hidden").and_then(Value::as_bool) == Some(true);
		let enabled = ghosts_enabled(self.shown, true, hidden, mode.rig().is_some(), frames.len());
		let wanted = ghost_frames(&frames, s.frame as f64, enabled);
		self.cached.retain(|(frame, _)| wanted.contains(frame));
		if wanted.is_empty() {
			return;
		}
		let material = ghost_material_of();
		let mid = f::MaterialId(list.materials.len() as u32);
		list.materials.push(skin::pose_material(material.color.map(|c| c as f32), material.opacity as f32));
		for frame in wanted {
			let meshes = if let Some((_, m)) = self.cached.iter().find(|(f, _)| *f == frame) {
				m
			} else {
				let Some(meshes) = sample(scene, stage, frame, id) else { continue };
				self.cached.push((frame, meshes));
				&self.cached.last().unwrap().1
			};
			if meshes.is_empty() {
				continue;
			}
			self.drawn.push(frame);
			for mesh in meshes {
				let mesh_id = f::MeshId(list.meshes.len() as u32);
				list.meshes.push(mesh.clone());
				list.items.push(f::Item {
					mesh: mesh_id,
					transform: t::IDENTITY.map(|v| v as f32),
					materials: vec![mid],
					pick: f::PickId(0), pick_sub: 0,
					visible: true, cast_shadow: false, receive_shadow: false, outline: false,
					render_order: GHOST_RENDER_ORDER, layer: f::Layer::ViewOnly,
				});
			}
		}
	}
}

fn sample(scene: &Value, stage: &Value, frame: f64, id: &str) -> Option<Vec<f::Mesh>> {
	let views = cast::character_views(&figure::opened_cast(stage), frame);
	let index = views.iter().position(|v| v.pick_id == id)?;
	let view = &views[index];
	let carriers = cast::carriers_at(scene, &views, frame);
	let posed = cast::posed_rig(view, frame, &carriers[index])?;
	let source = skin::skin_of(&view.model, &figure::drawn_look(&Value::Null))?;
	let matrices: Vec<_> = posed.worlds.iter().zip(&source.inverses).map(|(world, inv)| t::mul(world, inv)).collect();
	Some(source.meshes.iter().map(|mesh| skin::skin_mesh(mesh, &matrices)).collect())
}
