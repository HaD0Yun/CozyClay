//! verify_result's closeup drawn by the kernel (PORT-r-close.md, lane r-close).
//!
//! The JS original is studio-closeup.js's `within` pass over the hidden three.js picture rig (stage-capture.jsx
//! `renderView` with a `within` view): the drawn box of the target records (`drawnBox`), then one read-back per camera
//! with every other record's drawn node and every figure's hidden (`ownerOf`), and a plain grey stand-in (`standIn`)
//! at a spot beside the box (hidden in the top view). Here:
//!
//! - `close_still`: a still (capture.rs `still_of`: the page's document at a frame through a camera, at the output's
//!   size and look) whose list draws the records `only` names alone of the document's records and no figure (the
//!   given camera's staging, tool_picture.rs `stage`), with the stand-in added (`add_stand_in`).
//! - `drawn_box`: studio-closeup.js `drawnBox`, the world box of the visible drawn nodes on layer 0 owned by some
//!   records, each node's geometry box turned by its world matrix as three's `Box3.applyMatrix4` turns it.
//!
//! The page module's entry points (`close_draw`, `close_box`, `close_last`) take a document opened for export
//! (export.rs `export_open`) and draw on the export's WebGPU device.
use crate::capture::{still_list, still_of, Still};
use crate::list::Report;
use crate::picture::{view_doc, Refused, View};
use crate::tool_picture::Given;
use cc_doc::json::Value;
use cc_gpu::frame::{Blend, DrawList, Item, Layer, Material, MaterialBase, MaterialId, MeshId, PickId, Side, Topology};
use cc_view::scene::three_geometry::{capsule_geometry, sphere_geometry, Geometry};
use cc_view::scene::three_object::color_hex;
use cc_view::scene::{EditorShow, SceneDraw};
use cc_view::types::{Setup, ViewCams};

/// The word a closeup's record carries (`close_last`, the page's QA hook `__cozyclayKernelClose`): only this file
/// writes it.
pub const SIGN: &str = "kernel-closeup-cc-gpu";

type V3 = [f64; 3];

/// studio-closeup.js `standIn`: drawn 1.8 m tall, then scaled to the asked height.
const STAND_IN_DRAWN: f64 = 1.8;
/// Its material: MeshStandardMaterial({ color: 0x8c919b, roughness: 0.9 }).
const STAND_IN_COLOR: u32 = 0x8c919b;
const STAND_IN_ROUGHNESS: f32 = 0.9;

/// The closeup's stand-in in a still: `height` m tall, its feet at `at`, drawn when `shown`.
#[derive(Debug, Clone, PartialEq)]
pub struct StandIn {
	pub height: f64,
	pub at: V3,
	pub shown: bool,
}

fn ids_of(v: Option<&Value>) -> Option<Vec<String>> {
	v.filter(|v| !v.is_null()).and_then(Value::as_arr).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
}

/// The stand-in a request names: `standIn: { height, at: [x, y, z], shown? }`.
pub fn stand_in_of(request: &Value) -> Option<StandIn> {
	let s = request.get("standIn").filter(|s| !s.is_null())?;
	let height = s.get("height").and_then(Value::as_f64).filter(|h| h.is_finite() && *h > 0.0)?;
	let at = s.get("at").and_then(Value::as_arr).filter(|a| a.len() == 3)?;
	let at = [at[0].as_f64()?, at[1].as_f64()?, at[2].as_f64()?];
	Some(StandIn { height, at, shown: s.get("shown").and_then(Value::as_bool).unwrap_or(true) })
}

