//! Port of `src/physics-overlay.js` (152 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! The physics overlay as draw items: the centre of mass as a 4 cm ball with a line down to the ground, the support
//! polygon on the ground, per air run the hips path (white, dashed) against the gravity parabola (orange), and each
//! spring object's tip trail; lines are thin tubes (one instanced cylinder per segment), points are instanced
//! spheres. The numbers come from motion3/physics-view.js and physics-trail.js (`comAt`, `supportAt`, `airArcs`,
//! `tipTrails`), ported in crate cc-viewport (physics_view.rs): here they are inputs (`OverlayFrame`); the drawn
//! meshes are physics_overlay_draw.rs. The instance matrices are
//! kept as the InstancedMesh's Float32Array holds them.
//! `addPhysicsOverlaySync` / `syncPhysicsOverlays` are the page's registry of mounted overlays (the export path
//! poses each for the frame it records): the session poses its one overlay at the frame it draws.
#![allow(dead_code)]

use crate::camera::three_math::{Matrix4, Quaternion, Vector3};

/// JS `PHYSICS_COLORS`.
pub fn physics_color(name: &str) -> &'static str {
	match name {
		"inside" => "#2ee66b",
		"outside" => "#ff2d2d",
		"air" => "#9aa0a6",
		"supported" => "#9aa0a6",
		"support" => "#ffd84a",
		"path" => "#ffffff",
		"fit" => "#ff8a1f",
		"trail" => "#3cc8ff",
		_ => "",
	}
}
pub const ORDER: f64 = 70.0;
pub const LINE: f64 = 0.006;
pub const DOT: f64 = 0.011;
pub const COM_RADIUS: f64 = 0.02;
pub const LIFT: f64 = 0.004;
/// motion3/physics-trail.js `TRAIL_FRAMES`.
pub const TRAIL_FRAMES: usize = 24;

const UP: Vector3 = Vector3::new(0.0, 1.0, 0.0);

/// three.js `Quaternion.setFromUnitVectors(vFrom, vTo)` (then `normalize`).
pub fn set_from_unit_vectors(from: Vector3, to: Vector3) -> Quaternion {
	let mut r = from.dot(to) + 1.0;
	let (x, y, z, w);
	if r < 1e-8 {
		r = 0.0;
		if from.x.abs() > from.z.abs() {
			(x, y, z, w) = (-from.y, from.x, 0.0, r);
		} else {
			(x, y, z, w) = (0.0, -from.z, from.y, r);
		}
	} else {
		(x, y, z, w) = (from.y * to.z - from.z * to.y, from.z * to.x - from.x * to.z, from.x * to.y - from.y * to.x, r);
	}
	let l = cc_doc::math::sqrt(x * x + y * y + z * z + w * w);
	if l == 0.0 {
		return Quaternion::from_arr([0.0, 0.0, 0.0, 1.0]);
	}
	let l = 1.0 / l;
	Quaternion::from_arr([x * l, y * l, z * l, w * l])
}

/// A matrix as `InstancedMesh.setMatrixAt` stores it (Float32Array).
fn stored(m: &Matrix4) -> [f64; 16] {
	m.e.map(|v| v as f32 as f64)
}

/// JS `Tubes`: a polyline drawn as tube segments (one instance each); dashed draws every other one.
#[derive(Debug, Clone, PartialEq)]
pub struct Tubes {
	pub color: &'static str,
	pub capacity: usize,
	pub radius: f64,
	/// The instances drawn (`mesh.count`), their matrices.
	pub matrices: Vec<[f64; 16]>,
	pub visible: bool,
}

impl Tubes {
	pub fn new(color: &'static str, capacity: usize, radius: f64) -> Tubes {
		Tubes { color, capacity, radius, matrices: Vec::new(), visible: true }
	}

	/// JS `Tubes.set(points, { closed, dashed })`.
	pub fn set(&mut self, points: &[[f64; 3]], closed: bool, dashed: bool) {
		let n = points.len();
		let segments = if closed && n > 2 { n as i64 } else { n as i64 - 1 };
		self.matrices.clear();
		let mut i = 0i64;
		while i < segments && self.matrices.len() < self.capacity {
			if dashed && i % 2 != 0 {
				i += 1;
				continue;
			}
			let a = Vector3::from_arr(points[i as usize]);
			let b = Vector3::from_arr(points[(i as usize + 1) % n]);
			let d = b.sub(a);
			let length = d.length();
			if length < 1e-6 {
				i += 1;
				continue;
			}
			let q = set_from_unit_vectors(UP, d.multiply_scalar(1.0 / length));
			let m = Matrix4::compose(a.add(b).multiply_scalar(0.5), q, Vector3::new(self.radius, length, self.radius));
			self.matrices.push(stored(&m));
			i += 1;
		}
	}
}

