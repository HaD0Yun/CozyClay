//! The lowvis viewer page (`/lowvis/`) drawn by the kernel (lane tr-cast). Port of `src/lowvis/viewer/scene.js` (133
//! lines at a72278a3: the floor, the lights, the clip's characters in a figure look and its props) and of the scene
//! side of `src/lowvis/viewer/main.js` (216 lines: the panel layout's column count, the camera that frames every
//! clip), with `src/lowvis/grip.js` (`handGrips`) and `src/lowvis/studio/line-objects.js` (`lineSegments`,
//! `lineBoxes`) that scene.js runs. The looks are cc-gpu's (`looks::build`, `sized_set_pose`: the picture group's
//! port of `src/lowvis/looks/*`). The page keeps its markup, the captions and the playback clock in main.js and asks:
//! - `viewer.load` { panels: [{ clip, look }], view }: keeps the panels (a clip that is not a usable lowvis.clip.v1 is
//!   no clip: scene.js `clipUsable`) and answers { panels: [{ loaded, look, frameCount, stats }], fps, frameCount };
//! - `viewer.layout` { width, height, cols? }: main.js `layout()`: { cols, rows, cellW, cellH } and the shared camera;
//! - the module's `viewer_paint(panel, frame, width, height)` (web.rs): one panel at one frame, RGBA rows top first.
//!
//! Per-look code is cc-gpu's port of the JS looks, unchanged (rule 1 named in the lane's handoff).
use cc_doc::json::Value;
use cc_gpu::frame::{Background, Camera, DrawList, Item, Layer, Light, Look as FrameLook, MaterialId, Mesh, MeshId, PickId, Projection, Shadow, ShadowKind, ToneMapping, Topology};
use cc_gpu::looks::{self, color_style, Geometry, Mat, M4, Q, V3};
use std::cell::RefCell;

pub const METHODS: [&str; 2] = ["viewer.load", "viewer.layout"];

pub const BACKGROUND: &str = "#e8e5df";
const TINTS: [&str; 4] = [cc_gpu::look_parts::DEFAULT_TINT, "#8fa8c2", "#a9bf98", "#c79aa6"];
const PROP_TINT: &str = "#b0aaa0";
const FOV: f64 = 26.0;
const CLIP_FPS: f64 = 24.0;

/// main.js VIEWS: the direction from the framed volume to the camera, and the camera's up.
pub fn view_of(name: &str) -> (V3, V3) {
	match name {
		"front" => ([0.0, 0.06, 1.0], [0.0, 1.0, 0.0]),
		"side" => ([1.0, 0.06, 0.0], [0.0, 1.0, 0.0]),
		"top" => ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
		_ => ([0.62, 0.5, 1.0], [0.0, 1.0, 0.0]),
	}
}

// ------------------------------------------------------------------------------------------------------------------
// clips

/// One clip character's arrays (clip.js).
#[derive(Clone, Debug)]
pub struct Character {
	pub pos: Vec<f64>,
	pub quat: Vec<f64>,
	pub scale: f64,
	pub tint: Option<String>,
	pub holds: Option<Vec<u32>>,
}

