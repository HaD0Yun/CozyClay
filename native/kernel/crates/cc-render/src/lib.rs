//! cc-render: a CPU rasteriser for the box-project look (CONTRACT.md, "Render look"). Measure lane.
//!
//! Draws what cc-measure measures: the interpreted objects' boxes and the box people at a frame, flat solid
//! colours, a ground plane with a 1 m grid and one fixed shade per face direction so depth reads. A per-sample
//! depth buffer, 2 x 2 samples per pixel. Integer and IEEE arithmetic only (cc_doc::math for anything else), so the
//! pixels are the same natively and in WASM.

use cc_doc::math;
use cc_doc::model::{Document, Form};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_measure::body::{PartSolid, World};
use cc_measure::camera::{self, Projector};
use cc_measure::geom::{self, SolidBox, V3};
use cc_measure::set::{parse_color, Set, GREY};
use cc_measure::{path, Camera};

pub mod figure;
mod font;
pub mod png;

/// An image: rows top to bottom, 4 bytes per pixel (red, green, blue, alpha), no premultiplication.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
}

/// What a picture looks through.
#[derive(Clone, Debug, PartialEq)]
pub enum View {
	/// The camera of the shot with this id at the request's frame (cc_measure::camera_at).
	Shot(String),
	/// The shot that owns the request's frame; `NotFound` when none does.
	ShotAtFrame,
	/// Straight down on the whole set and cast, fitted to the picture: a floor plan. +x is to the right and +z
	/// toward the bottom, as a camera above the floor sees it (the Studio's top view).
	Plan,
	/// A camera given in the request.
	Free(Camera),
	/// The whole timeline as the Studio's export records it (scope "timeline", src/domains/shots.js:404-406): each
	/// frame a shot owns through that shot's camera; a frame no shot owns through the camera of the last shot that
	/// ended before it, held at its last frame, else of the first shot at its first frame. The Studio draws such a
	/// frame through the camera its page held when the export started, which no document holds. `NotFound` when the
	/// scene has no shot. `timeline_frames` gives the frame count the Studio records.
	Timeline,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderRequest {
	pub view: View,
	pub frame: u32,
	/// Pixels, 16 to 4096 each.
	pub width: u32,
	pub height: u32,
}

/// Near plane of a perspective view, metres.
pub const NEAR: f64 = 0.05;
/// Nothing farther than this is drawn, metres (the ground stops there).
pub const FAR: f64 = 500.0;
/// Samples per pixel along each side.
const SS: u32 = 2;

const SKY: [u8; 3] = [0xdc, 0xdf, 0xe3];
const GROUND: [u8; 3] = [0xa9, 0xac, 0xb0];
const GRID: [u8; 3] = [0x8e, 0x91, 0x96];
const SURROUND: [u8; 3] = [0x1c, 0x1d, 0x20];
/// Half the width of a grid line, metres, and how far the grid shows.
const GRID_HALF_WIDTH: f64 = 0.012;
const GRID_FADE_M: f64 = 60.0;

fn invalid(message: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message)
}

/// The shade of a face by its world normal, in thousandths: top 1000, +-x 820, +-z 700, bottom 500, a turned face
/// blended by its normal's squared components.
fn shade(normal: V3) -> u32 {
	let (x2, y2, z2) = (normal[0] * normal[0], normal[1] * normal[1], normal[2] * normal[2]);
	let up = if normal[1] > 0.0 { 1.0 } else { 0.5 };
	let f = x2 * 0.82 + z2 * 0.7 + y2 * up;
	math::floor(f * 1000.0 + 0.5).max(0.0).min(1000.0) as u32
}

fn shaded(color: [u8; 3], milli: u32) -> [u8; 3] {
	[((color[0] as u32 * milli + 500) / 1000) as u8, ((color[1] as u32 * milli + 500) / 1000) as u8, ((color[2] as u32 * milli + 500) / 1000) as u8]
}

/// One box to draw.
struct Drawn {
	/// The record it belongs to: an object id or a character id.
	owner: String,
	solid: SolidBox,
	color: [u8; 3],
	/// A person: on the plan its front edge is drawn lighter.
	person: bool,
}

/// What a picture of a document reads once for any number of frames: the set and, in a human project, the bodies
/// with their decoded takes and the objects those takes move (cc_measure::body::World). Read-only, so the threads
/// of `render_frames_threaded` share one.
pub struct Prepared<'a> {
	doc: &'a Document,
	set: Set,
	world: Option<World<'a>>,
}

