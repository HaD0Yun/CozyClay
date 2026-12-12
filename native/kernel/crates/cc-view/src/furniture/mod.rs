//! The viewport's editor furniture (PORT-BIND.md): what the Studio draws over the document that is not the document
//! (gizmos and their pick proxies, the key-light puck, the plan board, the shot camera's ghost and inset, crane marks,
//! route and rail handles, the held-object edit, the measurement). One slot file per kind, each owned by one bind
//! lane; each builds the meshes it adds to the viewport's draw (a `Fragment`, drawn by the scene
//! pass with depth as the JS draws them) and the overlays it lays on the picture (`frame::Overlay`, with pick ids).
//!
//! The JS original is the specification for each kind (the file named in its slot). [`mounted`] answers the
//! components the session's viewport mounts, in App.jsx's order, each with the oracle's records of its items: the
//! session's draw (`Studio::draw`, `view.draw`) lays them where the scene's traverse meets them, the pickers cast them
//! ([`add_to_draw`]), and cc-viewport (paint.rs) merges [`all`] of them but the plan board into the viewport's list
//! after the document's items; the final picture and video (`Layer::PictureOnly`) carry no furniture
//! (stage-capture.jsx).
use crate::page::session::Studio;
use crate::scene::SceneDraw;
use cc_doc::json::Value;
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
pub mod shot_ghost;
pub mod shot_inset;

/// The word a run prints when the session's draw carried mounted furniture (crate cc-viewport's page-list measure).
pub const SIGN: &str = "session-furniture-mounted";

/// The furniture kinds (each slot file's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
	/// object-gizmo.jsx, object-gizmo-parts.js, stage-editor-gizmos.jsx (object and character gizmos, their pick
	/// proxies `gizmoHandleProxy`). Lane bind-furniture-edit.
	Gizmo,
	/// stage-editor-gizmos.jsx key light (`keyLightPick`). Lane bind-furniture-edit.
	KeyLightPuck,
	/// held-object-edit.jsx. Lane bind-furniture-edit.
	HeldObject,
	/// viewport-measurement.jsx. Lane bind-furniture-edit.
	Measurement,
	/// planview.jsx, plan-cast-ring.jsx (the plan board). Lane bind-furniture-stage.
	PlanBoard,
	/// stage-editor-gizmos.jsx ShotCameraGhost (`shotCameraPick`). Lane bind-furniture-stage.
	ShotGhost,
	/// crane-turn-rings.jsx, CraneHandles (`craneIndex`, `craneRing`). Lane bind-furniture-stage.
	CraneMarks,
	/// ObjectPathHandles, route-owner.js (`pathIndex`, `pathRing`). Lane bind-furniture-stage.
	RouteHandles,
	/// CameraRailScenePreview, ShotPathPreview, rail-dot-drag.js. Lane bind-furniture-stage.
	RailHandles,
	/// view-ghosts.jsx over ghost-set.js (the onion skin of the active character's take). Lane page-overlays.
	ViewGhosts,
	/// draft-ghost.jsx (the agent's latest motion draft). Lane page-overlays.
	DraftGhost,
	/// physics-overlay.jsx over physics-overlay.js (centre of mass, support, air arcs, spring trails). Lane
	/// page-overlays.
	PhysicsOverlay,
}

impl Kind {
	/// The overlays of the active character's motion take no ray (ghost-set.js and physics-overlay.js `noRay`).
	pub fn takes_ray(self) -> bool {
		!matches!(self, Kind::ViewGhosts | Kind::DraftGhost | Kind::PhysicsOverlay)
	}
}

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

/// One mounted furniture component's answer: what the viewport draws and, item by item in the same order, what the
/// oracle reads of its drawn nodes (page.js DRAW: kind, name, layers, owner marks, world, geometry, materials, ...).
#[derive(Debug, Clone)]
pub struct Piece {
	pub kind: Kind,
	pub furniture: Furniture,
	pub records: Vec<Value>,
}

impl Piece {
	fn built(kind: Kind, b: gizmo::edit_build::Built) -> Piece {
		let records = b.items.clone();
		Piece { kind, furniture: b.furniture(), records }
	}
	fn staged(kind: Kind, st: &shot_ghost::stage_graph::Stage) -> Piece {
		let (furniture, records) = st.finish();
		Piece { kind, furniture, records }
	}
	fn drawn(&self) -> bool {
		!self.records.is_empty() || !self.furniture.overlays.is_empty()
	}
}

/// The furniture App.jsx mounts in its Canvas, in the scene's traverse order: `before` the document's parts (the
/// key-light sun, mounted before the floor) and `after` them (the character's pick-only gizmo, the plan board, the
/// primary gizmo with its held-object trail, the rail preview, the route handles, the crane rings and marks, the
/// ruler, the shot camera's ghost). A component that draws nothing is left out.
pub struct Mounted {
	pub before: Vec<Piece>,
	pub after: Vec<Piece>,
}

impl Mounted {
	pub fn pieces(&self) -> impl Iterator<Item = &Piece> {
		self.before.iter().chain(self.after.iter())
	}
}

