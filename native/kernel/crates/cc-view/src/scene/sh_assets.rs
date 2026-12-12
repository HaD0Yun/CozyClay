//! Lane sh-assets: the scene objects that show a stored file. Ports `src/imported-mesh.jsx` (`ImportedMesh`,
//! `instantiateMesh`), `src/mesh-graph-clone.js` (each instance its own materials), props.jsx `Cutout` (the picture
//! card) and the page's two session caches (`src/scene-mesh-cache.js`, `src/scene-asset-cache.js`) as the kernel holds
//! them: an asset id's bytes are read once (cc-shape `sh_assets`: glTF binary and OBJ) and every record that names
//! the id draws them; a picture arrives as decoded RGBA rows (the browser decodes PNG, JPEG, WebP and GIF bytes, as
//! `createImageBitmap` does for the JS cache). Until an asset is here (or when it never comes) a model draws as its
//! grey placeholder box and a card as a blank grey card, as the JS does.
//!
//! The picture rows follow three's upload: a card's bitmap is decoded flipped (`imageOrientation: "flipY"`) and drawn
//! with `flipY` false, a model's texture is drawn with `flipY` false; cc-gpu's rows run top to bottom with GL's last
//! row first (cc_gpu::frame::Texture).

use super::js::{nullish, num_or, to_number};
use super::three_geometry::{box_geometry, plane_geometry, Geometry};
use super::three_object::{Graph, Mat, Node};
use cc_doc::json::Value;
use cc_gpu::frame::{Filter, Texture, Wrap};
use cc_shape::sh_assets::{self as model, Kind, Model};
use std::cell::RefCell;
use std::collections::HashMap;
#[cfg(target_arch = "wasm32")]
pub(super) use std::rc::Rc as Shared;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use std::sync::Arc as Shared;

#[cfg(not(target_arch = "wasm32"))]
mod snapshot;
#[cfg(not(target_arch = "wasm32"))]
pub use snapshot::{missing_asset, Snapshot};

/// The program names the binder (crate cc-viewport) turns into cc-gpu materials.
pub const MESH_PROGRAM: &str = "src/imported-mesh.jsx#ImportedMesh";
pub const CUTOUT_PROGRAM: &str = "src/props.jsx#Cutout";

/// imported-mesh.jsx MISSING_MESH and props.jsx MISSING_CUTOUT: blockout grey.
const MISSING: &str = "#c2c6c8";

/// The mark a model's item carries when its file's loader set `geometry.boundingBox` (see `geometry_summary`).
const LOADER_BOX: &str = "loaderBoundingBox";
/// The mark a skinned model item carries: the sum of its stored (not skinned) positions.
const STORED_SUM: &str = "storedPositionSum";

/// page.js `geo(g)` reads `g.boundingBox` when it is set and computes it only when it is not: an item of a model whose
/// loader set it reports that box (a morphed mesh's widened box, a skinned mesh's stored one), every other item the
/// box of its vertices as `summary` computed it. A skinned item's position sum is of its stored positions (three skins
/// in the shader; the attribute page.js sums is the stored one).
pub fn geometry_summary(node: &Node, mut summary: Value) -> Value {
	for (mark, field) in [(LOADER_BOX, "box"), (STORED_SUM, "sum")] {
		if let (Some((_, v)), Value::Obj(fields)) = (node.user.iter().find(|(k, _)| k == mark), &mut summary) {
			if let Some(slot) = fields.iter_mut().find(|(k, _)| k == field) {
				slot.1 = v.clone();
			}
		}
	}
	summary
}

/// What the kernel holds for an asset id.
#[derive(Clone)]
enum Held {
	/// A model and, per glTF texture, the slot of its picture once the picture's texels came.
	Model { model: Shared<Model>, textures: Vec<Option<usize>> },
	/// A picture (a card's), in its slot.
	Picture(usize),
	/// The bytes did not read (the JS cache's `failed`): drawn as when the file is gone.
	Failed(String),
}

