//! Figure look: block.js, with its proportion table block-shapes.js.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/block.js 243`: a figure of plain primitives with a thin dark line on every edge; two hand shapes
//!   (a half-closed hand and a fist) of which setPose shows one per side
//! - `src/lowvis/looks/block-shapes.js 50` (MAN)
//!
//! Measured by: through looks (module cases looks.jsonl).
use crate::look_parts::{attach, create_joint_rig, loose, rest_of, span};
use crate::look_solids::convex_geometry;
use crate::looks::{add, add_scaled, box_geometry, color_lerp, color_style, cross, cylinder_geometry, dot, edges_geometry, normalize, scale, sphere_geometry, sub, Geometry, Graph, Kind, Look, Mat, MatKind, Poser, Rgb, V3};
use cc_doc::math as m;

const GREY_BOX: &str = "#c2c6c8";
const DOWEL_GREY: &str = "#45484b";
const LINE_GREY: &str = "#4b4e51";
const LEAN: f64 = 0.12;
const DOWEL_LEAN: f64 = 0.06;
const EDGE_ANGLE: f64 = 12.0;
const CUP: f64 = 0.01;
const GAP: f64 = 0.006;
const ORIGIN: V3 = [0.0; 3];
pub const UP: V3 = [0.0, 1.0, 0.0];
pub const OUT: V3 = [1.0, 0.0, 0.0];

/// block-shapes.js: one proportion table (see the JS for what each part is).
pub struct Shape {
	pub head: Head,
	pub neck: [[f64; 2]; 2],
	pub chest: Vec<[f64; 4]>,
	pub bust: Option<Vec<[f64; 2]>>,
	pub waist: f64,
	pub pelvis: Pelvis,
	pub shoulder: (f64, f64),
	pub upper_arm: [[f64; 2]; 3],
	pub arm_lift: Option<f64>,
	pub elbow: [f64; 2],
	pub fore_arm: [[f64; 2]; 2],
	pub wrist: [f64; 3],
	pub hand: f64,
	pub hip: f64,
	pub thigh: [[f64; 2]; 2],
	pub thigh_out: Option<f64>,
	pub thigh_top: Option<f64>,
	pub knee: [f64; 2],
	pub shin: [[f64; 2]; 2],
	pub ankle: [f64; 3],
	pub foot: Foot,
}
pub struct Head {
	pub back: f64,
	pub face: f64,
	pub chin: f64,
	pub top: f64,
	pub low: f64,
	pub front: f64,
	pub rear: f64,
	pub crown: Option<f64>,
	pub cheek: Option<f64>,
	pub back_cut: Option<f64>,
	pub brow: Option<f64>,
	pub nape: Option<f64>,
	pub temple: Option<f64>,
}
pub struct Pelvis {
	pub from: f64,
	pub to: f64,
	pub low: [f64; 2],
	pub high: [f64; 2],
	pub briefs: Option<Vec<[f64; 3]>>,
}
pub struct Foot {
	pub toe: f64,
	pub heel: [f64; 2],
	pub tip: [f64; 2],
}

/// block-shapes.js MAN
pub fn man() -> Shape {
	Shape {
		head: Head { back: 0.083, face: 0.074, chin: 0.053, top: 1.758, low: 1.56, front: 0.097, rear: -0.087, crown: Some(0.012), cheek: None, back_cut: None, brow: None, nape: None, temple: None },
		neck: [[0.1, 0.1], [0.085, 0.09]],
		chest: vec![[1.17, -0.006, 0.19, 0.15], [1.375, -0.0085, 0.294, 0.217], [1.505, -0.035, 0.36, 0.21]],
		bust: None,
		waist: 0.05,
		pelvis: Pelvis { from: 0.985, to: 1.12, low: [0.29, 0.18], high: [0.235, 0.162], briefs: None },
		shoulder: (0.03, 0.104),
		upper_arm: [[0.05, 0.05], [0.083, 0.087], [0.071, 0.075]],
		arm_lift: None,
		elbow: [0.06, 0.058],
		fore_arm: [[0.069, 0.073], [0.05, 0.056]],
		wrist: [0.04, 0.04, 0.048],
		hand: 1.0,
		hip: 0.05,
		thigh: [[0.14, 0.15], [0.1, 0.11]],
		thigh_out: None,
		thigh_top: None,
		knee: [0.08, 0.084],
		shin: [[0.1, 0.11], [0.06, 0.07]],
		ankle: [0.048, 0.06, 0.056],
		foot: Foot { toe: 0.172, heel: [0.085, 0.09], tip: [0.095, 0.035] },
	}
}