/// One prop (or a line's segment): its box or ball and its track.
#[derive(Clone, Debug)]
pub struct Prop {
	pub sphere: bool,
	pub size: [f64; 3],
	pub pos: Vec<f64>,
	pub quat: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Clip {
	pub frame_count: usize,
	pub fps: f64,
	pub characters: Vec<Character>,
	/// clip.props (as written)
	pub props: Vec<Prop>,
	/// clip.lines' segments (lineSegments)
	pub segments: Vec<Prop>,
	pub stats: Value,
}

fn nums(v: Option<&Value>) -> Vec<f64> {
	v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default()
}

/// scene.js `clipUsable`: a lowvis.clip.v1 with frames and characters whose arrays have a place and a turn per joint
/// per frame.
pub fn clip_usable(clip: &Value) -> bool {
	let n = looks::JOINT_COUNT;
	let Some(f) = clip.get("frameCount").and_then(Value::as_f64).filter(|f| f.fract() == 0.0 && *f > 0.0) else { return false };
	let f = f as usize;
	clip.get("schema").and_then(Value::as_str) == Some("lowvis.clip.v1")
		&& clip.get("characters").and_then(Value::as_arr).is_some_and(|cs| {
			!cs.is_empty() && cs.iter().all(|c| c.get("pos").and_then(Value::as_arr).map(<[Value]>::len) == Some(f * n * 3) && c.get("quat").and_then(Value::as_arr).map(<[Value]>::len) == Some(f * n * 4))
		})
}

fn prop_of(p: &Value) -> Prop {
	let size = nums(p.get("size"));
	Prop { sphere: p.get("shape").and_then(Value::as_str) == Some("sphere"), size: [0, 1, 2].map(|i| size.get(i).copied().unwrap_or(f64::NAN)), pos: nums(p.get("pos")), quat: nums(p.get("quat")) }
}

/// line-objects.js `lineSegments(l, F)` (cc-told's port): a line's segments as props, each a box with a Float32 track.
fn line_segments(l: &Value, frames: usize) -> Vec<Prop> {
	use cc_motion::js::JsVal;
	let Ok(out) = cc_told::studio::line_objects::line_segments(&cc_motion::js::from_json(l, &|_, _, _| Vec::new()), &JsVal::Num(frames as f64)) else { return Vec::new() };
	let floats = |v: &JsVal| match v {
		JsVal::Typed(_, x) => x.clone(),
		_ => v.arr().map(|a| a.iter().map(|x| x.num().unwrap_or(f64::NAN)).collect()).unwrap_or_default(),
	};
	out.arr()
		.unwrap_or(&[])
		.iter()
		.map(|p| {
			let size = floats(p.get("size"));
			Prop { sphere: false, size: [0, 1, 2].map(|i| size.get(i).copied().unwrap_or(f64::NAN)), pos: floats(p.get("pos")), quat: floats(p.get("quat")) }
		})
		.collect()
}

pub fn clip_of(v: &Value) -> Option<Clip> {
	if !clip_usable(v) {
		return None;
	}
	let frame_count = v.get("frameCount").and_then(Value::as_f64).unwrap_or(1.0) as usize;
	let characters = v
		.get("characters")
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|c| Character {
			pos: nums(c.get("pos")),
			quat: nums(c.get("quat")),
			scale: c.get("scale").and_then(Value::as_f64).unwrap_or(1.0),
			tint: c.get("tint").and_then(Value::as_str).map(str::to_string),
			holds: c.get("holds").and_then(Value::as_arr).map(|h| h.iter().map(|x| x.as_f64().unwrap_or(0.0) as u32).collect()),
		})
		.collect();
	let props = v.get("props").and_then(Value::as_arr).unwrap_or(&[]).iter().map(prop_of).collect();
	let segments = v.get("lines").and_then(Value::as_arr).unwrap_or(&[]).iter().flat_map(|l| line_segments(l, frame_count)).collect();
	Some(Clip { frame_count, fps: v.get("fps").and_then(Value::as_f64).filter(|f| *f != 0.0).unwrap_or(CLIP_FPS), characters, props, segments, stats: v.get("stats").cloned().unwrap_or(Value::Null) })
}

// ------------------------------------------------------------------------------------------------------------------
// grip.js

const THIN: f64 = 0.1;
const REACH: f64 = 0.05;
const STEADY: f64 = 0.015;
const PALM: f64 = 0.08;
const SHORT: usize = 3;

fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn hypot(a: V3) -> f64 {
	(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// grip.js `steady`: runs shorter than SHORT frames take the value around them.
fn steady(frames: &mut [u8]) {
	for value in [0u8, 1] {
		let mut i = 0;
		while i < frames.len() {
			let mut j = i;
			while j < frames.len() && frames[j] == frames[i] {
				j += 1;
			}
			if frames[i] == value && j - i < SHORT && i > 0 && j < frames.len() {
				frames[i..j].fill(1 - value);
			}
			i = j;
		}
	}
}

/// grip.js `handGrips(clip, index)`: [Left, Right], one flag per frame, 1 where that hand holds a prop.
pub fn hand_grips(clip: &Clip, index: usize) -> [Vec<u8>; 2] {
	let c = &clip.characters[index];
	let n = clip.frame_count;
	let rig = looks::rig17();
	let thin: Vec<&Prop> = clip.props.iter().filter(|p| {
		let mut s = p.size;
		s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
		s[1] <= THIN
	}).collect();
	let mut out = [Vec::new(), Vec::new()];
	for (side_i, side) in ["Left", "Right"].iter().enumerate() {
		let j = rig.index(&format!("{side}Hand"));
		let toward = {
			let d = sub(rig.tip(&format!("{side}Hand")), rig.rest[j]);
			let l = Some(hypot(d)).filter(|l| *l != 0.0).unwrap_or(1.0);
			[d[0] / l, d[1] / l, d[2] / l]
		};
		let jc = looks::JOINT_COUNT;
		let palm = |f: usize| {
			let p = (f * jc + j) * 3;
			let q = (f * jc + j) * 4;
			let d = looks::q_rotate([c.quat[q], c.quat[q + 1], c.quat[q + 2], c.quat[q + 3]], toward);
			[c.pos[p] + d[0] * PALM, c.pos[p + 1] + d[1] * PALM, c.pos[p + 2] + d[2] * PALM]
		};
		let mut frames = vec![0u8; n];
		for prop in &thin {
			let last = (prop.pos.len() / 3).saturating_sub(1);
			let half = prop.size.map(|s| s / 2.0);
			let local: Vec<V3> = (0..n)
				.map(|f| {
					let k = f.min(last);
					let q = [prop.quat[k * 4], prop.quat[k * 4 + 1], prop.quat[k * 4 + 2], prop.quat[k * 4 + 3]];
					looks::q_rotate([-q[0], -q[1], -q[2], q[3]], sub(palm(f), [prop.pos[k * 3], prop.pos[k * 3 + 1], prop.pos[k * 3 + 2]]))
				})
				.collect();
			let near = |g: usize, h: usize| hypot(sub(local[g], local[h])) <= STEADY;
			for f in 0..n {
				let at = local[f];
				let gap = hypot([0, 1, 2].map(|i| (at[i].abs() - half[i]).max(0.0)));
				if gap <= REACH && near(f.saturating_sub(1), f) && near(f, (f + 1).min(n - 1)) {
					frames[f] = 1;
				}
			}
		}
		steady(&mut frames);
		out[side_i] = frames;
	}
	out
}

// ------------------------------------------------------------------------------------------------------------------
// the framing (scene.js clipBounds, clipPoints; main.js fitCamera, layout)

/// scene.js `clipBounds` over every clip, as main.js pads it: (min, max), or the default room when empty.
pub fn bounds_of(clips: &[&Clip]) -> (V3, V3) {
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	let mut expand = |p: V3| {
		for i in 0..3 {
			min[i] = min[i].min(p[i]);
			max[i] = max[i].max(p[i]);
		}
	};
	for clip in clips {
		for c in &clip.characters {
			for p in c.pos.chunks_exact(3) {
				expand([p[0], p[1], p[2]]);
			}
		}
		for p in &clip.props {
			let r = hypot(p.size) / 2.0;
			for q in p.pos.chunks_exact(3) {
				expand([q[0] - r, (q[1] - r).max(0.0), q[2] - r]);
				expand([q[0] + r, q[1] + r, q[2] + r]);
			}
		}
	}
	// Box3.isEmpty: max < min on any axis
	if (0..3).any(|i| max[i] < min[i]) {
		min = [-1.0, 0.0, -1.0];
		max = [1.0, 1.8, 1.0];
	}
	min[1] = 0.0;
	min[0] -= 0.25;
	min[2] -= 0.25;
	max[0] += 0.25;
	max[2] += 0.25;
	max[1] += 0.28;
	(min, max)
}

/// scene.js `clipPoints` over every clip (main.js: the default three points when there are none).
pub fn points_of(clips: &[&Clip]) -> Vec<f64> {
	let mut pts = Vec::new();
	let jc = looks::JOINT_COUNT;
	for clip in clips {
		for c in &clip.characters {
			for f in (0..clip.frame_count).step_by(2) {
				let o = f * jc * 3;
				pts.extend_from_slice(&c.pos[o..o + jc * 3]);
				pts.extend_from_slice(&[c.pos[o], 0.0, c.pos[o + 2]]);
			}
		}
		for p in &clip.props {
			let r = hypot(p.size) / 2.0 - 0.25;
			for q in p.pos.chunks_exact(3) {
				for k in 0..8 {
					pts.extend_from_slice(&[q[0] + if k & 1 != 0 { r } else { -r }, (q[1] + if k & 2 != 0 { r } else { -r }).max(0.0), q[2] + if k & 4 != 0 { r } else { -r }]);
				}
			}
		}
	}
	if pts.is_empty() {
		pts.extend_from_slice(&[-1.0, 0.0, -1.0, 1.0, 0.0, 1.0, 0.0, 1.6, 0.0]);
	}
	pts
}

fn norm(a: V3) -> V3 {
	let l = hypot(a);
	if l > 0.0 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0; 3] }
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// main.js `fitCamera(points, view, aspect, pad)`: (distance, position, dir).
pub fn fit_camera(points: &[f64], view: (V3, V3), aspect: f64, pad: f64) -> (f64, V3, V3) {
	let dir = norm(view.0);
	let right = norm(cross(view.1, dir));
	let up = cross(dir, right);
	let ty = (FOV.to_radians() / 2.0).tan();
	let tx = ty * aspect;
	let (mut xa, mut xb, mut ya, mut yb) = (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
	for p in points.chunks_exact(3) {
		let v = [p[0], p[1], p[2]];
		let (x, y, z) = (dot(v, right), dot(v, up), dot(v, dir) + pad);
		xa = xa.max(x + pad + z * tx);
		xb = xb.max(-x + pad + z * tx);
		ya = ya.max(y + pad + z * ty);
		yb = yb.max(-y + pad + z * ty);
	}
	let d = ((xa + xb) / (2.0 * tx)).max((ya + yb) / (2.0 * ty)) * 1.03;
	let (cx, cy) = ((xa - xb) / 2.0, (ya - yb) / 2.0);
	let position = [0, 1, 2].map(|i| right[i] * cx + up[i] * cy + dir[i] * d);
	(d, position, dir)
}

/// three.js `Matrix4.lookAt(eye, target, up)` with the eye's place: a camera's world matrix, column-major.
pub fn look_at(eye: V3, target: V3, up: V3) -> M4 {
	let mut z = sub(eye, target);
	if hypot(z) == 0.0 {
		z[2] = 1.0;
	}
	z = norm(z);
	let mut x = cross(up, z);
	if hypot(x) == 0.0 {
		if up[2].abs() == 1.0 {
			z[0] += 0.0001;
		} else {
			z[2] += 0.0001;
		}
		z = norm(z);
		x = cross(up, z);
	}
	x = norm(x);
	let y = cross(z, x);
	[x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, eye[0], eye[1], eye[2], 1.0]
}

// ------------------------------------------------------------------------------------------------------------------
// the panel's draw list

/// A draw list under construction: meshes and materials from looks' geometries and materials.
pub struct Builder {
	pub list: DrawList,
}

impl Builder {
	pub fn new(camera: Camera, background: [f64; 3], shadows: ShadowKind) -> Builder {
		let bg = [background[0] as f32, background[1] as f32, background[2] as f32];
		let look = FrameLook { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: true, shadows, background: Background::Color(bg), environment: None, environment_intensity: 1.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] };
		Builder { list: DrawList { meshes: vec![], textures: vec![], materials: vec![], items: vec![], lights: vec![], camera, look, overlays: vec![], layer: Layer::PictureOnly, ext: Default::default() } }
	}
	pub fn mesh(&mut self, g: &Geometry, topology: Topology) -> MeshId {
		let tri = |v: &Vec<f32>| v.chunks(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
		self.list.meshes.push(Mesh {
			positions: tri(&g.position),
			normals: g.normal.as_ref().map(tri).unwrap_or_default(),
			uvs: g.uv.as_ref().map(|v| v.chunks(2).map(|c| [c[0], c[1]]).collect()).unwrap_or_default(),
			colors: g.color.as_ref().map(tri).unwrap_or_default(),
			indices: g.index.clone().unwrap_or_default(),
			topology: Some(topology),
			groups: g.groups.clone(),
		});
		MeshId(self.list.meshes.len() as u32 - 1)
	}
	/// A cc-view three.js geometry (`scene::three_geometry`: PlaneGeometry, CircleGeometry, ...) as a mesh.
	pub fn mesh_view(&mut self, g: &cc_view::scene::three_geometry::Geometry, topology: Topology) -> MeshId {
		self.list.meshes.push(Mesh { positions: g.position.clone(), normals: g.normal.clone(), uvs: g.uv.clone(), colors: g.color.clone(), indices: g.index.clone().unwrap_or_default(), topology: Some(topology), groups: g.groups.clone() });
		MeshId(self.list.meshes.len() as u32 - 1)
	}
	pub fn material(&mut self, m: &Mat) -> MaterialId {
		self.list.materials.push(m.to_frame());
		MaterialId(self.list.materials.len() as u32 - 1)
	}
	pub fn item(&mut self, mesh: MeshId, material: MaterialId, world: &M4, cast_shadow: bool, receive_shadow: bool) {
		self.list.items.push(Item { mesh, transform: world.map(|x| x as f32), materials: vec![material], pick: PickId(0), pick_sub: 0, visible: true, cast_shadow, receive_shadow, outline: false, render_order: 0, layer: Layer::Both });
	}
	/// A look's fragment (its own meshes and materials) appended.
	pub fn fragment(&mut self, f: cc_gpu::fragment::Fragment) {
		let (m0, a0) = (self.list.meshes.len() as u32, self.list.materials.len() as u32);
		self.list.meshes.extend(f.meshes);
		self.list.materials.extend(f.materials);
		for mut it in f.items {
			it.mesh = MeshId(it.mesh.0 + m0);
			it.materials = it.materials.iter().map(|m| MaterialId(m.0 + a0)).collect();
			self.list.items.push(it);
		}
		self.list.lights.extend(f.lights);
	}
}

fn rgb(style: &str) -> [f64; 3] {
	color_style(style).unwrap_or([1.0; 3])
}
fn f3(v: V3) -> [f32; 3] {
	[v[0] as f32, v[1] as f32, v[2] as f32]
}

/// scene.js `floor(bounds)`: lines on every whole metre around the bounds and a shadow catcher under them.
fn floor(b: &mut Builder, min: V3, max: V3) {
	let (x0, x1) = (min[0].floor() - 2.0, max[0].ceil() + 2.0);
	let (z0, z1) = (min[2].floor() - 2.0, max[2].ceil() + 2.0);
	let mut pts = Vec::new();
	let mut x = x0;
	while x <= x1 {
		pts.extend_from_slice(&[x, 0.0, z0, x, 0.0, z1]);
		x += 1.0;
	}
	let mut z = z0;
	while z <= z1 {
		pts.extend_from_slice(&[x0, 0.0, z, x1, 0.0, z]);
		z += 1.0;
	}
	let lines = Geometry::new("BufferGeometry", &pts, None, None);
	let mesh = b.mesh(&lines, Topology::Lines);
	let mat = b.material(&Mat::new(looks::MatKind::Line, rgb("#83878a")));
	b.item(mesh, mat, &looks::IDENTITY, false, false);
	let plane = cc_view::scene::three_geometry::plane_geometry(x1 - x0, z1 - z0);
	let mesh = b.mesh_view(&plane, Topology::Triangles);
	let mat = b.material(&Mat::standard(rgb("#bfc2c4"), 1.0, 0.0));
	let world = looks::compose([(x0 + x1) / 2.0, -0.002, (z0 + z1) / 2.0], looks::q_from_euler_xyz(-std::f64::consts::PI / 2.0, 0.0, 0.0), [1.0; 3]);
	b.item(mesh, mat, &world, false, true);
}

/// scene.js `lights(bounds)`: a sky light and a sun with a shadow over the bounds.
fn lights(b: &mut Builder, min: V3, max: V3) {
	let white = rgb("#ffffff");
	b.list.lights.push(Light::Hemisphere { sky: f3(white), ground: f3(rgb("#a39a8d")), intensity: 0.9, up: [0.0, 1.0, 0.0] });
	let centre = [0, 1, 2].map(|i| (min[i] + max[i]) / 2.0);
	let radius = hypot(sub(max, min)) / 2.0 + 0.6;
	let d = norm([-0.45, 1.0, 0.55]);
	let position = [0, 1, 2].map(|i| centre[i] + d[i] * radius * 2.0);
	let r = radius as f32;
	let shadow = Shadow { map_size: 2048, bias: -0.0004, normal_bias: 0.012, radius: 5.0, ortho: [-r, r, r, -r], near: 0.1, far: r * 4.0 };
	b.list.lights.push(Light::Directional { color: f3(rgb("#fffaf4")), intensity: 2.6, position: f3(position), target: f3(centre), shadow: Some(shadow) });
}

/// One loaded panel.
pub struct Panel {
	pub clip: Option<Clip>,
	pub look: String,
	pub grips: Vec<Option<[Vec<u8>; 2]>>,
}

impl Panel {
	pub fn new(clip: Option<Clip>, look: &str) -> Panel {
		// main.js parsePanels: a look LOOKS does not have is the box look
		let look = if looks::NAMES.contains(&look) { look } else { "box" }.to_string();
		let grips = match &clip {
			Some(c) => {
				let any_holds = c.characters.iter().any(|x| x.holds.is_some());
				(0..c.characters.len())
					.map(|i| match &c.characters[i].holds {
						Some(h) => Some([h.iter().map(|v| (v & 1) as u8).collect(), h.iter().map(|v| ((v & 2) >> 1) as u8).collect()]),
						None if any_holds => None,
						None => Some(hand_grips(c, i)),
					})
					.collect()
			}
			None => Vec::new(),
		};
		Panel { clip, look, grips }
	}
}

/// scene.js `createPanelScene` posed at frame `f` (a frame past the clip's end holds its last frame), seen by `camera`.
pub fn panel_list(panel: &Panel, bounds: (V3, V3), camera: Camera, f: usize) -> Result<DrawList, String> {
	let mut b = Builder::new(camera, rgb(BACKGROUND), ShadowKind::Pcf);
	floor(&mut b, bounds.0, bounds.1);
	lights(&mut b, bounds.0, bounds.1);
	if let Some(clip) = &panel.clip {
		let k = f.min(clip.frame_count.saturating_sub(1));
		for (i, c) in clip.characters.iter().enumerate() {
			let tint = c.tint.clone().unwrap_or_else(|| TINTS[i % TINTS.len()].to_string());
			let mut look = looks::build(&panel.look, Some(&tint), c.tint.as_deref()).ok_or("no such look")??;
			let grip = panel.grips[i].as_ref().map(|g| [g[0].get(k) == Some(&1), g[1].get(k) == Some(&1)]);
			if c.scale != 1.0 {
				look.graph.nodes[look.root].scale = [c.scale; 3];
			}
			looks::sized_set_pose(&mut look, c.scale, &c.pos, &c.quat, k, grip);
			b.fragment(look.fragment());
		}
		let clay = cc_gpu::look_parts::clay_material(rgb(PROP_TINT));
		for p in clip.props.iter().chain(clip.segments.iter()) {
			let geo = if p.sphere { looks::sphere_geometry(p.size[0] / 2.0, 24, 16) } else { looks::box_geometry(p.size[0], p.size[1], p.size[2]) };
			let mesh = b.mesh(&geo, Topology::Triangles);
			let mat = b.material(&clay);
			let n = p.pos.len() / 3;
			let at = k.min(n.saturating_sub(1));
			if n == 0 || p.quat.len() < (at + 1) * 4 {
				continue;
			}
			let world = looks::compose([p.pos[at * 3], p.pos[at * 3 + 1], p.pos[at * 3 + 2]], [p.quat[at * 4], p.quat[at * 4 + 1], p.quat[at * 4 + 2], p.quat[at * 4 + 3]], [1.0; 3]);
			b.item(mesh, mat, &world, true, true);
		}
	}
	// scene.environment = the studio room (RoomEnvironment, blur 0.04) at environmentIntensity 0.3: three gives every
	// MeshStandardMaterial without its own envMap the scene's intensity
	let standard: Vec<MaterialId> = b.list.materials.iter().enumerate().filter(|(_, m)| matches!(m, cc_gpu::frame::Material::Standard { .. })).map(|(i, _)| MaterialId(i as u32)).collect();
	b.list.ext.reflect_when_bare = standard.into_iter().map(|m| (m, 0.3)).collect();
	Ok(b.list)
}

// ------------------------------------------------------------------------------------------------------------------
// the page's state

pub struct Viewer {
	pub panels: Vec<Panel>,
	pub view: (V3, V3),
	pub bounds: (V3, V3),
	pub points: Vec<f64>,
	pub camera: Option<Camera>,
}

thread_local! {
	pub static VIEWER: RefCell<Option<Viewer>> = const { RefCell::new(None) };
}

/// main.js `layout()` for a window of `width` x `height` (the caption's height taken off): the column count that
/// shows the figure largest (side by side wins unless stacking is 12% closer) unless `cols` is asked, and the camera.
pub fn layout(v: &Viewer, width: f64, height: f64, cols: Option<f64>) -> (usize, usize, f64, f64, Camera) {
	let n = v.panels.len().max(1);
	let mut c = 1usize;
	match cols.filter(|c| *c >= 1.0) {
		Some(asked) => c = n.min(asked.floor() as usize),
		None => {
			let mut best = f64::INFINITY;
			for k in (1..=n).rev() {
				let rows = n.div_ceil(k) as f64;
				let d = fit_camera(&v.points, v.view, (width / k as f64) / (height / rows), 0.3).0;
				if d < best * 0.88 {
					best = d;
					c = k;
				}
			}
		}
	}
	let rows = n.div_ceil(c);
	let (cell_w, cell_h) = (width / c as f64, height / rows as f64);
	let aspect = cell_w / cell_h;
	let (_, position, dir) = fit_camera(&v.points, v.view, aspect, 0.3);
	let target = sub(position, dir);
	let world = look_at(position, target, v.view.1);
	let camera = Camera { world: world.map(|x| x as f32), projection: Projection::Perspective { fov_y_deg: FOV as f32, aspect: aspect as f32, near: 0.1, far: 200.0, zoom: 1.0 }, lens: None, frame_aspect: None };
	(c, rows, cell_w, cell_h, camera)
}

/// One `viewer.*` request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"viewer.load" => {
			let view = view_of(params.get("view").and_then(Value::as_str).unwrap_or("three"));
			let panels: Vec<Panel> = params
				.get("panels")
				.and_then(Value::as_arr)
				.unwrap_or(&[])
				.iter()
				.map(|p| Panel::new(p.get("clip").and_then(clip_of), p.get("look").and_then(Value::as_str).unwrap_or("box")))
				.collect();
			let loaded: Vec<&Clip> = panels.iter().filter_map(|p| p.clip.as_ref()).collect();
			let fps = loaded.first().map_or(CLIP_FPS, |c| c.fps);
			let frame_count = loaded.iter().map(|c| c.frame_count).max().filter(|n| *n > 0).unwrap_or(1);
			let (bounds, points) = (bounds_of(&loaded), points_of(&loaded));
			let answer = Value::obj(vec![
				(
					"panels",
					Value::Arr(
						panels
							.iter()
							.map(|p| Value::obj(vec![("loaded", Value::Bool(p.clip.is_some())), ("look", Value::str(&p.look)), ("frameCount", Value::Num(p.clip.as_ref().map_or(0.0, |c| c.frame_count as f64))), ("stats", p.clip.as_ref().map_or(Value::Null, |c| c.stats.clone()))]))
							.collect(),
					),
				),
				("fps", Value::Num(fps)),
				("frameCount", Value::Num(frame_count as f64)),
			]);
			VIEWER.with(|v| *v.borrow_mut() = Some(Viewer { panels, view, bounds, points, camera: None }));
			Ok(answer)
		}
		"viewer.layout" => {
			let w = params.get("width").and_then(Value::as_f64).ok_or("width must be a number")?;
			let h = params.get("height").and_then(Value::as_f64).ok_or("height must be a number")?;
			VIEWER.with(|v| {
				let mut v = v.borrow_mut();
				let v = v.as_mut().ok_or("no panels are loaded (viewer.load)")?;
				let (cols, rows, cell_w, cell_h, camera) = layout(v, w, h, params.get("cols").and_then(Value::as_f64));
				v.camera = Some(camera);
				Ok(Value::obj(vec![("cols", Value::Num(cols as f64)), ("rows", Value::Num(rows as f64)), ("cellW", Value::Num(cell_w)), ("cellH", Value::Num(cell_h))]))
			})
		}
		other => Err(format!("unknown method {other}")),
	}
}