/// studio-closeup.js `standIn` into a draw list: four limb capsules and a body capsule (CapsuleGeometry(r, length, 4,
/// 12)) and a head (SphereGeometry(0.11, 16, 12)) sharing one standard material, children of a group at `at` scaled by
/// height / 1.8. A three.js mesh casts and receives no shadow unless told; the stand-in is not told. It owns no record
/// (pick 0), so the closeup's staging never hides it. Answers how many meshes it added (none when not shown: the top
/// view's `figure.group.visible = false`).
pub fn add_stand_in(list: &mut DrawList, s: &StandIn) -> usize {
	if !s.shown {
		return 0;
	}
	let c = color_hex(STAND_IN_COLOR);
	let base = MaterialBase { opacity: 1.0, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: true };
	list.materials.push(Material::Standard { base, color: [c[0] as f32, c[1] as f32, c[2] as f32], roughness: STAND_IN_ROUGHNESS, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, normal_map: None, roughness_map: None, env_map_intensity: 1.0 });
	let material = MaterialId((list.materials.len() - 1) as u32);
	let k = s.height / STAND_IN_DRAWN;
	let mut parts: Vec<(Geometry, V3)> = Vec::new();
	for side in [-1.0, 1.0] {
		parts.push((capsule_geometry(0.075, 0.74, 4, 12), [side * 0.1, 0.445, 0.0]));
		parts.push((capsule_geometry(0.05, 0.56, 4, 12), [side * 0.235, 1.12, 0.0]));
	}
	parts.push((capsule_geometry(0.17, 0.42, 4, 12), [0.0, 1.24, 0.0]));
	parts.push((sphere_geometry(0.11, 16, 12), [0.0, STAND_IN_DRAWN - 0.11, 0.0]));
	let added = parts.len();
	for (g, p) in parts {
		list.meshes.push(g.mesh(Topology::Triangles));
		let mesh = MeshId((list.meshes.len() - 1) as u32);
		// the group's matrix (position `at`, scale k) times the child's (position p), column-major
		let t = [s.at[0] + k * p[0], s.at[1] + k * p[1], s.at[2] + k * p[2]];
		let transform = [k as f32, 0.0, 0.0, 0.0, 0.0, k as f32, 0.0, 0.0, 0.0, 0.0, k as f32, 0.0, t[0] as f32, t[1] as f32, t[2] as f32, 1.0];
		list.items.push(Item { mesh, transform, materials: vec![material], pick: PickId(0), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: true, render_order: 0, layer: Layer::Both });
	}
	added
}

/// A closeup pane as the page asks it: capture.rs `still_of` (`frame`, `width`, `height`, `toon`, `camera: { position,
/// quaternion, fov, near, far }`) with `only` (the target records and their parts: the still is then a given camera
/// whose list tool_picture.rs `stage` stages, so no figure is drawn) and `standIn`. Answers the still, its list, the
/// binding's report, the cards lettered and the stand-in's meshes.
pub fn close_still(doc: &Value, request: &Value) -> Result<(Still, DrawList, Report, usize, usize), Refused> {
	let mut still = still_of(doc, request)?;
	if let Some(only) = ids_of(request.get("only")) {
		let cam = &still.cam;
		still.picture.view = View::Camera(Given { eye: cam.position, quaternion: cam.quaternion, fov_deg: cam.fov.unwrap_or(50.0), near: Some(cam.near), far: Some(cam.far), fade: Vec::new(), only: Some(only) });
	}
	let (mut list, report, lettered, _) = still_list(doc, &still)?;
	let stood = stand_in_of(request).map(|s| add_stand_in(&mut list, &s)).unwrap_or(0);
	Ok((still, list, report, lettered, stood))
}

/// The record of a drawn closeup pane (`close_last`).
pub fn close_record(still: &Still, report: &Report, lettered: usize, stood: usize) -> Value {
	let mut out = crate::capture::record(still, report, lettered, 0, 4);
	if let Value::Obj(fields) = &mut out {
		for (k, v) in fields.iter_mut() {
			if k == "sign" {
				*v = Value::str(SIGN);
			}
			if k == "camera" {
				if let Value::Obj(c) = v {
					c.push(("near".into(), Value::Num(still.cam.near)));
					c.push(("far".into(), Value::Num(still.cam.far)));
				}
			}
		}
		let only = match &still.picture.view {
			View::Camera(g) => g.only.as_ref().map(|o| Value::Arr(o.iter().map(|s| Value::str(s)).collect())).unwrap_or(Value::Null),
			_ => Value::Null,
		};
		fields.push(("only".into(), only));
		fields.push(("standIn".into(), Value::Num(stood as f64)));
	}
	out
}

/// cc-view's draw of the document at a frame (what the export's list is made from), through `still`'s camera.
pub fn scene_draw(doc: &Value, still: &Still) -> Result<SceneDraw, Refused> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| Refused::Invalid("the document has no scene".into()))?;
	let (w, h) = (still.picture.width as f64, still.picture.height as f64);
	let setup = Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32 };
	let cams = ViewCams { editor: still.cam.clone(), shot: still.cam.clone(), look_through_shot: true };
	Ok(cc_view::scene::draw_at(&vdoc, still.picture.frame, &cams, &setup, &EditorShow::default()))
}