/// `loftBox(rings, side, axis)`: a stack of rectangles joined by flat walls; also its `userData.front` line.
pub fn loft_box(rings: &[(V3, [f64; 2])], side: V3, axis: Option<V3>) -> (Geometry, Vec<V3>) {
	let a = normalize(match axis {
		Some(x) => x,
		None => sub(rings[rings.len() - 1].0, rings[0].0),
	});
	let s = normalize(add_scaled(side, a, -dot(side, a)));
	let f = cross(s, a);
	let corners: Vec<Vec<V3>> = rings.iter().map(|(c, [w, d])| [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].iter().map(|[i, j]| add_scaled(add_scaled(*c, s, (i * w) / 2.0), f, (j * d) / 2.0)).collect()).collect();
	let mut position: Vec<f64> = vec![];
	let mut quad = |p: V3, q: V3, r: V3, t: V3, inside: V3| {
		let n = cross(sub(q, p), sub(r, p));
		let outward = dot(n, sub(scale(add(p, r), 0.5), inside)) >= 0.0;
		let order = if outward { [p, q, r, p, r, t] } else { [p, r, q, p, t, r] };
		for v in order {
			position.extend_from_slice(&v);
		}
	};
	for i in 0..rings.len() - 1 {
		let inside = scale(add(rings[i].0, rings[i + 1].0), 0.5);
		for k in 0..4 {
			quad(corners[i][k], corners[i][(k + 1) % 4], corners[i + 1][(k + 1) % 4], corners[i + 1][k], inside);
		}
	}
	let c0 = &corners[0];
	quad(c0[0], c0[1], c0[2], c0[3], rings[1].0);
	let cl = &corners[corners.len() - 1];
	quad(cl[0], cl[1], cl[2], cl[3], rings[rings.len() - 2].0);
	let mut g = Geometry::new("BufferGeometry", &position, None, None);
	g.compute_vertex_normals();
	let front = |(c, [_, d]): &(V3, [f64; 2])| add_scaled(*c, f, d / 2.0 + 0.001);
	let line = (1..rings.len()).flat_map(|i| [front(&rings[i - 1]), front(&rings[i])]).collect();
	(g, line)
}

/// `taperBox(from, to, a, b, side, axis)`
pub fn taper_box(from: V3, to: V3, a: [f64; 2], b: [f64; 2], side: V3, axis: Option<V3>) -> (Geometry, Vec<V3>) {
	loft_box(&[(from, a), (to, b)], side, axis)
}

/// `rod(from, to, r0, r1)`
fn rod(from: V3, to: V3, r0: f64, r1: f64) -> Geometry {
	let s = span(from, to);
	let mut g = cylinder_geometry(r1, r0, s.length, 24, "CylinderGeometry");
	g.apply_quaternion(s.quaternion);
	g.translate(s.centre[0], s.centre[1], s.centre[2]);
	g
}

fn ball(c: V3, r: f64) -> Geometry {
	let mut g = sphere_geometry(r, 24, 16);
	g.translate(c[0], c[1], c[2]);
	g
}

/// `cube(centre, size)`: a box square to the world axes.
pub fn cube(c: V3, size: V3) -> Geometry {
	let mut g = box_geometry(size[0], size[1], size[2]);
	g.translate(c[0], c[1], c[2]);
	g
}

