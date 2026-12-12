//! The page's stills, live captures and data passes drawn by the kernel's renderer (PORT-BIND.md, lane page-capture).
//!
//! The JS original is the hidden three.js picture rig's capture (`src/stage-capture.jsx` CaptureRig: `render`,
//! `renderView`; `captureMcpFrame`'s assertions), its pass draw (`src/render-passes.js` `renderPass`) and the fade of a
//! verify view (`src/capture-fade.js` `withFaded`). A still is the export's list (`export.rs` `export_list`: the picture
//! chain of `picture.rs` with the text cards lettered) of the project document at a frame, drawn through either the
//! export camera of the frame (`view`: the shot that owns it, a named shot, or the timeline's) or a camera the page
//! gives (`camera`: the shot camera as the viewport's session holds it, or a verify view's own eye), at the output's
//! aspect. A pass is the same list drawn by cc-gpu's data passes (`Output::Normal`, `Output::Depth` with the ramp the
//! page asks for). The probe is `captureMcpFrame`'s assertions measured on the same draw: each character's drawn box,
//! where it stands from the camera and the floor, and which scene object covers it on a grid of rays.
//!
//! Every answer is in GL's row order (bottom row first), what the rig's `readRenderTargetPixels` answered, so the page's
//! encoders and plate makers take it unchanged.
use crate::export::ExportFrame;
use crate::list::Report;
use crate::picture::{Picture, PictureSource, Refused, View};
use cc_doc::json::Value;
use cc_gpu::frame::{DrawList, Layer, Material, MaterialBase, Side, Topology};
use cc_view::camera::controls::update_world;
use cc_view::camera::three_math::{perspective_projection, Matrix4};
use cc_view::types::CamState;

/// The word a capture's record carries (`capture_last`, the page's QA hook): only this file writes it.
pub const SIGN: &str = "kernel-capture-cc-gpu";

/// capture-fade.js `FADE_OPACITY`: how much of a faded body a verify view still draws.
pub const FADE_OPACITY: f32 = 0.18;

/// stage-capture.jsx `MCP_CAPTURE_SAMPLE_STEP`: the probe's grid, in pixels.
pub const SAMPLE_STEP: u32 = 32;

/// Which picture of the draw: the final colour, or one of render-passes.js's data passes.
#[derive(Debug, Clone, PartialEq)]
pub enum Pass {
	Color,
	Normal,
	/// The depth pass with its ramp: `curve` ("linear", "inverse", "log", "ratio") and the range (near, far) the page
	/// asks for (`renderPass` options `depthCurve`, `depthRange`); "ratio" is read back as half floats.
	Depth { curve: String, range: Option<(f64, f64)> },
}

/// One still the page asks for.
#[derive(Debug, Clone)]
pub struct Still {
	pub picture: Picture,
	pub cam: CamState,
	pub fade: Vec<String>,
	pub pass: Pass,
}

fn num(v: &Value, key: &str) -> Option<f64> {
	v.get(key).and_then(Value::as_f64).filter(|n| n.is_finite())
}

fn nums<const N: usize>(v: Option<&Value>) -> Option<[f64; N]> {
	let a = v?.as_arr()?;
	if a.len() != N {
		return None;
	}
	let mut out = [0.0; N];
	for (o, x) in out.iter_mut().zip(a) {
		*o = x.as_f64().filter(|n| n.is_finite())?;
	}
	Some(out)
}

/// A perspective camera at `position` turned by `quaternion` (x, y, z, w) with a vertical `fov` in degrees, at the
/// output's aspect: the rig's clone of the shot camera (`cam.aspect = width / height`, no view offset) or renderView's
/// camera (`cam.position`, `cam.quaternion`, `cam.fov`, and `near` / `far` when the view brings them).
pub fn camera_at(position: [f64; 3], quaternion: [f64; 4], fov: f64, near: f64, far: f64, width: u32, height: u32) -> CamState {
	let aspect = width as f64 / height as f64;
	let mut cam = CamState {
		kind: "PerspectiveCamera".into(),
		position,
		quaternion,
		up: [0.0, 1.0, 0.0],
		world: [0.0; 16],
		projection: perspective_projection(fov, aspect, near, far, 1.0, None).e,
		fov: Some(fov),
		aspect: Some(aspect),
		near,
		far,
		zoom: 1.0,
		ortho: None,
		view_offset: None,
	};
	update_world(&mut cam);
	cam
}

