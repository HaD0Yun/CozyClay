//! The motion check of an installed take (`verify_result` with the motion check), ported one to one from the JS:
//! - src/motion/center-of-mass.js (60 lines): SEGMENT_MASSES, computeCenterOfMass;
//! - src/motion/physics-surface.js (116): createSurfaceSampler, the measured skin under each support site;
//! - src/motion/physics-review.js (118): SUPPORT_SITES, PHYSICS_LIMITS, supportIntervals, physicsMetrics
//!   (copyPhysicsKeys and physicsKeyStamp copy and stamp the page's key map: they stay with that map, see the handoff);
//! - src/motion/physics-support.js (137): createDynamicsSampler, supportMotion, solveSupportForces,
//!   supportDiagnostics;
//! - src/motion/ground.js createGroundSampler and isCollidable (43), which only this check reads;
//! - src/studio-agent-motion.js (227): verifyInstalledTake on private rigs, its judge, receipt and frame jumps.
//!
//! The rigs are cc-pose's (`build_rig_model_rig`: the bones and the two skinned meshes cut from the look, the bind
//! pose primed), placed where the page's stage group stands at the playhead and posed with cc-pose's take playback and
//! IK evaluation. Body collisions are cc-pose's port through `crate::collisions`; the jumps are cc-told's port of
//! src/lowvis/jumps.js; scene records at a frame are cc-view's object-travel.js sceneObjectsAt.
//!
//! Per-body tables the JS carries (rules 1 and 2, ported as they are): the Dempster segment fractions on Mixamo bone
//! names (SEGMENT_FRACTIONS), the support sites and the extra body patches (SUPPORT_SITES, BODY_SUPPORT_SITES) with
//! their bone-name patterns, the segment radii (pelvis and torso 0.13, head 0.09, limbs 0.045), the contact limits
//! (PHYSICS_LIMITS, SUPPORT_LIMITS) and the limitation words of the receipt.
//!
//! Method (crate cc-viewport routes it): `measure.verifyTake` { id, characterId, look, playhead, frameCount,
//! physicsRevision, floor: { model, y }, range?, protectedFrames?, objects, cast: [{ character, motion?, ik? }] }:
//! the receipt verification `{ characterId, id, status, profile, range, ... }`, or `{ refused: { code, message } }`
//! with the JS's words.

use crate::collisions;
use cc_doc::json::Value;
use cc_doc::math;
use cc_pose::m::{motion_fingers, motion_find_bone, motion_ik};
use cc_pose::trace::TVal;
use cc_pose::types::{IkRig, IkState, NodeKind, Rig, M4, Q, V3};
use cc_view::scene::object_travel::{Track, Tracks};
use cc_view::scene::three_object as t;

pub const METHODS: [&str; 1] = ["measure.verifyTake"];

// ---------------------------------------------------------------------------------------------------------------
// JS number helpers

/// Math.max over two numbers (NaN wins).
fn jmax(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a > b {
		a
	} else {
		b
	}
}
fn jmin(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a < b {
		a
	} else {
		b
	}
}
/// Math.hypot.
fn hypot(v: &[f64]) -> f64 {
	cc_view::scene::character_playback::js_hypot(v)
}
fn world_pos(m: &M4) -> V3 {
	[m[12], m[13], m[14]]
}
fn world_quat(m: &M4) -> Q {
	t::decompose(m).1
}
/// Vector3.angleTo.
fn angle_to(a: V3, b: V3) -> f64 {
	let denominator = math::sqrt(t::length_sq(a) * t::length_sq(b));
	if denominator == 0.0 {
		return math::PI / 2.0;
	}
	let theta = t::dot(a, b) / denominator;
	math::acos(theta.max(-1.0).min(1.0))
}

// ---------------------------------------------------------------------------------------------------------------
// center-of-mass.js

/// One body segment: the two Mixamo bones whose midpoint carries its share of the body mass.
pub struct Segment {
	pub id: &'static str,
	pub start: &'static str,
	pub end: &'static str,
	pub mass: f64,
}

/// SEGMENT_MASSES: segment mass fractions of total body mass (Dempster, via Winter) on Mixamo bone names; they sum
/// to 1.
pub const SEGMENT_MASSES: [Segment; 11] = [
	Segment { id: "pelvis", start: "mixamorigHips", end: "mixamorigSpine1", mass: 0.142 },
	Segment { id: "torso", start: "mixamorigSpine1", end: "mixamorigNeck", mass: 0.355 },
	Segment { id: "head", start: "mixamorigNeck", end: "mixamorigHead", mass: 0.081 },
	Segment { id: "leftUpperArm", start: "mixamorigLeftArm", end: "mixamorigLeftForeArm", mass: 0.028 },
	Segment { id: "leftForeArmHand", start: "mixamorigLeftForeArm", end: "mixamorigLeftHand", mass: 0.022 },
	Segment { id: "rightUpperArm", start: "mixamorigRightArm", end: "mixamorigRightForeArm", mass: 0.028 },
	Segment { id: "rightForeArmHand", start: "mixamorigRightForeArm", end: "mixamorigRightHand", mass: 0.022 },
	Segment { id: "leftThigh", start: "mixamorigLeftUpLeg", end: "mixamorigLeftLeg", mass: 0.100 },
	Segment { id: "leftShankFoot", start: "mixamorigLeftLeg", end: "mixamorigLeftFoot", mass: 0.061 },
	Segment { id: "rightThigh", start: "mixamorigRightUpLeg", end: "mixamorigRightLeg", mass: 0.100 },
	Segment { id: "rightShankFoot", start: "mixamorigRightLeg", end: "mixamorigRightFoot", mass: 0.061 },
];

fn find_bone(rig: &Rig, name: &str) -> Option<usize> {
	motion_find_bone::find_bone(rig, 0, name)
}

/// `computeCenterOfMass(rig)`: the mass-weighted average of every segment's midpoint in the rig's current pose (its
/// world matrices up to date), or None when a segment bone is missing.
pub fn compute_center_of_mass(rig: &Rig) -> Option<V3> {
	let mut com = [0.0; 3];
	let mut total = 0.0;
	for segment in &SEGMENT_MASSES {
		let a = find_bone(rig, segment.start)?;
		let b = find_bone(rig, segment.end)?;
		let mid = t::scale(t::add(world_pos(&rig.world[a]), world_pos(&rig.world[b])), 0.5);
		com = t::add_scaled(com, mid, segment.mass);
		total += segment.mass;
	}
	if total <= 0.0 {
		return None;
	}
	Some(t::div(com, total))
}

// ---------------------------------------------------------------------------------------------------------------
// physics-review.js and physics-surface.js: the sites

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteKind {
	Foot,
	Hand,
	Knee,
	Body,
}

/// A measured site: its id, its Mixamo bone (no prefix), what it is, and the bone-name pattern its skin is under.
pub struct Site {
	pub id: &'static str,
	pub bone: &'static str,
	pub kind: SiteKind,
	pub matches: fn(&str) -> bool,
}

fn ends(name: &str, tails: &[&str]) -> bool {
	tails.iter().any(|t| name.ends_with(t))
}

/// SUPPORT_SITES (physics-review.js): feet, hands and knees (`match` as the JS's regular expressions).
pub const SUPPORT_SITES: [Site; 6] = [
	Site { id: "leftFoot", bone: "LeftFoot", kind: SiteKind::Foot, matches: |n| n.contains("LeftFoot") || n.contains("LeftToe") },
	Site { id: "rightFoot", bone: "RightFoot", kind: SiteKind::Foot, matches: |n| n.contains("RightFoot") || n.contains("RightToe") },
	Site { id: "leftHand", bone: "LeftHand", kind: SiteKind::Hand, matches: |n| n.contains("LeftHand") },
	Site { id: "rightHand", bone: "RightHand", kind: SiteKind::Hand, matches: |n| n.contains("RightHand") },
	Site { id: "leftKnee", bone: "LeftLeg", kind: SiteKind::Knee, matches: |n| ends(n, &["LeftUpLeg", "LeftLeg"]) },
	Site { id: "rightKnee", bone: "RightLeg", kind: SiteKind::Knee, matches: |n| ends(n, &["RightUpLeg", "RightLeg"]) },
];

/// BODY_SUPPORT_SITES (physics-surface.js): measured patches that are not IK handles.
pub const BODY_SUPPORT_SITES: [Site; 13] = [
	Site { id: "pelvis", bone: "Hips", kind: SiteKind::Body, matches: |n| n.ends_with("Hips") },
	Site { id: "abdomen", bone: "Spine", kind: SiteKind::Body, matches: |n| n.ends_with("Spine") },
	Site { id: "chest", bone: "Spine1", kind: SiteKind::Body, matches: |n| ends(n, &["Spine1", "Spine2"]) },
	Site { id: "head", bone: "Head", kind: SiteKind::Body, matches: |n| n.contains("Head") },
	Site { id: "neck", bone: "Neck", kind: SiteKind::Body, matches: |n| n.ends_with("Neck") },
	Site { id: "leftShoulder", bone: "LeftShoulder", kind: SiteKind::Body, matches: |n| n.ends_with("LeftShoulder") },
	Site { id: "rightShoulder", bone: "RightShoulder", kind: SiteKind::Body, matches: |n| n.ends_with("RightShoulder") },
	Site { id: "leftThigh", bone: "LeftUpLeg", kind: SiteKind::Body, matches: |n| n.ends_with("LeftUpLeg") },
	Site { id: "rightThigh", bone: "RightUpLeg", kind: SiteKind::Body, matches: |n| n.ends_with("RightUpLeg") },
	Site { id: "leftShin", bone: "LeftLeg", kind: SiteKind::Body, matches: |n| n.ends_with("LeftLeg") },
	Site { id: "rightShin", bone: "RightLeg", kind: SiteKind::Body, matches: |n| n.ends_with("RightLeg") },
	Site { id: "leftElbow", bone: "LeftForeArm", kind: SiteKind::Body, matches: |n| ends(n, &["LeftArm", "LeftForeArm"]) },
	Site { id: "rightElbow", bone: "RightForeArm", kind: SiteKind::Body, matches: |n| ends(n, &["RightArm", "RightForeArm"]) },
];