impl<'a> Prepared<'a> {
	pub fn of(doc: &'a Document) -> KernelResult<Prepared<'a>> {
		// a box project's rig rows are carried, not read or drawn (CONTRACT.md 2): its set is round 1's
		let world = if doc.form() == Form::Human { Some(World::of(doc)?) } else { None };
		Ok(Prepared { doc, set: Set::of(doc), world })
	}
}

fn scene_at(p: &Prepared, frame: u32) -> Vec<Drawn> {
	let drawn = |b: &cc_measure::set::SetBox| Drawn { owner: b.id.clone(), solid: b.solid.clone(), color: b.color, person: false };
	// an object a take moves stands where the take puts it at this frame, and is left out on a frame it hides it
	let mut out: Vec<Drawn> = match &p.world {
		Some(world) => world.set_at(frame).boxes.iter().map(drawn).collect(),
		None => p.set.boxes.iter().map(drawn).collect(),
	};
	for c in p.doc.characters().into_iter().filter(|c| c.is_box_person() && !c.hidden) {
		let place = path::root_path(&c, frame as f64);
		if let Some(solid) = path::person_solid(&place, path::scale_of(&c)) {
			out.push(Drawn { owner: c.id.clone(), solid, color: c.tint.as_deref().and_then(parse_color).unwrap_or(GREY), person: true });
		}
	}
	travel_drawn(p.doc, frame, &mut out);
	if let Some(world) = &p.world {
		for b in figure::boxes_of(p.doc, &world.bodies, frame) {
			let part = cc_body::PartBox { name: b.part.clone(), joint: 0, centre: b.centre, quat: b.quat, half: b.half };
			if let Some(solid) = PartSolid::of(&part).solid() {
				out.push(Drawn { owner: b.character_id, solid, color: b.rgb, person: false });
			}
		}
	}
	out
}

/// Things that move over time (cc_measure::travel, CONTRACT.md 20): each object on a route, or going with one, drawn
/// where it is at this frame, and each person riding one carried there with the boxes drawn for it.
fn travel_drawn(doc: &Document, frame: u32, out: &mut Vec<Drawn>) {
	for b in cc_measure::travel::boxes_at(doc, frame as f64) {
		out.push(Drawn { owner: b.id.clone(), solid: b.solid, color: b.color, person: false });
	}
	for (id, carry) in cc_measure::travel::riders_at(doc, frame as f64) {
		for d in out.iter_mut().filter(|d| d.owner == id) {
			if let Some(solid) = cc_measure::travel::carried_solid(&d.solid, &carry) {
				d.solid = solid;
			}
		}
	}
}

/// How samples map to rays: a perspective camera or a view straight down.
enum Lens {
	Perspective(Projector),
	/// Centre (x, z), metres per sample, and half the sample buffer's width and height.
	Plan { cx: f64, cz: f64, per: f64, hw: f64, hh: f64 },
}

/// A sample buffer of the drawn rectangle. A thread keeps one for all the frames it draws: when a frame's lens and
/// size are the last frame's, the ground under it is the same, and only the samples boxes were drawn over since are
/// drawn again (`ground`).
struct Target {
	w: usize,
	h: usize,
	color: Vec<[u8; 3]>,
	/// Larger is nearer: 1 / distance along the view axis for a perspective view, the height for the plan.
	depth: Vec<f64>,
	/// Which drawn box each sample shows (its index), NOTHING for ground and sky; empty when nothing reads it.
	owner: Vec<u32>,
	/// The bits of the lens and size the ground in the buffer was drawn for; empty when it holds no ground.
	ground_of: Vec<u64>,
	/// Per row, the samples `lo..hi` boxes may have been drawn over since the ground was drawn (none when lo >= hi).
	dirty: Vec<(usize, usize)>,
}

const NOTHING: u32 = u32::MAX;

impl Target {
	fn new() -> Target {
		Target { w: 0, h: 0, color: Vec::new(), depth: Vec::new(), owner: Vec::new(), ground_of: Vec::new(), dirty: Vec::new() }
	}

	/// A `w x h` buffer of sky, nothing drawn; with `owners`, which box each sample shows is kept too.
	fn blank(w: usize, h: usize, owners: bool) -> Target {
		let mut t = Target::new();
		t.size(w, h);
		t.color.fill(SKY);
		t.depth.fill(f64::NEG_INFINITY);
		if owners {
			t.owner = vec![NOTHING; w * h];
		}
		t
	}

