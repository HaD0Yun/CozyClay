//! The meshes of `src/ghost-set.js` (GhostSet: `addSlot`, `addDepthTwin`, `update`) and `src/view-ghosts.jsx`
//! (ViewGhosts, 51 lines at 251d40bb), lane page-overlays. The choices (which frames, which colour and opacity, the
//! render orders) are `view_ghosts.rs` and `ghost_set.rs`; here each shown slot becomes what the viewport draws and
//! what the oracle reads of it (page.js DRAW).
//!
//! A slot is a clone of the active character's live rig (`cloneRig`): its two skinned meshes `Figure_Surface` and
//! `Figure_Joints` (rig-model.js buildRigModel: the look's parts cut and bound to the rig's bones, which the look hides
//! on the live rig and the ghost shows), each in the slot's matcap material and with a depth-only twin child drawn
//! just before it, posed from the take at the slot's frame (character-playback.js `playTakeFrame`, which for a
//! built-in body is motion3/playback.js `applyTakeFrame`: `character_playback::apply_take_frame`). The slots ride the
//! character's placement (`rig.parent.matrixWorld`). Every node is on GIZMO_LAYER and takes no ray.
//!
//! The skin is cc-pose's port of rig-model.js (cc-pose depends on this crate, so a binder hands it over:
//! [`set_skin_source`], crate cc-viewport). Without one no slot is drawn.
//!
//! Drawn differently, by the policy (listed in the lane's handoff): the skinned meshes are posed on the CPU (each
//! vertex by its one bone, weight 1, as the skin binds it) and drawn in world space with flat normals (the skin keeps
//! no normals, cc-pose types.rs); the matcap material without a matcap texture is page program slot 5 (cc-gpu
//! graph/programs.rs: three's `mix(0.2, 0.8, uv.y)` of the view normal); the depth twin's `colorWrite: false` is a
//! fully transparent colour that writes depth (the same picture). The oracle's records are the JS's (bind geometry,
//! the mesh's own world matrix).
//!
//! The records the take carries (`rideIds`: its object tracks with `pos` and what is grouped under them) ride along:
//! `propSources` reads each record's drawn meshes from the document's draw (visible meshes on layer 0 with its
//! `sceneObjectId`, relative to the record's place now), and each slot draws a copy of them where the take has the
//! record at the slot's frame (`sceneObjectTravelMatrixAt`), hidden where the track hides it (`trackShown`).
use super::ghost_set::{self, Slot};
use super::view_ghosts::{ghost_frames, take_key_frames, GhostEntry, GhostSettings};
use crate::scene::character_playback::{apply_take_frame, Take};
use crate::scene::rig_model::build_rig_model;
use crate::scene::three_object::{self as t, M4};
use cc_doc::json::Value;
use cc_gpu::fragment::Fragment;
use cc_gpu::frame as f;
use std::sync::Arc;

/// GIZMO_LAYER (dualview.jsx) as a layers mask.
pub const GIZMO_MASK: u32 = 1 << 5;

/// The program the matcap material without a matcap texture draws with (cc-gpu graph/programs.rs slot 5).
pub const MATCAP_PROGRAM: &str = "MeshMatcapMaterial";

/// One skinned mesh of a rig model (rig-model.js `skinned`): its positions at the bind pose (centimetres, the rig
/// root's frame), the one bone each vertex follows (weight 1, rig JSON order).
#[derive(Debug, Clone)]
pub struct SkinMesh {
	pub name: String,
	pub position: Vec<[f32; 3]>,
	pub bone: Vec<u16>,
}

/// A rig model's skin: its meshes in the order the model holds them, and each bone's bind inverse (Skeleton
/// `boneInverses`, rig JSON order).
#[derive(Debug, Clone)]
pub struct Skin {
	pub meshes: Vec<SkinMesh>,
	pub inverses: Vec<M4>,
}

/// The skin of `buildRigModel(model, look)`, or None for a model with no rig.
pub type SkinSource = fn(model: &str, look: &str) -> Option<Arc<Skin>>;

thread_local! {
	static SKIN: std::cell::Cell<Option<SkinSource>> = const { std::cell::Cell::new(None) };
}

/// Gives (or takes away) the skin every later ghost is drawn with on this thread.
pub fn set_skin_source(source: Option<SkinSource>) {
	SKIN.with(|s| s.set(source));
}

pub fn skin_of(model: &str, look: &str) -> Option<Arc<Skin>> {
	SKIN.with(|s| s.get()).and_then(|f| f(model, look))
}

/// The ghosts' character: what a slot clones and where it stands.
pub struct Subject {
	pub id: String,
	pub model: String,
	/// The rig's parent in the world (the character's group: `rig.parent.matrixWorld`).
	pub group_world: M4,
	/// The rig root's own matrix (the model scaled by 0.01 times the body scale).
	pub root: M4,
	/// The look the rig's skin was cut from (`buildRigModel(model, FIGURE ?? "block")`).
	pub look: String,
}