fn measured_sites() -> impl Iterator<Item = &'static Site> {
	SUPPORT_SITES.iter().chain(BODY_SUPPORT_SITES.iter())
}

/// PHYSICS_LIMITS (physics-review.js).
pub struct PhysicsLimits {
	pub root: f64,
	pub pull: f64,
	pub tilt: f64,
	pub floor: f64,
	pub slide: f64,
	pub float: f64,
}
pub const PHYSICS_LIMITS: PhysicsLimits = PhysicsLimits { root: 0.18, pull: 0.10, tilt: math::PI / 60.0, floor: 0.005, slide: 0.015, float: 0.025 };

/// One measured site at a frame: the bone's world place and turn, the lowest skin point (`floor`, `point`), how many
/// skin vertices were read, and the support patch (up to eight near-lowest vertices).
#[derive(Clone, Debug, PartialEq)]
pub struct SitePoint {
	pub position: V3,
	pub rotation: Q,
	pub floor: f64,
	pub vertices: f64,
	pub point: V3,
	pub patch: Vec<V3>,
}

/// A sample's sites in the JS's object order (SUPPORT_SITES, then BODY_SUPPORT_SITES; a site whose bone the rig lacks
/// is absent).
pub type Support = Vec<(&'static str, SitePoint)>;

fn site<'a>(support: &'a Support, id: &str) -> Option<&'a SitePoint> {
	support.iter().find(|(k, _)| *k == id).map(|(_, p)| p)
}

// ---------------------------------------------------------------------------------------------------------------
// physics-surface.js createSurfaceSampler

struct SkinVertex {
	p: V3,
	ids: [usize; 4],
	weights: [f64; 4],
	weight_sum: f64,
	world: V3,
	copies: f64,
}

struct SkinGroup {
	mesh: usize,
	vertices: Vec<SkinVertex>,
	/// per measured site (in `measured_sites` order) the indices of its vertices
	lists: Vec<Vec<usize>>,
}

/// `createSurfaceSampler(rig, SUPPORT_SITES)`: exact linear skinning of the vertices under each site, read once per
/// pose. Coincident vertices with the same skin inputs are evaluated once and counted by their copies. The rig cc-pose
/// builds has no morph targets, so the JS's morph path (getVertexPosition) is never taken.
pub struct SurfaceSampler {
	bones: Vec<Option<usize>>,
	groups: Vec<SkinGroup>,
}

impl SurfaceSampler {
	pub fn new(rig: &Rig) -> SurfaceSampler {
		let sites: Vec<&Site> = measured_sites().collect();
		let bones = sites.iter().map(|s| find_bone(rig, &format!("mixamorig{}", s.bone))).collect();
		let mut groups = Vec::new();
		for i in cc_pose::m::poses::traverse(rig, 0) {
			let node = &rig.nodes[i];
			let Some(mesh) = &node.mesh else { continue };
			if node.kind != NodeKind::SkinnedMesh || mesh.skin_index.is_empty() || mesh.skin_weight.is_empty() || mesh.position.is_empty() {
				continue;
			}
			let count = mesh.position.len() / 3;
			let mut vertices: Vec<SkinVertex> = Vec::new();
			let mut by_key: std::collections::HashMap<[u32; 11], usize> = std::collections::HashMap::new();
			let mut lists: Vec<Vec<usize>> = vec![Vec::new(); sites.len()];
			for v in 0..count {
				let raw_ids = [0, 1, 2, 3].map(|j| mesh.skin_index[v * 4 + j]);
				let raw_weights = [0, 1, 2, 3].map(|j| mesh.skin_weight[v * 4 + j]);
				let ids = raw_ids.map(|x| x as usize);
				let weights = raw_weights.map(|x| x as f64);
				let name = |id: usize| mesh.bones.get(id).map(|&b| rig.nodes[b].name.as_str()).unwrap_or("");
				let memberships: Vec<usize> = (0..sites.len())
					.filter(|&s| {
						let mut sum = 0.0;
						for j in 0..4 {
							sum += if (sites[s].matches)(name(ids[j])) { weights[j] } else { 0.0 };
						}
						sum >= 0.5
					})
					.collect();
				if memberships.is_empty() {
					continue;
				}
				let raw_p = [mesh.position[v * 3], mesh.position[v * 3 + 1], mesh.position[v * 3 + 2]];
				// the JS key: the numbers joined (0 and -0 write the same)
				let bits = |x: f32| if x == 0.0 { 0u32 } else { x.to_bits() };
				let key = [bits(raw_p[0]), bits(raw_p[1]), bits(raw_p[2]), bits(raw_ids[0]), bits(raw_ids[1]), bits(raw_ids[2]), bits(raw_ids[3]), bits(raw_weights[0]), bits(raw_weights[1]), bits(raw_weights[2]), bits(raw_weights[3])];
				let index = match by_key.get(&key) {
					Some(&k) => k,
					None => {
						let weight_sum = ((weights[0] + weights[1]) + weights[2]) + weights[3];
						vertices.push(SkinVertex { p: raw_p.map(|x| x as f64), ids, weights, weight_sum, world: [0.0; 3], copies: 0.0 });
						by_key.insert(key, vertices.len() - 1);
						vertices.len() - 1
					}
				};
				vertices[index].copies += 1.0;
				if vertices[index].copies == 1.0 {
					for &s in &memberships {
						lists[s].push(index);
					}
				}
			}
			groups.push(SkinGroup { mesh: i, vertices, lists });
		}
		SurfaceSampler { bones, groups }
	}

	/// sample(): every site of the rig's current pose (world matrices up to date).
	pub fn sample(&mut self, rig: &Rig) -> Support {
		let sites: Vec<&Site> = measured_sites().collect();
		let mut out: Vec<Option<SitePoint>> = sites
			.iter()
			.enumerate()
			.map(|(s, _)| self.bones[s].map(|b| SitePoint { position: world_pos(&rig.world[b]), rotation: world_quat(&rig.world[b]), floor: f64::INFINITY, vertices: 0.0, point: [0.0; 3], patch: Vec::new() }))
			.collect();
		for group in &mut self.groups {
			let mesh_world = rig.world[group.mesh];
			let Some(mesh) = &rig.nodes[group.mesh].mesh else { continue };
			// the attached bind: bindMatrixInverse is the inverse of the mesh's world (SkinnedMesh.updateMatrixWorld)
			let post = t::mul(&mesh_world, &t::invert(&mesh_world));
			let bind = mesh.bind_matrix.unwrap_or(t::IDENTITY);
			let palette: Vec<M4> = (0..mesh.bones.len()).map(|b| t::mul(&t::mul(&t::mul(&post, &rig.world[mesh.bones[b]]), &mesh.bone_inverses[b]), &bind)).collect();
			for vertex in &mut group.vertices {
				let p = vertex.p;
				let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
				for j in 0..4 {
					let w = vertex.weights[j];
					if w == 0.0 {
						continue;
					}
					let Some(e) = palette.get(vertex.ids[j]) else { continue };
					x += w * (e[0] * p[0] + e[4] * p[1] + e[8] * p[2] + e[12]);
					y += w * (e[1] * p[0] + e[5] * p[1] + e[9] * p[2] + e[13]);
					z += w * (e[2] * p[0] + e[6] * p[1] + e[10] * p[2] + e[14]);
				}
				// the homogeneous w = 1 of three.js's final transform when float32 weights do not sum to one
				let remainder = 1.0 - vertex.weight_sum;
				vertex.world = [x + remainder * post[12], y + remainder * post[13], z + remainder * post[14]];
			}
			for (s, item) in out.iter_mut().enumerate() {
				let Some(item) = item else { continue };
				for &v in &group.lists[s] {
					let vertex = &group.vertices[v];
					if sites[s].kind == SiteKind::Knee && math::sqrt(t::distance_sq(vertex.world, item.position)) > 0.14 {
						continue;
					}
					if vertex.world[1] < item.floor {
						item.floor = vertex.world[1];
						item.point = vertex.world;
					}
					item.vertices += vertex.copies;
				}
			}
		}
		// the support area: the near-lowest vertices, the extreme one in each of eight directions
		for (s, item) in out.iter_mut().enumerate() {
			let Some(item) = item else { continue };
			let kind = sites[s].kind;
			if !item.floor.is_finite() {
				item.floor = item.position[1] - if kind == SiteKind::Foot { 0.05 } else { 0.035 };
				item.point = item.position;
				item.point[1] = item.floor;
				continue;
			}
			let mut extrema: [Option<(usize, usize)>; 8] = [None; 8];
			let mut scores = [f64::NEG_INFINITY; 8];
			for (g, group) in self.groups.iter().enumerate() {
				for &v in &group.lists[s] {
					let p = group.vertices[v].world;
					if p[1] > item.floor + 0.012 || (kind == SiteKind::Knee && math::sqrt(t::distance_sq(p, item.position)) > 0.14) {
						continue;
					}
					for k in 0..8 {
						let angle = k as f64 * math::PI / 4.0;
						let score = p[0] * math::cos(angle) + p[2] * math::sin(angle);
						if score > scores[k] {
							scores[k] = score;
							extrema[k] = Some((g, v));
						}
					}
				}
			}
			let mut seen: Vec<(usize, usize)> = Vec::new();
			for e in extrema.iter().flatten() {
				if !seen.contains(e) {
					seen.push(*e);
				}
			}
			item.patch = seen.iter().map(|&(g, v)| self.groups[g].vertices[v].world).collect();
		}
		sites.iter().zip(out).filter_map(|(s, p)| p.map(|p| (s.id, p))).collect()
	}
}