/// What the session's viewport mounts now (`studio` and the document's draw at its frame).
pub fn mounted(ctx: &Ctx) -> Mounted {
	assemble(ctx, true)
}

/// The plan and motion overlays have no pickable meshes in the main pane.
pub(crate) fn pick_targets(ctx: &Ctx) -> Mounted {
	assemble(ctx, false)
}

fn assemble(ctx: &Ctx, include_visuals: bool) -> Mounted {
	use crate::handles::object_gizmo::Gizmo;
	let s = ctx.studio;
	let cam = gizmo::view_camera(s);
	let gizmo_of = |g: &Gizmo, hovered: Option<&str>| gizmo::build_gizmo(g, &cam, s.handles.active_handle.as_deref(), hovered, &s.setup);
	let before = vec![Piece::built(Kind::KeyLightPuck, key_light_puck::build_puck(s))];
	let mut after = Vec::new();
	if let Some((g, _, _)) = s.handles.character_gizmo(&s.doc, s.frame) {
		after.push(Piece::built(Kind::Gizmo, gizmo_of(&g, s.handles.character_hovered())));
	}
	if include_visuals {
		for st in plan_board::stages(s) {
			after.push(Piece::staged(Kind::PlanBoard, &st));
		}
	}
	// HeldTrail mounts inside the primary ObjectGizmo, before the gizmo's own root
	if let Some((points, keys)) = s.handles.selected_object_id().and_then(|id| crate::handles::held_object_edit::trail_of(&s.doc, id)) {
		after.push(Piece::built(Kind::HeldObject, held_object::build_trail(&points, &keys, &s.setup)));
	}
	if let Some(g) = s.handles.primary_gizmo_at(&s.doc, s.frame) {
		after.push(Piece::built(Kind::Gizmo, gizmo_of(&g, s.handles.hovered.as_deref())));
	}
	for st in rail_handles::stages(s) {
		after.push(Piece::staged(Kind::RailHandles, &st));
	}
	after.push(Piece::staged(Kind::RouteHandles, &route_handles::stage(s)));
	for st in crane_marks::stages(s) {
		after.push(Piece::staged(Kind::CraneMarks, &st));
	}
	after.push(Piece::built(Kind::Measurement, measurement::build_measure(&s.handles.measure, &s.setup)));
	after.push(Piece::staged(Kind::ShotGhost, &shot_ghost::ghost(&shot_ghost::props(s))));
	// ViewGhosts, DraftGhost, PhysicsOverlayLayer: their groups join the scene's root when they turn on (page/overlays.rs)
	if include_visuals {
		after.extend(crate::page::overlays::pieces(s, ctx.draw));
	}
	Mounted { before: before.into_iter().filter(Piece::drawn).collect(), after: after.into_iter().filter(Piece::drawn).collect() }
}

/// What the main pane draws of the furniture, in mount order: every piece but the plan board (PLAN_LAYER: only the
/// plan camera of the inset draws it, shot_inset.rs).
pub fn all(ctx: &Ctx) -> Vec<(Kind, Furniture)> {
	let m = mounted(ctx);
	m.before.into_iter().chain(m.after).filter(|p| p.kind != Kind::PlanBoard).map(|p| (p.kind, p.furniture)).collect()
}

/// The furniture's items added to a document's draw for the pickers, with what they read of each (layers, owner
/// marks, world, geometry): the JS pickers cast the whole scene, so the sun, the camera ghost and the gizmo's pick
/// proxies are hit as they are there.
pub fn add_to_draw(draw: &mut SceneDraw, mounted: &Mounted) {
	use crate::scene::ItemInfo;
	// the plan board is on PLAN_LAYER alone, which no picker casts (its lettering has records and no mesh)
	for p in mounted.pieces().filter(|p| p.kind != Kind::PlanBoard && p.kind.takes_ray()) {
		let f = &p.furniture.fragment;
		let (m0, a0) = (draw.list.meshes.len() as u32, draw.list.materials.len() as u32);
		draw.list.meshes.extend(f.meshes.iter().cloned());
		draw.list.materials.extend(f.materials.iter().cloned());
		for (it, v) in f.items.iter().zip(&p.records) {
			let mut it = it.clone();
			it.mesh = MeshId(it.mesh.0 + m0);
			it.materials = it.materials.iter().map(|m| MaterialId(m.0 + a0)).collect();
			let world: Vec<f64> = v.get("world").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_f64).collect();
			let mut w = [0.0; 16];
			if world.len() == 16 {
				w.copy_from_slice(&world);
			}
			draw.info.push(ItemInfo {
				kind: v.get("kind").and_then(Value::as_str).unwrap_or("Mesh").to_string(),
				name: v.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
				layers: v.get("layers").and_then(Value::as_f64).unwrap_or(0.0) as u32,
				owner: v.get("owner").cloned().unwrap_or(Value::Null),
				material_types: v.get("materials").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|m| m.get("type").and_then(Value::as_str).unwrap_or("").to_string()).collect(),
				world: w,
				geometry: v.get("geometry").cloned().unwrap_or(Value::Null),
				instances: None,
				part: "furniture",
			});
			draw.list.items.push(it);
		}
	}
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