thread_local! {
	static HELD: RefCell<HashMap<String, Held>> = RefCell::new(HashMap::new());
	static SLOTS: RefCell<Vec<Option<Shared<Texture>>>> = const { RefCell::new(Vec::new()) };
	/// What the draws did since the last report (for the page's QA hook): models drawn, placeholders, cards with and
	/// without their picture.
	static DRAWN: RefCell<[u32; 4]> = const { RefCell::new([0; 4]) };
}

fn slot(t: Texture) -> usize {
	SLOTS.with(|s| {
		let mut s = s.borrow_mut();
		s.push(Some(Shared::new(t)));
		s.len() - 1
	})
}

fn free(slot: usize) {
	SLOTS.with(|s| {
		if let Some(x) = s.borrow_mut().get_mut(slot) {
			*x = None;
		}
	});
}

/// The texture in a slot (the binder adds it to a draw list).
pub fn texture(slot: usize) -> Option<Shared<Texture>> {
	SLOTS.with(|s| s.borrow().get(slot).cloned().flatten())
}

/// Forgets an id (`evictMeshScene`, `evictAssetTexture`): its records draw as missing until it is given again.
pub fn forget(id: &str) {
	if let Some(h) = HELD.with(|h| h.borrow_mut().remove(id)) {
		match h {
			Held::Model { textures, .. } => textures.into_iter().flatten().for_each(free),
			Held::Picture(s) => free(s),
			Held::Failed(_) => {}
		}
	}
}

/// `loadMeshScene(id)` with the record in hand: the model file's bytes read once. Answers the pictures inside the
/// file the caller should decode (`{ images: [{ index, mime }] }`), or why the file did not read (the records then draw
/// their placeholder box).
pub fn put_model(id: &str, kind: &str, bytes: &[u8]) -> Result<Value, String> {
	forget(id);
	match model::load(kind, bytes) {
		Ok(m) => {
			let images: Vec<Value> = m.images.iter().enumerate().filter(|(i, _)| m.textures.iter().any(|t| t.image == *i)).map(|(i, im)| Value::obj(vec![("index", Value::Num(i as f64)), ("mime", Value::str(im.mime.clone()))])).collect();
			let n = m.textures.len();
			HELD.with(|h| h.borrow_mut().insert(id.to_string(), Held::Model { model: Shared::new(m), textures: vec![None; n] }));
			Ok(Value::obj(vec![("images", Value::Arr(images))]))
		}
		Err(e) => {
			HELD.with(|h| h.borrow_mut().insert(id.to_string(), Held::Failed(e.clone())));
			Err(e)
		}
	}
}

pub(super) fn loaded_model(id: &str) -> Option<Shared<Model>> {
	HELD.with(|held| match held.borrow().get(id) {
		Some(Held::Model { model, .. }) => Some(model.clone()),
		_ => None,
	})
}

/// The bytes of picture `index` inside model `id` (for the caller to decode).
pub fn model_image(id: &str, index: usize) -> Option<Vec<u8>> {
	HELD.with(|h| match h.borrow().get(id) {
		Some(Held::Model { model, .. }) => model.images.get(index).map(|i| i.bytes.clone()),
		_ => None,
	})
}

/// Rows top first as decoded, reversed (GL's row 0 is the decoded top row when `flipY` is false).
fn flipped(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
	let row = width as usize * 4;
	let mut out = Vec::with_capacity(rgba.len());
	for y in (0..height as usize).rev() {
		out.extend_from_slice(&rgba[y * row..(y + 1) * row]);
	}
	out
}