// ---------------------------------------------------------------------------------------------------------------
// physics-support.js

/// One body segment of the approximate physical body at a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct DynSegment {
	pub mass: f64,
	pub center: V3,
	pub rotation: Q,
	pub axis: V3,
	pub length: f64,
	pub radius: f64,
}

/// `createDynamicsSampler(rig)`: each segment's centre, turn, axis and cylinder radius; None when a bone is missing.
pub fn dynamics(rig: &Rig) -> Option<Vec<DynSegment>> {
	let mut out = Vec::new();
	for s in &SEGMENT_MASSES {
		let a = find_bone(rig, s.start)?;
		let b = find_bone(rig, s.end)?;
		let (pa, pb) = (world_pos(&rig.world[a]), world_pos(&rig.world[b]));
		let direction = t::sub(pb, pa);
		let length = t::length(direction);
		let radius = if s.id == "pelvis" || s.id == "torso" { 0.13 } else if s.id == "head" { 0.09 } else { 0.045 };
		out.push(DynSegment { mass: s.mass, center: t::scale(t::add(pa, pb), 0.5), rotation: world_quat(&rig.world[a]), axis: t::normalize(direction), length, radius });
	}
	Some(out)
}

const G: f64 = 9.81;
struct SupportLimits {
	gap: f64,
	force: f64,
	moment: f64,
	friction: f64,
}
const SUPPORT_LIMITS: SupportLimits = SupportLimits { gap: 0.025, force: 0.22, moment: 0.10, friction: 0.6 };

/// `derivative(values, f, fps, order, radius = 4)`: a local quadratic fit (one-sided at the clip's ends).
pub fn derivative(values: &[f64], f: usize, fps: f64, order: usize) -> f64 {
	let radius = 4usize;
	let first = f.saturating_sub(radius);
	let last = (f + radius).min(values.len().saturating_sub(1));
	if (last as i64) - (first as i64) < 2 {
		return 0.0;
	}
	let mut sums = [0.0; 5];
	let mut rhs = [0.0; 3];
	for i in first..=last {
		let t = (i as f64 - f as f64) / fps;
		for j in 0..5 {
			sums[j] += math::pow(t, j as f64);
		}
		for j in 0..3 {
			rhs[j] += values[i] * math::pow(t, j as f64);
		}
	}
	let mut m = [[sums[0], sums[1], sums[2], rhs[0]], [sums[1], sums[2], sums[3], rhs[1]], [sums[2], sums[3], sums[4], rhs[2]]];
	for k in 0..3 {
		let mut pivot = k;
		for i in k + 1..3 {
			if m[i][k].abs() > m[pivot][k].abs() {
				pivot = i;
			}
		}
		m.swap(k, pivot);
		let scale = m[k][k];
		if scale.abs() < 1e-14 {
			return 0.0;
		}
		for j in k..4 {
			m[k][j] /= scale;
		}
		for i in 0..3 {
			if i != k {
				let x = m[i][k];
				for j in k..4 {
					m[i][j] -= x * m[k][j];
				}
			}
		}
	}
	m[order][3] * if order == 2 { 2.0 } else { 1.0 }
}

/// One frame's demand on the supports.
#[derive(Clone, Debug)]
pub struct Demand {
	pub force: V3,
	pub moment: V3,
	pub acceleration: V3,
	pub velocity: V3,
	pub complete: bool,
}

/// `supportMotion(rows, fps)`: the centre of mass's force (in body weights) and the change of angular momentum.
pub fn support_motion(rows: &[Sample], fps: f64) -> Vec<Demand> {
	let centers: Vec<V3> = rows.iter().map(|r| r.com.unwrap_or(r.root)).collect();
	let track: Vec<Vec<f64>> = (0..3).map(|a| centers.iter().map(|p| p[a]).collect()).collect();
	let n = rows.len();
	let d3 = |tr: &Vec<Vec<f64>>, f: usize, order: usize| -> V3 { [derivative(&tr[0], f, fps, order), derivative(&tr[1], f, fps, order), derivative(&tr[2], f, fps, order)] };
	let accelerations: Vec<V3> = (0..n).map(|f| d3(&track, f, 2)).collect();
	let velocities: Vec<V3> = (0..n).map(|f| d3(&track, f, 1)).collect();
	let mut momentum = vec![[0.0; 3]; n];
	let segments = rows.first().and_then(|r| r.dynamics.as_ref()).map_or(0, Vec::len);
	let total = rows.first().and_then(|r| r.dynamics.as_ref()).map(|d| d.iter().fold(0.0, |s, x| s + x.mass)).filter(|t| *t != 0.0 && !t.is_nan()).unwrap_or(1.0);
	if rows.iter().all(|r| r.dynamics.as_ref().is_some_and(|d| d.len() == segments)) {
		for s in 0..segments {
			let seg = |f: usize| &rows[f].dynamics.as_ref().unwrap()[s];
			let positions: Vec<Vec<f64>> = (0..3).map(|a| (0..n).map(|f| seg(f).center[a]).collect()).collect();
			for f in 0..n {
				let segment = seg(f);
				let mass = segment.mass / total;
				let velocity = d3(&positions, f, 1);
				momentum[f] = t::add(momentum[f], t::scale(t::cross(t::sub(segment.center, centers[f]), t::sub(velocity, velocities[f])), mass));
				let (a, b) = (f.saturating_sub(2), (f + 2).min(n - 1));
				let dt = (b - a) as f64 / fps;
				if dt == 0.0 || dt.is_nan() {
					continue;
				}
				let mut dq = t::q_normalize(t::q_mul(seg(b).rotation, t::q_invert(seg(a).rotation)));
				if dq[3] < 0.0 {
					dq = [-dq[0], -dq[1], -dq[2], -dq[3]];
				}
				let sin = hypot(&[dq[0], dq[1], dq[2]]);
				let omega = t::scale([dq[0], dq[1], dq[2]], if sin > 1e-9 { 2.0 * math::atan2(sin, dq[3]) / (sin * dt) } else { 2.0 / dt });
				let parallel = mass * segment.radius * segment.radius / 2.0;
				let perpendicular = mass * (segment.length * segment.length / 12.0 + segment.radius * segment.radius / 4.0);
				momentum[f] = t::add_scaled(t::add_scaled(momentum[f], omega, perpendicular), segment.axis, t::dot(omega, segment.axis) * (parallel - perpendicular));
			}
		}
	}
	let moment_track: Vec<Vec<f64>> = (0..3).map(|a| momentum.iter().map(|p| p[a]).collect()).collect();
	(0..n)
		.map(|f| {
			let mut force = t::div(accelerations[f], G);
			force[1] += 1.0;
			let moment = t::div(d3(&moment_track, f, 1), G);
			Demand { force, moment, acceleration: accelerations[f], velocity: velocities[f], complete: rows[f].com.is_some() && rows[f].dynamics.is_some() }
		})
		.collect()
}

/// solveSupportForces' answer.
#[derive(Clone, Debug)]
pub struct SupportFit {
	pub force_residual: f64,
	pub moment_residual: f64,
	pub residual: f64,
	pub loads: Vec<(String, f64)>,
}

/// `solveSupportForces(row, demand, patches)`: non-negative least squares over the rays of an inscribed friction
/// pyramid at each patch point; force and centre-of-mass moment residuals (a centroidal feasibility check).
pub fn solve_support_forces(row: &Sample, demand: &Demand, patches: &[(&str, &SitePoint)], friction: f64, iterations: usize) -> SupportFit {
	let height = 0.7f64.max(2.2f64.min(1.7));
	let moment = t::div(demand.moment, height);
	let target = [demand.force[0], demand.force[1], demand.force[2], moment[0], moment[1], moment[2]];
	let mut columns: Vec<[f64; 6]> = Vec::new();
	let mut ids: Vec<&str> = Vec::new();
	let mu = friction / std::f64::consts::SQRT_2;
	let center = row.com.unwrap_or(row.root);
	for (id, item) in patches {
		let points: Vec<V3> = if !item.patch.is_empty() { item.patch.clone() } else { vec![item.point] };
		for p in points {
			let arm = t::div(t::sub(p, center), height);
			for x in [-mu, mu] {
				for z in [-mu, mu] {
					let force = [x, 1.0, z];
					let m = t::cross(arm, force);
					columns.push([force[0], force[1], force[2], m[0], m[1], m[2]]);
					ids.push(id);
				}
			}
		}
	}
	let mut residual = target;
	let mut weights = vec![0.0f64; columns.len()];
	let norms: Vec<f64> = columns.iter().map(|c| c.iter().fold(0.0002, |s, v| s + v * v)).collect();
	let start = jmax(0.0, target[1]) / jmax(1.0, columns.len() as f64);
	for w in weights.iter_mut() {
		*w = start;
	}
	for i in 0..columns.len() {
		for j in 0..6 {
			residual[j] -= columns[i][j] * weights[i];
		}
	}
	for _ in 0..iterations {
		let mut change = 0.0;
		for n in 0..columns.len() {
			let col = &columns[n];
			let mut dot = -0.0002 * weights[n];
			for j in 0..6 {
				dot += col[j] * residual[j];
			}
			let next = jmax(0.0, weights[n] + dot / norms[n]);
			let delta = next - weights[n];
			weights[n] = next;
			change += delta.abs();
			for j in 0..6 {
				residual[j] -= col[j] * delta;
			}
		}
		if change < 1e-6 {
			break;
		}
	}
	let mut loads: Vec<(String, f64)> = Vec::new();
	for (i, w) in weights.iter().enumerate() {
		if *w > 0.001 {
			match loads.iter_mut().find(|(k, _)| k == ids[i]) {
				Some(e) => e.1 += w,
				None => loads.push((ids[i].to_string(), 0.0 + w)),
			}
		}
	}
	let force_residual = hypot(&residual[0..3]);
	let moment_residual = hypot(&residual[3..6]);
	SupportFit { force_residual, moment_residual, residual: hypot(&[force_residual, moment_residual]), loads }
}