const PALM: f64 = 0.019;
const KNUCKLE: f64 = 0.1;
const BREADTH: f64 = 0.043;

/// `mitten(at, start)`: the half-closed hand.
pub fn mitten(at: &dyn Fn(f64, f64, f64) -> V3, start: f64) -> Vec<Geometry> {
	let curl = (55.0 * m::PI) / 180.0;
	let fingers = 0.06;
	let section = |u: f64, t: f64, du: f64, dt: f64, h: f64, b: f64| -> Vec<V3> { [-1.0, 1.0].iter().flat_map(|i| [-1.0, 1.0].map(|j| at(u + i * h * du, t + i * h * dt, j * b))).collect() };
	let knuckle = section(KNUCKLE, 0.0, m::sin(curl / 2.0), m::cos(curl / 2.0), PALM / m::cos(curl / 2.0), BREADTH - 0.001);
	let mut palm = section(start, 0.0, 0.0, 1.0, PALM, BREADTH);
	palm.extend_from_slice(&knuckle);
	let mut finger = knuckle.clone();
	finger.extend(section(KNUCKLE + fingers * m::cos(curl), -fingers * m::sin(curl), m::sin(curl), m::cos(curl), 0.014, 0.036));
	vec![convex_geometry(&palm), convex_geometry(&finger), taper_box(at(0.045, -0.006, 0.036), at(0.095, -0.022, 0.042), [0.024, 0.024], [0.019, 0.02], UP, None).0]
}

/// `fist(at, start)`: the closed hand.
pub fn fist(at: &dyn Fn(f64, f64, f64) -> V3, start: f64) -> Vec<Geometry> {
	let side = [[start, PALM], [KNUCKLE, PALM + 0.003], [KNUCKLE + 0.008, 0.004], [KNUCKLE + 0.004, -0.034], [0.084, -0.052], [0.048, -0.05], [start + 0.008, -0.026], [start, -PALM]];
	let pts: Vec<V3> = side.iter().flat_map(|[u, t]| [at(*u, *t, BREADTH), at(*u, *t, -BREADTH)]).collect();
	vec![convex_geometry(&pts), taper_box(at(0.062, -0.028, 0.046), at(0.094, -0.05, 0.006), [0.022, 0.024], [0.018, 0.02], UP, None).0]
}

/// One entry of layoutParts: { joint, geometry, line, marks, dark, hand }.
pub struct LaidPart {
	pub joint: String,
	pub geometry: Geometry,
	/// geometry.userData.front when the part asks for its centre line
	pub line: Option<Vec<V3>>,
	pub marks: Option<Vec<V3>>,
	pub dark: bool,
	/// (side 0 Left / 1 Right, 0 open / 1 fist)
	pub hand: Option<(usize, usize)>,
}

fn part(joint: &str, geometry: Geometry) -> LaidPart {
	LaidPart { joint: joint.into(), geometry, line: None, marks: None, dark: false, hand: None }
}