/// The decoded picture `index` of model `id` (RGBA rows, top first): every glTF texture showing it gets its texture
/// (sRGB, its sampler's wrap and filters, `flipY` false).
pub fn put_model_texels(id: &str, index: usize, width: u32, height: u32, rgba: &[u8]) -> bool {
	if rgba.len() != (width * height * 4) as usize || width == 0 || height == 0 {
		return false;
	}
	HELD.with(|h| {
		let mut h = h.borrow_mut();
		let Some(Held::Model { model, textures }) = h.get_mut(id) else { return false };
		let rows = flipped(width, height, rgba);
		for (t, def) in model.textures.iter().enumerate() {
			if def.image != index {
				continue;
			}
			let wrap = |w: u32| match w {
				1001 => Wrap::Clamp,
				1002 => Wrap::Mirror,
				_ => Wrap::Repeat,
			};
			let filter = if def.mag_filter == 1003 { Filter::Nearest } else if matches!(def.min_filter, 1004 | 1005 | 1007 | 1008) { Filter::Mipmap } else { Filter::Linear };
			if let Some(old) = textures[t].take() {
				free(old);
			}
			let (repeat, offset) = ([def.repeat[0] as f32, def.repeat[1] as f32], [def.offset[0] as f32, def.offset[1] as f32]);
			textures[t] = Some(slot(Texture { width, height, rgba: rows.clone(), srgb: true, wrap: [wrap(def.wrap_s), wrap(def.wrap_t)], filter, repeat, offset, rotation: 0.0 }));
		}
		true
	})
}

/// `rememberAsset` / `loadAssetTexture` for a card's picture: the decoded rows (top first). The JS decodes the
/// bitmap flipped and draws it with `flipY` false, so GL's row 0 is the picture's bottom row: the rows as decoded are
/// cc-gpu's rows. sRGB, mipmaps (three's LinearMipmapLinearFilter), clamped at the edges.
pub fn put_picture(id: &str, width: u32, height: u32, rgba: &[u8]) -> bool {
	if rgba.len() != (width * height * 4) as usize || width == 0 || height == 0 {
		return false;
	}
	forget(id);
	let s = slot(Texture { width, height, rgba: rgba.to_vec(), srgb: true, wrap: [Wrap::Clamp, Wrap::Clamp], filter: Filter::Mipmap, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 });
	HELD.with(|h| h.borrow_mut().insert(id.to_string(), Held::Picture(s)));
	true
}

/// What the kernel holds and what the draws did since the last call: `{ models, pictures, failed: {id: why},
/// drawn: { models, placeholders, cards, blankCards } }`.
pub fn report() -> Value {
	let drawn = DRAWN.with(|d| std::mem::take(&mut *d.borrow_mut()));
	HELD.with(|h| {
		let h = h.borrow();
		let mut ids: Vec<&String> = h.keys().collect();
		ids.sort();
		let count = |f: &dyn Fn(&Held) -> bool| h.values().filter(|x| f(x)).count() as f64;
		Value::obj(vec![
			("models", Value::Num(count(&|x| matches!(x, Held::Model { .. })))),
			("pictures", Value::Num(count(&|x| matches!(x, Held::Picture(_))))),
			("failed", Value::Obj(ids.iter().filter_map(|id| match &h[*id] { Held::Failed(e) => Some(((*id).clone(), Value::str(e.clone()))), _ => None }).collect())),
			("drawn", Value::obj(vec![("models", Value::Num(drawn[0] as f64)), ("placeholders", Value::Num(drawn[1] as f64)), ("cards", Value::Num(drawn[2] as f64)), ("blankCards", Value::Num(drawn[3] as f64))])),
		])
	})
}

fn drawn(k: usize) {
	DRAWN.with(|d| d.borrow_mut()[k] += 1);
}

fn standard(program: &str, params: Vec<(&str, Value)>) -> Mat {
	Mat::new("MeshStandardMaterial", program, params)
}

fn rgb(c: [f64; 3]) -> Value {
	Value::Arr(c.iter().map(|x| Value::Num(*x)).collect())
}