/// `patchesAt(row, floorY)`: the measured sites within the support gap of the floor.
fn patches_at(row: &Sample, floor_y: f64) -> Vec<(&str, &SitePoint)> {
	row.support.iter().filter(|(_, p)| p.vertices > 0.0 && p.floor <= floor_y + SUPPORT_LIMITS.gap && p.floor >= floor_y - 0.03).map(|(k, p)| (*k, p)).collect()
}

/// One frame of supportDiagnostics.
#[derive(Clone, Debug)]
pub struct SupportFrame {
	pub frame: usize,
	pub fit: SupportFit,
	pub clearance: f64,
	pub flight: bool,
	pub measured: bool,
}

/// supportDiagnostics' answer.
#[derive(Clone, Debug)]
pub struct SupportDiagnostics {
	pub frames: Vec<SupportFrame>,
	pub unsupported_frames: usize,
	pub unsupported_gap: f64,
	pub force_residual: f64,
	pub moment_residual: f64,
	pub unresolved: usize,
}

/// `supportDiagnostics(rows, fps, floorY)`: per frame whether gravity's demand can be met by the patches on the
/// floor; independent of the detected contact spans.
pub fn support_diagnostics(rows: &[Sample], fps: f64, floor_y: f64) -> SupportDiagnostics {
	let motion = support_motion(rows, fps);
	let frames: Vec<SupportFrame> = rows
		.iter()
		.enumerate()
		.map(|(f, row)| {
			let fit = solve_support_forces(row, &motion[f], &patches_at(row, floor_y), SUPPORT_LIMITS.friction, 96);
			let clearance = row.support.iter().filter(|(_, p)| p.vertices > 0.0).map(|(_, p)| p.floor - floor_y).fold(f64::INFINITY, jmin);
			SupportFrame { frame: f, fit, clearance, flight: t::length(motion[f].force) < 0.28, measured: clearance.is_finite() && row.dynamics.is_some() }
		})
		.collect();
	let unsupported: Vec<&SupportFrame> = frames.iter().filter(|r| r.measured && !r.flight && r.clearance > SUPPORT_LIMITS.gap && r.fit.force_residual > SUPPORT_LIMITS.force).collect();
	let measured = || frames.iter().filter(|f| f.measured);
	SupportDiagnostics {
		unsupported_frames: unsupported.len(),
		unsupported_gap: unsupported.iter().fold(0.0, |m, f| jmax(m, f.clearance)),
		force_residual: measured().fold(0.0, |m, f| jmax(m, f.fit.force_residual)),
		moment_residual: measured().fold(0.0, |m, f| jmax(m, f.fit.moment_residual)),
		unresolved: frames.iter().filter(|r| r.measured && !r.flight && (r.fit.force_residual > SUPPORT_LIMITS.force || r.fit.moment_residual > SUPPORT_LIMITS.moment)).count(),
		frames,
	}
}

// ---------------------------------------------------------------------------------------------------------------
// physics-review.js: contact spans and metrics