/// The still a request names (JSON from the page): `frame`, `width`, `height` (default 1920 x 1080), `toon` (the
/// Studio's view setting, default on), the camera (`camera: { position, quaternion, fov, near?, far? }`, else `view`
/// "shot" / "timeline" with `shotId`: the export camera of the frame), `fade` (scene object ids drawn see-through),
/// `pass` ("color", "normal", "depth" with `depthCurve` and `depthRange: { near, far }`).
pub fn still_of(doc: &Value, request: &Value) -> Result<Still, Refused> {
	read_still(&PictureSource::new(doc), request)
}

pub(crate) fn read_still(source: &PictureSource, request: &Value) -> Result<Still, Refused> {
	let frame = num(request, "frame").unwrap_or(0.0).round().max(0.0) as u32;
	let width = num(request, "width").unwrap_or(1920.0).round() as u32;
	let height = num(request, "height").unwrap_or(1080.0).round() as u32;
	if width == 0 || height == 0 || width > 8192 || height > 8192 {
		return Err(Refused::Invalid(format!("a still of {width} x {height}")));
	}
	let toon = request.get("toon").and_then(Value::as_bool).unwrap_or(true);
	let view = match request.get("view").and_then(Value::as_str).unwrap_or("shot") {
		"shot" => View::Shot(request.get("shotId").and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from)),
		"timeline" => View::Timeline,
		other => return Err(Refused::Invalid(format!("a still is drawn through a shot, the timeline or a camera, not \"{other}\""))),
	};
	let picture = Picture { frame, view, width, height, toon };
	let cam = match request.get("camera").filter(|c| !c.is_null()) {
		Some(c) => {
			let position = nums::<3>(c.get("position")).ok_or_else(|| Refused::Invalid("the camera has no position".into()))?;
			let quaternion = nums::<4>(c.get("quaternion")).ok_or_else(|| Refused::Invalid("the camera has no quaternion".into()))?;
			let fov = num(c, "fov").filter(|f| *f > 0.0).ok_or_else(|| Refused::Invalid("the camera has no field of view".into()))?;
			let near = num(c, "near").filter(|n| *n > 0.0).unwrap_or(0.1);
			let far = num(c, "far").filter(|f| *f > near).unwrap_or(100.0);
			camera_at(position, quaternion, fov, near, far, width, height)
		}
		None => source.camera(&picture)?,
	};
	let fade = request.get("fade").and_then(Value::as_arr).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
	let pass = match request.get("pass").and_then(Value::as_str).unwrap_or("color") {
		"color" => Pass::Color,
		"normal" => Pass::Normal,
		"depth" => {
			let range = request.get("depthRange").filter(|r| !r.is_null()).map(|r| (num(r, "near").unwrap_or(f64::NAN), num(r, "far").unwrap_or(f64::NAN)));
			Pass::Depth { curve: request.get("depthCurve").and_then(Value::as_str).unwrap_or("linear").to_string(), range }
		}
		other => return Err(Refused::Invalid(format!("Unknown render pass: {other}"))),
	};
	Ok(Still { picture, cam, fade, pass })
}

fn base_mut(m: &mut Material) -> &mut MaterialBase {
	match m {
		Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => base,
	}
}

fn base_of(m: &Material) -> &MaterialBase {
	match m {
		Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => base,
	}
}

/// The owner of each drawn item, by its pick (cc-view numbers an item's pick from 1 in draw order).
fn owner_of<'a>(owners: &'a [Value], pick: u32) -> Option<&'a Value> {
	owners.get((pick as usize).checked_sub(1)?)
}

/// capture-fade.js `withFaded`: every material of the items the faded scene objects own drawn see-through (a copy
/// with `transparent`, `FADE_OPACITY` of its opacity and no depth write); answers how many items it faded.
fn fade_items(list: &mut DrawList, owners: &[Value], fade: &[String]) -> usize {
	let mut faded = 0;
	for i in 0..list.items.len() {
		let owned = owner_of(owners, list.items[i].pick.0).and_then(|o| o.get("sceneObjectId")).and_then(Value::as_str).is_some_and(|id| fade.iter().any(|f| f == id));
		if !owned || !is_mesh(list, i) {
			continue;
		}
		let mut made = Vec::with_capacity(list.items[i].materials.len());
		for k in 0..list.items[i].materials.len() {
			let was = list.items[i].materials[k];
			if (was.0 as usize) < list.materials.len() {
				made.push(push_faded(list, was));
			}
		}
		list.items[i].materials = made;
		faded += 1;
	}
	faded
}