/// studio-closeup.js `ownerOf`: a node's scene object id, else "character" for a figure's node.
fn staged_owner(owner: &Value) -> Option<&str> {
	owner.get("sceneObjectId").and_then(Value::as_str).or_else(|| owner.get("characterPick").map(|_| "character"))
}

/// studio-closeup.js `drawnBox`: the world box (`{ min: [x, y, z], max }`) of the visible drawn nodes on layer 0 owned
/// by `keep`: each node's geometry box (of its positions, `computeBoundingBox`) turned by its world matrix as three's
/// `Box3.applyMatrix4` turns it (its eight corners, each with the perspective divide); null when none is drawn.
pub fn drawn_box(draw: &SceneDraw, keep: &[String]) -> Value {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for (item, info) in draw.list.items.iter().zip(&draw.info) {
		if !item.visible || info.layers & 1 == 0 || !staged_owner(&info.owner).is_some_and(|o| keep.iter().any(|k| k == o)) {
			continue;
		}
		let Some(mesh) = draw.list.meshes.get(item.mesh.0 as usize) else { continue };
		if mesh.positions.is_empty() {
			continue;
		}
		let (mut a, mut b) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		for p in &mesh.positions {
			for k in 0..3 {
				a[k] = a[k].min(p[k] as f64);
				b[k] = b[k].max(p[k] as f64);
			}
		}
		let m = &info.world;
		for i in 0..8 {
			let c = [if i & 4 != 0 { b[0] } else { a[0] }, if i & 2 != 0 { b[1] } else { a[1] }, if i & 1 != 0 { b[2] } else { a[2] }];
			let w = 1.0 / (m[3] * c[0] + m[7] * c[1] + m[11] * c[2] + m[15]);
			let q = [(m[0] * c[0] + m[4] * c[1] + m[8] * c[2] + m[12]) * w, (m[1] * c[0] + m[5] * c[1] + m[9] * c[2] + m[13]) * w, (m[2] * c[0] + m[6] * c[1] + m[10] * c[2] + m[14]) * w];
			for k in 0..3 {
				lo[k] = lo[k].min(q[k]);
				hi[k] = hi[k].max(q[k]);
			}
		}
	}
	if !lo[0].is_finite() {
		return Value::Null;
	}
	let arr = |v: V3| Value::Arr(v.iter().map(|x| Value::Num(*x)).collect());
	Value::obj(vec![("min", arr(lo)), ("max", arr(hi))])
}

/// The drawn box a request names: `{ frame, ids }` (the document drawn at the frame through the timeline's camera,
/// which moves no record).
pub fn drawn_box_request(doc: &Value, request: &Value) -> Result<Value, Refused> {
	let mut ask = request.clone();
	if let Value::Obj(fields) = &mut ask {
		fields.retain(|(k, _)| k != "camera" && k != "view");
		fields.push(("view".into(), Value::str("timeline")));
		fields.push(("width".into(), Value::Num(420.0)));
		fields.push(("height".into(), Value::Num(480.0)));
	}
	let still = still_of(doc, &ask)?;
	let draw = scene_draw(doc, &still)?;
	Ok(drawn_box(&draw, &ids_of(request.get("ids")).unwrap_or_default()))
}

#[cfg(target_arch = "wasm32")]
pub mod page {
	use super::*;
	use crate::export::page::{Mapped, DOCS, RENDERER};
	use cc_doc::json;
	use cc_gpu::frame::Target;
	use std::cell::RefCell;
	use std::rc::Rc;
	use wasm_bindgen::prelude::*;

	thread_local! {
		static LAST: RefCell<Value> = const { RefCell::new(Value::Null) };
	}

	fn err(e: impl Into<String>) -> JsValue {
		JsValue::from_str(&e.into())
	}

	fn with_doc<T>(handle: u32, f: impl FnOnce(&Value) -> Result<T, String>) -> Result<T, JsValue> {
		DOCS.with(|d| {
			let d = d.borrow();
			let doc = d.get(handle as usize).and_then(Option::as_ref).ok_or_else(|| format!("no document open for export under {handle}"))?;
			f(doc)
		})
		.map_err(err)
	}