/// One frame's measured sample (studio-agent-motion.js readSample).
#[derive(Clone, Debug)]
pub struct Sample {
	pub support: Support,
	/// toes by foot site (`leftFoot`, `rightFoot`)
	pub toes: Vec<(&'static str, V3)>,
	/// knee angle in degrees by foot chain
	pub knees: [f64; 2],
	/// ground height under each site's lowest point
	pub ground: Vec<(&'static str, f64)>,
	pub root: V3,
	pub com: Option<V3>,
	pub dynamics: Option<Vec<DynSegment>>,
}

/// `quantile(a, t)` over the finite values (0 when there are none).
fn quantile(values: &[f64], at: f64) -> f64 {
	let mut s: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
	s.sort_by(|a, b| a.partial_cmp(b).unwrap());
	let i = math::floor((s.len() as f64 - 1.0) * at);
	if i < 0.0 {
		return 0.0;
	}
	s.get(i as usize).copied().unwrap_or(0.0)
}

/// `sitePoint(row, site)`: a foot's toe (else its bone), any other site's bone.
fn site_point(row: &Sample, s: &Site) -> Option<V3> {
	if s.kind == SiteKind::Foot {
		if let Some((_, p)) = row.toes.iter().find(|(k, _)| *k == s.id) {
			return Some(*p);
		}
	}
	site(&row.support, s.id).map(|p| p.position)
}

/// A contact span: a site held still on its ground over frames start..=end.
#[derive(Clone, Debug)]
pub struct Span {
	pub id: String,
	pub site: &'static str,
	pub start: usize,
	pub end: usize,
	pub anchor: V3,
	pub manual: bool,
	pub wander: f64,
}

/// An override of the contact detection: a site planted or freed over frames start..=end.
pub struct ContactOverride {
	pub site: String,
	pub start: i64,
	pub end: i64,
	pub plant: bool,
}

/// supportIntervals' answer: the spans, per frame the span of each site in contact, the spans refused.
pub struct Intervals {
	pub spans: Vec<Span>,
	pub masks: Vec<Vec<(&'static str, usize)>>,
	pub rejected: Vec<Span>,
}

/// `supportIntervals(samples, fps, overrides, floorY, groundAt)`.
pub fn support_intervals(samples: &[Sample], fps: f64, overrides: &[ContactOverride], floor_y: f64, ground_at: Option<&dyn Fn(f64, f64, f64) -> f64>) -> Intervals {
	let count = samples.len();
	let mut spans: Vec<Span> = Vec::new();
	let mut rejected = Vec::new();
	let mut masks: Vec<Vec<(&'static str, usize)>> = vec![Vec::new(); count];
	for s in &SUPPORT_SITES {
		let floors: Vec<f64> = samples.iter().map(|r| site(&r.support, s.id).map_or(f64::NAN, |p| p.floor)).collect();
		let floor = quantile(&floors, 0.08);
		let mut flags: Vec<bool> = (0..count)
			.map(|i| {
				let (ia, ib) = (i.saturating_sub(2), (i + 2).min(count - 1));
				let (a, b, c) = (site(&samples[ia].support, s.id), site(&samples[ib].support, s.id), site(&samples[i].support, s.id));
				let (pa, pb) = (site_point(&samples[ia], s), site_point(&samples[ib], s));
				let (Some(a), Some(b), Some(c), Some(pa), Some(pb)) = (a, b, c, pa, pb) else { return false };
				let dt = {
					let d = (ib - ia) as f64 / fps;
					if d == 0.0 || d.is_nan() {
						1.0 / fps
					} else {
						d
					}
				};
				let local_ground = match samples[i].ground.iter().find(|(k, _)| *k == s.id) {
					Some((_, g)) => *g,
					None => match ground_at {
						Some(g) => {
							let p = site_point(&samples[i], s).unwrap_or(c.position);
							g(p[0], p[2], c.position[1] + 0.001)
						}
						None => floor_y,
					},
				};
				c.floor < local_ground + if s.kind == SiteKind::Foot { 0.15 } else { 0.07 } && c.floor < floor + 0.055 && (b.position[1] - a.position[1]).abs() / dt < 0.25 && hypot(&[pb[0] - pa[0], pb[2] - pa[2]]) / dt < 0.16
			})
			.collect();
		let mut forced: Vec<usize> = Vec::new();
		for edit in overrides.iter().filter(|o| o.site == s.id) {
			let mut f = edit.start.max(0);
			while f <= edit.end.min(count as i64 - 1) {
				flags[f as usize] = edit.plant;
				if edit.plant {
					if !forced.contains(&(f as usize)) {
						forced.push(f as usize);
					}
				} else {
					forced.retain(|x| *x != f as usize);
				}
				f += 1;
			}
		}
		let mut start: Option<usize> = None;
		for f in 0..=count {
			let flag = f < count && flags[f];
			if flag && start.is_none() {
				start = Some(f);
			}
			if (f == count || !flag) && start.is_some() {
				let st = start.unwrap();
				let manual = forced.iter().any(|&i| i >= st && i < f);
				if (f - st) as f64 >= 3f64.max(math::round(fps * 0.12)) || manual {
					let rows: Vec<V3> = samples[st..f].iter().map(|r| site_point(r, s).unwrap_or([f64::NAN; 3])).collect();
					let mut anchor = [quantile(&rows.iter().map(|r| r[0]).collect::<Vec<_>>(), 0.5), 0.0, quantile(&rows.iter().map(|r| r[2]).collect::<Vec<_>>(), 0.5)];
					let wander = rows.iter().map(|r| hypot(&[r[0] - anchor[0], r[2] - anchor[2]])).fold(f64::NEG_INFINITY, jmax);
					if s.kind == SiteKind::Foot {
						let y = quantile(&rows.iter().map(|r| r[1]).collect::<Vec<_>>(), 0.5);
						anchor[1] = match ground_at {
							Some(g) => g(anchor[0], anchor[2], y + 0.001),
							None => y,
						};
					}
					let span = Span { id: format!("{}:{}", s.id, st), site: s.id, start: st, end: f - 1, anchor, manual, wander };
					if wander <= PHYSICS_LIMITS.pull || manual {
						spans.push(span);
						let k = spans.len() - 1;
						for mask in masks.iter_mut().take(f).skip(st) {
							match mask.iter_mut().find(|(id, _)| *id == s.id) {
								Some(e) => e.1 = k,
								None => mask.push((s.id, k)),
							}
						}
					} else {
						rejected.push(span);
					}
				}
				start = None;
			}
		}
	}
	Intervals { spans, masks, rejected }
}

/// physicsMetrics' answer.
#[derive(Clone, Debug, Default)]
pub struct Metrics {
	pub penetration: f64,
	pub penetration_frame: usize,
	pub float: f64,
	pub float_frame: usize,
	pub slide: f64,
	pub slide_frame: usize,
	pub mean_slide: f64,
	pub knee_step: f64,
	pub knee_step_frame: usize,
	pub knee_acceleration: f64,
	pub root_acceleration: f64,
	pub count: usize,
	pub surface_measured: bool,
}

/// `physicsMetrics(samples, masks, fps, floorY)`: the worst floor penetration, contact slip and float, the knee's
/// angle steps and accelerations and the root's acceleration.
pub fn physics_metrics(samples: &[Sample], intervals: &Intervals, fps: f64, floor_y: f64) -> Metrics {
	let mut m = Metrics { surface_measured: samples.iter().all(|s| SUPPORT_SITES[..2].iter().all(|site_| site(&s.support, site_.id).is_some_and(|p| p.vertices > 0.0))), ..Default::default() };
	let ground_of = |s: &Sample, id: &str| s.ground.iter().find(|(k, _)| *k == id).map_or(floor_y, |(_, g)| *g);
	for f in 0..samples.len() {
		for (id, point) in &samples[f].support {
			if point.vertices > 0.0 {
				let g = ground_of(&samples[f], id);
				if g - point.floor > m.penetration {
					m.penetration = g - point.floor;
					m.penetration_frame = f;
				}
			}
		}
		for s in &SUPPORT_SITES {
			let Some(r) = site(&samples[f].support, s.id) else { continue };
			let ground = ground_of(&samples[f], s.id);
			let depth = jmax(0.0, ground - r.floor);
			if depth > m.penetration {
				m.penetration = depth;
				m.penetration_frame = f;
			}
			if let Some((_, k)) = intervals.masks.get(f).and_then(|mask| mask.iter().find(|(id, _)| *id == s.id)) {
				let span = &intervals.spans[*k];
				let point = site_point(&samples[f], s).unwrap_or([f64::NAN; 3]);
				let slide = hypot(&[point[0] - span.anchor[0], point[2] - span.anchor[2]]);
				if slide > m.slide {
					m.slide = slide;
					m.slide_frame = f;
				}
				let gap = jmax(0.0, r.floor - ground);
				if gap > m.float {
					m.float = gap;
					m.float_frame = f;
				}
				m.mean_slide += slide;
				m.count += 1;
			}
		}
		for side in 0..2 {
			if f > 0 {
				let step = (samples[f].knees[side] - samples[f - 1].knees[side]).abs();
				if step > m.knee_step {
					m.knee_step = step;
					m.knee_step_frame = f;
				}
			}
			if f > 1 {
				let a = (samples[f].knees[side] - 2.0 * samples[f - 1].knees[side] + samples[f - 2].knees[side]).abs() * fps * fps;
				if a > m.knee_acceleration {
					m.knee_acceleration = a;
				}
			}
		}
		if f > 1 {
			let a = t::length(t::add_scaled(t::add(samples[f].root, samples[f - 2].root), samples[f - 1].root, -2.0)) * fps * fps;
			if a > m.root_acceleration {
				m.root_acceleration = a;
			}
		}
	}
	m.mean_slide /= if m.count == 0 { 1.0 } else { m.count as f64 };
	m
}

// ---------------------------------------------------------------------------------------------------------------
// ground.js

/// `createGroundSampler(objects, { floorY, characters })`: the ground under a point, the highest flat top of a
/// collidable object whose footprint holds it and that is not above `maxY`, else the floor.
pub struct Ground {
	surfaces: Vec<[f64; 6]>,
	floor_y: f64,
}

/// `isCollidable(object)`: solid records with a real footprint (no cutout, camera-less checks as the JS has them).
pub fn is_collidable(object: &Value) -> bool {
	let truthy = |k: &str| !matches!(object.get(k), None | Some(Value::Null) | Some(Value::Bool(false))) && object.get(k) != Some(&Value::Str(String::new())) && object.get(k) != Some(&Value::Num(0.0));
	if !matches!(object, Value::Obj(_)) || object.get("kind").and_then(Value::as_str) == Some("cutout") || object.get("hidden") == Some(&Value::Bool(true)) {
		return false;
	}
	if truthy("parentId") || truthy("attach") {
		return false;
	}
	if object.get("collide") == Some(&Value::Bool(false)) {
		return false;
	}
	let b = cc_view::scene::scene_objects::object_footprint_bounds(object);
	b[1] - b[0] > 1e-6 && b[3] - b[2] > 1e-6 && b[5] > b[4] + 1e-6
}

impl Ground {
	pub fn new(objects: &[Value], floor_y: f64, characters: &[Value]) -> Ground {
		let surfaces = objects.iter().filter(|o| !cc_view::scene::scene_objects::is_effectively_hidden(o, objects, characters) && is_collidable(o)).map(cc_view::scene::scene_objects::object_footprint_bounds).collect();
		Ground { surfaces, floor_y }
	}
	pub fn at(&self, x: f64, z: f64, max_y: f64) -> f64 {
		let mut best = self.floor_y;
		for b in &self.surfaces {
			if x < b[0] || x > b[1] || z < b[2] || z > b[3] {
				continue;
			}
			if b[5] > max_y || b[5] <= best {
				continue;
			}
			best = b[5];
		}
		best
	}
}

// ---------------------------------------------------------------------------------------------------------------
// studio-agent-motion.js verifyInstalledTake

const PROFILE: &str = "studio-motion-v1";
const BLEND: f64 = 6.0;
const FPS: f64 = 24.0;
const BASE_LIMITATIONS: [&str; 6] = ["discrete-integer-24fps-frames", "calibrated-capsule-and-upright-box-proxies", "external-torso-head-and-other-cast-fingers-excluded", "rest-overlap-calibration-and-4mm-actionable-depth", "centroidal-support-not-biomechanical-certification", "semantic-and-visual-review-unavailable"];

/// A refusal with the JS's code and words.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
	pub code: &'static str,
	pub message: String,
}
fn fail<T>(code: &'static str, message: &str) -> Result<T, Refusal> {
	Err(Refusal { code, message: message.to_string() })
}

/// An installed take as the page plays it (the motion store's take: decoded, merged fixes, the timing edit).
#[derive(Clone, Debug)]
pub struct Take {
	pub frames: f64,
	pub frame_count: f64,
	pub bones: Vec<String>,
	pub rot: Vec<f32>,
	pub hips: Vec<f32>,
	pub schema: String,
	/// its object tracks (take v3 `objects`)
	pub objects: Vec<(String, Track)>,
}

fn floats(v: Option<&Value>) -> Vec<f32> {
	v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN) as f32).collect()).unwrap_or_default()
}

impl Take {
	pub fn of(v: &Value) -> Option<Take> {
		if !matches!(v, Value::Obj(_)) {
			return None;
		}
		let num = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
		let frame_count = num("frameCount");
		let objects = match v.get("objects") {
			Some(Value::Obj(fields)) => fields
				.iter()
				.map(|(id, tr)| {
					let opt = |k: &str| tr.get(k).filter(|x| !x.is_null()).map(|x| floats(Some(x)));
					let flags = |key| tr.get(key).and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as u8).collect());
					(id.clone(), Track { frame_count: if frame_count.is_finite() && frame_count > 0.0 { frame_count as usize } else { 0 }, pos: opt("pos"), quat: opt("quat"), world: flags("world"), hold: flags("hold"), vis: flags("vis") })
				})
				.collect(),
			_ => Vec::new(),
		};
		Some(Take {
			frames: num("frames"),
			frame_count,
			bones: v.get("bones").and_then(Value::as_arr).map(|a| a.iter().map(|b| b.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default(),
			rot: floats(v.get("rot")),
			hips: floats(v.get("hips")),
			schema: v.get("schema").and_then(Value::as_str).unwrap_or("").to_string(),
			objects,
		})
	}

	/// sample-at.js `sampleAt({ frameCount: take.frames, motion: take }, null, frame).motionFrame`.
	fn motion_frame(&self, frame: f64) -> f64 {
		let frames = self.frames;
		let max_frame = if frames.is_finite() { (math::round(frames) - 1.0).max(0.0) } else { 0.0 };
		let sampled = (if frame.is_finite() { frame } else { 0.0 }).max(0.0).min(max_frame);
		let rounded = math::round(sampled);
		if frames.is_finite() && frames > 0.0 {
			rounded.max(0.0).min(frames - 1.0)
		} else {
			rounded
		}
	}
}