/// three's `node.isMesh` of a drawn item (a Mesh, SkinnedMesh or InstancedMesh: triangles, no sprite material), which
/// capture-fade.js `withFaded` and pose-fade.js `applyPoseFade` ask before they touch a node's materials: a line,
/// points or a sprite (object-glow.js's halo) keeps its own.
pub fn is_mesh(list: &DrawList, item: usize) -> bool {
	let it = &list.items[item];
	let triangles = list.meshes.get(it.mesh.0 as usize).is_none_or(|m| matches!(m.topology, None | Some(Topology::Triangles)));
	triangles && !it.materials.iter().any(|id| matches!(list.materials.get(id.0 as usize), Some(Material::Sprite { .. })))
}

/// capture-fade.js `withFaded`'s `see(m)`: `m.clone()`, transparent, `FADE_OPACITY` of its opacity, no depth write.
/// three's `Material.clone()` does not copy `onBeforeCompile` (lookMaterial's pattern: the pattern program's material
/// keeps its lit numbers alone, `lookTile` 0 and no `lookMap`), and `MeshStandardMaterial.copy` resets `defines` (the
/// finish's surface look). Answers the copy and whether it is such a lit material (for `Extras::stock_look`).
pub fn faded_copy(m: &Material) -> (Material, bool) {
	let mut see = m.clone();
	let lit = stock_copy(&mut see);
	let base = base_mut(&mut see);
	base.transparent = true;
	base.opacity *= FADE_OPACITY;
	base.depth_write = false;
	(see, lit)
}

/// [`faded_copy`] of the list's material `was`, added to the list: a lit copy is marked `Extras::stock_look`, and it
/// keeps the studio room reflection its source had on a bare stage (`Extras::reflect_when_bare`): material-look.js
/// sets `envMap` in the material's own `onBeforeRender`, which the clone does not carry, but the clone copies the
/// `envMap` and `envMapIntensity` the source was last drawn with (the Studio has drawn it before a capture).
pub fn push_faded(list: &mut DrawList, was: cc_gpu::frame::MaterialId) -> cc_gpu::frame::MaterialId {
	let (see, lit) = faded_copy(&list.materials[was.0 as usize]);
	list.materials.push(see);
	let id = cc_gpu::frame::MaterialId((list.materials.len() - 1) as u32);
	if lit {
		list.ext.stock_look.push(id);
	}
	if let Some(&(_, k)) = list.ext.reflect_when_bare.iter().find(|(m, _)| *m == was) {
		list.ext.reflect_when_bare.push((id, k));
	}
	// the copy is drawn on the same mesh, whose castShadow is the mesh's (props.jsx Primitive)
	if list.ext.cast_with_pane.contains(&was) {
		list.ext.cast_with_pane.push(id);
	}
	id
}

fn stock_copy(m: &mut Material) -> bool {
	match m {
		Material::Standard { .. } | Material::Physical { .. } => true,
		Material::Program { program, uniforms, .. } if program == cc_gpu::stage_set::PATTERN_PROGRAM => {
			uniforms.retain(|(k, _)| !matches!(k.as_str(), "lookMap" | "lookTile" | "lookExtent" | "lookGrain" | "lookAmount" | "lookMask"));
			true
		}
		_ => false,
	}
}

/// The draw list of a still and what the binding did: the export's list through the still's camera, its faded bodies
/// see-through; with the count of cards lettered and of items faded.
pub fn still_list(doc: &Value, still: &Still) -> Result<(DrawList, Report, usize, usize), Refused> {
	let (frame, faded) = draw_still(&PictureSource::new(doc), still)?;
	Ok((frame.list, frame.report, frame.lettered, faded))
}

pub(crate) fn draw_still(source: &PictureSource, still: &Still) -> Result<(ExportFrame, usize), Refused> {
	let mut frame = source.export_at(&still.picture, still.cam.clone())?;
	let mut faded = 0;
	if !still.fade.is_empty() {
		let owners: Vec<_> = frame.draw.info.iter().map(|i| i.owner.clone()).collect();
		faded = fade_items(&mut frame.list, &owners, &still.fade);
	}
	Ok((frame, faded))
}

/// The depth ramp of a depth still (render-passes.js `passMaterial("depth", camera, depthRange, depthCurve)`): the
/// camera's near plane unless the range names one.
pub fn ramp_of(still: &Still) -> Option<cc_gpu::passes::DepthRamp> {
	match &still.pass {
		Pass::Depth { curve, range } => Some(cc_gpu::passes::depth_ramp(Some(still.cam.near), *range, curve)),
		_ => None,
	}
}