	/// One closeup pane of the document `handle` (an `export_open` handle) as the request names it (`close_still`,
	/// JSON text): RGBA bytes in GL's row order (bottom row first), what the rig's read-back answered. The record is
	/// `close_last()`.
	#[wasm_bindgen]
	pub async fn close_draw(handle: u32, request: String) -> Result<Vec<u8>, JsValue> {
		let request = json::parse(&request).map_err(|e| err(format!("the closeup request is not JSON: {e:?}")))?;
		let (still, list, report, lettered, stood) = with_doc(handle, |doc| close_still(doc, &request).map_err(|e| e.message().to_string()))?;
		let (width, height) = (still.picture.width, still.picture.height);
		let (texture, device, queue) = RENDERER
			.with(|r| -> Result<_, String> {
				let mut r = r.borrow_mut();
				let renderer = r.as_mut().ok_or("the export's WebGPU device is not started (export_start)")?;
				let tex = renderer.color_texture(&list, Target { width, height }).map_err(|e| e.0)?;
				Ok((tex, renderer.gpu.device.clone(), renderer.gpu.queue.clone()))
			})
			.map_err(err)?;
		let row = width * 4;
		let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
		let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("closeup read-back"), size: (padded * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
		let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
		enc.copy_texture_to_buffer(
			texture.as_image_copy(),
			wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(height) } },
			wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
		);
		queue.submit([enc.finish()]);
		let state: Rc<RefCell<(Option<Result<(), wgpu::BufferAsyncError>>, Option<std::task::Waker>)>> = Rc::new(RefCell::new((None, None)));
		let tell = state.clone();
		buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
			let mut s = tell.borrow_mut();
			s.0 = Some(r);
			if let Some(w) = s.1.take() {
				w.wake();
			}
		});
		Mapped { state }.await.map_err(|e| err(format!("the closeup's read-back failed: {e}")))?;
		let mut bytes = Vec::with_capacity((row * height) as usize);
		{
			let data = buf.slice(..).get_mapped_range().map_err(|e| err(format!("{e:?}")))?;
			for y in 0..height {
				let s = (y * padded) as usize;
				bytes.extend_from_slice(&data[s..s + row as usize]);
			}
		}
		buf.unmap();
		// the browser frees a GPU object when it is destroyed or collected, not when wgpu drops it (capture.rs)
		buf.destroy();
		texture.destroy();
		LAST.with(|l| *l.borrow_mut() = close_record(&still, &report, lettered, stood));
		Ok(bytes)
	}

	/// studio-closeup.js `drawnBox` of the document `handle` (`drawn_box_request`, JSON text in and out: `{ min, max }`
	/// or null).
	#[wasm_bindgen]
	pub fn close_box(handle: u32, request: String) -> Result<String, JsValue> {
		let request = json::parse(&request).map_err(|e| err(format!("the closeup box request is not JSON: {e:?}")))?;
		with_doc(handle, |doc| drawn_box_request(doc, &request).map(|v| v.to_json()).map_err(|e| e.message().to_string()))
	}

	/// The last closeup pane's record (JSON text): sign, frame, size, camera with its planes, the records drawn alone,
	/// the stand-in's meshes, the binding's report.
	#[wasm_bindgen]
	pub fn close_last() -> String {
		LAST.with(|l| l.borrow().to_json())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_stand_in_is_six_meshes_scaled_to_its_height() {
		let mut list = crate::export::thumb_list(&[], false);
		let before = list.items.len();
		assert_eq!(add_stand_in(&mut list, &StandIn { height: 0.9, at: [1.0, 0.0, 2.0], shown: true }), 6);
		assert_eq!(list.items.len(), before + 6);
		// the head: scaled by 0.5, its centre at 0.5 * 1.69 above the feet
		let head = &list.items[before + 5].transform;
		assert!((head[0] - 0.5).abs() < 1e-6 && (head[13] - 0.845).abs() < 1e-6 && (head[12] - 1.0).abs() < 1e-6 && (head[14] - 2.0).abs() < 1e-6);
		assert!(list.items[before..].iter().all(|i| !i.cast_shadow && !i.receive_shadow && i.pick == PickId(0)));
		assert_eq!(add_stand_in(&mut list, &StandIn { height: 1.8, at: [0.0; 3], shown: false }), 0);
		assert_eq!(list.items.len(), before + 6);
	}

	#[test]
	fn a_stand_in_is_read_from_a_request() {
		let r = cc_doc::json::parse(r#"{"standIn":{"height":1.7,"at":[1,0,-2],"shown":false}}"#).unwrap();
		assert_eq!(stand_in_of(&r), Some(StandIn { height: 1.7, at: [1.0, 0.0, -2.0], shown: false }));
		assert_eq!(stand_in_of(&cc_doc::json::parse(r#"{"standIn":null}"#).unwrap()), None);
	}
}