	/// Makes the buffer `w x h`; a new size holds no ground. The same size keeps the buffer and what it holds.
	fn size(&mut self, w: usize, h: usize) {
		if (self.w, self.h) != (w, h) || self.color.len() != w * h {
			self.w = w;
			self.h = h;
			self.color.resize(w * h, SKY);
			self.depth.resize(w * h, f64::NEG_INFINITY);
			self.ground_of.clear();
			self.dirty.clear();
			self.dirty.resize(h, (usize::MAX, 0));
		}
	}
}

impl Lens {
	/// The sample position (x right, y down, in samples) and nearness of a world point; none behind the near plane.
	fn project(&self, p: V3, w: usize, h: usize) -> Option<(f64, f64, f64)> {
		match self {
			Lens::Perspective(pr) => {
				let c = pr.to_camera(p);
				if c[2] > -NEAR {
					return None;
				}
				let inv = 1.0 / -c[2];
				let nx = c[0] / (pr.aspect * pr.tan_v) * inv;
				let ny = c[1] / pr.tan_v * inv;
				Some(((nx + 1.0) * 0.5 * w as f64, (1.0 - ny) * 0.5 * h as f64, inv))
			}
			Lens::Plan { cx, cz, per, hw, hh } => {
				let _ = (w, h);
				Some(((p[0] - cx) / per + hw, (p[2] - cz) / per + hh, p[1]))
			}
		}
	}
}

fn edge(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
	(b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

/// A triangle of (x, y, nearness) vertices, filled with one colour where it is nearer than what is there. Pixel
/// centres on an edge belong to the triangle only on its top or left edges, so two triangles sharing an edge never
/// both draw a sample and never both leave it.
fn triangle(t: &mut Target, v: [(f64, f64, f64); 3], owner: u32, color: &dyn Fn(f64, f64) -> [u8; 3]) {
	let (a, b, c) = ((v[0].0, v[0].1), (v[1].0, v[1].1), (v[2].0, v[2].1));
	let mut area = edge(a, b, c);
	if area == 0.0 || !area.is_finite() {
		return;
	}
	let (p0, mut p1, mut p2) = (v[0], v[1], v[2]);
	if area < 0.0 {
		std::mem::swap(&mut p1, &mut p2);
		area = -area;
	}
	let (a, b, c) = ((p0.0, p0.1), (p1.0, p1.1), (p2.0, p2.1));
	let x0 = math::floor(a.0.min(b.0).min(c.0)).max(0.0) as usize;
	let x1 = (math::ceil(a.0.max(b.0).max(c.0)).max(0.0) as usize).min(t.w);
	let y0 = math::floor(a.1.min(b.1).min(c.1)).max(0.0) as usize;
	let y1 = (math::ceil(a.1.max(b.1).max(c.1)).max(0.0) as usize).min(t.h);
	// top-left rule in a y-down picture with counter-clockwise (positive area) winding
	let owns = |from: (f64, f64), to: (f64, f64)| {
		let (dx, dy) = (to.0 - from.0, to.1 - from.1);
		dy < 0.0 || (dy == 0.0 && dx > 0.0)
	};
	let (o0, o1, o2) = (owns(b, c), owns(c, a), owns(a, b));
	if x0 < x1 {
		for row in &mut t.dirty[y0.min(y1)..y1] {
			*row = (row.0.min(x0), row.1.max(x1));
		}
	}
	for y in y0..y1 {
		let py = y as f64 + 0.5;
		// along a row each edge's value only rises or only falls (rounding keeps the order), so the samples inside
		// are one run: the row ends at the first sample out after one in
		let mut entered = false;
		for x in x0..x1 {
			let p = (x as f64 + 0.5, py);
			let (w0, w1, w2) = (edge(b, c, p), edge(c, a, p), edge(a, b, p));
			let inside = |w: f64, own: bool| w > 0.0 || (w == 0.0 && own);
			if !(inside(w0, o0) && inside(w1, o1) && inside(w2, o2)) {
				if entered {
					break;
				}
				continue;
			}
			entered = true;
			let near = (w0 * p0.2 + w1 * p1.2 + w2 * p2.2) / area;
			let i = y * t.w + x;
			if near > t.depth[i] {
				t.depth[i] = near;
				t.color[i] = color(p.0, p.1);
				if let Some(o) = t.owner.get_mut(i) {
					*o = owner;
				}
			}
		}
	}
}

/// A polygon in camera space cut to the near plane (perspective only).
fn clip_near(points: &[V3]) -> Vec<V3> {
	let mut out = Vec::new();
	let n = points.len();
	for i in 0..n {
		let (a, b) = (points[i], points[(i + 1) % n]);
		let (fa, fb) = (a[2] + NEAR, b[2] + NEAR);
		if fa <= 0.0 {
			out.push(a);
		}
		if (fa <= 0.0) != (fb <= 0.0) {
			let t = fa / (fa - fb);
			out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, -NEAR]);
		}
	}
	out
}

fn draw_box(t: &mut Target, lens: &Lens, d: &Drawn, owner: u32) {
	for (normal, middle, axis, sign) in d.solid.faces() {
		// cull the faces that look away
		let facing = match lens {
			Lens::Perspective(p) => geom::dot(normal, geom::sub(p.eye, middle)) > 0.0,
			Lens::Plan { .. } => normal[1] > 1e-9,
		};
		if !facing {
			continue;
		}
		let (u, v) = match axis {
			0 => (1, 2),
			1 => (0, 2),
			_ => (0, 1),
		};
		let corner = |su: f64, sv: f64| {
			let mut l = [0.0; 3];
			l[axis] = sign;
			l[u] = su;
			l[v] = sv;
			geom::add(d.solid.center, geom::mul_v(&d.solid.axes, l))
		};
		let quad = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
		let base = shaded(d.color, shade(normal));
		let screen: Vec<(f64, f64, f64)> = match lens {
			Lens::Perspective(p) => {
				let cam: Vec<V3> = quad.iter().map(|q| p.to_camera(*q)).collect();
				clip_near(&cam)
					.into_iter()
					.map(|c| {
						let inv = 1.0 / -c[2];
						((c[0] / (p.aspect * p.tan_v) * inv + 1.0) * 0.5 * t.w as f64, (1.0 - c[1] / p.tan_v * inv) * 0.5 * t.h as f64, inv)
					})
					.collect()
			}
			Lens::Plan { .. } => quad.iter().filter_map(|q| lens.project(*q, t.w, t.h)).collect(),
		};
		if screen.len() < 3 {
			continue;
		}
		// a person's facing on the plan: the front tenth of its top face lighter
		let front = if d.person && matches!(lens, Lens::Plan { .. }) && normal[1] > 0.5 { Some(d.solid.clone()) } else { None };
		let color = |sx: f64, sy: f64| -> [u8; 3] {
			if let (Some(solid), Lens::Plan { cx, cz, per, hw, hh }) = (&front, lens) {
				let wx = cx + (sx - hw) * per;
				let wz = cz + (sy - hh) * per;
				let local = solid.local([wx, solid.center[1], wz]);
				if local[2] > 0.8 {
					return [((base[0] as u32 + 255) / 2) as u8, ((base[1] as u32 + 255) / 2) as u8, ((base[2] as u32 + 255) / 2) as u8];
				}
			}
			base
		};
		for k in 1..screen.len() - 1 {
			triangle(t, [screen[0], screen[k], screen[k + 1]], owner, &color);
		}
	}
}

/// The parts of a perspective lens's sample rays that depend on the column or on the row alone, computed once a
/// frame: a sample's ray `rot x (nx aspect tan_v, ny tan_v, -1)` is summed from them in the order `geom::mul_v`
/// sums it, so each ray has the bits it would have computed whole.
struct Rays {
	/// Per column, `rot[i][0] x nx aspect tan_v` for each row `i` of the turn.
	col: Vec<[f64; 3]>,
	/// Per row, `rot[i][1] x ny tan_v`.
	row: Vec<[f64; 3]>,
	/// `rot[i][2] x -1`.
	back: [f64; 3],
}

impl Rays {
	fn of(lens: &Lens, w: usize, h: usize) -> Option<Rays> {
		let Lens::Perspective(p) = lens else { return None };
		let col = (0..w)
			.map(|x| {
				let nx = (x as f64 + 0.5) / w as f64 * 2.0 - 1.0;
				let a = nx * p.aspect * p.tan_v;
				[p.rot[0][0] * a, p.rot[1][0] * a, p.rot[2][0] * a]
			})
			.collect();
		let row = (0..h)
			.map(|y| {
				let ny = 1.0 - (y as f64 + 0.5) / h as f64 * 2.0;
				let b = ny * p.tan_v;
				[p.rot[0][1] * b, p.rot[1][1] * b, p.rot[2][1] * b]
			})
			.collect();
		Some(Rays { col, row, back: [p.rot[0][2] * -1.0, p.rot[1][2] * -1.0, p.rot[2][2] * -1.0] })
	}
}

/// The ground or sky a sample shows through the lens (`rays` for a perspective one), and its nearness.
#[inline(always)]
fn ground_sample(lens: &Lens, rays: Option<&Rays>, x: usize, y: usize) -> ([u8; 3], f64) {
	// the point the sample's ray meets the ground at, the eye it is seen from (none on the plan) and its nearness
	let (hit, eye, near) = match (lens, rays) {
		(Lens::Perspective(p), Some(r)) => {
			let (c, w) = (r.col[x], r.row[y]);
			let dir = [c[0] + w[0] + r.back[0], c[1] + w[1] + r.back[1], c[2] + w[2] + r.back[2]];
			if !(p.eye[1] > 0.0 && dir[1] < 0.0) {
				return (SKY, f64::NEG_INFINITY);
			}
			let s = -p.eye[1] / dir[1];
			if s > FAR || s.is_nan() {
				return (SKY, f64::NEG_INFINITY);
			}
			(geom::add(p.eye, geom::scale(dir, s)), Some(p.eye), 1.0 / s)
		}
		(Lens::Plan { cx, cz, per, hw, hh }, _) => {
			let (sx, sy) = (x as f64 + 0.5, y as f64 + 0.5);
			([cx + (sx - hw) * per, 0.0, cz + (sy - hh) * per], None, 0.0)
		}
		(Lens::Perspective(_), None) => return (SKY, f64::NEG_INFINITY),
	};
	let fx = (hit[0] - math::floor(hit[0] + 0.5)).abs();
	let fz = (hit[2] - math::floor(hit[2] + 0.5)).abs();
	if !(fx < GRID_HALF_WIDTH || fz < GRID_HALF_WIDTH) {
		return (GROUND, near);
	}
	// the grid fades with the distance from the eye (none on the plan)
	let distance = match eye {
		Some(eye) => geom::length(geom::sub(hit, eye)),
		None => 0.0,
	};
	let fade = (1.0 - distance / GRID_FADE_M).max(0.0);
	if fade > 0.0 {
		let k = math::floor(fade * 1000.0) as u32;
		([((GRID[0] as u32 * k + GROUND[0] as u32 * (1000 - k) + 500) / 1000) as u8, ((GRID[1] as u32 * k + GROUND[1] as u32 * (1000 - k) + 500) / 1000) as u8, ((GRID[2] as u32 * k + GROUND[2] as u32 * (1000 - k) + 500) / 1000) as u8], near)
	} else {
		(GROUND, near)
	}
}

/// The bits a ground depends on: the lens and the buffer's size.
fn ground_key(lens: &Lens, w: usize, h: usize) -> Vec<u64> {
	let mut key = vec![w as u64, h as u64];
	match lens {
		Lens::Perspective(p) => {
			key.push(0);
			key.extend(p.eye.iter().chain(p.rot.iter().flatten()).chain([&p.tan_v, &p.aspect]).map(|f| f.to_bits()));
		}
		Lens::Plan { cx, cz, per, hw, hh } => {
			key.push(1);
			key.extend([cx, cz, per, hw, hh].iter().map(|f| f.to_bits()));
		}
	}
	key
}

/// Fills the buffer with ground and sky. When it already holds the ground of this lens and size, only the samples
/// boxes were drawn over since are drawn again: the same bytes as a whole new ground.
fn ground(t: &mut Target, lens: &Lens) {
	let key = ground_key(lens, t.w, t.h);
	let (w, h) = (t.w, t.h);
	let rays = Rays::of(lens, w, h);
	let again = t.ground_of == key;
	for y in 0..h {
		let (lo, hi) = if again { (t.dirty[y].0, t.dirty[y].1.min(w)) } else { (0, w) };
		for x in lo..hi {
			let (c, d) = ground_sample(lens, rays.as_ref(), x, y);
			t.color[y * w + x] = c;
			t.depth[y * w + x] = d;
		}
	}
	t.ground_of = key;
	t.dirty.clear();
	t.dirty.resize(h, (usize::MAX, 0));
}

fn check_size(width: u32, height: u32) -> KernelResult<()> {
	if !(16..=4096).contains(&width) || !(16..=4096).contains(&height) {
		return Err(invalid("a picture side is a whole number of pixels from 16 to 4096"));
	}
	Ok(())
}

/// The camera of a shot view at a frame.
fn camera_of(doc: &Document, view: &View, frame: u32) -> KernelResult<Option<Camera>> {
	match view {
		View::Shot(id) => camera::camera_at(doc, id, frame as f64).map(Some),
		View::ShotAtFrame => {
			let shots = doc.shots();
			let shot = camera::shot_at_frame(&shots, frame as f64).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no shot owns frame {frame}")))?;
			camera::camera_of_shot(doc, shot, frame as f64).map(Some)
		}
		View::Free(c) => Ok(Some(*c)),
		View::Plan => Ok(None),
		View::Timeline => {
			let shots = doc.shots();
			let at = frame as f64;
			if let Some(shot) = camera::shot_at_frame(&shots, at) {
				return camera::camera_of_shot(doc, shot, at).map(Some);
			}
			// a frame between or after shots holds the camera of the last shot before it; one before every shot the
			// first shot's opening camera
			let before = shots.iter().filter(|s| s.end_frame < at).max_by(|a, b| a.end_frame.partial_cmp(&b.end_frame).unwrap_or(std::cmp::Ordering::Equal));
			let first = shots.iter().min_by(|a, b| a.start_frame.partial_cmp(&b.start_frame).unwrap_or(std::cmp::Ordering::Equal));
			match (before, first) {
				(Some(shot), _) => camera::camera_of_shot(doc, shot, shot.end_frame).map(Some),
				(None, Some(shot)) => camera::camera_of_shot(doc, shot, shot.start_frame).map(Some),
				(None, None) => Err(KernelError::new(ErrorCode::NotFound, "the scene has no shot: the whole timeline has no camera to be drawn through (view plan draws it from the top)")),
			}
		}
	}
}

/// How many frames the Studio's export of the whole timeline records (src/domains/shots.js:406,
/// src/App.jsx:2933 currentRecordFrameCount, src/timeline-extent.js:11): the longest saved take of the cast when
/// any row holds one, else the timeline's length; never ending before a shot's last frame.
pub fn timeline_frames(doc: &Document) -> u32 {
	let takes = doc
		.characters()
		.iter()
		.filter(|c| c.has_take)
		.filter_map(|c| doc.character_value(&c.id).and_then(|r| r.path(&["motionTake", "spec", "frames"])).and_then(Value::as_finite))
		.filter(|f| *f > 0.0)
		.fold(0.0f64, f64::max);
	let extent = if takes > 0.0 { takes } else { doc.frame_count() as f64 };
	let shot_end = doc.shots().iter().map(|s| s.end_frame + 1.0).fold(0.0f64, f64::max);
	math::round(extent.max(shot_end)).max(1.0) as u32
}

/// The plan's centre and metres per pixel: the set's and the cast's boxes at the frame with a 10 % margin.
fn plan_fit(scene: &[Drawn], w: u32, h: u32) -> (f64, f64, f64) {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for d in scene {
		let (a, b) = d.solid.aabb();
		for k in 0..3 {
			lo[k] = lo[k].min(a[k]);
			hi[k] = hi[k].max(b[k]);
		}
	}
	if !lo[0].is_finite() {
		lo = [-2.0, 0.0, -2.0];
		hi = [2.0, 0.0, 2.0];
	}
	let (cx, cz) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
	let (sx, sz) = ((hi[0] - lo[0]).max(2.0) * 1.2, (hi[2] - lo[2]).max(2.0) * 1.2);
	let per = (sx / w as f64).max(sz / h as f64);
	(cx, cz, per)
}

/// One frame. `InvalidArgument` for a size outside 16..4096, `NotFound` for an unknown shot.
pub fn render(doc: &Document, request: &RenderRequest) -> KernelResult<Image> {
	check_size(request.width, request.height)?;
	render_prepared(&Prepared::of(doc)?, request)
}

/// `render` of a document read once (`Prepared::of`).
pub fn render_prepared(p: &Prepared, request: &RenderRequest) -> KernelResult<Image> {
	let mut t = Target::new();
	let mut rgba = Vec::new();
	draw_frame(p, request, &mut t, &mut rgba, 4)?;
	Ok(Image { width: request.width, height: request.height, rgba })
}

/// One frame drawn in the thread's buffer `t` and averaged into `out`, `channels` bytes a pixel: 4 is red, green,
/// blue and alpha (always 255), 3 the same without alpha. `out` is resized to the picture.
fn draw_frame(p: &Prepared, request: &RenderRequest, t: &mut Target, out: &mut Vec<u8>, channels: usize) -> KernelResult<()> {
	check_size(request.width, request.height)?;
	let (doc, width, height) = (p.doc, request.width, request.height);
	let scene = scene_at(p, request.frame);
	let camera = camera_of(doc, &request.view, request.frame)?;
	// the drawn rectangle: the whole picture for the plan, the stage's frame letterboxed for a camera
	let (rx, ry, rw, rh) = match &camera {
		None => (0u32, 0u32, width, height),
		Some(c) => {
			let aspect = if c.aspect.is_finite() && c.aspect > 0.0 { c.aspect } else { 16.0 / 9.0 };
			if width as f64 / height as f64 > aspect {
				let rw = (math::round(height as f64 * aspect) as u32).max(1).min(width);
				((width - rw) / 2, 0, rw, height)
			} else {
				let rh = (math::round(width as f64 / aspect) as u32).max(1).min(height);
				(0, (height - rh) / 2, width, rh)
			}
		}
	};
	let (w, h) = ((rw * SS) as usize, (rh * SS) as usize);
	let lens = match &camera {
		Some(c) => Lens::Perspective(Projector::of(c)),
		None => {
			let (cx, cz, per) = plan_fit(&scene, rw, rh);
			Lens::Plan { cx, cz, per: per / SS as f64, hw: w as f64 * 0.5, hh: h as f64 * 0.5 }
		}
	};
	t.size(w, h);
	ground(t, &lens);
	for (i, d) in scene.iter().enumerate() {
		draw_box(t, &lens, d, i as u32);
	}
	// average the samples into pixels, the surround outside the drawn rectangle
	out.clear();
	out.resize((width * height) as usize * channels, 255);
	let (rx, ry, rw, rh) = (rx as usize, ry as usize, rw as usize, rh as usize);
	let n = SS * SS;
	for (y, row) in out.chunks_exact_mut(width as usize * channels).enumerate() {
		for (x, px) in row.chunks_exact_mut(channels).enumerate() {
			px[..3].copy_from_slice(&SURROUND);
			if y < ry || y >= ry + rh || x < rx || x >= rx + rw {
				continue;
			}
			let (lx, ly) = ((x - rx) * SS as usize, (y - ry) * SS as usize);
			let mut sum = [0u32; 3];
			for dy in 0..SS as usize {
				for s in &t.color[(ly + dy) * w + lx..(ly + dy) * w + lx + SS as usize] {
					for k in 0..3 {
						sum[k] += s[k] as u32;
					}
				}
			}
			px[..3].copy_from_slice(&[((sum[0] + n / 2) / n) as u8, ((sum[1] + n / 2) / n) as u8, ((sum[2] + n / 2) / n) as u8]);
		}
	}
	Ok(())
}

/// Which record each pixel of a camera's picture shows, one sample per pixel, the picture `width x height` taken
/// whole at the camera's own aspect (no letterbox): the record ids, and per pixel the index into them or `None` for
/// ground and sky. With `only`, the other records are left out of the drawing. For checks of what the camera shows
/// (the `view` facts are computed again from these pixels by examples/check_views.rs).
pub fn coverage(doc: &Document, camera: &Camera, frame: u32, width: u32, height: u32, only: Option<&str>) -> KernelResult<(Vec<String>, Vec<Option<u32>>)> {
	check_size(width, height)?;
	let scene: Vec<Drawn> = scene_at(&Prepared::of(doc)?, frame).into_iter().filter(|d| only.map(|id| d.owner == id).unwrap_or(true)).collect();
	let (w, h) = (width as usize, height as usize);
	let lens = Lens::Perspective(Projector::of(camera));
	let mut t = Target::blank(w, h, true);
	for (i, d) in scene.iter().enumerate() {
		draw_box(&mut t, &lens, d, i as u32);
	}
	let mut ids: Vec<String> = Vec::new();
	let mut index_of = Vec::new();
	for d in &scene {
		let at = match ids.iter().position(|id| *id == d.owner) {
			Some(at) => at,
			None => {
				ids.push(d.owner.clone());
				ids.len() - 1
			}
		};
		index_of.push(at as u32);
	}
	Ok((ids, t.owner.iter().map(|o| if *o == NOTHING { None } else { Some(index_of[*o as usize]) }).collect()))
}

/// Several frames of one view as tiles of one picture, left to right then top to bottom, each tile with its
/// frame number drawn in a corner: what the agent's `render sheet` shows. `frames` holds 1 to 8 frames.
pub fn render_sheet(doc: &Document, view: &View, frames: &[u32], width: u32, height: u32) -> KernelResult<Image> {
	check_size(width, height)?;
	if frames.is_empty() || frames.len() > 8 {
		return Err(invalid("a sheet shows 1 to 8 frames"));
	}
	let cols = frames.len().min(4) as u32;
	let rows = (frames.len() as u32).div_ceil(cols);
	let (tw, th) = (width / cols, height / rows);
	if tw < 16 || th < 16 {
		return Err(invalid("a sheet tile would be under 16 pixels"));
	}
	let mut rgba = vec![0u8; (width * height * 4) as usize];
	for px in rgba.chunks_mut(4) {
		px.copy_from_slice(&[SURROUND[0], SURROUND[1], SURROUND[2], 255]);
	}
	let prepared = Prepared::of(doc)?;
	let mut target = Target::new();
	for (i, frame) in frames.iter().enumerate() {
		let mut tile = Image { width: tw, height: th, rgba: Vec::new() };
		draw_frame(&prepared, &RenderRequest { view: view.clone(), frame: *frame, width: tw, height: th }, &mut target, &mut tile.rgba, 4)?;
		font::label(&mut tile, &format!("{frame}"));
		let (ox, oy) = ((i as u32 % cols) * tw, (i as u32 / cols) * th);
		for y in 0..th {
			let from = (y * tw * 4) as usize;
			let to = (((oy + y) * width + ox) * 4) as usize;
			rgba[to..to + (tw * 4) as usize].copy_from_slice(&tile.rgba[from..from + (tw * 4) as usize]);
		}
	}
	Ok(Image { width, height, rgba })
}

/// Frames `from..=to` of a view as PNG files `<dir>/frame-000000.png` (the frame number, six digits), written
/// one by one; answers the file paths in frame order. At 24 fps for an outside encoder. Native only:
/// `ErrorCode::Unsupported` in WASM.
pub fn render_frames(doc: &Document, view: &View, from: u32, to: u32, width: u32, height: u32, dir: &str) -> KernelResult<Vec<String>> {
	render_frames_threaded(doc, view, from, to, width, height, dir, 1)
}

/// The threads a request of `threads` uses for `frames` frames: 0 is one per core the machine reports (1 when it
/// reports none), never more than the frames.
pub fn thread_count(threads: u32, frames: u32) -> u32 {
	let wanted = if threads == 0 { std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1) } else { threads };
	wanted.clamp(1, frames.max(1))
}