pub(crate) fn camera_record(cam: &CamState) -> Value {
	Value::obj(vec![
		("position", Value::Arr(cam.position.iter().copied().map(Value::Num).collect())),
		("quaternion", Value::Arr(cam.quaternion.iter().copied().map(Value::Num).collect())),
		("fov", Value::Num(cam.fov.unwrap_or(f64::NAN))),
	])
}

/// The record of a drawn still (`capture_last`).
pub fn record(still: &Still, report: &Report, lettered: usize, faded: usize, bytes_per_pixel: u32) -> Value {
	let pass = match &still.pass {
		Pass::Color => "color",
		Pass::Normal => "normal",
		Pass::Depth { .. } => "depth",
	};
	Value::obj(vec![
		("sign", Value::str(SIGN)),
		("pass", Value::str(pass)),
		("frame", Value::Num(still.picture.frame as f64)),
		("width", Value::Num(still.picture.width as f64)),
		("height", Value::Num(still.picture.height as f64)),
		("bytesPerPixel", Value::Num(bytes_per_pixel as f64)),
		("camera", camera_record(&still.cam)),
		("lettered", Value::Num(lettered as f64)),
		("faded", Value::Num(faded as f64)),
		("report", report.to_value()),
	])
}

// ---------------------------------------------------------------------------------------------------------------
// The probe: captureMcpFrame's assertions on the drawn picture

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn apply(m: &[f64; 16], p: V3) -> V3 {
	[m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]]
}
/// three's `Vector3.applyMatrix4` (with the perspective divide).
fn apply_projective(m: &[f64; 16], p: V3) -> V3 {
	let w = 1.0 / (m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15]);
	let a = apply(m, p);
	[a[0] * w, a[1] * w, a[2] * w]
}

/// One drawn triangle mesh in world space: its triangles, its box, which faces a ray meets (three's `Mesh.raycast`:
/// a front-sided material is met from the front only, a back-sided one from the back only).
struct Solid {
	tris: Vec<[V3; 3]>,
	min: V3,
	max: V3,
	side: Side,
}

/// The triangle meshes the picture draws (on the picture's layers, visible), in world space, with each item's owner.
fn solids(list: &DrawList, owners: &[Value]) -> Vec<(Value, Solid)> {
	let mut out = Vec::new();
	let mul = |a: &[f32; 16], b: &[f32; 16]| -> [f32; 16] { std::array::from_fn(|i| (0..4).map(|k| a[(k * 4) + (i % 4)] * b[(i / 4) * 4 + k]).sum()) };
	for (index, item) in list.items.iter().enumerate() {
		if !item.visible || item.layer == Layer::ViewOnly {
			continue;
		}
		let Some(owner) = owner_of(owners, item.pick.0) else { continue };
		let Some(mesh) = list.meshes.get(item.mesh.0 as usize) else { continue };
		if !matches!(mesh.topology, None | Some(Topology::Triangles)) || mesh.positions.is_empty() {
			continue;
		}
		let side = item.materials.first().and_then(|m| list.materials.get(m.0 as usize)).map_or(Side::Front, |m| base_of(m).side);
		let instanced: Vec<[f32; 16]> = list.ext.instances.iter().filter(|i| i.item == index && !i.matrices.is_empty()).flat_map(|i| i.matrices.iter().map(|m| mul(&item.transform, m))).collect();
		let worlds = if instanced.is_empty() { vec![item.transform] } else { instanced };
		let count = if mesh.indices.is_empty() { mesh.positions.len() } else { mesh.indices.len() };
		for w in &worlds {
			let w = w.map(|v| v as f64);
			let at = |i: usize| -> Option<V3> {
				let k = if mesh.indices.is_empty() { i } else { *mesh.indices.get(i)? as usize };
				let p = mesh.positions.get(k)?;
				Some(apply(&w, [p[0] as f64, p[1] as f64, p[2] as f64]))
			};
			let mut solid = Solid { tris: Vec::with_capacity(count / 3), min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3], side };
			for t in 0..count / 3 {
				let (Some(a), Some(b), Some(c)) = (at(t * 3), at(t * 3 + 1), at(t * 3 + 2)) else { continue };
				for p in [a, b, c] {
					for k in 0..3 {
						solid.min[k] = solid.min[k].min(p[k]);
						solid.max[k] = solid.max[k].max(p[k]);
					}
				}
				solid.tris.push([a, b, c]);
			}
			if !solid.tris.is_empty() {
				out.push((owner.clone(), solid));
			}
		}
	}
	out
}