/// character-playback.js playTakeFrame of a built-in body (motion3/playback.js applyTakeFrame) on a cc-pose rig:
/// each take bone's local turn, the hips' place in centimetres, every other take bone back to its bind place.
fn play_take_frame(rig: &mut Rig, take: &Take, frame: f64) {
	let Some(model) = cc_view::scene::rig_model::build_rig_model(&rig.model) else { return };
	let r = math::round(frame);
	let f = (if r.is_nan() { 0.0 } else { r }).min(take.frame_count - 1.0).max(0.0) as usize;
	let b = take.bones.len();
	let hips = take.bones.iter().position(|n| n == "Hips");
	for (bi, name) in take.bones.iter().enumerate() {
		let Some(data_bone) = model.find(name) else { continue };
		let node_name = &model.bone_names[data_bone];
		let Some(node) = rig.nodes.iter().position(|n| n.kind == NodeKind::Bone && &n.name == node_name) else { continue };
		let i = (f * b + bi) * 4;
		let Some(q) = take.rot.get(i..i + 4) else { continue };
		rig.nodes[node].quaternion = [q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64];
		rig.nodes[node].position = if Some(bi) == hips {
			match take.hips.get(f * 3..f * 3 + 3) {
				Some(h) => [h[0] as f64 * 100.0, h[1] as f64 * 100.0, h[2] as f64 * 100.0],
				None => [f64::NAN; 3],
			}
		} else {
			model.data.local_pos[data_bone]
		};
	}
	motion_ik::update_matrix_world(rig, 0);
}

/// A character's private evaluator (isolatedRig): its rig, what resolveIkRig found, the pose it stood in at the
/// playhead (`rest`, every bone's local place, turn and scale), the skin sampler, its contact radii.
struct Evaluator {
	rig: Rig,
	ik: IkRig,
	clip: motion_ik::ClipPositions,
	rest: Vec<(usize, V3, Q, V3)>,
	surface: SurfaceSampler,
	radii: TVal,
}

fn bones_of(rig: &Rig) -> Vec<usize> {
	cc_pose::m::poses::traverse(rig, 0).into_iter().filter(|&i| rig.nodes[i].kind == NodeKind::Bone).collect()
}

/// The IK layer the check evaluates (copyLayer): createIkState with the keys and tracked parts only.
fn layer_of(ik: Option<&Value>) -> IkState {
	let Some(ik) = ik.filter(|v| !v.is_null()) else { return motion_ik::create_ik_state() };
	let rows = cc_pose::m::domains_motion::js::from_json(ik.get("keys").unwrap_or(&Value::Null));
	let keys = cc_pose::m::domains_motion_motion_intent_codec::decode_motion_keys(&rows);
	let tracked = cc_pose::m::domains_motion::js::from_json(ik.get("tracked").unwrap_or(&Value::Arr(Vec::new())));
	motion_ik::ik_state_of(&TVal::Obj(vec![("keys".into(), keys), ("tracked".into(), tracked)]))
}

/// The cast row's stage placement at the playhead (App.jsx characterViews and RiggedCharacter: the group's place and
/// yaw, the model's centimetre scale times figure.js bodyScale) and its saved pose when it has no take.
fn placed(row: &Value, playhead: f64) -> Option<(M4, Option<Value>)> {
	let views = cc_view::scene::stage_characters::character_views(std::slice::from_ref(row), playhead);
	let view = views.into_iter().next()?;
	let group = t::compose(view.position, t::q_from_euler([0.0, (view.rot * math::PI) / 180.0, 0.0], t::Order::Xyz), [1.0; 3]);
	let model = t::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.01 * view.scale; 3]);
	Some((t::mul(&group, &model), view.pose))
}

/// isolatedRig: the character's rig as the page has it mounted at the playhead (placed, posed by its take's frame or
/// its saved pose, its IK layer on), resolved for IK, with its skin sampler.
fn isolated_rig(row: &Value, take: Option<&Take>, layer: &IkState, playhead: f64, look: &str) -> Result<Evaluator, Refusal> {
	let model = row.get("model").and_then(Value::as_str).unwrap_or("");
	let not_ready = || Refusal { code: "TARGET_NOT_READY", message: "A target rig with its original bind snapshot is required.".into() };
	if model == "proxy-figure" {
		return Err(not_ready());
	}
	let mut rig = std::panic::catch_unwind(|| cc_pose::m::rig_model::build_rig_model_rig(model, Some(look)).ok()).ok().flatten().ok_or_else(not_ready)?;
	let (stage, pose) = placed(row, playhead).ok_or_else(not_ready)?;
	rig.parent_world = stage;
	motion_ik::update_matrix_world(&mut rig, 0);
	cc_pose::m::poses::prime_bind_pose_rig(&mut rig);
	if !motion_ik::has_bind_pose(&rig) {
		return Err(not_ready());
	}
	// RiggedCharacter: the saved pose of a character without a take
	if take.is_none() {
		if let Some(pose) = &pose {
			let mut bones: Vec<(String, Value)> = cc_view::scene::rig_model::POSE_BONES.iter().map(|(id, _)| (id.to_string(), Value::Arr(vec![Value::Num(0.0); 3]))).collect();
			if let Some(Value::Obj(given)) = pose.get("bones") {
				for (k, v) in given {
					match bones.iter_mut().find(|(id, _)| id == k) {
						Some(slot) => slot.1 = v.clone(),
						None => bones.push((k.clone(), v.clone())),
					}
				}
			}
			let pose_bones = cc_pose::m::poses::pose_bones_of_json(&Value::Obj(bones));
			cc_pose::m::poses::apply_pose_rig(&mut rig, Some(&pose_bones));
			cc_pose::m::poses::apply_hips_offset_rig(&mut rig, pose.get("rootY").and_then(Value::as_f64).unwrap_or(0.0));
		}
	}
	let mut contact = motion_ik::ContactCache::default();
	let mut hinge = motion_fingers::HingeCache::default();
	let ik = motion_ik::resolve_ik_rig_with(&mut rig, &mut contact, |rig, fk| {
		let mut tracks: Vec<motion_fingers::FingerTrack> = Vec::new();
		motion_fingers::resolve_fingers_rig(rig, &mut tracks, &mut hinge);
		for tr in tracks {
			if !fk.iter().any(|j| j.track == tr.joint.track) {
				fk.push(tr.joint);
			}
		}
		Value::Null
	});
	let tree = collisions::rig_tree(&rig);
	let Some(ik) = ik.filter(|_| collisions::supports_collision_cleanup(&tree)) else {
		return fail("TARGET_NOT_READY", "Complete supported target IK and collision bones are required.");
	};
	let mut clip = motion_ik::ClipPositions::default();
	// poseMemberAtFrame at the playhead: the take's frame, then the layer
	if let Some(take) = take {
		play_take_frame(&mut rig, take, take.motion_frame(playhead));
	}
	if !layer.keys.is_empty() {
		motion_ik::ik_evaluate(&mut rig, &ik.chains, layer, playhead, &ik.fk_joints, if take.is_some() { BLEND } else { 0.0 }, false, &mut clip);
	}
	motion_ik::update_matrix_world(&mut rig, 0);
	let rest = bones_of(&rig).into_iter().map(|i| (i, rig.nodes[i].position, rig.nodes[i].quaternion, rig.nodes[i].scale)).collect();
	let surface = SurfaceSampler::new(&rig);
	let radii = collisions::radii_value(&ik.contact_radii);
	Ok(Evaluator { rig, ik, clip: motion_ik::ClipPositions::default(), rest, surface, radii })
}

impl Evaluator {
	/// poseFrame: back to the rest pose, the take's frame, the IK layer.
	fn pose_frame(&mut self, take: Option<&Take>, layer: &IkState, frame: f64) {
		for &(i, p, q, s) in &self.rest {
			let n = &mut self.rig.nodes[i];
			n.position = p;
			n.quaternion = q;
			n.scale = s;
		}
		motion_ik::update_matrix_world(&mut self.rig, 0);
		if let Some(take) = take {
			play_take_frame(&mut self.rig, take, take.motion_frame(frame));
		}
		motion_ik::ik_evaluate(&mut self.rig, &self.ik.chains, layer, frame, &self.ik.fk_joints, if take.is_some() { BLEND } else { 0.0 }, false, &mut self.clip);
		motion_ik::update_matrix_world(&mut self.rig, 0);
	}

	/// poseValues(rest): every bone's local place, turn and scale now.
	fn pose_values(&self) -> Vec<f64> {
		self.rest.iter().flat_map(|&(i, ..)| {
			let n = &self.rig.nodes[i];
			[n.position[0], n.position[1], n.position[2], n.quaternion[0], n.quaternion[1], n.quaternion[2], n.quaternion[3], n.scale[0], n.scale[1], n.scale[2]]
		})
		.collect()
	}

	/// readSample: the sites, toes, knee angles, ground under each site, hips, centre of mass and segments.
	fn read_sample(&mut self, ground: &Ground) -> Sample {
		let support = self.surface.sample(&self.rig);
		let toes = [("leftFoot", "mixamorigLeftToeBase"), ("rightFoot", "mixamorigRightToeBase")].iter().map(|(k, b)| (*k, find_bone(&self.rig, b).map_or([f64::NAN; 3], |i| world_pos(&self.rig.world[i])))).collect();
		let knee = |track: &str| -> f64 {
			let Some(chain) = self.ik.chains.iter().find(|c| c.track == track) else { return f64::NAN };
			let [a, b, c] = chain.bones.map(|i| world_pos(&self.rig.world[i]));
			angle_to(t::sub(a, b), t::sub(c, b)) * 180.0 / math::PI
		};
		let knees = [knee("leftFoot"), knee("rightFoot")];
		let ground_rows = support.iter().map(|(k, p)| (*k, ground.at(p.point[0], p.point[2], p.position[1] + 0.001))).collect();
		let root = self.ik.fk_joints.iter().find(|j| j.track == "hips").map_or([f64::NAN; 3], |j| world_pos(&self.rig.world[j.bone]));
		Sample { support, toes, knees, ground: ground_rows, root, com: compute_center_of_mass(&self.rig), dynamics: dynamics(&self.rig) }
	}
}

/// One other cast member staged for the check.
struct Member {
	character: Value,
	take: Option<Take>,
	layer: IkState,
	evaluator: Option<Evaluator>,
}