/// One slot as drawn: the frame it is posed at, its colour (linear, the material's) and opacity, its render order.
pub struct ShownSlot {
	pub f: f64,
	pub color: [f64; 3],
	pub opacity: f64,
	pub order: f64,
}

/// What one ghost set draws: the slots' meshes (rig traverse order: each mesh, then its twin) and their records.
#[derive(Default)]
pub struct Drawn {
	pub fragment: Fragment,
	pub records: Vec<Value>,
	/// Per shown slot, its bones' world matrices (rig traverse order of the bones), for the measure.
	pub bones: Vec<Vec<M4>>,
}

fn num_arr(m: &M4) -> Value {
	Value::Arr(m.iter().map(|v| Value::Num(*v)).collect())
}

/// page.js `geo(g)` of a skinned mesh's geometry (BufferGeometry, not indexed, position, normal, uv, skinIndex,
/// skinWeight).
fn skin_summary(mesh: &SkinMesh) -> Value {
	let (mut sx, mut sy, mut sz) = (0.0f64, 0.0f64, 0.0f64);
	let mut lo = [f64::INFINITY; 3];
	let mut hi = [f64::NEG_INFINITY; 3];
	for p in &mesh.position {
		let q = [p[0] as f64, p[1] as f64, p[2] as f64];
		sx += q[0];
		sy += q[1];
		sz += q[2];
		for k in 0..3 {
			lo[k] = lo[k].min(q[k]);
			hi[k] = hi[k].max(q[k]);
		}
	}
	let n = Value::Num;
	let bx = if lo[0].is_finite() { Value::Arr(vec![n(lo[0]), n(lo[1]), n(lo[2]), n(hi[0]), n(hi[1]), n(hi[2])]) } else { Value::Null };
	Value::obj(vec![
		("type", Value::str("BufferGeometry")),
		("vertices", n(mesh.position.len() as f64)),
		("indices", n(0.0)),
		("groups", n(0.0)),
		("drawRange", Value::Arr(vec![n(0.0), n(-1.0)])),
		("box", bx),
		("sum", Value::Arr(vec![n(sx), n(sy), n(sz)])),
		("attributes", Value::Arr(["normal", "position", "skinIndex", "skinWeight", "uv"].iter().map(|s| Value::str(*s)).collect())),
	])
}

fn material_record(kind: &str, color: &str, opacity: f64, depth_write: bool) -> Value {
	Value::obj(vec![
		("type", Value::str(kind)),
		("color", Value::str(color)),
		("emissive", Value::Null),
		("opacity", Value::Num(opacity)),
		("transparent", Value::Bool(true)),
		("visible", Value::Bool(true)),
		("side", Value::Num(0.0)),
		("depthTest", Value::Bool(true)),
		("depthWrite", Value::Bool(depth_write)),
		("vertexColors", Value::Bool(false)),
		("map", Value::Bool(false)),
		("wireframe", Value::Bool(false)),
		("roughness", Value::Null),
		("metalness", Value::Null),
		("linewidth", Value::Null),
	])
}

fn item_record(kind: &str, name: &str, world: &M4, geometry: Value, material: Value, order: f64) -> Value {
	Value::obj(vec![
		("kind", Value::str(kind)),
		("name", Value::str(name)),
		("layers", Value::Num(GIZMO_MASK as f64)),
		("owner", Value::Obj(Vec::new())),
		("world", num_arr(world)),
		("geometry", geometry),
		("materials", Value::Arr(vec![material])),
		("castShadow", Value::Bool(false)),
		("receiveShadow", Value::Bool(false)),
		("renderOrder", Value::Num(order)),
		("instances", Value::Null),
	])
}

/// The same skinned triangles for motion trails and the Pose key bar.
pub fn skin_mesh(mesh: &SkinMesh, skinning: &[M4]) -> f::Mesh {
	let positions: Vec<f::Vec3> = mesh
		.position
		.iter()
		.zip(&mesh.bone)
		.map(|(p, &b)| {
			let m = skinning.get(b as usize).unwrap_or(&t::IDENTITY);
			let q = t::apply_m4([p[0] as f64, p[1] as f64, p[2] as f64], m);
			[q[0] as f32, q[1] as f32, q[2] as f32]
		})
		.collect();
	// each triangle's own normal (the skin keeps none; three's matcap reads the view normal)
	let normals: Vec<f::Vec3> = positions
		.chunks(3)
		.flat_map(|tri| {
			let n = if tri.len() == 3 {
				let (a, b, c) = (tri[0], tri[1], tri[2]);
				let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
				let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
				let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
				if l > 0.0 { [n[0] / l, n[1] / l, n[2] / l] } else { [0.0, 1.0, 0.0] }
			} else {
				[0.0, 1.0, 0.0]
			};
			std::iter::repeat_n(n, tri.len())
		})
		.collect();
	f::Mesh { positions, normals, topology: Some(f::Topology::Triangles), ..Default::default() }
}