/// three's `Ray.intersectBox` as a yes or no (the ray may start inside).
fn meets_box(o: V3, d: V3, min: V3, max: V3) -> bool {
	let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
	for k in 0..3 {
		let inv = 1.0 / d[k];
		let (mut a, mut b) = ((min[k] - o[k]) * inv, (max[k] - o[k]) * inv);
		if a > b {
			std::mem::swap(&mut a, &mut b);
		}
		if a.is_nan() || b.is_nan() {
			if o[k] < min[k] || o[k] > max[k] {
				return false;
			}
			continue;
		}
		lo = lo.max(a);
		hi = hi.min(b);
	}
	hi >= lo.max(0.0)
}

/// three's `Ray.intersectTriangle`: the distance along the (unit) ray, or None.
fn ray_triangle(o: V3, d: V3, [a, b, c]: [V3; 3], backface_culling: bool) -> Option<f64> {
	let edge1 = sub(b, a);
	let edge2 = sub(c, a);
	let normal = cross(edge1, edge2);
	let mut ddn = dot(d, normal);
	let sign;
	if ddn > 0.0 {
		if backface_culling {
			return None;
		}
		sign = 1.0;
	} else if ddn < 0.0 {
		sign = -1.0;
		ddn = -ddn;
	} else {
		return None;
	}
	let diff = sub(o, a);
	let ddqxe2 = sign * dot(d, cross(diff, edge2));
	if ddqxe2 < 0.0 {
		return None;
	}
	let dde1xq = sign * dot(d, cross(edge1, diff));
	if dde1xq < 0.0 || ddqxe2 + dde1xq > ddn {
		return None;
	}
	let qdn = -sign * dot(diff, normal);
	if qdn < 0.0 {
		return None;
	}
	Some(qdn / ddn)
}

/// The nearest distance at which the ray meets `solid` (three's raycast: a front-sided material culls the faces seen
/// from behind; a back-sided one sees only those, which is the culled test with the triangle turned).
fn hit(o: V3, d: V3, solid: &Solid) -> Option<f64> {
	if !meets_box(o, d, solid.min, solid.max) {
		return None;
	}
	let mut best: Option<f64> = None;
	for t in &solid.tris {
		let met = match solid.side {
			Side::Front => ray_triangle(o, d, *t, true),
			Side::Back => ray_triangle(o, d, [t[0], t[2], t[1]], true),
			Side::Double => ray_triangle(o, d, *t, false),
		};
		if let Some(dist) = met {
			if best.is_none_or(|b| dist < b) {
				best = Some(dist);
			}
		}
	}
	best
}

