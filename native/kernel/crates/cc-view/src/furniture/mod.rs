//! The viewport's editor furniture (PORT-BIND.md): what the Studio draws over the document that is not the document
//! (gizmos and their pick proxies, the key-light puck, the plan board, the shot camera's ghost and inset, crane marks,
//! route and rail handles, the sculpt part gizmo, the held-object edit, the measurement). One slot file per kind, each
//! owned by one bind lane; each answers the meshes it adds to the viewport's draw (a `Fragment`, drawn by the scene
//! pass with depth as the JS draws them) and the overlays it lays on the picture (`frame::Overlay`, with pick ids).
//!
//! The JS original is the specification for each kind (the file named in its slot). A slot that is not bound answers
//! nothing. cc-viewport (paint.rs) merges every slot's answer into the viewport's list in [`KINDS`] order, after the
//! document's items; the final picture and video (`Layer::PictureOnly`) carry no furniture (stage-capture.jsx).
use crate::page::session::Studio;
use crate::scene::SceneDraw;
use cc_gpu::fragment::Fragment;
use cc_gpu::frame::{DrawList, Layer, MaterialId, MeshId, Overlay, TextureId};

pub mod crane_marks;
pub mod gizmo;
pub mod held_object;
pub mod key_light_puck;
pub mod measurement;
pub mod plan_board;
pub mod rail_handles;
pub mod route_handles;
pub mod sculpt_part_gizmo;
pub mod shot_ghost;
pub mod shot_inset;

/// The furniture kinds, in the order they are merged (and drawn among themselves).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
	/// object-gizmo.jsx, object-gizmo-parts.js, stage-editor-gizmos.jsx (object and character gizmos, their pick
	/// proxies `gizmoHandleProxy`). Lane bind-furniture-edit.
	Gizmo,
	/// stage-editor-gizmos.jsx key light (`keyLightPick`). Lane bind-furniture-edit.
	KeyLightPuck,
	/// sculpt-part-gizmo.jsx, sculpt-part-outline.jsx. Lane bind-furniture-edit.
	SculptPartGizmo,
	/// held-object-edit.jsx. Lane bind-furniture-edit.
	HeldObject,
	/// viewport-measurement.jsx. Lane bind-furniture-edit.
	Measurement,
	/// planview.jsx, plan-cast-ring.jsx (the plan board). Lane bind-furniture-stage.
	PlanBoard,
	/// stage-editor-gizmos.jsx ShotCameraGhost (`shotCameraPick`). Lane bind-furniture-stage.
	ShotGhost,
	/// dualview.jsx inset of the shot camera. Lane bind-furniture-stage.
	ShotInset,
	/// crane-turn-rings.jsx, CraneHandles (`craneIndex`, `craneRing`). Lane bind-furniture-stage.
	CraneMarks,
	/// ObjectPathHandles, route-owner.js (`pathIndex`, `pathRing`). Lane bind-furniture-stage.
	RouteHandles,
	/// CameraRailScenePreview, ShotPathPreview, rail-dot-drag.js. Lane bind-furniture-stage.
	RailHandles,
}

pub const KINDS: [Kind; 11] = [Kind::Gizmo, Kind::KeyLightPuck, Kind::SculptPartGizmo, Kind::HeldObject, Kind::Measurement, Kind::PlanBoard, Kind::ShotGhost, Kind::ShotInset, Kind::CraneMarks, Kind::RouteHandles, Kind::RailHandles];

/// What one kind adds to the viewport's picture.
#[derive(Debug, Clone, Default)]
pub struct Furniture {
	/// Meshes drawn in the scene (`Item::mesh` and `Item::materials` index this fragment's own lists).
	pub fragment: Fragment,
	/// Laid on the picture after the read-back (graph/overlays.rs).
	pub overlays: Vec<Overlay>,
}

/// What a slot reads: the session (document, selection, tool, cameras, frame, modes) and the document's draw at this
/// frame (items with their owners, for handles placed on an object).
pub struct Ctx<'a> {
	pub studio: &'a Studio,
	pub draw: &'a SceneDraw,
}

/// Every kind's answer, in [`KINDS`] order.
pub fn all(ctx: &Ctx) -> Vec<(Kind, Furniture)> {
	KINDS
		.iter()
		.map(|k| {
			let f = match k {
				Kind::Gizmo => gizmo::draw(ctx),
				Kind::KeyLightPuck => key_light_puck::draw(ctx),
				Kind::SculptPartGizmo => sculpt_part_gizmo::draw(ctx),
				Kind::HeldObject => held_object::draw(ctx),
				Kind::Measurement => measurement::draw(ctx),
				Kind::PlanBoard => plan_board::draw(ctx),
				Kind::ShotGhost => shot_ghost::draw(ctx),
				Kind::ShotInset => shot_inset::draw(ctx),
				Kind::CraneMarks => crane_marks::draw(ctx),
				Kind::RouteHandles => route_handles::draw(ctx),
				Kind::RailHandles => rail_handles::draw(ctx),
			};
			(*k, f)
		})
		.collect()
}

/// Adds furniture to a viewport list: meshes, textures and materials renumbered after the list's own, items on
/// `Layer::ViewOnly`, overlays appended.
pub fn merge(list: &mut DrawList, parts: Vec<(Kind, Furniture)>) {
	for (_, f) in parts {
		let (m0, t0, a0) = (list.meshes.len() as u32, list.textures.len() as u32, list.materials.len() as u32);
		list.meshes.extend(f.fragment.meshes);
		list.textures.extend(f.fragment.textures);
		for mut mat in f.fragment.materials {
			renumber_textures(&mut mat, t0);
			list.materials.push(mat);
		}
		for mut it in f.fragment.items {
			it.mesh = MeshId(it.mesh.0 + m0);
			it.materials = it.materials.iter().map(|m| MaterialId(m.0 + a0)).collect();
			it.layer = Layer::ViewOnly;
			list.items.push(it);
		}
		list.lights.extend(f.fragment.lights);
		list.overlays.extend(f.overlays);
	}
}

fn renumber_textures(m: &mut cc_gpu::frame::Material, t0: u32) {
	use cc_gpu::frame::{Material, Param};
	let shift = |t: &mut Option<TextureId>| {
		if let Some(id) = t {
			*id = TextureId(id.0 + t0);
		}
	};
	match m {
		Material::Standard { map, normal_map, roughness_map, .. } => {
			shift(map);
			shift(normal_map);
			shift(roughness_map);
		}
		Material::Physical { map, .. } | Material::Basic { map, .. } | Material::Sprite { map, .. } => shift(map),
		Material::Matcap { matcap, .. } => shift(matcap),
		Material::Program { uniforms, .. } => {
			for (_, p) in uniforms.iter_mut() {
				if let Param::Texture(id) = p {
					*id = TextureId(id.0 + t0);
				}
			}
		}
		Material::Normal { .. } | Material::Line { .. } => {}
	}
}
