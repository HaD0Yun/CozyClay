//! three.js r187 `examples/jsm/controls/TransformControls.js` (MIT), the controls Sculpt mode's part gizmo drives
//! (sculpt-part-gizmo.jsx): the pickers, the drag plane, the pointer handlers (`pointerHover`, `pointerDown`,
//! `pointerMove`, `pointerUp`), `attach` / `detach`, and what each render lays out (`TransformControlsRoot`,
//! `TransformControlsGizmo` and `TransformControlsPlane` `updateMatrixWorld`): the handles' place, size, visibility
//! and highlight. Not ported: snapping (the page sets none), the orthographic camera branch (the turntable camera is
//! perspective), the pointer-lock pointer, `reset`, `setColors`, `setSpace` (the page keeps 'world').
//!
//! The controls hold the object they move as a proxy: its parent's world matrix (`parent_world`) and its own local
//! position, quaternion and scale, as the page's proxy `Object3D` under its base.
//!
//! A render lays the handles out from the camera and the object as they are then; the page renders between pointer
//! events, so a caller calls [`TransformControls::update`] after each event's effects and before the next event.
use crate::handles::raycast::{intersect, Geometry, Mesh, Side};
use crate::handles::three::{Eye, Ray};
use crate::camera::three_math::{camera_look_at_quaternion, Vector3};
use crate::scene::three_object::{self as t, M4, Q, V3};
use crate::types::CamState;
use cc_doc::math;
use std::rc::Rc;

const PI: f64 = math::PI;

/// TransformControls' modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
	Translate,
	Rotate,
	Scale,
}

impl Mode {
	pub fn name(self) -> &'static str {
		match self {
			Mode::Translate => "translate",
			Mode::Rotate => "rotate",
			Mode::Scale => "scale",
		}
	}
	fn index(self) -> usize {
		self as usize
	}
}

/// What the controls dispatched during one handler.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
	MouseDown,
	ObjectChange,
	MouseUp,
	DraggingChanged(bool),
}

/// The pointer as `_getPointer` gives it: normalized device coordinates and the button.
#[derive(Debug, Clone, Copy)]
pub struct Pointer {
	pub x: f64,
	pub y: f64,
	pub button: i32,
}

/// A gizmo material (MeshBasicMaterial or LineBasicMaterial with depthTest off): colour and opacity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
	pub color: u32,
	pub opacity: f64,
}

const INVISIBLE: Paint = Paint { color: 0xffffff, opacity: 0.15 };
const HELPER: Paint = Paint { color: 0xffffff, opacity: 0.5 };
const RED: Paint = Paint { color: 0xff0000, opacity: 1.0 };
const GREEN: Paint = Paint { color: 0x00ff00, opacity: 1.0 };
const BLUE: Paint = Paint { color: 0x0000ff, opacity: 1.0 };
const RED_T: Paint = Paint { color: 0xff0000, opacity: 0.5 };
const GREEN_T: Paint = Paint { color: 0x00ff00, opacity: 0.5 };
const BLUE_T: Paint = Paint { color: 0x0000ff, opacity: 0.5 };
const WHITE_T: Paint = Paint { color: 0xffffff, opacity: 0.25 };
const YELLOW_T: Paint = Paint { color: 0xffff00, opacity: 0.25 };
const GRAY: Paint = Paint { color: 0x787878, opacity: 1.0 };
/// `materialLib.active`.
const ACTIVE: u32 = 0xffff00;

/// One handle of a gizmo, picker or helper group: its name and tag, its geometry (the definition's transform baked
/// in, Float32), its material, and its layout of the last render.
#[derive(Debug, Clone)]
pub struct Handle {
	pub name: &'static str,
	pub helper: bool,
	/// A `Line` (drawn as line segments) rather than a mesh.
	pub line: bool,
	pub geometry: Rc<Geometry>,
	pub paint: Paint,
	pub visible: bool,
	pub position: V3,
	pub quaternion: Q,
	pub scale: V3,
	/// The material's colour and opacity this render (the highlight).
	pub shown: Paint,
}

impl Handle {
	pub fn world(&self) -> M4 {
		t::compose(self.position, self.quaternion, self.scale)
	}
}

// ------------------------------------------------------------------------------------------------ geometry