/// `captureMcpFrame`'s assertions for the characters (`[{ id, hidden }]`) against the scene objects (`objects`, ids),
/// on the draw of `still`: per character `{ id, renderable, behindCameraPlane, fartherAlongCameraForward,
/// distanceToFloor, occludedBy, visiblePixelCount }`, in the characters' order. A character is drawn by the items
/// cc-view marks with its pick (`characterPick`); one with none drawn is not renderable, as a rig not loaded is.
pub fn probe(doc: &Value, still: &Still, characters: &[(String, bool)], objects: &[String]) -> Result<Value, Refused> {
	let ExportFrame { list, draw, .. } = PictureSource::new(doc).export_at(&still.picture, still.cam.clone())?;
	let owners: Vec<_> = draw.info.into_iter().map(|i| i.owner).collect();
	let drawn = solids(&list, &owners);
	let (width, height) = (still.picture.width, still.picture.height);
	let cam = &still.cam;
	let view = Matrix4 { e: cam.world }.invert().e;
	let projection = cam.projection;
	let unproject_inverse = Matrix4 { e: projection }.invert().e;
	let origin = cam.position;
	// three's Raycaster.setFromCamera for a perspective camera
	let ray = |nx: f64, ny: f64| -> V3 {
		let p = apply(&cam.world, apply_projective(&unproject_inverse, [nx, ny, 0.5]));
		let d = sub(p, origin);
		let l = dot(d, d).sqrt();
		[d[0] / l, d[1] / l, d[2] / l]
	};
	let project = |p: V3| -> V3 { apply_projective(&projection, apply(&view, p)) };
	let not_renderable = |id: &str| Value::obj(vec![("id", Value::str(id)), ("renderable", Value::Bool(false)), ("behindCameraPlane", Value::Null), ("fartherAlongCameraForward", Value::Null), ("distanceToFloor", Value::Null), ("occludedBy", Value::Null), ("visiblePixelCount", Value::Num(0.0))]);
	let mut rows = Vec::new();
	for (id, hidden) in characters {
		let body: Vec<&Solid> = drawn.iter().filter(|(o, _)| o.get("characterPick").and_then(Value::as_str) == Some(id.as_str())).map(|(_, s)| s).collect();
		if *hidden || body.is_empty() {
			rows.push(not_renderable(id));
			continue;
		}
		let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		for s in &body {
			for k in 0..3 {
				min[k] = min[k].min(s.min[k]);
				max[k] = max[k].max(s.max[k]);
			}
		}
		let center = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, (min[2] + max[2]) / 2.0];
		let in_camera = apply(&view, center);
		let behind = in_camera[2] >= 0.0;
		let floor = min[1].max(0.0);
		let row = |occluded: Option<&str>, visible: f64| Value::obj(vec![("id", Value::str(id.as_str())), ("renderable", Value::Bool(true)), ("behindCameraPlane", Value::Bool(behind)), ("fartherAlongCameraForward", Value::Num(-in_camera[2])), ("distanceToFloor", Value::Num(floor)), ("occludedBy", occluded.map_or(Value::Null, Value::str)), ("visiblePixelCount", Value::Num(visible))]);
		if behind {
			rows.push(row(None, 0.0));
			continue;
		}
		let corners: Vec<V3> = (0..8).map(|c| project([if c & 4 == 0 { min[0] } else { max[0] }, if c & 2 == 0 { min[1] } else { max[1] }, if c & 1 == 0 { min[2] } else { max[2] }])).collect();
		let (w, h) = (width as f64, height as f64);
		let fold = |f: fn(f64, f64) -> f64, k: usize, start: f64| corners.iter().fold(start, |a, c| f(a, c[k]));
		let min_x = (((fold(f64::min, 0, f64::INFINITY) + 1.0) * 0.5) * w).floor().max(0.0);
		let max_x = (((fold(f64::max, 0, f64::NEG_INFINITY) + 1.0) * 0.5) * w).ceil().min(w - 1.0);
		let min_y = (((1.0 - fold(f64::max, 1, f64::NEG_INFINITY)) * 0.5) * h).floor().max(0.0);
		let max_y = (((1.0 - fold(f64::min, 1, f64::INFINITY)) * 0.5) * h).ceil().min(h - 1.0);
		let pixels = (SAMPLE_STEP * SAMPLE_STEP) as f64;
		let mut occluders: Vec<(String, f64)> = Vec::new();
		let mut visible = 0.0;
		let mut y = min_y;
		while y <= max_y {
			let mut x = min_x;
			while x <= max_x {
				let d = ray((x / w) * 2.0 - 1.0, 1.0 - (y / h) * 2.0);
				x += SAMPLE_STEP as f64;
				let Some(character_hit) = body.iter().filter_map(|s| hit(origin, d, s)).min_by(f64::total_cmp) else { continue };
				let object_hit = drawn
					.iter()
					.filter_map(|(o, s)| {
						let oid = o.get("sceneObjectId").and_then(Value::as_str)?;
						objects.iter().any(|x| x == oid).then_some(())?;
						hit(origin, d, s).map(|dist| (oid, dist))
					})
					.min_by(|a, b| a.1.total_cmp(&b.1));
				match object_hit {
					Some((oid, dist)) if dist < character_hit - 1e-4 => match occluders.iter_mut().find(|(o, _)| o == oid) {
						Some(e) => e.1 += pixels,
						None => occluders.push((oid.to_string(), pixels)),
					},
					_ => visible += pixels,
				}
			}
			y += SAMPLE_STEP as f64;
		}
		// sorted by covered pixels, the first met first among equals (a stable sort of the Map's entries)
		let mut best: Option<&(String, f64)> = None;
		for e in &occluders {
			if best.is_none_or(|b| e.1 > b.1) {
				best = Some(e);
			}
		}
		rows.push(row(best.map(|(o, _)| o.as_str()), visible));
	}
	Ok(Value::Arr(rows))
}

/// The probe of a request: the still (`still_of`) with `characters: [{ id, hidden }]` and `objects: [id]`.
pub fn probe_request(doc: &Value, request: &Value) -> Result<Value, Refused> {
	let still = still_of(doc, request)?;
	let characters: Vec<(String, bool)> = request.get("characters").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|c| Some((c.get("id")?.as_str()?.to_string(), c.get("hidden").and_then(Value::as_bool).unwrap_or(false)))).collect();
	let objects: Vec<String> = request.get("objects").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|o| o.as_str().map(String::from)).collect();
	probe(doc, &still, &characters, &objects)
}