/// A file material as the instance's own copy (cloneMeshGraph), with the record's auto colour over its colour.
fn file_material(m: &model::Material, textures: &[Option<usize>], auto_color: Option<&Value>, missing_normals: bool) -> Mat {
	let color = match auto_color {
		Some(c) => c.clone(),
		None => rgb(m.color),
	};
	let mut params = vec![
		("color", color),
		("opacity", Value::Num(m.opacity)),
		("transparent", Value::Bool(m.transparent)),
		("depthWrite", Value::Bool(m.depth_write)),
		("alphaTest", Value::Num(m.alpha_test)),
		("side", Value::Num(if m.double_sided { 2.0 } else { 0.0 })),
		("roughness", Value::Num(m.roughness)),
		("metalness", Value::Num(m.metalness)),
		("emissive", rgb(m.emissive)),
		("emissiveIntensity", Value::Num(m.emissive_intensity)),
		("vertexColors", Value::Bool(m.vertex_colors)),
		("flatShading", Value::Bool(m.flat_shading || missing_normals)),
		("transmission", Value::Num(m.transmission)),
		("thickness", Value::Num(m.thickness)),
		("ior", Value::Num(m.ior)),
	];
	if let Some(s) = m.map.and_then(|t| textures.get(t).copied().flatten()) {
		params.push(("map", Value::Num(s as f64)));
	}
	Mat::new(m.kind, MESH_PROGRAM, params)
}

/// cc-shape's geometry as the scene graph's (three's BufferGeometry), the vertices a node draws with.
pub(super) fn geometry_of(m: &Model, i: usize, pose: Option<&[super::three_object::M4]>) -> Geometry {
	let g = m.nodes[i].geometry.as_ref().unwrap();
	let (positions, normals) = pose.map_or_else(|| m.drawn_vertices(i), |worlds| m.posed_vertices(i, worlds));
	let f3 = |v: &[[f64; 3]]| v.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect::<Vec<_>>();
	let extra: Vec<&'static str> = g.attributes.iter().copied().filter(|a| !matches!(*a, "position" | "normal" | "uv" | "color")).collect();
	Geometry {
		kind: "BufferGeometry",
		position: f3(&positions),
		normal: f3(&normals),
		uv: g.uvs.iter().map(|p| [p[0] as f32, p[1] as f32]).collect(),
		color: f3(&g.colors),
		extra,
		index: g.index.clone(),
		groups: g.groups.clone(),
		draw_range: (0, None),
		pending: None,
	}
}