/// The checks a range of frames passes before anything is drawn.
fn check_range(from: u32, to: u32, width: u32, height: u32, what: &str) -> KernelResult<()> {
	if cfg!(target_arch = "wasm32") {
		return Err(KernelError::new(ErrorCode::Unsupported, format!("{what}: the native kernel only")));
	}
	if to < from {
		return Err(invalid("\"to\" is before \"from\""));
	}
	if to - from >= 28800 {
		return Err(invalid("at most 28800 frames"));
	}
	check_size(width, height)
}

/// Draws frames `from..=to` on `workers` threads, each thread with its own buffer, and hands each finished frame's
/// pixels (`channels` bytes a pixel, as `draw_frame`) to `take` on the thread that drew it. Each thread takes the
/// next frame not taken yet, and not one `ahead` frames or more past the first frame `done` (shared with `take`'s
/// caller) has not reached; a failure stops the others from taking more, and every frame before the failing one
/// that was taken is still drawn and taken. Answers what `take` answered per frame, in frame order; on an error the
/// first failing frame's error.
#[allow(clippy::too_many_arguments)]
fn draw_range<T: Send>(p: &Prepared, view: &View, from: u32, to: u32, width: u32, height: u32, channels: usize, workers: u32, ahead: Option<(&std::sync::Mutex<u32>, &std::sync::Condvar, u32)>, take: &(dyn Fn(u32, &[u8]) -> KernelResult<T> + Sync)) -> KernelResult<Vec<T>> {
	use std::sync::atomic::{AtomicU32, Ordering};
	let next = AtomicU32::new(from);
	// the first frame that failed, u32::MAX while none has
	let failed = AtomicU32::new(u32::MAX);
	let work = || {
		let mut mine = Vec::new();
		let (mut target, mut pixels) = (Target::new(), Vec::new());
		while failed.load(Ordering::SeqCst) == u32::MAX {
			let frame = next.fetch_add(1, Ordering::Relaxed);
			if frame > to || frame < from {
				break;
			}
			if let Some((done, wake, window)) = ahead {
				let mut reached = done.lock().unwrap_or_else(|e| e.into_inner());
				while frame >= reached.saturating_add(window) && frame < failed.load(Ordering::SeqCst) {
					reached = wake.wait(reached).unwrap_or_else(|e| e.into_inner());
				}
				if frame > failed.load(Ordering::SeqCst) {
					break;
				}
			}
			// a frame whose drawing panics fails like any other, so no thread is left waiting for it
			let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw_frame(p, &RenderRequest { view: view.clone(), frame, width, height }, &mut target, &mut pixels, channels).and_then(|_| take(frame, &pixels))))
				.unwrap_or_else(|_| Err(KernelError::new(ErrorCode::Io, "a drawing thread stopped")));
			if answer.is_err() {
				failed.fetch_min(frame, Ordering::SeqCst);
				if let Some((done, wake, _)) = ahead {
					// wake the threads waiting for frames to be taken, so they see the failure
					let _held = done.lock().unwrap_or_else(|e| e.into_inner());
					wake.notify_all();
				}
			}
			mine.push((frame, answer));
		}
		mine
	};
	let mut done: Vec<(u32, KernelResult<T>)> = if workers == 1 {
		work()
	} else {
		std::thread::scope(|scope| {
			let handles: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
			handles.into_iter().flat_map(|h| h.join().unwrap_or_else(|_| vec![(u32::MAX, Err(KernelError::new(ErrorCode::Io, "a drawing thread stopped")))])).collect()
		})
	};
	done.sort_by_key(|(frame, _)| *frame);
	done.into_iter().map(|(_, answer)| answer).collect()
}