/// `layoutParts(S)`
pub fn layout_parts(s: &Shape) -> Vec<LaidPart> {
	let mut parts = vec![];
	let h = &s.head;
	let (back, face, chin, full_top, low, face_z, back_z) = (h.back, h.face, h.chin, h.top, h.low, h.front, h.rear);
	let at = |k: f64| low + (full_top - low) * (k / 0.215);
	let top_y = full_top - h.crown.unwrap_or(0.0);
	let cross_z = face_z + 0.001;
	let back_cut = h.back_cut.unwrap_or(0.16) * (face_z - back_z);
	let half = |b: f64| back - ((back - face) / (face_z - back_z)) * b;
	let (brow, nape, temple, base) = (h.brow.unwrap_or(0.0), h.nape.unwrap_or(0.0), h.temple.unwrap_or(0.0), at(0.055));
	let top = |x: f64, z: f64| -> Vec<V3> {
		if temple != 0.0 {
			vec![[x - temple, top_y, z], [x, top_y - temple, z]]
		} else {
			vec![[x, top_y, z]]
		}
	};
	let mut head_pts: Vec<V3> = vec![];
	for i in [1.0, -1.0] {
		let mirror = |v: Vec<V3>| v.into_iter().map(|[x, y, z]| [i * x, y, z]).collect::<Vec<_>>();
		if brow != 0.0 {
			head_pts.push([i * face, top_y - brow, face_z]);
			head_pts.extend(mirror(top(half(face_z - back_z - brow), face_z - brow)));
		} else {
			head_pts.extend(mirror(top(face, face_z)));
		}
		head_pts.push([i * face, at(h.cheek.unwrap_or(0.08)), face_z]);
		head_pts.push([i * chin, low, face_z]);
		head_pts.extend(mirror(top(half(back_cut), back_z + back_cut)));
		head_pts.push([i * back, top_y - back_cut, back_z]);
		if nape != 0.0 {
			head_pts.push([i * back, base + nape, back_z]);
			head_pts.push([i * half(nape), base, back_z + nape]);
		} else {
			head_pts.push([i * back, base, back_z]);
		}
	}
	let mut head = part("Head", convex_geometry(&head_pts));
	head.marks = Some(vec![[0.0, low, cross_z], [0.0, top_y - brow, cross_z], [-face, at(0.125), cross_z], [face, at(0.125), cross_z]]);
	parts.push(head);
	let chest_top = s.chest[s.chest.len() - 1][0];
	parts.push(part("Neck", taper_box([0.0, chest_top - 0.005, -0.03], [0.0, 1.61, -0.02], s.neck[0], s.neck[1], OUT, None).0));
	match &s.bust {
		None => {
			let rings: Vec<(V3, [f64; 2])> = s.chest.iter().map(|[y, z, w, d]| ([0.0, *y, *z], [*w, *d])).collect();
			let (g, front) = loft_box(&rings, OUT, Some(UP));
			let mut p = part("Spine2", g);
			p.line = Some(front);
			parts.push(p);
		}
		Some(bust) => {
			let mut strips = bust.clone();
			strips.sort_by(|a, b| b[0].partial_cmp(&a[0]).unwrap_or(std::cmp::Ordering::Equal));
			let (first, last) = (s.chest[0], s.chest[s.chest.len() - 1]);
			let half_width = |y: f64| {
				let found = s.chest.iter().position(|r| r[0] >= y).map(|i| i as i64).unwrap_or(-1);
				let i = 0i64.max(found - 1) as usize;
				let (ya, wa, yb, wb) = (s.chest[i][0], s.chest[i][2], s.chest[i + 1][0], s.chest[i + 1][2]);
				(wa + ((wb - wa) * (y - ya)) / (yb - ya)) / 2.0 - 0.004
			};
			let mut pts: Vec<V3> = s.chest.iter().flat_map(|[y, cz, w, d]| [-1.0, 1.0].iter().flat_map(move |i| [-1.0, 1.0].map(move |j| [(i * w) / 2.0, *y, cz + (j * d) / 2.0])).collect::<Vec<_>>()).collect();
			pts.extend(strips.iter().flat_map(|[y, z]| [[-half_width(*y), *y, *z], [half_width(*y), *y, *z]]));
			let front = |r: [f64; 4]| [0.0, r[0], r[1] + r[3] / 2.0 + 0.001];
			let mut path = vec![front(last)];
			path.extend(strips.iter().map(|[y, z]| [0.0, *y, z + 0.001]));
			path.push(front(first));
			let line = (1..path.len()).flat_map(|i| [path[i - 1], path[i]]).collect();
			let mut p = part("Spine2", convex_geometry(&pts));
			p.marks = Some(line);
			parts.push(p);
		}
	}
	let mut waist = part("Spine", rod([0.0, 1.1, 0.008], [0.0, 1.22f64.max(s.chest[0][0] + 0.02), -0.006], s.waist, s.waist));
	waist.dark = true;
	parts.push(waist);
	match &s.pelvis.briefs {
		None => {
			let (g, front) = taper_box([0.0, s.pelvis.from, 0.0], [0.0, s.pelvis.to, 0.006], s.pelvis.low, s.pelvis.high, OUT, None);
			let mut p = part("Hips", g);
			p.line = Some(front);
			parts.push(p);
		}
		Some(levels) => {
			let z = 0.004;
			let points: Vec<V3> = levels.iter().flat_map(|[y, w, d]| [-1.0, 1.0].iter().flat_map(move |i| [-1.0, 1.0].map(move |j| [(i * w) / 2.0, *y, z + (j * d) / 2.0])).collect::<Vec<_>>()).collect();
			let front = |l: [f64; 3]| [0.0, l[0], z + l[2] / 2.0 + 0.001];
			let (top_l, crotch) = (levels[0], levels[3]);
			let mut p = part("Hips", convex_geometry(&points));
			p.marks = Some(vec![front(crotch), front(levels[2]), front(levels[2]), front(levels[1]), front(levels[1]), front(top_l)]);
			parts.push(p);
		}
	}
	for (si, side) in ["Left", "Right"].iter().enumerate() {
		let k = if si == 0 { 1.0 } else { -1.0 };
		let j = |name: &str| rest_of(&format!("{side}{name}"));
		let along = |p: V3, d: f64| [p[0] + k * d, p[1], p[2]];
		let down = |p: V3, d: f64| [p[0], p[1] - d, p[2]];
		let joint = |n: &str| format!("{side}{n}");
		let shoulder = along(j("Arm"), s.shoulder.0);
		let (elbow, wrist, hip, knee, ankle) = (j("ForeArm"), j("Hand"), j("UpLeg"), j("Leg"), j("Foot"));
		let (h_elbow, h_wrist, h_knee, h_ankle) = (s.elbow[0] / 2.0, s.wrist[0] / 2.0, s.knee[1] / 2.0, s.ankle[1] / 2.0);
		parts.push(part("Spine2", cube(shoulder, [s.shoulder.1, s.shoulder.1, s.shoulder.1])));
		let lift = s.arm_lift.unwrap_or(0.03);
		let arm_axis = [k, 0.0, 0.0];
		let [arm_root, arm_full, arm_low] = s.upper_arm;
		let arm_top = down(along(j("Arm"), 0.065), -lift);
		parts.push(part(&joint("Arm"), taper_box(down(j("Arm"), -0.4 * lift), arm_top, arm_root, arm_full, UP, Some(arm_axis)).0));
		parts.push(part(&joint("Arm"), taper_box(arm_top, along(elbow, CUP - h_elbow), arm_full, arm_low, UP, Some(arm_axis)).0));
		parts.push(part(&joint("ForeArm"), cube(elbow, [s.elbow[0], s.elbow[1], s.elbow[0]])));
		parts.push(part(&joint("ForeArm"), taper_box(along(elbow, h_elbow + GAP), along(wrist, CUP - h_wrist), s.fore_arm[0], s.fore_arm[1], UP, None).0));
		parts.push(part(&joint("Hand"), cube(wrist, s.wrist)));
		let hs = s.hand;
		let at = move |u: f64, t: f64, z: f64| -> V3 { [wrist[0] + k * u * hs, wrist[1] + t * hs, wrist[2] + z * hs] };
		for g in mitten(&at, (h_wrist + GAP) / hs) {
			let mut p = part(&joint("Hand"), g);
			p.hand = Some((si, 0));
			parts.push(p);
		}
		for g in fist(&at, (h_wrist + GAP) / hs) {
			let mut p = part(&joint("Hand"), g);
			p.hand = Some((si, 1));
			parts.push(p);
		}
		let mut hip_ball = part(&joint("UpLeg"), ball(hip, s.hip));
		hip_ball.dark = true;
		parts.push(hip_ball);
		parts.push(part(&joint("UpLeg"), taper_box([hip[0] + k * s.thigh_out.unwrap_or(0.0), s.thigh_top.unwrap_or(0.95), hip[2]], down(knee, CUP - h_knee), s.thigh[0], s.thigh[1], OUT, None).0));
		parts.push(part(&joint("Leg"), cube(knee, [s.knee[0], s.knee[1], s.knee[1]])));
		let ankle_box = down(ankle, -0.012);
		parts.push(part(&joint("Leg"), taper_box(down(knee, h_knee + GAP), down(ankle_box, CUP - h_ankle), s.shin[0], s.shin[1], OUT, None).0));
		parts.push(part(&joint("Foot"), cube(ankle_box, s.ankle)));
		parts.push(part(&joint("Foot"), taper_box([ankle[0], 0.045, ankle[2] - 0.06], [ankle[0], 0.0175, s.foot.toe], s.foot.heel, s.foot.tip, OUT, None).0));
	}
	parts
}