/// JS `ImportedMesh`: the cached model cloned per record, fitted to `object.height` and stood on y = 0, clay or the
/// file's materials (auto colour over them), or the grey placeholder box while the file is not here.
pub fn imported_mesh(graph: &mut Graph, parent: usize, object: &Value) {
	let id = object.get("assetId").and_then(Value::as_str).unwrap_or("");
	let held = HELD.with(|h| match h.borrow().get(id) {
		Some(Held::Model { model, textures }) => Some((model.clone(), textures.clone())),
		_ => None,
	});
	let Some((m, textures)) = held else {
		drawn(1);
		let fp = object.get("footprint");
		let width = fp.and_then(|f| nullish(f.get("width"))).map_or(1.0, to_number);
		let depth = fp.and_then(|f| nullish(f.get("depth"))).map_or(1.0, to_number);
		let height = nullish(object.get("height")).map_or(1.0, to_number);
		let gid = graph.geometry(box_geometry(width, height, depth));
		let mat = standard(MESH_PROGRAM, vec![("color", Value::str(MISSING)), ("roughness", Value::Num(0.92)), ("metalness", Value::Num(0.0))]);
		graph.add(parent, Node::item("Mesh", gid, vec![mat]).at([0.0, height / 2.0, 0.0]).shadows(true, true));
		return;
	};
	drawn(0);
	let target = object.get("height").map_or(f64::NAN, to_number);
	let (position, quaternion, scale) = m.fit(target);
	let clay = object.get("clay").and_then(Value::as_bool) == Some(true);
	let clay_color = nullish(object.get("autoColor")).or(nullish(object.get("color"))).cloned().unwrap_or(Value::str("#c4b8a8"));
	let auto_color = nullish(object.get("autoColor"));
	let mut root = Node::group();
	root.name = m.nodes[0].name.clone();
	root.position = position;
	root.quaternion = quaternion;
	root.scale = scale;
	let root_id = graph.add(parent, root);
	let mut ids = vec![usize::MAX; m.nodes.len()];
	ids[0] = root_id;
	for i in m.traverse().into_iter().skip(1) {
		let n = &m.nodes[i];
		let at = ids[n.parent.unwrap_or(0)];
		let mut node = match (n.kind.draw_name(), &n.geometry) {
			(Some(kind), Some(geometry)) => {
				let gid = graph.geometry(geometry_of(&m, i, None));
				let mesh = matches!(n.kind, Kind::Mesh | Kind::SkinnedMesh);
				// A model with no vertex normals needs face normals, including when
				// clay replaces a loader's original flat-shaded material.
				let missing_normals = mesh && geometry.normals.is_empty();
				let mats: Vec<Mat> = n
					.materials
					.iter()
					.map(|fm| {
						if clay && mesh {
							standard(MESH_PROGRAM, vec![("color", clay_color.clone()), ("roughness", Value::Num(0.9)), ("metalness", Value::Num(0.0)), ("flatShading", Value::Bool(missing_normals))])
						} else {
							file_material(fm, &textures, auto_color, missing_normals)
						}
					})
					.collect();
				let mut item = Node::item(kind, gid, mats).shadows(mesh, mesh);
				// the loader's `geometry.boundingBox` (glTF accessor min / max, widened by morph targets), which the
				// draw reader reports instead of a box of the drawn vertices
				if let Some((lo, hi)) = geometry.bounding_box {
					item.user.push((LOADER_BOX.into(), Value::Arr([lo, hi].concat().into_iter().map(Value::Num).collect())));
				}
				// a skinned mesh draws its vertices through its bones (on the CPU here, in the vertex shader in three):
				// the reader sums the stored position attribute, as page.js does
				if n.kind == Kind::SkinnedMesh {
					let mut sum = [0.0f64; 3];
					for p in &geometry.positions {
						for k in 0..3 {
							sum[k] += p[k] as f32 as f64;
						}
					}
					item.user.push((STORED_SUM.into(), Value::Arr(sum.into_iter().map(Value::Num).collect())));
				}
				item
			}
			_ => Node::group(),
		};
		node.name = n.name.clone();
		node.matrix = Some(n.local);
		ids[i] = graph.add(at, node);
	}
}

/// JS `Cutout`: the picture card, double sided, alpha-cut at 0.15, tinted by the record's colour; a blank grey card
/// while its picture is not here.
pub fn cutout(graph: &mut Graph, parent: usize, object: &Value) {
	let width = object.get("footprint").and_then(|f| nullish(f.get("width"))).map_or(1.0, to_number);
	let height = num_or(object.get("height"), 1.0);
	let id = object.get("assetId").and_then(Value::as_str).unwrap_or("");
	let picture = HELD.with(|h| match h.borrow().get(id) {
		Some(Held::Picture(s)) => Some(*s),
		_ => None,
	});
	let gid = graph.geometry(plane_geometry(width, height));
	let (mat, mark) = match picture {
		Some(s) => {
			drawn(2);
			let color = nullish(object.get("color")).cloned().unwrap_or(Value::str("#ffffff"));
			(
				standard(CUTOUT_PROGRAM, vec![("map", Value::Num(s as f64)), ("color", color), ("side", Value::Num(2.0)), ("alphaTest", Value::Num(0.15)), ("alphaToCoverage", Value::Bool(true)), ("roughness", Value::Num(0.92)), ("metalness", Value::Num(0.0))]),
				Value::str(id),
			)
		}
		None => {
			drawn(3);
			(standard(CUTOUT_PROGRAM, vec![("color", Value::str(MISSING)), ("side", Value::Num(2.0)), ("alphaTest", Value::Num(0.0)), ("roughness", Value::Num(0.92)), ("metalness", Value::Num(0.0))]), Value::Null)
		}
	};
	graph.add(parent, Node::item("Mesh", gid, vec![mat]).at([0.0, height / 2.0, 0.0]).shadows(true, true).mark("cutoutTexture", mark));
}