fn rot_x(a: f64) -> M4 {
	let (c, s) = (math::cos(a), math::sin(a));
	[1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}
fn rot_y(a: f64) -> M4 {
	let (c, s) = (math::cos(a), math::sin(a));
	[c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}
fn translation(x: f64, y: f64, z: f64) -> M4 {
	[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
}

/// `BufferGeometry.applyMatrix4` on the positions (stored back as Float32).
fn applied(g: &Geometry, m: &M4) -> Geometry {
	let positions = g.positions.iter().map(|p| {
		let (x, y, z) = (p[0], p[1], p[2]);
		let w = 1.0 / (m[3] * x + m[7] * y + m[11] * z + m[15]);
		let v = [(m[0] * x + m[4] * y + m[8] * z + m[12]) * w, (m[1] * x + m[5] * y + m[9] * z + m[13]) * w, (m[2] * x + m[6] * y + m[10] * z + m[14]) * w];
		[v[0] as f32 as f64, v[1] as f32 as f64, v[2] as f32 as f64]
	});
	Geometry::new_exact(positions.collect(), g.index.clone())
}

fn from_three(g: &crate::scene::three_geometry::Geometry) -> Geometry {
	let positions = g.position.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect::<Vec<_>>();
	let index = match &g.index {
		Some(i) => i.iter().map(|k| *k as usize).collect(),
		None => (0..positions.len()).collect(),
	};
	Geometry::new_exact(positions, index)
}

fn box_g(w: f64, h: f64, d: f64) -> Geometry {
	from_three(&crate::scene::three_geometry::box_geometry(w, h, d))
}

/// `new OctahedronGeometry(radius, detail)` (PolyhedronGeometry, non-indexed).
fn octahedron(radius: f64, detail: usize) -> Geometry {
	let vertices = [1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0];
	let indices = [0, 2, 4, 0, 4, 3, 0, 3, 5, 0, 5, 2, 1, 2, 5, 1, 5, 3, 1, 3, 4, 1, 4, 2];
	let g = cc_shape::three_polyhedron::polyhedron_geometry(&vertices, &indices, radius, detail);
	let p = g.attribute("position").map(|a| a.array.clone()).unwrap_or_default();
	let positions: Vec<V3> = p.chunks(3).map(|c| [c[0] as f32 as f64, c[1] as f32 as f64, c[2] as f32 as f64]).collect();
	let n = positions.len();
	Geometry::new_exact(positions, (0..n).collect())
}

/// A two-point line geometry (`[0,0,0, 1,0,0]` or `[0,0,0, 1,1,1]`).
fn line(to: V3) -> Geometry {
	Geometry::new_exact(vec![[0.0; 3], to], vec![0, 1])
}

/// The gizmo's `CircleGeometry(radius, arc)`: a thin torus turned to face +x.
fn circle(radius: f64, arc: f64) -> Geometry {
	let g = Geometry::torus(radius, 0.0075, 3, 64, arc * PI * 2.0);
	let g = applied(&g, &rot_y(PI / 2.0));
	applied(&g, &rot_x(PI / 2.0))
}

/// `new PlaneGeometry(width, height, widthSegments, heightSegments)` (Float32 positions).
fn plane_geometry(width: f64, height: f64, grid_x: usize, grid_y: usize) -> Geometry {
	let (wh, hh) = (width / 2.0, height / 2.0);
	let (sw, sh) = (width / grid_x as f64, height / grid_y as f64);
	let mut positions = Vec::new();
	for iy in 0..=grid_y {
		let y = iy as f64 * sh - hh;
		for ix in 0..=grid_x {
			let x = ix as f64 * sw - wh;
			positions.push([x as f32 as f64, -y as f32 as f64, 0.0]);
		}
	}
	let gx1 = grid_x + 1;
	let mut index = Vec::new();
	for iy in 0..grid_y {
		for ix in 0..grid_x {
			let a = ix + gx1 * iy;
			let b = ix + gx1 * (iy + 1);
			let c = (ix + 1) + gx1 * (iy + 1);
			let d = (ix + 1) + gx1 * iy;
			index.extend([a, b, d, b, c, d]);
		}
	}
	Geometry::new_exact(positions, index)
}

/// One definition row: the geometry, material, position, rotation (Euler XYZ), scale, helper tag, line.
struct Def(Geometry, Paint, Option<V3>, Option<V3>, Option<V3>, bool, bool);

fn mesh(g: &Geometry, p: Paint, pos: Option<V3>, rot: Option<V3>) -> Def {
	Def(g.clone(), p, pos, rot, None, false, false)
}
fn helper_line(g: &Geometry, pos: Option<V3>, rot: Option<V3>, scale: Option<V3>) -> Def {
	Def(g.clone(), HELPER, pos, rot, scale, true, true)
}

/// `setupGizmo(gizmoMap)`: for each name in order, its rows from the last to the first, the row's transform baked
/// into a copy of its geometry.
fn setup(map: Vec<(&'static str, Vec<Def>)>) -> Vec<Handle> {
	let mut out = Vec::new();
	for (name, rows) in map {
		for Def(g, paint, pos, rot, scale, helper, is_line) in rows.into_iter().rev() {
			let q = rot.map_or(t::q_from_euler([0.0; 3], t::Order::Xyz), |r| t::q_from_euler(r, t::Order::Xyz));
			let m = t::compose(pos.unwrap_or([0.0; 3]), q, scale.unwrap_or([1.0, 1.0, 1.0]));
			out.push(Handle {
				name,
				helper,
				line: is_line,
				geometry: Rc::new(applied(&g, &m)),
				paint,
				visible: true,
				position: [0.0; 3],
				quaternion: [0.0, 0.0, 0.0, 1.0],
				scale: [1.0, 1.0, 1.0],
				shown: paint,
			});
		}
	}
	out
}

/// The three groups of each mode (`gizmo`, `picker`, `helper`), built as the constructor builds them.
#[derive(Debug, Clone)]
pub struct Groups {
	pub gizmo: [Vec<Handle>; 3],
	pub picker: [Vec<Handle>; 3],
	pub helper: [Vec<Handle>; 3],
	/// `TransformControlsPlane`'s geometry (PlaneGeometry 100000 x 100000, 2 x 2 segments).
	pub plane: Rc<Geometry>,
}

thread_local! {
	static GROUPS: Groups = build_groups();
}

fn build_groups() -> Groups {
	let arrow = applied(&Geometry::cylinder(0.0, 0.04, 0.1, 12), &translation(0.0, 0.05, 0.0));
	let scale_handle = applied(&box_g(0.08, 0.08, 0.08), &translation(0.0, 0.04, 0.0));
	let line_g = line([1.0, 0.0, 0.0]);
	let line2 = applied(&Geometry::cylinder(0.0075, 0.0075, 0.5, 3), &translation(0.0, 0.25, 0.0));
	let cone = || Geometry::cylinder(0.2, 0.0, 0.6, 4);
	let plane_box = |s: f64| box_g(s, s, 0.01);
	let h = PI / 2.0;
	let gizmo_translate = vec![
		("X", vec![mesh(&arrow, RED, Some([0.5, 0.0, 0.0]), Some([0.0, 0.0, -h])), mesh(&arrow, RED, Some([-0.5, 0.0, 0.0]), Some([0.0, 0.0, h])), mesh(&line2, RED, Some([0.0, 0.0, 0.0]), Some([0.0, 0.0, -h]))]),
		("Y", vec![mesh(&arrow, GREEN, Some([0.0, 0.5, 0.0]), None), mesh(&arrow, GREEN, Some([0.0, -0.5, 0.0]), Some([PI, 0.0, 0.0])), mesh(&line2, GREEN, None, None)]),
		("Z", vec![mesh(&arrow, BLUE, Some([0.0, 0.0, 0.5]), Some([h, 0.0, 0.0])), mesh(&arrow, BLUE, Some([0.0, 0.0, -0.5]), Some([-h, 0.0, 0.0])), mesh(&line2, BLUE, None, Some([h, 0.0, 0.0]))]),
		("XYZ", vec![mesh(&octahedron(0.1, 0), WHITE_T, Some([0.0; 3]), None)]),
		("XY", vec![mesh(&plane_box(0.15), BLUE_T, Some([0.15, 0.15, 0.0]), None)]),
		("YZ", vec![mesh(&plane_box(0.15), RED_T, Some([0.0, 0.15, 0.15]), Some([0.0, h, 0.0]))]),
		("XZ", vec![mesh(&plane_box(0.15), GREEN_T, Some([0.15, 0.0, 0.15]), Some([-h, 0.0, 0.0]))]),
	];
	let picker_translate = vec![
		("X", vec![mesh(&cone(), INVISIBLE, Some([0.3, 0.0, 0.0]), Some([0.0, 0.0, -h])), mesh(&cone(), INVISIBLE, Some([-0.3, 0.0, 0.0]), Some([0.0, 0.0, h]))]),
		("Y", vec![mesh(&cone(), INVISIBLE, Some([0.0, 0.3, 0.0]), None), mesh(&cone(), INVISIBLE, Some([0.0, -0.3, 0.0]), Some([0.0, 0.0, PI]))]),
		("Z", vec![mesh(&cone(), INVISIBLE, Some([0.0, 0.0, 0.3]), Some([h, 0.0, 0.0])), mesh(&cone(), INVISIBLE, Some([0.0, 0.0, -0.3]), Some([-h, 0.0, 0.0]))]),
		("XYZ", vec![mesh(&octahedron(0.2, 0), INVISIBLE, None, None)]),
		("XY", vec![mesh(&plane_box(0.2), INVISIBLE, Some([0.15, 0.15, 0.0]), None)]),
		("YZ", vec![mesh(&plane_box(0.2), INVISIBLE, Some([0.0, 0.15, 0.15]), Some([0.0, h, 0.0]))]),
		("XZ", vec![mesh(&plane_box(0.2), INVISIBLE, Some([0.15, 0.0, 0.15]), Some([-h, 0.0, 0.0]))]),
	];
	let helper_translate = vec![
		("START", vec![Def(octahedron(0.01, 2), HELPER, None, None, None, true, false)]),
		("END", vec![Def(octahedron(0.01, 2), HELPER, None, None, None, true, false)]),
		("DELTA", vec![helper_line(&line([1.0, 1.0, 1.0]), None, None, None)]),
		("X", vec![helper_line(&line_g, Some([-1e3, 0.0, 0.0]), None, Some([1e6, 1.0, 1.0]))]),
		("Y", vec![helper_line(&line_g, Some([0.0, -1e3, 0.0]), Some([0.0, 0.0, h]), Some([1e6, 1.0, 1.0]))]),
		("Z", vec![helper_line(&line_g, Some([0.0, 0.0, -1e3]), Some([0.0, -h, 0.0]), Some([1e6, 1.0, 1.0]))]),
	];
	let gizmo_rotate = vec![
		("XYZE", vec![mesh(&circle(0.5, 1.0), GRAY, None, Some([0.0, h, 0.0]))]),
		("X", vec![mesh(&circle(0.5, 0.5), RED, None, None)]),
		("Y", vec![mesh(&circle(0.5, 0.5), GREEN, None, Some([0.0, 0.0, -h]))]),
		("Z", vec![mesh(&circle(0.5, 0.5), BLUE, None, Some([0.0, h, 0.0]))]),
		("E", vec![mesh(&circle(0.75, 1.0), YELLOW_T, None, Some([0.0, h, 0.0]))]),
	];
	let helper_rotate = vec![("AXIS", vec![helper_line(&line_g, Some([-1e3, 0.0, 0.0]), None, Some([1e6, 1.0, 1.0]))])];
	let picker_rotate = vec![
		("XYZE", vec![mesh(&Geometry::sphere(0.25, 10, 8), INVISIBLE, None, None)]),
		("X", vec![mesh(&Geometry::torus(0.5, 0.1, 4, 24, PI * 2.0), INVISIBLE, Some([0.0; 3]), Some([0.0, -h, -h]))]),
		("Y", vec![mesh(&Geometry::torus(0.5, 0.1, 4, 24, PI * 2.0), INVISIBLE, Some([0.0; 3]), Some([h, 0.0, 0.0]))]),
		("Z", vec![mesh(&Geometry::torus(0.5, 0.1, 4, 24, PI * 2.0), INVISIBLE, Some([0.0; 3]), Some([0.0, 0.0, -h]))]),
		("E", vec![mesh(&Geometry::torus(0.75, 0.1, 2, 24, PI * 2.0), INVISIBLE, None, None)]),
	];
	let gizmo_scale = vec![
		("X", vec![mesh(&scale_handle, RED, Some([0.5, 0.0, 0.0]), Some([0.0, 0.0, -h])), mesh(&line2, RED, Some([0.0; 3]), Some([0.0, 0.0, -h])), mesh(&scale_handle, RED, Some([-0.5, 0.0, 0.0]), Some([0.0, 0.0, h]))]),
		("Y", vec![mesh(&scale_handle, GREEN, Some([0.0, 0.5, 0.0]), None), mesh(&line2, GREEN, None, None), mesh(&scale_handle, GREEN, Some([0.0, -0.5, 0.0]), Some([0.0, 0.0, PI]))]),
		("Z", vec![mesh(&scale_handle, BLUE, Some([0.0, 0.0, 0.5]), Some([h, 0.0, 0.0])), mesh(&line2, BLUE, Some([0.0; 3]), Some([h, 0.0, 0.0])), mesh(&scale_handle, BLUE, Some([0.0, 0.0, -0.5]), Some([-h, 0.0, 0.0]))]),
		("XY", vec![mesh(&plane_box(0.15), BLUE_T, Some([0.15, 0.15, 0.0]), None)]),
		("YZ", vec![mesh(&plane_box(0.15), RED_T, Some([0.0, 0.15, 0.15]), Some([0.0, h, 0.0]))]),
		("XZ", vec![mesh(&plane_box(0.15), GREEN_T, Some([0.15, 0.0, 0.15]), Some([-h, 0.0, 0.0]))]),
		("XYZ", vec![mesh(&box_g(0.1, 0.1, 0.1), WHITE_T, None, None)]),
	];
	let picker_scale = vec![
		("X", vec![mesh(&cone(), INVISIBLE, Some([0.3, 0.0, 0.0]), Some([0.0, 0.0, -h])), mesh(&cone(), INVISIBLE, Some([-0.3, 0.0, 0.0]), Some([0.0, 0.0, h]))]),
		("Y", vec![mesh(&cone(), INVISIBLE, Some([0.0, 0.3, 0.0]), None), mesh(&cone(), INVISIBLE, Some([0.0, -0.3, 0.0]), Some([0.0, 0.0, PI]))]),
		("Z", vec![mesh(&cone(), INVISIBLE, Some([0.0, 0.0, 0.3]), Some([h, 0.0, 0.0])), mesh(&cone(), INVISIBLE, Some([0.0, 0.0, -0.3]), Some([-h, 0.0, 0.0]))]),
		("XY", vec![mesh(&plane_box(0.2), INVISIBLE, Some([0.15, 0.15, 0.0]), None)]),
		("YZ", vec![mesh(&plane_box(0.2), INVISIBLE, Some([0.0, 0.15, 0.15]), Some([0.0, h, 0.0]))]),
		("XZ", vec![mesh(&plane_box(0.2), INVISIBLE, Some([0.15, 0.0, 0.15]), Some([-h, 0.0, 0.0]))]),
		("XYZ", vec![mesh(&box_g(0.2, 0.2, 0.2), INVISIBLE, Some([0.0; 3]), None)]),
	];
	let helper_scale = vec![
		("X", vec![helper_line(&line_g, Some([-1e3, 0.0, 0.0]), None, Some([1e6, 1.0, 1.0]))]),
		("Y", vec![helper_line(&line_g, Some([0.0, -1e3, 0.0]), Some([0.0, 0.0, h]), Some([1e6, 1.0, 1.0]))]),
		("Z", vec![helper_line(&line_g, Some([0.0, 0.0, -1e3]), Some([0.0, -h, 0.0]), Some([1e6, 1.0, 1.0]))]),
	];
	Groups {
		gizmo: [setup(gizmo_translate), setup(gizmo_rotate), setup(gizmo_scale)],
		picker: [setup(picker_translate), setup(picker_rotate), setup(picker_scale)],
		helper: [setup(helper_translate), setup(helper_rotate), setup(helper_scale)],
		plane: Rc::new(plane_geometry(100000.0, 100000.0, 2, 2)),
	}
}

// ------------------------------------------------------------------------------------------------ the controls

/// The object the controls move: its parent's world matrix and its local transform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Proxy {
	pub parent_world: M4,
	pub position: V3,
	pub quaternion: Q,
	pub scale: V3,
}

impl Proxy {
	pub fn world(&self) -> M4 {
		t::mul(&self.parent_world, &t::compose(self.position, self.quaternion, self.scale))
	}
}

fn v_sub(a: V3, b: V3) -> V3 {
	t::sub(a, b)
}
fn v_len(a: V3) -> f64 {
	t::length(a)
}
fn v_normalize(a: V3) -> V3 {
	t::normalize(a)
}
fn v_div(a: V3, b: V3) -> V3 {
	[a[0] / b[0], a[1] / b[1], a[2] / b[2]]
}
fn v_mul(a: V3, b: V3) -> V3 {
	[a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
/// `Vector3.angleTo`.
fn angle_to(a: V3, b: V3) -> f64 {
	let denominator = math::sqrt(t::length_sq(a) * t::length_sq(b));
	if denominator == 0.0 {
		return PI / 2.0;
	}
	let theta = t::dot(a, b) / denominator;
	math::acos(theta.clamp(-1.0, 1.0))
}
/// `Matrix4.lookAt(eye, target, up)` then `Quaternion.setFromRotationMatrix`.
fn look_at_q(eye: V3, target: V3, up: V3) -> Q {
	camera_look_at_quaternion(Vector3::from_arr(eye), Vector3::from_arr(target), Vector3::from_arr(up)).to_arr()
}
fn q_axis_angle(axis: V3, angle: f64) -> Q {
	let half = angle / 2.0;
	let s = math::sin(half);
	[axis[0] * s, axis[1] * s, axis[2] * s, math::cos(half)]
}

/// TransformControls with its root, gizmo and plane.
#[derive(Debug, Clone)]
pub struct TransformControls {
	pub mode: Mode,
	pub axis: Option<&'static str>,
	pub dragging: bool,
	pub enabled: bool,
	pub size: f64,
	/// `space`: 'world' (true) or 'local'.
	pub world_space: bool,
	pub object: Option<Proxy>,
	/// `_root.visible` (attach shows it, detach hides it).
	pub root_visible: bool,
	pub world_position: V3,
	pub world_position_start: V3,
	pub world_quaternion: Q,
	pub world_quaternion_start: Q,
	pub camera_position: V3,
	pub camera_quaternion: Q,
	pub point_start: V3,
	pub point_end: V3,
	pub rotation_axis: V3,
	pub rotation_angle: f64,
	pub eye: V3,
	offset: V3,
	parent_quaternion: Q,
	parent_quaternion_inv: Q,
	parent_scale: V3,
	world_quaternion_inv: Q,
	position_start: V3,
	quaternion_start: Q,
	scale_start: V3,
	/// The handles of every mode, laid out by the last `update`.
	pub groups: Groups,
	/// The plane's world matrix as of the last `update`.
	pub plane_world: M4,
	/// The module's `_dirVector`: an axis no case names (none, or a rotate axis in translate) keeps the last one.
	plane_dir: V3,
	/// The camera of the last `update` (the raycaster's).
	pub camera: Option<Eye>,
	pub camera_fov: f64,
	pub camera_zoom: f64,
}

impl Default for TransformControls {
	fn default() -> Self {
		TransformControls::new()
	}
}

impl TransformControls {
	pub fn new() -> TransformControls {
		TransformControls {
			mode: Mode::Translate,
			axis: None,
			dragging: false,
			enabled: true,
			size: 1.0,
			world_space: true,
			object: None,
			root_visible: false,
			world_position: [0.0; 3],
			world_position_start: [0.0; 3],
			world_quaternion: [0.0, 0.0, 0.0, 1.0],
			world_quaternion_start: [0.0, 0.0, 0.0, 1.0],
			camera_position: [0.0; 3],
			camera_quaternion: [0.0, 0.0, 0.0, 1.0],
			point_start: [0.0; 3],
			point_end: [0.0; 3],
			rotation_axis: [0.0; 3],
			rotation_angle: 0.0,
			eye: [0.0; 3],
			offset: [0.0; 3],
			parent_quaternion: [0.0, 0.0, 0.0, 1.0],
			parent_quaternion_inv: [0.0, 0.0, 0.0, 1.0],
			parent_scale: [1.0, 1.0, 1.0],
			world_quaternion_inv: [0.0, 0.0, 0.0, 1.0],
			position_start: [0.0; 3],
			quaternion_start: [0.0, 0.0, 0.0, 1.0],
			scale_start: [1.0, 1.0, 1.0],
			groups: GROUPS.with(|g| g.clone()),
			plane_world: t::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0]),
			plane_dir: [0.0; 3],
			camera: None,
			camera_fov: 50.0,
			camera_zoom: 1.0,
		}
	}

	/// `attach(object)`.
	pub fn attach(&mut self, object: Proxy) {
		self.object = Some(object);
		self.root_visible = true;
	}

	/// `detach()`.
	pub fn detach(&mut self) {
		self.object = None;
		self.axis = None;
		self.root_visible = false;
	}

	/// `setMode(mode)`.
	pub fn set_mode(&mut self, mode: Mode) {
		self.mode = mode;
	}

	fn set_dragging(&mut self, on: bool, events: &mut Vec<Event>) {
		if self.dragging != on {
			self.dragging = on;
			events.push(Event::DraggingChanged(on));
		}
	}

	fn ray(&self, pointer: &Pointer) -> Option<Ray> {
		self.camera.as_ref().map(|e| e.ray([pointer.x, pointer.y]))
	}

	/// `pointerHover(pointer)`.
	pub fn pointer_hover(&mut self, pointer: &Pointer) {
		if self.object.is_none() || self.dragging {
			return;
		}
		let Some(ray) = self.ray(pointer) else { return };
		let pickers = &self.groups.picker[self.mode.index()];
		let meshes: Vec<Mesh> = pickers.iter().map(|h| Mesh { geometry: h.geometry.clone(), world: h.world(), layers: 1, side: Side::Front, key: h.name.to_string() }).collect();
		let hit = intersect(&ray, &meshes, 1).into_iter().find(|hit| pickers[hit.mesh].visible);
		self.axis = hit.map(|h| pickers[h.mesh].name);
	}

	fn plane_point(&self, ray: &Ray) -> Option<V3> {
		let mesh = Mesh { geometry: self.groups.plane.clone(), world: self.plane_world, layers: 1, side: Side::Double, key: String::new() };
		intersect(ray, &[mesh], 1).first().map(|h| h.point)
	}

	/// `pointerDown(pointer)`.
	pub fn pointer_down(&mut self, pointer: &Pointer, events: &mut Vec<Event>) {
		if self.object.is_none() || self.dragging || pointer.button != 0 {
			return;
		}
		if self.axis.is_some() {
			if let Some(point) = self.ray(pointer).and_then(|r| self.plane_point(&r)) {
				let object = self.object.unwrap();
				self.position_start = object.position;
				self.quaternion_start = object.quaternion;
				self.scale_start = object.scale;
				let (p, q, _s) = t::decompose(&object.world());
				self.world_position_start = p;
				self.world_quaternion_start = q;
				self.point_start = v_sub(point, self.world_position_start);
			}
			self.set_dragging(true, events);
			events.push(Event::MouseDown);
		}
	}

	/// `pointerMove(pointer)`.
	pub fn pointer_move(&mut self, pointer: &Pointer, events: &mut Vec<Event>) {
		let Some(axis) = self.axis else { return };
		let mode = self.mode;
		let world = if mode == Mode::Scale {
			false
		} else if matches!(axis, "E" | "XYZE" | "XYZ") {
			true
		} else {
			self.world_space
		};
		if self.object.is_none() || !self.dragging || pointer.button != -1 {
			return;
		}
		let Some(point) = self.ray(pointer).and_then(|r| self.plane_point(&r)) else { return };
		self.point_end = v_sub(point, self.world_position_start);
		let mut object = self.object.unwrap();
		match mode {
			Mode::Translate => {
				let mut offset = v_sub(self.point_end, self.point_start);
				let local = !world && axis != "XYZ";
				if local {
					offset = t::apply_quat(offset, self.world_quaternion_inv);
				}
				if !axis.contains('X') {
					offset[0] = 0.0;
				}
				if !axis.contains('Y') {
					offset[1] = 0.0;
				}
				if !axis.contains('Z') {
					offset[2] = 0.0;
				}
				offset = if local { v_div(t::apply_quat(offset, self.quaternion_start), self.parent_scale) } else { v_div(t::apply_quat(offset, self.parent_quaternion_inv), self.parent_scale) };
				self.offset = offset;
				object.position = t::add(offset, self.position_start);
				// minX..maxZ are -Infinity..Infinity: the clamp leaves every number as it is
			}
			Mode::Scale => {
				let ratio = if axis.contains("XYZ") {
					let mut d = v_len(self.point_end) / v_len(self.point_start);
					if t::dot(self.point_end, self.point_start) < 0.0 {
						d *= -1.0;
					}
					[d, d, d]
				} else {
					let a = t::apply_quat(self.point_start, self.world_quaternion_inv);
					let b = t::apply_quat(self.point_end, self.world_quaternion_inv);
					let mut r = v_div(b, a);
					if !axis.contains('X') {
						r[0] = 1.0;
					}
					if !axis.contains('Y') {
						r[1] = 1.0;
					}
					if !axis.contains('Z') {
						r[2] = 1.0;
					}
					r
				};
				object.scale = v_mul(self.scale_start, ratio);
			}
			Mode::Rotate => {
				self.offset = v_sub(self.point_end, self.point_start);
				let camera_position = self.camera.as_ref().map_or([0.0; 3], |c| c.position());
				let speed = 20.0 / math::sqrt(t::distance_sq(self.world_position, camera_position));
				let mut in_plane = false;
				if axis == "XYZE" {
					self.rotation_axis = v_normalize(t::cross(self.offset, self.eye));
					self.rotation_angle = t::dot(self.offset, t::cross(self.rotation_axis, self.eye)) * speed;
				} else if matches!(axis, "X" | "Y" | "Z") {
					let unit = match axis {
						"X" => [1.0, 0.0, 0.0],
						"Y" => [0.0, 1.0, 0.0],
						_ => [0.0, 0.0, 1.0],
					};
					self.rotation_axis = unit;
					let mut v = unit;
					if !world {
						v = t::apply_quat(v, self.world_quaternion);
					}
					v = t::cross(v, self.eye);
					if v_len(v) == 0.0 {
						in_plane = true;
					} else {
						self.rotation_angle = t::dot(self.offset, v_normalize(v)) * speed;
					}
				}
				if axis == "E" || in_plane {
					self.rotation_axis = self.eye;
					self.rotation_angle = angle_to(self.point_end, self.point_start);
					let start_norm = v_normalize(self.point_start);
					let end_norm = v_normalize(self.point_end);
					self.rotation_angle *= if t::dot(t::cross(end_norm, start_norm), self.eye) < 0.0 { 1.0 } else { -1.0 };
				}
				if !world && axis != "E" && axis != "XYZE" {
					object.quaternion = t::q_normalize(t::q_mul(self.quaternion_start, q_axis_angle(self.rotation_axis, self.rotation_angle)));
				} else {
					self.rotation_axis = t::apply_quat(self.rotation_axis, self.parent_quaternion_inv);
					object.quaternion = t::q_normalize(t::q_mul(q_axis_angle(self.rotation_axis, self.rotation_angle), self.quaternion_start));
				}
			}
		}
		self.object = Some(object);
		events.push(Event::ObjectChange);
	}

	/// `pointerUp(pointer)`.
	pub fn pointer_up(&mut self, pointer: &Pointer, events: &mut Vec<Event>) {
		if pointer.button != 0 {
			return;
		}
		if self.dragging && self.axis.is_some() {
			events.push(Event::MouseUp);
		}
		self.set_dragging(false, events);
		self.axis = None;
	}

	/// One render's layout (`_root.updateMatrixWorld`): the object's and camera's frames, the eye, the handles of the
	/// current mode and the plane.
	pub fn update(&mut self, camera: &CamState) {
		if let Some(object) = self.object {
			let (_pp, pq, ps) = t::decompose(&object.parent_world);
			self.parent_quaternion = pq;
			self.parent_scale = ps;
			let (wp, wq, _ws) = t::decompose(&object.world());
			self.world_position = wp;
			self.world_quaternion = wq;
			self.parent_quaternion_inv = t::q_invert(self.parent_quaternion);
			self.world_quaternion_inv = t::q_invert(self.world_quaternion);
		}
		let (cp, cq, _cs) = t::decompose(&camera.world);
		self.camera_position = cp;
		self.camera_quaternion = cq;
		self.eye = v_normalize(v_sub(self.camera_position, self.world_position));
		self.camera = Some(Eye::of(camera));
		self.camera_fov = camera.fov.unwrap_or(50.0);
		self.camera_zoom = camera.zoom;
		self.layout_gizmo();
		self.layout_plane();
	}

	fn layout_gizmo(&mut self) {
		let space_local = self.mode == Mode::Scale || !self.world_space;
		let quaternion = if space_local { self.world_quaternion } else { [0.0, 0.0, 0.0, 1.0] };
		let m = self.mode.index();
		let factor = math::sqrt(t::distance_sq(self.world_position, self.camera_position)) * (1.9 * math::tan(PI * self.camera_fov / 360.0) / self.camera_zoom).min(7.0);
		let unit_x = [1.0, 0.0, 0.0];
		let unit_y = [0.0, 1.0, 0.0];
		let unit_z = [0.0, 0.0, 1.0];
		let s = self.clone_state();
		for group in 0..3 {
			let handles = match group {
				0 => &mut self.groups.picker[m],
				1 => &mut self.groups.gizmo[m],
				_ => &mut self.groups.helper[m],
			};
			for handle in handles.iter_mut() {
				handle.visible = true;
				handle.quaternion = [0.0, 0.0, 0.0, 1.0];
				handle.position = s.world_position;
				let k = factor * s.size / 4.0;
				handle.scale = [k, k, k];
				if handle.helper {
					handle.visible = false;
					match handle.name {
						"AXIS" => {
							handle.visible = s.axis.is_some();
							let aligned = |u: V3| t::dot(t::apply_quat(u, quaternion), s.eye).abs() > 0.9;
							match s.axis {
								Some("X") => {
									handle.quaternion = t::q_mul(quaternion, t::q_from_euler([0.0, 0.0, 0.0], t::Order::Xyz));
									if aligned(unit_x) {
										handle.visible = false;
									}
								}
								Some("Y") => {
									handle.quaternion = t::q_mul(quaternion, t::q_from_euler([0.0, 0.0, PI / 2.0], t::Order::Xyz));
									if aligned(unit_y) {
										handle.visible = false;
									}
								}
								Some("Z") => {
									handle.quaternion = t::q_mul(quaternion, t::q_from_euler([0.0, PI / 2.0, 0.0], t::Order::Xyz));
									if aligned(unit_z) {
										handle.visible = false;
									}
								}
								Some("XYZE") => {
									let tq = t::q_from_euler([0.0, PI / 2.0, 0.0], t::Order::Xyz);
									handle.quaternion = t::q_mul(look_at_q([0.0; 3], s.rotation_axis, unit_y), tq);
									handle.visible = s.dragging;
								}
								Some("E") => handle.visible = false,
								_ => {}
							}
						}
						"START" => {
							handle.position = s.world_position_start;
							handle.visible = s.dragging;
						}
						"END" => {
							handle.position = s.world_position;
							handle.visible = s.dragging;
						}
						"DELTA" => {
							handle.position = s.world_position_start;
							handle.quaternion = s.world_quaternion_start;
							let v = t::scale(t::sub(t::add([1e-10, 1e-10, 1e-10], s.world_position_start), s.world_position), -1.0);
							handle.scale = t::apply_quat(v, t::q_invert(s.world_quaternion_start));
							handle.visible = s.dragging;
						}
						_ => {
							handle.quaternion = quaternion;
							handle.position = if s.dragging { s.world_position_start } else { s.world_position };
							if let Some(axis) = s.axis {
								handle.visible = axis.contains(handle.name);
							}
						}
					}
					continue;
				}
				handle.quaternion = quaternion;
				if matches!(s.mode, Mode::Translate | Mode::Scale) {
					let along = |u: V3| t::dot(t::apply_quat(u, quaternion), s.eye).abs();
					let hide = match handle.name {
						"X" => along(unit_x) > 0.99,
						"Y" => along(unit_y) > 0.99,
						"Z" => along(unit_z) > 0.99,
						"XY" => along(unit_z) < 0.2,
						"YZ" => along(unit_x) < 0.2,
						"XZ" => along(unit_y) < 0.2,
						_ => false,
					};
					if hide {
						handle.scale = [1e-10, 1e-10, 1e-10];
						handle.visible = false;
					}
				} else {
					let q2 = quaternion;
					let align = t::apply_quat(s.eye, t::q_invert(quaternion));
					if handle.name.contains('E') {
						handle.quaternion = look_at_q(s.eye, [0.0; 3], unit_y);
					}
					match handle.name {
						"X" => handle.quaternion = t::q_mul(q2, q_axis_angle(unit_x, math::atan2(-align[1], align[2]))),
						"Y" => handle.quaternion = t::q_mul(q2, q_axis_angle(unit_y, math::atan2(align[0], align[2]))),
						"Z" => handle.quaternion = t::q_mul(q2, q_axis_angle(unit_z, math::atan2(align[1], align[0]))),
						_ => {}
					}
				}
				// show* flags are all true; highlight the selected axis
				handle.shown = handle.paint;
				if s.enabled {
					if let Some(axis) = s.axis {
						if handle.name == axis || axis.chars().any(|a| handle.name.len() == 1 && handle.name.starts_with(a)) {
							handle.shown = Paint { color: ACTIVE, opacity: 1.0 };
						}
					}
				}
			}
		}
	}

	fn layout_plane(&mut self) {
		let local = self.mode == Mode::Scale || !self.world_space;
		let q = if local { self.world_quaternion } else { [0.0, 0.0, 0.0, 1.0] };
		let v1 = t::apply_quat([1.0, 0.0, 0.0], q);
		let v2 = t::apply_quat([0.0, 1.0, 0.0], q);
		let v3 = t::apply_quat([0.0, 0.0, 1.0], q);
		let mut align = v2;
		let mut dir = self.plane_dir;
		match self.mode {
			Mode::Translate | Mode::Scale => match self.axis {
				Some("X") => {
					align = t::cross(self.eye, v1);
					dir = t::cross(v1, align);
				}
				Some("Y") => {
					align = t::cross(self.eye, v2);
					dir = t::cross(v2, align);
				}
				Some("Z") => {
					align = t::cross(self.eye, v3);
					dir = t::cross(v3, align);
				}
				Some("XY") => dir = v3,
				Some("YZ") => dir = v1,
				Some("XZ") => {
					align = v3;
					dir = v2;
				}
				Some("XYZ") | Some("E") => dir = [0.0; 3],
				_ => {}
			},
			Mode::Rotate => dir = [0.0; 3],
		}
		self.plane_dir = dir;
		let quaternion = if v_len(dir) == 0.0 { self.camera_quaternion } else { look_at_q([0.0; 3], dir, align) };
		self.plane_world = t::compose(self.world_position, quaternion, [1.0, 1.0, 1.0]);
	}

	fn clone_state(&self) -> Snapshot {
		Snapshot {
			mode: self.mode,
			axis: self.axis,
			dragging: self.dragging,
			enabled: self.enabled,
			size: self.size,
			world_position: self.world_position,
			world_position_start: self.world_position_start,
			world_quaternion_start: self.world_quaternion_start,
			rotation_axis: self.rotation_axis,
			eye: self.eye,
		}
	}

	/// The handles a render draws (the current mode's gizmo and helper groups, visible ones, the root shown).
	pub fn drawn(&self) -> Vec<&Handle> {
		if !self.root_visible {
			return Vec::new();
		}
		let m = self.mode.index();
		self.groups.gizmo[m].iter().chain(self.groups.helper[m].iter()).filter(|h| h.visible).collect()
	}
}

struct Snapshot {
	mode: Mode,
	axis: Option<&'static str>,
	dragging: bool,
	enabled: bool,
	size: f64,
	world_position: V3,
	world_position_start: V3,
	world_quaternion_start: Q,
	rotation_axis: V3,
	eye: V3,
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::Value;

	/// The JS original over seeded drags (notes tool controls-record.mjs): `CC_SM_PARTS_CONTROLS=<controls-js.json>`.
	/// Prints `SM-PARTS-KERNEL CONTROLS same n of N` per kind.
	#[test]
	fn the_js_controls_corpus() {
		let Ok(path) = std::env::var("CC_SM_PARTS_CONTROLS") else { return };
		let all = cc_doc::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let nums = |v: Option<&Value>| -> Vec<f64> { v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default() };
		let close = |a: &[f64], b: &[f64], tol: f64| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol * x.abs().max(y.abs()).max(1.0));
		let (mut steps, mut axis_same, mut drag_same, mut events_same, mut object_same, mut object_near, mut cases_same) = (0, 0, 0, 0, 0, 0, 0);
		let mut kinds = std::collections::BTreeMap::<String, u32>::new();
		let started = std::time::Instant::now();
		let cases = all.get("cases").and_then(Value::as_arr).unwrap();
		for c in cases {
			let cam = c.get("camera").unwrap();
			let m16 = |v: Vec<f64>| -> M4 { let mut o = [0.0; 16]; o.copy_from_slice(&v); o };
			let p = nums(cam.get("position"));
			let q = nums(cam.get("quaternion"));
			let camera = CamState { kind: "PerspectiveCamera".into(), position: [p[0], p[1], p[2]], quaternion: [q[0], q[1], q[2], q[3]], up: [0.0, 1.0, 0.0], world: m16(nums(cam.get("world"))), projection: m16(nums(cam.get("projection"))), fov: cam.get("fov").and_then(Value::as_f64), aspect: None, near: 0.05, far: 100.0, zoom: cam.get("zoom").and_then(Value::as_f64).unwrap_or(1.0), ortho: None, view_offset: None };
			let proxy = c.get("proxy").unwrap();
			let (pp, pq, ps) = (nums(proxy.get("position")), nums(proxy.get("quaternion")), nums(proxy.get("scale")));
			let mut controls = TransformControls::new();
			controls.set_mode(match c.get("mode").and_then(Value::as_str) { Some("rotate") => Mode::Rotate, Some("scale") => Mode::Scale, _ => Mode::Translate });
			controls.attach(Proxy { parent_world: m16(nums(c.get("parent"))), position: [pp[0], pp[1], pp[2]], quaternion: [pq[0], pq[1], pq[2], pq[3]], scale: [ps[0], ps[1], ps[2]] });
			let mut all_same = true;
			for s in c.get("steps").and_then(Value::as_arr).unwrap() {
				steps += 1;
				controls.update(&camera);
				let pointer = Pointer { x: s.get("x").and_then(Value::as_f64).unwrap(), y: s.get("y").and_then(Value::as_f64).unwrap(), button: s.get("button").and_then(Value::as_f64).unwrap() as i32 };
				let mut events = Vec::new();
				match s.get("type").and_then(Value::as_str).unwrap() {
					"hover" => controls.pointer_hover(&pointer),
					"down" => {
						controls.pointer_hover(&pointer);
						controls.pointer_down(&pointer, &mut events);
					}
					"move" => {
						controls.pointer_hover(&pointer);
						controls.pointer_move(&pointer, &mut events);
					}
					_ => controls.pointer_up(&pointer, &mut events),
				}
				let names: Vec<String> = events.iter().map(|e| match e {
					Event::MouseDown => "mouseDown".to_string(),
					Event::MouseUp => "mouseUp".to_string(),
					Event::ObjectChange => "objectChange".to_string(),
					Event::DraggingChanged(on) => format!("dragging {on}"),
				}).collect();
				// the JS dispatches dragging-changed from the setter, before mouseDown and after mouseUp
				let js: Vec<String> = s.get("events").and_then(Value::as_arr).unwrap().iter().map(|e| e.as_str().unwrap().to_string()).collect();
				let mut sorted_js = js.clone();
				sorted_js.sort();
				let mut sorted = names.clone();
				sorted.sort();
				let o = controls.object.unwrap();
				let a = s.get("axis").and_then(Value::as_str);
				let ok_axis = a == controls.axis;
				let ok_drag = s.get("dragging").and_then(Value::as_bool) == Some(controls.dragging);
				let ok_events = sorted == sorted_js;
				let mine = [o.position.to_vec(), o.quaternion.to_vec(), o.scale.to_vec()].concat();
				let theirs = [nums(s.get("position")), nums(s.get("quaternion")), nums(s.get("scale"))].concat();
				let ok_object = close(&mine, &theirs, 1e-9);
				let near = close(&mine, &theirs, 1e-5);
				axis_same += ok_axis as u32;
				drag_same += ok_drag as u32;
				events_same += ok_events as u32;
				object_same += ok_object as u32;
				object_near += near as u32;
				if !ok_axis {
					*kinds.entry(format!("{} axis {:?} -> {:?}", c.get("mode").and_then(Value::as_str).unwrap(), a, controls.axis)).or_default() += 1;
				}
				if ok_axis && !near {
					*kinds.entry(format!("{} {} object", c.get("mode").and_then(Value::as_str).unwrap(), a.unwrap_or("-"))).or_default() += 1;
				}
				all_same &= ok_axis && ok_drag && ok_events && ok_object;
			}
			cases_same += all_same as u32;
		}
		println!("SM-PARTS-KERNEL CONTROLS cases same {cases_same} of {}", cases.len());
		println!("SM-PARTS-KERNEL CONTROLS steps {steps}: axis same {axis_same}, dragging same {drag_same}, events same {events_same}, proxy same {object_same} (1e-9), {object_near} (1e-5)");
		println!("SM-PARTS-KERNEL CONTROLS rust {} ms, js {} ms", started.elapsed().as_millis(), all.get("ms").and_then(Value::as_f64).unwrap_or(0.0).round());
		for (k, n) in kinds.iter().take(40) {
			println!("  {k}: {n}");
		}
	}
}