/// `render_frames` on `threads` worker threads (0: one per core the machine reports; 1: the frames one by one, as
/// `render_frames`). Every frame's bytes are the ones `render_frames` writes, whatever the count: a frame is drawn
/// whole by one thread from one read-only `Prepared`. The files are answered in frame order. On an error the
/// first failing frame's error is answered; frames other threads finished may be on disk. Native only
/// (CONTRACT-HUMAN.md 6.1).
#[allow(clippy::too_many_arguments)]
pub fn render_frames_threaded(doc: &Document, view: &View, from: u32, to: u32, width: u32, height: u32, dir: &str, threads: u32) -> KernelResult<Vec<String>> {
	check_range(from, to, width, height, "frames writes files")?;
	std::fs::create_dir_all(dir).map_err(|e| KernelError::new(ErrorCode::Io, format!("cannot make {dir}: {e}")))?;
	let prepared = Prepared::of(doc)?;
	let write = |frame: u32, rgba: &[u8]| -> KernelResult<String> {
		let path = format!("{}/frame-{frame:06}.png", dir.trim_end_matches('/'));
		std::fs::write(&path, png::encode(width, height, rgba)).map_err(|e| KernelError::new(ErrorCode::Io, format!("cannot write {path}: {e}")))?;
		Ok(path)
	};
	draw_range(&prepared, view, from, to, width, height, 4, thread_count(threads, to - from + 1), None, &write)
}