/// One pass over the range (`samples`).
struct Pass {
	rows: Vec<Sample>,
	poses: Vec<Vec<f64>>,
	collisions: Vec<usize>,
	intervals: Intervals,
	metrics: Metrics,
	support: SupportDiagnostics,
}

struct Check<'a> {
	evaluator: Evaluator,
	take: &'a Take,
	character: &'a Value,
	character_id: &'a str,
	cast: Vec<Member>,
	objects: &'a [Value],
	floor_y: f64,
	floor_model: &'a str,
	frame_count: f64,
	tracks: Vec<(String, Track)>,
	start: usize,
	end: usize,
	protected: Vec<f64>,
	tilted: Vec<String>,
}

fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) | Some(Value::Bool(false)) => false,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		_ => true,
	}
}
fn id_of(v: &Value) -> &str {
	v.get("id").and_then(Value::as_str).unwrap_or("")
}

impl Check<'_> {
	/// blockersAt: the other cast posed at `frame`, then collisionBlockers over them and the objects as drawn.
	fn blockers_at(&mut self, frame: f64, objects: &[Value]) -> Vec<collisions::Blocker> {
		let mut rigs = Vec::new();
		for member in &mut self.cast {
			let Some(ev) = &mut member.evaluator else { continue };
			ev.pose_frame(member.take.as_ref(), &member.layer, frame);
			rigs.push((id_of(&member.character).to_string(), collisions::rig_tree(&ev.rig), ev.radii.clone()));
		}
		let cast: Vec<Value> = self.cast.iter().map(|m| m.character.clone()).collect();
		collisions::collision_blockers(&rigs, self.character_id, &cast, objects)
	}

	/// samples(layer): one pass; `collide` false leaves out the collision test (the bare take's pass), `shown` collects
	/// the places of the objects drawn at each frame.
	fn samples(&mut self, layer: &IkState, mut shown: Option<&mut Vec<Vec<(String, V3)>>>, collide: bool) -> Pass {
		let (mut rows, mut poses, mut collisions_found) = (Vec::new(), Vec::new(), Vec::new());
		let cast_rows: Vec<Value> = self.cast.iter().map(|m| m.character.clone()).collect();
		for frame in self.start..self.end {
			let frame = frame as f64;
			self.evaluator.pose_frame(Some(self.take), layer, frame);
			let objects = cc_view::furniture::plan_board::objects_at(self.objects, frame, self.frame_count, &Tracks(&self.tracks));
			for o in &objects {
				if o.get("hidden") != Some(&Value::Bool(true)) && (truthy(o.get("rotX")) || truthy(o.get("rotZ"))) && !self.tilted.iter().any(|x| x == id_of(o)) {
					self.tilted.push(id_of(o).to_string());
				}
			}
			let shapes = if collide { Some(self.blockers_at(frame, &objects)) } else { None };
			let ground = Ground::new(&objects, self.floor_y, &cast_rows);
			rows.push(self.evaluator.read_sample(&ground));
			poses.push(self.evaluator.pose_values());
			if let Some(shapes) = shapes {
				let tree = collisions::rig_tree(&self.evaluator.rig);
				let capsules = collisions::collision_capsules(&tree, &self.evaluator.radii);
				collisions_found.push(collisions::penetrations(capsules.as_ref(), &shapes).len());
			}
			if let Some(shown) = shown.as_deref_mut() {
				let at = |o: &Value, k: &str| o.get(k).filter(|v| !v.is_null()).map_or(0.0, |v| v.as_f64().unwrap_or(f64::NAN));
				shown.push(objects.iter().filter(|o| o.get("hidden") != Some(&Value::Bool(true))).map(|o| (id_of(o).to_string(), [at(o, "x"), at(o, "y"), at(o, "z")])).collect());
			}
		}
		let intervals = support_intervals(&rows, FPS, &[], self.floor_y, None);
		let metrics = physics_metrics(&rows, &intervals, FPS, self.floor_y);
		let support = support_diagnostics(&rows, FPS, self.floor_y);
		Pass { rows, poses, collisions: collisions_found, intervals, metrics, support }
	}

	/// judge(before, after): status, limitations and the receipt's metrics.
	fn judge(&self, before: &Pass, after: &Pass) -> Value {
		let m = &after.metrics;
		let continuity_regressed = m.knee_step > jmax(before.metrics.knee_step + 2.0, 12.0) || m.knee_acceleration > jmax(1e-6, before.metrics.knee_acceleration * 1.1) || m.root_acceleration > jmax(1e-6, before.metrics.root_acceleration * 1.1);
		let mut protected_pose_error: f64 = 0.0;
		for &frame in &self.protected {
			let f = frame - self.start as f64;
			if f < 0.0 || f >= before.poses.len() as f64 || f.fract() != 0.0 {
				continue;
			}
			let f = f as usize;
			for (a, b) in before.poses[f].iter().zip(&after.poses[f]) {
				protected_pose_error = jmax(protected_pose_error, (a - b).abs());
			}
		}
		let supported_collision_frames = after.collisions.iter().filter(|n| **n > 0).count();
		let elevated: Vec<usize> = after.rows.iter().enumerate().filter(|(_, r)| r.ground.iter().any(|(_, y)| *y != self.floor_y)).map(|(f, _)| self.start + f).collect();
		let unsupported_objects = self.objects.iter().filter(|o| truthy(o.get("attach")) || truthy(o.get("rotX")) || truthy(o.get("rotZ")) || self.tilted.iter().any(|x| x == id_of(o))).count();
		let missing_cast = self.cast.iter().filter(|m| m.evaluator.is_none() || m.character.get("layer").and_then(|l| l.get("waypoints")).and_then(Value::as_arr).is_some_and(|w| !w.is_empty())).count();
		let measured_support_frames = after.support.frames.iter().filter(|f| f.measured).count();
		let y = self.character.get("y").filter(|v| !v.is_null()).map_or(0.0, |v| v.as_f64().unwrap_or(f64::NAN));
		let flat = self.floor_model == "flat" && elevated.is_empty() && y.abs() < 1e-8;
		let contact_defects = m.penetration > PHYSICS_LIMITS.floor || m.slide > PHYSICS_LIMITS.slide || m.float > PHYSICS_LIMITS.float || after.support.unsupported_frames > 0;
		let coverage_complete = m.surface_measured && measured_support_frames == after.rows.len() && !after.intervals.spans.is_empty() && missing_cast == 0 && unsupported_objects == 0;
		let verified = coverage_complete && flat && !contact_defects && after.support.unresolved == 0 && supported_collision_frames == 0 && !continuity_regressed && protected_pose_error <= 1e-8;
		let mut limitations: Vec<Value> = BASE_LIMITATIONS.iter().map(|s| Value::str(*s)).collect();
		if !m.surface_measured || measured_support_frames != after.rows.len() {
			limitations.push(Value::str("skin-or-dynamics-coverage-unavailable"));
		}
		if after.intervals.spans.is_empty() {
			limitations.push(Value::str("no-reliable-inferred-contact-spans"));
		}
		if !flat {
			limitations.push(Value::str("elevated-moving-or-nonflat-support-unsupported"));
		}
		if missing_cast > 0 {
			limitations.push(Value::str("other-cast-evaluation-incomplete"));
		}
		if unsupported_objects > 0 {
			limitations.push(Value::str("attached-or-tilted-object-proxies-unsupported"));
		}
		Value::obj(vec![
			("verified", Value::Bool(verified)),
			("limitations", Value::Arr(limitations)),
			("evaluatedFrames", Value::Num(after.rows.len() as f64)),
			("surfaceMeasured", Value::Bool(m.surface_measured)),
			("maxFloorPenetrationM", Value::Num(m.penetration)),
			("maxContactSlipM", Value::Num(m.slide)),
			("maxContactFloatM", Value::Num(m.float)),
			("unsupportedFrames", Value::Num(after.support.unsupported_frames as f64)),
			("supportedCollisionFrames", Value::Num(supported_collision_frames as f64)),
			("continuityRegressed", Value::Bool(continuity_regressed)),
		])
	}

	/// frameJumps(rows, shown): the one-frame jumps of the hips (at the character's scale) and of the objects drawn,
	/// the largest first, an object under one with a row left out, at most 3 objects.
	fn frame_jumps(&self, rows: &[Sample], shown: &[Vec<(String, V3)>]) -> (Vec<Value>, usize) {
		use cc_told::lowvis::jumps;
		let ff = rows.len() as i64;
		let start = self.start as f64;
		let mm = |v: f64| math::round(v * 1000.0) / 1000.0;
		let num = |v: &cc_motion::js::JsVal, k: &str| match v.get(k) {
			cc_motion::js::JsVal::Num(n) => *n,
			_ => f64::NAN,
		};
		let row = |id: &str, g: &cc_motion::js::JsVal| -> Value {
			let steps = match g.get("steps") {
				cc_motion::js::JsVal::Arr(a) => a.iter().map(|x| Value::Num(mm(if let cc_motion::js::JsVal::Num(n) = x { *n } else { f64::NAN }))).collect(),
				cc_motion::js::JsVal::Typed(_, a) => a.iter().map(|x| Value::Num(mm(*x))).collect(),
				_ => Vec::new(),
			};
			Value::obj(vec![
				("id", Value::str(id)),
				("frame", Value::Num(start + num(g, "f"))),
				("sizeM", Value::Num(mm(num(g, "size")))),
				("stepsM", Value::Arr(steps)),
				("frames", Value::Num(num(g, "frames"))),
				("firstFrame", Value::Num(start + num(g, "first"))),
				("lastFrame", Value::Num(start + num(g, "last"))),
			])
		};
		let scale = self.character.get("scale").filter(|v| !v.is_null()).map_or(1.0, |v| v.as_f64().unwrap_or(f64::NAN));
		let body = {
			let mut tracks = [jumps::Track { part: cc_motion::js::JsVal::Undef, id: cc_motion::js::JsVal::Undef, at: Box::new(|f: i64| rows[f as usize].root), runs: None }];
			jumps::group(&mut tracks, ff, jumps::JUMP * scale, &mut |_, _| true)
		};
		let mut ids: Vec<&str> = Vec::new();
		for m in shown {
			for (id, _) in m {
				if !ids.contains(&id.as_str()) {
					ids.push(id);
				}
			}
		}
		let mut found: Vec<(&str, cc_motion::js::JsVal)> = Vec::new();
		for id in ids {
			let mut runs: Vec<(i64, i64)> = Vec::new();
			for (f, m) in shown.iter().enumerate() {
				if !m.iter().any(|(k, _)| k == id) {
					continue;
				}
				match runs.last_mut() {
					Some(last) if last.1 == f as i64 => last.1 = f as i64 + 1,
					_ => runs.push((f as i64, f as i64 + 1)),
				}
			}
			let at = move |f: i64| shown[f as usize].iter().find(|(k, _)| k == id).map_or([f64::NAN; 3], |(_, p)| *p);
			let mut tracks = [jumps::Track { part: cc_motion::js::JsVal::Undef, id: cc_motion::js::JsVal::Undef, at: Box::new(at), runs: Some(runs) }];
			if let Some(g) = jumps::group(&mut tracks, ff, jumps::JUMP, &mut |_, _| true) {
				found.push((id, g));
			}
		}
		let parent = |id: &str| -> Option<String> { self.objects.iter().find(|o| id_of(o) == id).and_then(|o| o.get("parent")).and_then(Value::as_str).map(str::to_string) };
		let under = |id: &str| -> bool {
			let mut p = parent(id);
			let mut n = 0;
			while let Some(pid) = p {
				if n >= 64 {
					break;
				}
				if found.iter().any(|(k, _)| *k == pid) {
					return true;
				}
				p = parent(&pid);
				n += 1;
			}
			false
		};
		let mut top: Vec<&(&str, cc_motion::js::JsVal)> = found.iter().filter(|(id, _)| !under(id)).collect();
		top.sort_by(|x, y| num(&y.1, "size").partial_cmp(&num(&x.1, "size")).unwrap_or(std::cmp::Ordering::Equal));
		let mut out: Vec<Value> = Vec::new();
		if let Some(g) = &body {
			out.push(row(self.character_id, g));
		}
		out.extend(top.iter().take(3).map(|(id, g)| row(id, g)));
		(out, top.len().saturating_sub(3))
	}
}