/// The page's entry points (wasm-bindgen, built into the viewport module beside `export.rs`), on the export's device
/// and its open documents (`export_start`, `export_open`).
#[cfg(target_arch = "wasm32")]
pub mod page {
	use super::*;
	use crate::export::page::{Mapped, DOCS, RENDERER};
	use cc_doc::json;
	use cc_gpu::frame::{Output, Target};
	use std::cell::RefCell;
	use std::rc::Rc;
	use wasm_bindgen::prelude::*;

	thread_local! {
		static LAST: RefCell<Value> = const { RefCell::new(Value::Null) };
	}

	fn err(e: impl Into<String>) -> JsValue {
		JsValue::from_str(&e.into())
	}

	fn with_doc<T>(handle: u32, f: impl FnOnce(&PictureSource) -> Result<T, String>) -> Result<T, JsValue> {
		DOCS.with(|d| {
			let d = d.borrow();
			let doc = d.get(handle as usize).and_then(Option::as_ref).ok_or_else(|| format!("no document open for export under {handle}"))?;
			f(doc)
		})
		.map_err(err)
	}

	/// One still of the document `handle` (an `export_open` handle) as the request names it (`still_of`, JSON text):
	/// the colour picture or a data pass, read back in GL's row order: RGBA bytes, or RGBA half floats (8 bytes a pixel,
	/// little-endian) for the depth curve "ratio". The record is `capture_last()`.
	#[wasm_bindgen]
	pub async fn capture_draw(handle: u32, request: String) -> Result<Vec<u8>, JsValue> {
		let request = json::parse(&request).map_err(|e| err(format!("the capture request is not JSON: {e:?}")))?;
		let (still, list, report, lettered, faded) = with_doc(handle, |doc| {
			let still = read_still(doc, &request).map_err(|e| e.message().to_string())?;
			let (ExportFrame { list, report, lettered, .. }, faded) = draw_still(doc, &still).map_err(|e| e.message().to_string())?;
			Ok((still, list, report, lettered, faded))
		})?;
		let (width, height) = (still.picture.width, still.picture.height);
		let target = Target { width, height };
		let (texture, bpp, device, queue) = RENDERER
			.with(|r| -> Result<_, String> {
				let mut r = r.borrow_mut();
				let renderer = r.as_mut().ok_or("the export's WebGPU device is not started (export_start)")?;
				let (tex, bpp) = match &still.pass {
					Pass::Color => (renderer.color_texture(&list, target).map_err(|e| e.0)?, 4),
					Pass::Normal => renderer.pass_texture(&list, target, Output::Normal, None).map_err(|e| e.0)?,
					Pass::Depth { .. } => renderer.pass_texture(&list, target, Output::Depth, ramp_of(&still)).map_err(|e| e.0)?,
				};
				Ok((tex, bpp, renderer.gpu.device.clone(), renderer.gpu.queue.clone()))
			})
			.map_err(err)?;
		let row = width * bpp;
		let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
		let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("capture read-back"), size: (padded * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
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
		Mapped { state }.await.map_err(|e| err(format!("the capture's read-back failed: {e}")))?;
		let mut bytes = Vec::with_capacity((row * height) as usize);
		{
			let data = buf.slice(..).get_mapped_range().map_err(|e| err(format!("{e:?}")))?;
			for y in 0..height {
				let s = (y * padded) as usize;
				bytes.extend_from_slice(&data[s..s + row as usize]);
			}
		}
		buf.unmap();
		// the browser frees a GPU object when it is destroyed or collected, not when wgpu drops it (its WebGPU backend
		// does nothing on drop): the read-back buffer and the picture are destroyed here, so a run of captures does not
		// hold a frame's memory each until the page's collector runs
		buf.destroy();
		texture.destroy();
		LAST.with(|l| *l.borrow_mut() = record(&still, &report, lettered, faded, bpp));
		Ok(bytes)
	}

	/// `captureMcpFrame`'s assertions on the still of the document `handle` (`probe_request`, JSON text in and out).
	#[wasm_bindgen]
	pub fn capture_probe(handle: u32, request: String) -> Result<String, JsValue> {
		let request = json::parse(&request).map_err(|e| err(format!("the probe request is not JSON: {e:?}")))?;
		with_doc(handle, |doc| probe_request(doc.project(), &request).map(|v| v.to_json()).map_err(|e| e.message().to_string()))
	}

	/// The last capture's record (JSON text): sign, pass, frame, size, bytes a pixel, camera, cards lettered, items
	/// faded, the binding's report.
	#[wasm_bindgen]
	pub fn capture_last() -> String {
		LAST.with(|l| l.borrow().to_json())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_ray_meets_a_triangle_as_three_does() {
		let t = [[-1.0, -1.0, -5.0], [1.0, -1.0, -5.0], [0.0, 1.0, -5.0]];
		// seen from its front (counter-clockwise towards the ray's origin)
		assert_eq!(ray_triangle([0.0; 3], [0.0, 0.0, -1.0], t, true), Some(5.0));
		// from behind: culled for a front-sided material, met for a double-sided one
		assert_eq!(ray_triangle([0.0, 0.0, -10.0], [0.0, 0.0, 1.0], t, true), None);
		assert_eq!(ray_triangle([0.0, 0.0, -10.0], [0.0, 0.0, 1.0], t, false), Some(5.0));
		assert_eq!(ray_triangle([5.0, 0.0, 0.0], [0.0, 0.0, -1.0], t, false), None);
	}

	#[test]
	fn capture_reports_both_builtin_rigs_and_skips_hidden_characters() {
		let doc = cc_doc::json::parse(r#"{"scenes":{"activeSceneId":"s","scenes":[{
			"id":"s","objects":[],"stage":{"characters":[
				{"id":"old","model":"y-bot-tpose","x":-0.8,"z":0,"rot":0},
				{"id":"new","model":"x-bot-tpose","x":0.8,"z":0,"rot":0},
				{"id":"hidden","model":"y-bot-tpose","hidden":true}
			]},"shotDocument":{"frameCount":24}
		}]}}"#).unwrap();
		let request = cc_doc::json::parse(r#"{"width":640,"height":360,
			"camera":{"position":[0,1,4],"quaternion":[0,0,0,1],"fov":40},
			"characters":[{"id":"old"},{"id":"new"},{"id":"hidden","hidden":true}],"objects":[]
		}"#).unwrap();
		let result = probe_request(&doc, &request).unwrap();
		let rows = result.as_arr().unwrap();
		assert_eq!(rows.len(), 3);
		for row in &rows[..2] {
			assert_eq!(row.get("renderable"), Some(&Value::Bool(true)), "{}", row.to_json());
			assert_eq!(row.get("behindCameraPlane"), Some(&Value::Bool(false)));
			assert!(row.get("visiblePixelCount").and_then(Value::as_f64).unwrap() > 0.0, "{}", row.to_json());
		}
		assert_eq!(rows[2].get("renderable"), Some(&Value::Bool(false)));
		assert_eq!(rows[2].get("visiblePixelCount"), Some(&Value::Num(0.0)));
	}

	/// The probe of saved projects at frame 0 through the export camera: CC_CAPTURE_DOCS=<dir of .cclayproject>.
	#[test]
	#[ignore]
	fn probe_projects() {
		let Some(dir) = std::env::var_os("CC_CAPTURE_DOCS") else { return };
		for e in std::fs::read_dir(dir).unwrap() {
			let p = e.unwrap().path();
			let doc = cc_doc::json::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
			let vdoc = crate::picture::view_doc(&doc);
			let scene = vdoc.get("scene").cloned().unwrap_or(Value::Null);
			let ids = |k: &str| -> Vec<Value> { scene.get(k).and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|o| o.get("id").cloned()).collect() };
			let characters = Value::Arr(scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|c| c.get("id").cloned()).map(|id| Value::obj(vec![("id", id)])).collect());
			let request = Value::obj(vec![("width", Value::Num(640.0)), ("height", Value::Num(360.0)), ("view", Value::str("timeline")), ("characters", characters), ("objects", Value::Arr(ids("objects")))]);
			let t = std::time::Instant::now();
			let got = probe_request(&doc, &request);
			eprintln!("{} {:.0} ms {}", p.file_name().unwrap().to_string_lossy(), t.elapsed().as_secs_f64() * 1000.0, got.map(|v| v.to_json()).unwrap_or_else(|e| e.message().to_string()));
		}
	}

	#[test]
	fn a_camera_looks_down_its_minus_z() {
		let cam = camera_at([0.0, 1.5, 6.0], [0.0, 0.0, 0.0, 1.0], 45.0, 0.1, 100.0, 640, 360);
		assert!((cam.aspect.unwrap() - 640.0 / 360.0).abs() < 1e-12);
		assert_eq!(cam.world[12..15], [0.0, 1.5, 6.0]);
	}
}