pub fn pose_material(color: f::Rgb, opacity: f32) -> f::Material {
	f::Material::Basic { base: base(opacity, false, None), color, map: None }
}

fn base(opacity: f32, depth_write: bool, polygon_offset: Option<(f32, f32)>) -> f::MaterialBase {
	f::MaterialBase {
		opacity,
		transparent: true,
		side: f::Side::Front,
		blend: f::Blend::Normal,
		depth_test: true,
		depth_write,
		alpha_test: 0.0,
		vertex_colors: false,
		polygon_offset,
		tone_mapped: false,
		fog: false,
	}
}

/// One carried record's drawn meshes (`propSources`): each its mesh, its geometry's record and its matrix relative to
/// the record's own frame.
pub struct PropSource {
	pub id: String,
	pub meshes: Vec<(f::Mesh, Value, M4)>,
}

/// What the props of a ghost set read: the carried records' meshes, the authored records and the tracks the slots
/// place them by (`propTake`: `{ frameCount, objectTracks }`).
pub struct Props {
	pub sources: Vec<PropSource>,
	pub objects: Vec<Value>,
	pub tracks: Vec<(String, crate::scene::object_travel::Track)>,
	pub frame_count: f64,
}

/// ghost-set.js `rideIds(objects, take)` of a compiled take.
pub fn ride_ids_of(objects: &[Value], take: &Take) -> Vec<String> {
	let moved = Value::Obj(take.objects.iter().filter(|(_, tr)| tr.pos.is_some()).map(|(id, _)| (id.clone(), Value::obj(vec![("pos", Value::Bool(true))]))).collect());
	ghost_set::ride_ids(objects, &Value::obj(vec![("objects", moved)])).iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

/// ghost-set.js `propSources(scene, ids)` over the document's draw: per record, in the order the scene's traverse
/// meets them, its visible meshes on layer 0 (not instanced, with positions) whose nearest record is it, relative to
/// the record's world now (`now`: the record's matrix the props draw it at).
pub fn prop_sources(draw: &crate::scene::SceneDraw, ids: &[String], now: &dyn Fn(&str) -> Option<M4>) -> Vec<PropSource> {
	let mut out: Vec<PropSource> = Vec::new();
	for (i, info) in draw.info.iter().enumerate() {
		let Some(id) = info.owner.get("sceneObjectId").and_then(Value::as_str) else { continue };
		let item = &draw.list.items[i];
		let mesh = &draw.list.meshes[item.mesh.0 as usize];
		if !ids.iter().any(|w| w == id) || info.kind != "Mesh" || info.layers & 1 == 0 || mesh.positions.is_empty() {
			continue;
		}
		let Some(group) = now(id) else { continue };
		let mesh = mesh.clone();
		let rel = t::mul(&t::invert(&group), &info.world);
		match out.iter_mut().find(|p| p.id == id) {
			Some(p) => p.meshes.push((mesh, info.geometry.clone(), rel)),
			None => out.push(PropSource { id: id.to_string(), meshes: vec![(mesh, info.geometry.clone(), rel)] }),
		}
	}
	out
}

/// Draws `slots` of the rig of `subject` posed from `take`: each slot's skinned meshes with their depth twins, then
/// each slot's copies of the carried records, in the order three.js traverses the ghost set (the body group's slot
/// rigs, then the props group's slot groups).
pub fn draw_slots(subject: &Subject, take: &Take, slots: &[ShownSlot], props: Option<&Props>) -> Drawn {
	let mut out = Drawn::default();
	let Some(skin) = skin_of(&subject.model, &subject.look) else { return out };
	let model_world = t::mul(&subject.group_world, &subject.root);
	// the depth-only twin material: MeshBasicMaterial colorWrite false, polygonOffset 1, 1 (shared by every slot)
	out.fragment.materials.push(f::Material::Basic { base: base(0.0, true, Some((1.0, 1.0))), color: [1.0; 3], map: None });
	let twin = f::MaterialId(0);
	let mut colours = Vec::new();
	for slot in slots {
		let Some(mut rig) = build_rig_model(&subject.model) else { continue };
		apply_take_frame(&mut rig, take, slot.f);
		let worlds = rig.worlds(&model_world);
		out.bones.push(rig.order.iter().map(|&b| worlds[b]).collect());
		let hex = t::hex_string(slot.color);
		out.fragment.materials.push(f::Material::Program {
			base: base(slot.opacity as f32, false, None),
			program: MATCAP_PROGRAM.into(),
			uniforms: vec![("diffuse".into(), f::Param::Vec3([slot.color[0] as f32, slot.color[1] as f32, slot.color[2] as f32])), ("opacity".into(), f::Param::Float(slot.opacity as f32))],
		});
		let colour = f::MaterialId((out.fragment.materials.len() - 1) as u32);
		colours.push((colour, hex.clone()));
		// each bone's skinning matrix (bone world x bind inverse)
		let skinning: Vec<M4> = worlds.iter().zip(&skin.inverses).map(|(w, inv)| t::mul(w, inv)).collect();
		for mesh in &skin.meshes {
			out.fragment.meshes.push(skin_mesh(mesh, &skinning));
			let id = f::MeshId((out.fragment.meshes.len() - 1) as u32);
			let summary = skin_summary(mesh);
			for (material, order, record) in [
				(colour, slot.order + 1.0, item_record("SkinnedMesh", &mesh.name, &model_world, summary.clone(), material_record("MeshMatcapMaterial", &hex, slot.opacity, false), slot.order + 1.0)),
				(twin, slot.order, item_record("SkinnedMesh", "", &model_world, summary, material_record("MeshBasicMaterial", "ffffff", 1.0, true), slot.order)),
			] {
				out.fragment.items.push(f::Item {
					mesh: id,
					transform: t::IDENTITY.map(|v| v as f32),
					materials: vec![material],
					pick: f::PickId(0),
					pick_sub: 0,
					visible: true,
					cast_shadow: false,
					receive_shadow: false,
					outline: false,
					render_order: order as i32,
					layer: f::Layer::ViewOnly,
				});
				out.records.push(record);
			}
		}
	}
	// the props group: per slot its records' groups (each mesh, then its twin)
	if let Some(props) = props {
		let tracks = crate::scene::object_travel::Tracks(&props.tracks);
		for (slot, (colour, hex)) in slots.iter().zip(&colours) {
			for src in &props.sources {
				let shown = crate::scene::object_travel::track_shown(&src.id, slot.f, &tracks, Some(&props.objects));
				let Some(world) = shown.then(|| crate::scene::object_travel::scene_object_travel_matrix_at(&props.objects, &src.id, slot.f, &tracks, props.frame_count)).flatten() else { continue };
				for (mesh, summary, rel) in &src.meshes {
					out.fragment.meshes.push(mesh.clone());
					let id = f::MeshId((out.fragment.meshes.len() - 1) as u32);
					let w = t::mul(&world, rel);
					for (material, order, record) in [
						(*colour, slot.order + 1.0, item_record("Mesh", "", &w, summary.clone(), material_record("MeshMatcapMaterial", hex, slot.opacity, false), slot.order + 1.0)),
						(twin, slot.order, item_record("Mesh", "", &w, summary.clone(), material_record("MeshBasicMaterial", "ffffff", 1.0, true), slot.order)),
					] {
						out.fragment.items.push(f::Item {
							mesh: id,
							transform: w.map(|v| v as f32),
							materials: vec![material],
							pick: f::PickId(0),
							pick_sub: 0,
							visible: true,
							cast_shadow: false,
							receive_shadow: false,
							outline: false,
							render_order: order as i32,
							layer: f::Layer::ViewOnly,
						});
						out.records.push(record);
					}
				}
			}
		}
	}
	out
}

/// ViewGhosts for one frame: the entries of the ghost setting around the playhead (`ghostFrames` over the take's
/// frames; `takeKeyFrames` in mode keys) and the slots' looks (`GhostSet.update`). Answers the entries and the slots
/// shown (none when the setting is off or there is no take).
pub fn view_ghost_slots(settings: &GhostSettings, frame: f64, take: &Take, take_value: &Value, slots: &mut Vec<Slot>, take_token: u64) -> (Vec<GhostEntry>, Vec<ShownSlot>) {
	if settings.mode == "off" {
		return (Vec::new(), Vec::new());
	}
	// takeKeyFrames of a spec that uses skills is not ported (view_ghosts.rs): no key frames then
	let keys = if settings.mode == "keys" { take_key_frames(take_value).unwrap_or_default() } else { Vec::new() };
	let entries = ghost_frames(frame, take.frame_count as f64 - 1.0, &settings.mode, settings.count, settings.step, &keys);
	let looks = ghost_set::update_slots(slots, &entries, Some(take_token), None, true, settings.count);
	let shown = looks.iter().filter(|l| l.visible).map(|l| ShownSlot { f: l.f, color: l.color, opacity: l.opacity, order: l.order }).collect();
	(entries, shown)
}