/// installedObjectTracks: the object tracks of every installed take v3 (the target's last), a later take's track of an
/// id replacing an earlier one's in its place.
fn installed_object_tracks(cast: &[(String, Option<Take>)], target_id: &str, target: &Take) -> Vec<(String, Track)> {
	let mut takes: Vec<(String, Option<&Take>)> = cast.iter().map(|(id, t)| (id.clone(), t.as_ref())).collect();
	match takes.iter_mut().find(|(id, _)| id == target_id) {
		Some(slot) => slot.1 = Some(target),
		None => takes.push((target_id.to_string(), Some(target))),
	}
	let mut tracks: Vec<(String, Track)> = Vec::new();
	for (_, take) in takes {
		let Some(take) = take.filter(|t| t.schema == "cozyclay.take.v3") else { continue };
		for (id, track) in &take.objects {
			match tracks.iter_mut().find(|(k, _)| k == id) {
				Some(slot) => slot.1 = track.clone(),
				None => tracks.push((id.clone(), track.clone())),
			}
		}
	}
	tracks
}

/// `verifyInstalledTake`: the receipt verification of the target's installed take over the range (default and upper
/// bound: the whole take), tagged with the character id; `params` as `measure.verifyTake` takes them.
pub fn verify_installed_take(params: &Value) -> Result<Value, Refusal> {
	let character_id = params.get("characterId").and_then(Value::as_str).unwrap_or("");
	let cast_in = params.get("cast").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	let target = cast_in.iter().find(|m| m.get("character").map(id_of) == Some(character_id));
	let take = target.and_then(|m| m.get("motion")).and_then(Take::of).filter(|t| t.frames != 0.0 && !t.frames.is_nan());
	let Some(take) = take else { return fail("TARGET_NOT_READY", "The character has no installed take.") };
	let character = target.and_then(|m| m.get("character")).cloned().unwrap_or(Value::Null);
	let revision = params.get("physicsRevision").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let floor_y = params.get("floor").and_then(|f| f.get("y")).and_then(Value::as_f64).unwrap_or(f64::NAN);
	if !(revision.fract() == 0.0 && revision.abs() <= 9007199254740991.0) || revision < 0.0 || !floor_y.is_finite() {
		return fail("TARGET_NOT_READY", "Authoritative physics revision and floor are required.");
	}
	let floor_model = params.get("floor").and_then(|f| f.get("model")).and_then(Value::as_str).unwrap_or("");
	let range = params.get("range").filter(|r| !r.is_null());
	let start_frame = range.and_then(|r| r.get("startFrame")).filter(|v| !v.is_null()).map_or(0.0, |v| v.as_f64().unwrap_or(f64::NAN));
	let end_frame = jmin(range.and_then(|r| r.get("endFrameExclusive")).filter(|v| !v.is_null()).map_or(take.frames, |v| v.as_f64().unwrap_or(f64::NAN)), take.frames);
	if !(start_frame < end_frame) {
		return fail("INVALID_RANGE", "The range lies outside the installed take.");
	}
	let playhead = params.get("playhead").and_then(Value::as_f64).unwrap_or(0.0);
	let look = params.get("look").and_then(Value::as_str).unwrap_or("block");
	let objects = params.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let frame_count = params.get("frameCount").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let target_layer = layer_of(target.and_then(|m| m.get("ik")));
	let evaluator = isolated_rig(&character, Some(&take), &target_layer, playhead, look)?;
	// stageCast: the other visible rig characters, each with its own evaluator where its rig supports the check
	let mut cast = Vec::new();
	let mut takes: Vec<(String, Option<Take>)> = Vec::new();
	for member in &cast_in {
		let row = member.get("character").cloned().unwrap_or(Value::Null);
		let member_take = member.get("motion").and_then(Take::of);
		takes.push((id_of(&row).to_string(), member_take.clone()));
		if id_of(&row) == character_id || row.get("hidden") == Some(&Value::Bool(true)) || row.get("model").and_then(Value::as_str) == Some("proxy-figure") {
			continue;
		}
		let layer = layer_of(member.get("ik"));
		let has_rig = row.get("model").and_then(Value::as_str).is_some_and(|m| cc_view::scene::rig_model::rig_data(m).is_some());
		let evaluator = if has_rig { Some(isolated_rig(&row, member_take.as_ref(), &layer, playhead, look)?) } else { None };
		cast.push(Member { character: row, take: member_take, layer, evaluator });
	}
	let tracks = installed_object_tracks(&takes, character_id, &take);
	let start = jmax(0.0, start_frame) as usize;
	let end = end_frame as usize;
	let protected = params.get("protectedFrames").and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
	let mut check = Check { evaluator, take: &take, character: &character, character_id, cast, objects, floor_y, floor_model, frame_count, tracks, start, end, protected, tilted: Vec::new() };
	let before = check.samples(&motion_ik::create_ik_state(), None, false);
	let mut shown = Vec::new();
	let after = check.samples(&target_layer, Some(&mut shown), true);
	let j = check.judge(&before, &after);
	let (jumps, left_out) = check.frame_jumps(&after.rows, &shown);
	let field = |k: &str| j.get(k).cloned().unwrap_or(Value::Null);
	let mut out = vec![
		("characterId", Value::str(character_id)),
		("id", params.get("id").cloned().unwrap_or(Value::Null)),
		("status", Value::str(if j.get("verified") == Some(&Value::Bool(true)) { "verified" } else { "unverified" })),
		("profile", Value::str(PROFILE)),
		("range", Value::obj(vec![("startFrame", Value::Num(start_frame)), ("endFrameExclusive", Value::Num(end_frame))])),
		("evaluatedFrames", field("evaluatedFrames")),
		("physicsRevision", Value::Num(revision)),
		("limitations", field("limitations")),
		("surfaceMeasured", field("surfaceMeasured")),
		("maxFloorPenetrationM", field("maxFloorPenetrationM")),
		("maxContactSlipM", field("maxContactSlipM")),
		("maxContactFloatM", field("maxContactFloatM")),
		("unsupportedFrames", field("unsupportedFrames")),
		("supportedCollisionFrames", field("supportedCollisionFrames")),
		("continuityRegressed", field("continuityRegressed")),
		("semanticStatus", Value::str("unavailable")),
	];
	if !jumps.is_empty() {
		out.push(("frameJumps", Value::Arr(jumps)));
	}
	if left_out > 0 {
		out.push(("frameJumpsLeftOut", Value::Num(left_out as f64)));
	}
	Ok(Value::obj(out))
}

/// One request of this module: `measure.verifyTake`. A refusal answers `{ refused: { code, message } }`.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"measure.verifyTake" => {
			let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| verify_installed_take(params)));
			match run {
				Ok(Ok(v)) => Ok(v),
				Ok(Err(r)) => Ok(Value::obj(vec![("refused", Value::obj(vec![("code", Value::str(r.code)), ("message", Value::str(r.message))]))])),
				Err(_) => Err("the motion check failed inside the kernel".to_string()),
			}
		}
		other => Err(format!("\"{other}\" is not a physics method")),
	}
}

#[cfg(test)]
mod tests;