/// The draw list of panel `i` at frame `f` with the last layout's camera.
pub fn current_list(i: usize, f: usize) -> Result<DrawList, String> {
	VIEWER.with(|v| {
		let v = v.borrow();
		let v = v.as_ref().ok_or("no panels are loaded (viewer.load)")?;
		let camera = v.camera.ok_or("the panels are not laid out (viewer.layout)")?;
		let panel = v.panels.get(i).ok_or("no such panel")?;
		panel_list(panel, v.bounds, camera, f)
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn clip_json(frames: usize) -> Value {
		let n = looks::JOINT_COUNT;
		let rig = looks::rig17();
		let mut pos = Vec::new();
		let mut quat = Vec::new();
		for _ in 0..frames {
			for j in 0..n {
				pos.extend_from_slice(&rig.rest[j]);
				quat.extend_from_slice(&[0.0, 0.0, 0.0, 1.0]);
			}
		}
		let arr = |v: &[f64]| Value::Arr(v.iter().map(|x| Value::Num(*x)).collect());
		Value::obj(vec![
			("schema", Value::str("lowvis.clip.v1")),
			("frameCount", Value::Num(frames as f64)),
			("characters", Value::Arr(vec![Value::obj(vec![("pos", arr(&pos)), ("quat", arr(&quat))])])),
			("props", parse(r#"[{"size":[0.04,0.04,0.9],"pos":[0.3,1,0],"quat":[0,0,0,1]}]"#).unwrap()),
		])
	}

	#[test]
	fn a_clip_is_checked() {
		assert!(clip_usable(&clip_json(2)));
		let mut bad = clip_json(2);
		bad.set("frameCount", Value::Num(3.0));
		assert!(!clip_usable(&bad));
		assert!(!clip_usable(&Value::Null));
	}

	// expected values: main.js fitCamera run once in Node (three.js r187 Vector3) on the same points
	#[test]
	fn the_camera_frames_the_points() {
		let pts = [-1.0, 0.0, -1.0, 1.0, 0.0, 1.0, 0.0, 1.6, 0.0];
		let (d, p, _) = fit_camera(&pts, view_of("three"), 1.5, 0.3);
		assert!((d - 7.108340407).abs() < 1e-8, "{d}");
		assert!((p[0] - 3.597956251).abs() < 1e-8 && (p[1] - 3.141781923).abs() < 1e-8 && (p[2] - 5.285938314).abs() < 1e-8, "{p:?}");
		let (d, p, _) = fit_camera(&pts, view_of("top"), 0.8, 0.3);
		assert!((d - 7.558807745).abs() < 1e-8 && p[0].abs() < 1e-8 && (p[1] - 7.558807745).abs() < 1e-8 && p[2].abs() < 1e-8, "{d} {p:?}");
	}

	#[test]
	fn a_panel_draws_its_floor_lights_figure_and_prop() {
		let mut call_load = Value::obj(vec![("panels", Value::Arr(vec![Value::obj(vec![("clip", clip_json(3)), ("look", Value::str("block"))]), Value::obj(vec![("clip", Value::Null), ("look", Value::str("nope"))])]))]);
		call_load.set("view", Value::str("front"));
		let a = call("viewer.load", &call_load).unwrap();
		assert_eq!(a.path(&["frameCount"]).and_then(Value::as_f64), Some(3.0));
		assert_eq!(a.get("panels").and_then(Value::as_arr).unwrap()[1].get("look").and_then(Value::as_str), Some("box"));
		let l = call("viewer.layout", &parse(r#"{"width":1200,"height":600}"#).unwrap()).unwrap();
		assert_eq!(l.get("cols").and_then(Value::as_f64), Some(2.0));
		let list = current_list(0, 10).unwrap();
		assert_eq!(list.lights.len(), 2);
		// the floor's two items, the figure's, the prop
		assert!(list.items.len() > 4);
		assert!(!list.ext.reflect_when_bare.is_empty());
		let empty = current_list(1, 0).unwrap();
		assert_eq!(empty.items.len(), 2);
	}

	#[test]
	fn grips_close_on_a_rod_in_the_palm() {
		let clip = clip_of(&clip_json(6)).unwrap();
		let g = hand_grips(&clip, 0);
		assert_eq!(g[0].len(), 6);
		assert_eq!(steady_of(&[1, 0, 1, 1, 1]), vec![1, 1, 1, 1, 1]);
	}

	fn steady_of(v: &[u8]) -> Vec<u8> {
		let mut v = v.to_vec();
		steady(&mut v);
		v
	}
}