/// Frames `from..=to` of a view as raw video into `sink`, in frame order: each frame `width x height` pixels, rows
/// top to bottom, 3 bytes a pixel (red, green, blue), the same pixels `render_frames` writes as PNG without their
/// alpha (always 255). For an outside encoder reading `-f rawvideo -pix_fmt rgb24`. Drawn on `threads` threads as
/// `render_frames_threaded` while the calling thread writes; a drawing thread waits rather than draw more than two
/// frames a thread ahead of the frame `sink` takes next, so memory stays bounded however long the range. Answers
/// the frame count written. On an error the first failing frame's error, or `Io` when `sink` refuses bytes; the
/// frames before it were written. Native only.
#[allow(clippy::too_many_arguments)]
pub fn render_video(doc: &Document, view: &View, from: u32, to: u32, width: u32, height: u32, threads: u32, sink: &mut dyn std::io::Write) -> KernelResult<u32> {
	use std::sync::{mpsc, Condvar, Mutex};
	check_range(from, to, width, height, "video writes to an encoder")?;
	let prepared = Prepared::of(doc)?;
	let workers = thread_count(threads, to - from + 1);
	// the next frame the sink takes, which the drawing threads wait on
	let reached = Mutex::new(from);
	let wake = Condvar::new();
	let window = workers.saturating_mul(2);
	let (send, receive) = mpsc::channel::<(u32, Vec<u8>)>();
	let gone = || KernelError::new(ErrorCode::Io, "the encoder took no more frames");
	let (drawn, refused) = std::thread::scope(|scope| {
		let (prepared, reached, wake) = (&prepared, &reached, &wake);
		let drawer = scope.spawn(move || {
			let take = |frame: u32, rgb: &[u8]| send.send((frame, rgb.to_vec())).map_err(|_| gone());
			draw_range(prepared, view, from, to, width, height, 3, workers, Some((reached, wake, window)), &take)
		});
		// frames finished before their turn wait here; a sink that refuses bytes stops the drawing (the channel closes)
		let mut early = std::collections::BTreeMap::new();
		let mut turn = from;
		let mut refused = None;
		for (frame, rgb) in receive.iter() {
			early.insert(frame, rgb);
			while let Some(rgb) = early.remove(&turn) {
				if let Err(e) = sink.write_all(&rgb) {
					refused = Some(KernelError::new(ErrorCode::Io, format!("the encoder took no more frames: {e}")));
					break;
				}
				turn += 1;
			}
			// once the sink refuses, no thread waits for it: each draws its frame and finds the channel closed
			*reached.lock().unwrap_or_else(|e| e.into_inner()) = if refused.is_some() { u32::MAX } else { turn };
			wake.notify_all();
			if refused.is_some() {
				break;
			}
		}
		drop(receive);
		let drawn = drawer.join().unwrap_or_else(|_| Err(KernelError::new(ErrorCode::Io, "a drawing thread stopped")));
		(drawn, refused)
	});
	if let Some(e) = refused {
		return Err(e);
	}
	let written = drawn?.len() as u32;
	sink.flush().map_err(|e| KernelError::new(ErrorCode::Io, format!("the encoder took no more frames: {e}")))?;
	Ok(written)
}

/// The PNG bytes of an image (8-bit RGBA, no interlace). The same image gives the same bytes on every machine.
pub fn encode_png(image: &Image) -> Vec<u8> {
	png::encode(image.width, image.height, &image.rgba)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::model::Form;

	#[test]
	fn an_empty_plan_is_ground_and_grid() {
		let request = RenderRequest { view: View::Plan, frame: 0, width: 64, height: 36 };
		let image = render(&Document::new_project(Form::Box), &request).unwrap();
		assert_eq!((image.width, image.height, image.rgba.len()), (64, 36, 64 * 36 * 4));
		assert!(image.rgba.chunks(4).all(|p| p[3] == 255));
	}

	#[test]
	fn sizes_out_of_range_are_refused() {
		let request = RenderRequest { view: View::Plan, frame: 0, width: 8, height: 36 };
		assert_eq!(render(&Document::new_project(Form::Box), &request).unwrap_err().code, ErrorCode::InvalidArgument);
	}
}