/// `blockFigure(shape, { tint, colour })`
pub fn block_figure(shape: &Shape, tint: Rgb, colour: Option<Rgb>) -> Look {
	let mut g = Graph::default();
	let (root, joints) = create_joint_rig(&mut g);
	let matte = |base: Rgb, share: f64| Mat::standard(color_lerp(base, tint, share), 0.8, 0.0).offset(1.0, 1.0);
	let body = g.material(match colour {
		Some(c) => matte(c, 0.0),
		None => matte(color_style(GREY_BOX).unwrap(), LEAN),
	});
	let dowel = g.material(matte(color_style(DOWEL_GREY).unwrap(), DOWEL_LEAN));
	let ink = g.material(Mat::new(MatKind::Line, color_style(LINE_GREY).unwrap()));
	let mut hands: [[Vec<usize>; 2]; 2] = Default::default();
	let draw = |g: &mut Graph, joint: &str, geometry: Geometry| {
		let geo = g.geometry(geometry);
		let n = loose(g, Kind::LineSegments, geo, ink);
		attach(g, &joints, joint, n, ORIGIN);
		g.nodes[n].cast_shadow = false;
		n
	};
	for p in layout_parts(shape) {
		let is_sphere = p.geometry.kind == "SphereGeometry";
		let edges = (!p.dark && !is_sphere).then(|| edges_geometry(&p.geometry, EDGE_ANGLE));
		let geo = g.geometry(p.geometry);
		let mesh = loose(&mut g, Kind::Mesh, geo, if p.dark { dowel } else { body });
		attach(&mut g, &joints, &p.joint, mesh, ORIGIN);
		let mut objects = vec![mesh];
		if let Some(e) = edges {
			objects.push(draw(&mut g, &p.joint, e));
		}
		if let Some(line) = p.line {
			objects.push(draw(&mut g, &p.joint, Geometry::from_points(&line)));
		}
		if let Some(marks) = p.marks {
			objects.push(draw(&mut g, &p.joint, Geometry::from_points(&marks)));
		}
		if let Some((side, shape_)) = p.hand {
			let tag = format!("{}:{}", ["Left", "Right"][side], ["open", "fist"][shape_]);
			for &o in &objects {
				g.nodes[o].hand = Some(tag.clone());
			}
			hands[side][shape_].extend(objects);
		}
	}
	Look { graph: g, root, poser: Poser::Joints { joints, hands: Some(hands) } }
}

/// `block({ tint, colour })`
pub fn build(tint: Rgb, colour: Option<Rgb>) -> Look {
	block_figure(&man(), tint, colour)
}

/// `blockSolids()`: the block look's solids as drawn (parts.js solidsOf).
pub fn block_solids() -> Vec<crate::look_solids::Solid> {
	let parts: Vec<(String, Geometry)> = layout_parts(&man()).into_iter().map(|p| (p.joint, p.geometry)).collect();
	crate::look_solids::solids_of(&parts)
}

/// The module against the JS original's records: measured through looks (looks.jsonl, the block cases).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" block ")).collect()
}