/// JS `Dots`: a dot per point (instanced spheres of `radius`).
#[derive(Debug, Clone, PartialEq)]
pub struct Dots {
	pub color: &'static str,
	pub capacity: usize,
	pub radius: f64,
	pub matrices: Vec<[f64; 16]>,
}

impl Dots {
	pub fn new(color: &'static str, capacity: usize, radius: f64) -> Dots {
		Dots { color, capacity, radius, matrices: Vec::new() }
	}

	/// JS `Dots.set(points)`: `makeScale(r, r, r).setPosition(p)` per point (no capacity check: the JS writes past
	/// the buffer's count as three.js lets it, and `mesh.count` is the point count).
	pub fn set(&mut self, points: &[[f64; 3]]) {
		self.matrices = points
			.iter()
			.map(|p| {
				let r = self.radius;
				let mut m = Matrix4 { e: [r, 0.0, 0.0, 0.0, 0.0, r, 0.0, 0.0, 0.0, 0.0, r, 0.0, 0.0, 0.0, 0.0, 1.0] };
				m.e[12] = p[0];
				m.e[13] = p[1];
				m.e[14] = p[2];
				stored(&m)
			})
			.collect();
	}
}

/// What motion3's physics view gives for one frame (comAt, supportAt, airArcs, tipTrails).
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayFrame {
	/// `comAt(view, frame)`: `{ frame, p, ground, state }`.
	pub com_frame: f64,
	pub com_p: [f64; 3],
	pub com_ground: f64,
	pub com_state: String,
	pub support: Vec<[f64; 3]>,
	/// `airArcs(view)`: per run its hips `path` and gravity `fit`.
	pub arcs: Vec<(Vec<[f64; 3]>, Vec<[f64; 3]>)>,
	pub trails: Vec<Vec<[f64; 3]>>,
}

/// JS `{ com, support, arc, trail }` (physics-overlay-settings.js).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OverlaySettings {
	pub com: bool,
	pub support: bool,
	pub arc: bool,
	pub trail: bool,
}

/// The overlay posed for one frame (`PhysicsOverlay.update`): what each part draws; `body` is the placement matrix
/// the ball, drop, support and arcs ride (the trails are world space).
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayDraw {
	pub body: Option<[f64; 16]>,
	pub ball_color: &'static str,
	pub ball_position: [f64; 3],
	pub ball_visible: bool,
	pub drop: Tubes,
	pub support: Tubes,
	/// Per arc: fit, fit dots, path (dashed), path dots (in the JS's add order).
	pub arcs: Vec<(Tubes, Dots, Tubes, Dots)>,
	pub arcs_visible: bool,
	pub trails: Vec<Tubes>,
}

/// JS `PhysicsOverlay.update({ view, frame, placement, settings })` for a view that is there (`frame` given as its
/// numbers); None when the overlay is off (no view or no part asked for).
pub fn overlay_update(view: Option<&OverlayFrame>, placement: Option<[f64; 16]>, settings: OverlaySettings) -> Option<OverlayDraw> {
	let view = view?;
	if !(settings.com || settings.support || settings.arc || settings.trail) {
		return None;
	}
	let mut drop = Tubes::new(physics_color("inside"), 1, LINE * 0.6);
	let mut ball_color = physics_color("inside");
	if settings.com {
		ball_color = physics_color(&view.com_state);
		let p = view.com_p;
		drop.set(&[p, [p[0], view.com_ground + LIFT, p[2]]], false, false);
	}
	drop.visible = settings.com;
	let poly: Vec<[f64; 3]> = if settings.support { view.support.iter().map(|[x, y, z]| [*x, y + LIFT, *z]).collect() } else { Vec::new() };
	let mut support = Tubes::new(physics_color("support"), 64, LINE);
	support.visible = !poly.is_empty();
	support.set(&poly, true, false);
	let arcs = if settings.arc {
		view.arcs
			.iter()
			.map(|(path, fit)| {
				let mut p = Tubes::new(physics_color("path"), path.len(), LINE);
				let mut f = Tubes::new(physics_color("fit"), fit.len(), LINE);
				let mut pd = Dots::new(physics_color("path"), path.len(), DOT * 0.8);
				let mut fd = Dots::new(physics_color("fit"), fit.len(), DOT);
				p.set(path, false, true);
				f.set(fit, false, false);
				pd.set(path);
				fd.set(fit);
				(f, fd, p, pd)
			})
			.collect()
	} else {
		Vec::new()
	};
	let trails: Vec<Tubes> = if settings.trail {
		view.trails
			.iter()
			.map(|points| {
				let mut t = Tubes::new(physics_color("trail"), TRAIL_FRAMES, LINE * 0.75);
				t.set(points, false, false);
				t
			})
			.collect()
	} else {
		Vec::new()
	};
	Some(OverlayDraw { body: placement, ball_color, ball_position: view.com_p, ball_visible: settings.com, drop, support, arcs, arcs_visible: settings.arc, trails })
}
