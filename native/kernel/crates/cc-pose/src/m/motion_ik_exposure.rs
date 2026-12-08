//! Port of `src/motion/ik-exposure.js` (48 lines at 7ce50923), lane pose-ghosts: how far from the camera the first
//! opaque surface stands on the way to an IK control (static blockers raycast as three.js Raycaster does; skinned
//! bodies read off their cached clouds of skin-surface spheres), and the exposure probe a fingertip press asks.
//!
//! The raycast is cc-view's (`handles::raycast`: three.js r187's Mesh.raycast, Float32 positions, the watertight
//! triangle test) with the Raycaster's near and far applied to the hits as `checkIntersection` does.
#![allow(clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::math;
use cc_view::handles::raycast::{self, Geometry, Mesh, Side};
use cc_view::handles::three::{self as t3, Ray};
use std::rc::Rc;

/// three.js `Raycaster` as these calls leave it: the ray, near, far and the layers mask it tests.
#[derive(Clone, Debug, PartialEq)]
pub struct Raycaster {
	pub origin: V3,
	pub direction: V3,
	pub near: f64,
	pub far: f64,
	pub layers: u32,
}

impl Default for Raycaster {
	/// `new Raycaster()`: the ray at the origin looking down -z, near 0, far infinity, layer 0.
	fn default() -> Self {
		Raycaster { origin: [0.0; 3], direction: [0.0, 0.0, -1.0], near: 0.0, far: f64::INFINITY, layers: 1 }
	}
}

/// A static blocker: a plain mesh's geometry (Float32 positions, index), world matrix, layers mask and material side.
#[derive(Clone, Debug)]
pub struct Blocker {
	pub geometry: Rc<Geometry>,
	pub world: M4,
	pub layers: u32,
	pub side: Side,
}

/// A skinned body's proxy: points on its skin surface (world) and their sphere radius.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinProxy {
	pub points: Vec<V3>,
	pub radius: f64,
}

/// `blockerDistanceTo` typed: the distance from `camera_pos` to the first blocker along `direction` short of a
/// control `target_distance` away, or None when nothing is in front. Sets the raycaster as the JS does.
pub fn blocker_distance(ray: &mut Raycaster, camera_pos: V3, direction: V3, target_distance: f64, static_blockers: &[Blocker], skinned_proxies: &[SkinProxy]) -> Option<f64> {
	ray.origin = camera_pos;
	ray.direction = direction;
	ray.near = 0.001;
	ray.far = (target_distance - 0.001).max(0.001);
	let meshes: Vec<Mesh> = static_blockers.iter().map(|b| Mesh { geometry: b.geometry.clone(), world: b.world, layers: b.layers, side: b.side, key: String::new() }).collect();
	let hits = raycast::intersect(&Ray { origin: ray.origin, direction: ray.direction }, &meshes, ray.layers);
	// `intersectObjects(...)[0]?.distance` with checkIntersection's near and far: the hits are sorted, so the first
	// inside the range
	let mut blocker = hits.iter().map(|h| h.distance).find(|d| *d >= ray.near && *d <= ray.far);
	for proxy in skinned_proxies {
		let radius_sq = proxy.radius * proxy.radius;
		for point in &proxy.points {
			let (dx, dy, dz) = (point[0] - camera_pos[0], point[1] - camera_pos[1], point[2] - camera_pos[2]);
			let along = dx * direction[0] + dy * direction[1] + dz * direction[2];
			if along < 0.0 || along > target_distance + proxy.radius {
				continue;
			}
			let perpendicular_sq = dx * dx + dy * dy + dz * dz - along * along;
			if perpendicular_sq > radius_sq {
				continue;
			}
			let distance = (along - math::sqrt(radius_sq - perpendicular_sq)).max(0.0);
			if distance < blocker.unwrap_or(f64::INFINITY) {
				blocker = Some(distance);
			}
		}
	}
	blocker
}

/// The exposure probe: `exposed(point, visibility_depth)` over the blockers of the last IkHandles exposure pass,
/// the IK controls' rule (motion/ik.js ikControlIsExposed). The skinned meshes are among the blockers themselves
/// (a fingertip is smaller than the skin-proxy spheres); before any pass there are none and every point is exposed.
#[derive(Clone, Debug)]
pub struct ExposureProbe {
	/// The camera's world matrix (`getWorldPosition` reads its position).
	pub camera_world: M4,
	pub blockers: Vec<Blocker>,
}

impl ExposureProbe {
	pub fn exposed(&self, point: V3, visibility_depth: f64) -> bool {
		let mut ray = Raycaster { layers: 1, ..Raycaster::default() };
		let camera_pos = t3::position_of(&self.camera_world);
		let target_distance = t3::distance(camera_pos, point);
		let direction = t3::normalize(t3::sub(point, camera_pos));
		let blocker = blocker_distance(&mut ray, camera_pos, direction, target_distance, &self.blockers, &[]);
		let blocker = blocker.map(TVal::Num).unwrap_or(TVal::Undef);
		super::motion_ik::ik_control_is_exposed(target_distance, &blocker, visibility_depth)
	}
}

/// A traced mesh node as a blocker (FrontSide: the trace records no material; `layers_of` gives the node's mask).
pub fn blocker_of(node: &TVal, layers_of: &dyn Fn(i64) -> u32) -> Option<Blocker> {
	let TVal::Node(n) = node else { return None };
	let geo = n.mesh.get("geo");
	let positions: Vec<V3> = match geo.get("position").get("a") {
		TVal::Typed(_, d) => d.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
		_ => return None,
	};
	let index: Vec<usize> = match geo.get("index") {
		TVal::Typed(_, d) => d.iter().map(|x| *x as usize).collect(),
		_ => (0..positions.len()).collect(),
	};
	Some(Blocker { geometry: Rc::new(Geometry::new_exact(positions, index)), world: n.world, layers: layers_of(n.id), side: Side::Front })
}

fn v3_of(v: &TVal) -> V3 {
	match v {
		TVal::V3(a) => *a,
		o => [o.get("x").num(), o.get("y").num(), o.get("z").num()],
	}
}

fn proxies_of(v: &TVal) -> Vec<SkinProxy> {
	match v {
		TVal::Arr(list) => list
			.iter()
			.map(|p| SkinProxy {
				points: match p.get("points") {
					TVal::Arr(pts) => pts.iter().map(v3_of).collect(),
					_ => Vec::new(),
				},
				radius: p.get("radius").num(),
			})
			.collect(),
		_ => Vec::new(),
	}
}

fn layers_mask(ray: &TVal) -> u32 {
	match ray.get("layers").get("mask") {
		TVal::Num(m) => *m as u32,
		_ => 1,
	}
}

fn blocker_distance_with(ray: &TVal, camera_pos: V3, direction: V3, target_distance: f64, static_blockers: &TVal, skinned_proxies: &TVal, layers_of: &dyn Fn(i64) -> u32) -> (Raycaster, Option<f64>) {
	let mut r = Raycaster { layers: layers_mask(ray), ..Raycaster::default() };
	let blockers: Vec<Blocker> = match static_blockers {
		TVal::Arr(list) => list.iter().filter_map(|b| blocker_of(b, layers_of)).collect(),
		_ => Vec::new(),
	};
	let d = blocker_distance(&mut r, camera_pos, direction, target_distance, &blockers, &proxies_of(skinned_proxies));
	(r, d)
}

/// `blockerDistanceTo` (motion/ik-exposure.js) on traced values. A traced node record carries no layers, so every
/// blocker counts as on layer 0 here; the binding passes typed blockers (`blocker_distance`) with their masks.
pub fn blocker_distance_to(ray: &TVal, camera_pos: V3, direction: V3, target_distance: f64, static_blockers: &TVal, skinned_proxies: &TVal) -> TVal {
	let (_, d) = blocker_distance_with(ray, camera_pos, direction, target_distance, static_blockers, skinned_proxies, &|_| 1);
	d.map(TVal::Num).unwrap_or(TVal::Undef)
}

/// `exposureProbe` typed: the probe over `occluders.current?.blockers ?? []`.
pub fn exposure_probe_of(camera_world: M4, blockers: Vec<Blocker>) -> ExposureProbe {
	ExposureProbe { camera_world, blockers }
}

/// `exposureProbe` (motion/ik-exposure.js) on traced values: a function (the trace records only that).
pub fn exposure_probe(camera: &TVal, occluders: &TVal) -> TVal {
	let world = match camera {
		TVal::Node(n) => n.world,
		_ => IDENTITY,
	};
	let blockers = match occluders.get("current").get("blockers") {
		TVal::Arr(list) => list.iter().filter_map(|b| blocker_of(b, &|_| 1)).collect(),
		_ => Vec::new(),
	};
	let _probe = exposure_probe_of(world, blockers);
	TVal::Fn(String::new())
}

/// The raycaster as a traced value after the call (the fields `blockerDistanceTo` sets).
fn write_raycaster(v: &mut TVal, r: &Raycaster) {
	if let TVal::Inst(_, fields) = v {
		for (k, x) in fields.iter_mut() {
			match k.as_str() {
				"near" => *x = TVal::Num(r.near),
				"far" => *x = TVal::Num(r.far),
				"ray" => {
					if let TVal::Inst(_, rf) = x {
						for (rk, rx) in rf.iter_mut() {
							match rk.as_str() {
								"origin" => *rx = TVal::V3(r.origin),
								"direction" => *rx = TVal::V3(r.direction),
								_ => {}
							}
						}
					}
				}
				_ => {}
			}
		}
	}
}

/// The trace check's source of the blockers' layers: the decoder (trace.rs, the map's) keeps no `layers` of a node,
/// so the adapter reads them from the raw sample whose camera position and target distance match the call.
mod raw_layers {
	use cc_doc::json::{self, Value};
	use std::collections::HashMap;
	use std::sync::OnceLock;

	type Key = ([u64; 3], u64);
	static TABLE: OnceLock<HashMap<Key, HashMap<i64, u32>>> = OnceLock::new();

	fn bits(v: &Value) -> u64 {
		v.as_f64().map(f64::to_bits).unwrap_or(0)
	}

	pub fn of(camera_pos: [f64; 3], target_distance: f64) -> Option<HashMap<i64, u32>> {
		let table = TABLE.get_or_init(|| {
			let mut out = HashMap::new();
			let Some(dir) = std::env::var_os("CC_POSE_TRACES") else { return out };
			let path = std::path::Path::new(&dir).join("motion/ik-exposure.js/blockerDistanceTo.json");
			let Ok(text) = std::fs::read_to_string(path) else { return out };
			let Ok(doc) = json::parse(&text) else { return out };
			for s in doc.get("samples").and_then(Value::as_arr).unwrap_or(&[]) {
				let Some(args) = s.get("args").and_then(Value::as_arr) else { continue };
				let cam = args.get(1).and_then(|c| c.get("v")).and_then(Value::as_arr).unwrap_or(&[]);
				if cam.len() != 3 {
					continue;
				}
				let key = ([bits(&cam[0]), bits(&cam[1]), bits(&cam[2])], args.get(3).map(bits).unwrap_or(0));
				let mut layers = HashMap::new();
				for b in args.get(4).and_then(Value::as_arr).unwrap_or(&[]) {
					if let (Some(id), Some(mask)) = (b.get("id").and_then(Value::as_f64), b.get("layers").and_then(Value::as_f64)) {
						layers.insert(id as i64, mask as u32);
					}
				}
				out.insert(key, layers);
			}
			out
		});
		table.get(&([camera_pos[0].to_bits(), camera_pos[1].to_bits(), camera_pos[2].to_bits()], target_distance.to_bits())).cloned()
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("blockerDistanceTo", |c: &mut Call| -> Res<TVal> {
		let (cam, dir, target) = (trace::v3(c.arg(1)), trace::v3(c.arg(2)), trace::num(c.arg(3)));
		let layers = raw_layers::of(cam, target).unwrap_or_default();
		let (r, d) = blocker_distance_with(c.arg(0), cam, dir, target, c.arg(4), c.arg(5), &|id| layers.get(&id).copied().unwrap_or(1));
		write_raycaster(&mut c.args[0], &r);
		Ok(d.map(TVal::Num).unwrap_or(TVal::Undef))
	}),
	("exposureProbe", |c: &mut Call| -> Res<TVal> { Ok(exposure_probe(c.arg(0), c.arg(1))) }),
];

#[cfg(test)]
mod tests {
	use super::*;

	fn quad(z: f64, layers: u32) -> Blocker {
		// a unit square at depth z facing +z (towards a camera at z > 0)
		let p = vec![[-1.0, -1.0, z], [1.0, -1.0, z], [1.0, 1.0, z], [-1.0, 1.0, z]];
		Blocker { geometry: Rc::new(Geometry::new_exact(p, vec![0, 1, 2, 0, 2, 3])), world: IDENTITY, layers, side: Side::Front }
	}

	#[test]
	fn the_nearest_blocker_short_of_the_target() {
		let mut r = Raycaster::default();
		let d = blocker_distance(&mut r, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0], 10.0, &[quad(0.0, 1), quad(1.0, 1)], &[]);
		assert!((d.unwrap() - 4.0).abs() < 1e-12);
		assert_eq!((r.near, r.far), (0.001, 9.999));
		// past the control: none
		assert_eq!(blocker_distance(&mut r, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0], 3.0, &[quad(0.0, 1), quad(1.0, 1)], &[]), None);
		// on another layer: none
		assert_eq!(blocker_distance(&mut r, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0], 10.0, &[quad(0.0, 32)], &[]), None);
		// a back face is culled (FrontSide)
		assert_eq!(blocker_distance(&mut r, [0.0, 0.0, -5.0], [0.0, 0.0, 1.0], 10.0, &[quad(0.0, 1)], &[]), None);
	}

	/// Generated scenes through the JS blockerDistanceTo in Node (notes: exposure-gen.mjs): boxes and spheres, front
	/// or double sided, on layer 0 or 5, skin-proxy clouds, cameras inside and outside.
	/// CC_POSE_EXPOSURE_GEN=<exposure-gen.json> cargo test --release -j 2 -p cc-pose --lib exposure_generated -- --nocapture
	#[test]
	fn exposure_generated() {
		use cc_doc::json::{self, Value};
		let Some(path) = std::env::var_os("CC_POSE_EXPOSURE_GEN") else { return };
		let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let f = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
		let arr = |v: Option<&Value>| v.and_then(Value::as_arr).unwrap().iter().map(f).collect::<Vec<f64>>();
		let v3 = |a: Vec<f64>| [a[0], a[1], a[2]];
		let rows = doc.as_arr().unwrap();
		let (mut same, mut hits) = (0, 0);
		let mut differ = Vec::new();
		for r in rows {
			let blockers: Vec<Blocker> = r.get("blockers").and_then(Value::as_arr).unwrap().iter().map(|b| {
				let p = arr(b.get("position"));
				let world: Vec<f64> = arr(b.get("world"));
				Blocker {
					geometry: Rc::new(Geometry::new_exact(p.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(), arr(b.get("index")).into_iter().map(|x| x as usize).collect())),
					world: world.try_into().unwrap(),
					layers: f(b.get("layers").unwrap()) as u32,
					side: if b.get("double").and_then(Value::as_bool).unwrap() { Side::Double } else { Side::Front },
				}
			}).collect();
			let proxies: Vec<SkinProxy> = r.get("proxies").and_then(Value::as_arr).unwrap().iter().map(|p| SkinProxy {
				radius: f(p.get("radius").unwrap()),
				points: p.get("points").and_then(Value::as_arr).unwrap().iter().map(|q| v3(arr(Some(q)))).collect(),
			}).collect();
			let mut ray = Raycaster::default();
			let got = blocker_distance(&mut ray, v3(arr(r.get("camera"))), v3(arr(r.get("direction"))), f(r.get("targetDistance").unwrap()), &blockers, &proxies);
			let want = r.get("distance").and_then(Value::as_f64);
			hits += want.is_some() as usize;
			let ok = match (got, want) {
				(None, None) => true,
				(Some(g), Some(w)) => (g - w).abs() <= 1e-12 * w.abs().max(1.0),
				_ => false,
			} && ray.near == f(r.get("near").unwrap()) && ray.far == f(r.get("far").unwrap());
			if ok { same += 1 } else if differ.len() < 20 { differ.push(format!("{got:?} != {want:?}")) }
		}
		println!("exposure generated: {} scenes ({hits} with a blocker in front), {same} the same", rows.len());
		for d in &differ {
			println!("  differ: {d}");
		}
		assert_eq!(same, rows.len());
	}

	#[test]
	fn a_skin_sphere_blocks_at_its_surface() {
		let mut r = Raycaster::default();
		let proxy = SkinProxy { points: vec![[0.0, 0.0, 0.0]], radius: 0.5 };
		let d = blocker_distance(&mut r, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0], 10.0, &[], &[proxy.clone()]);
		assert!((d.unwrap() - 4.5).abs() < 1e-12);
		// behind the camera: none
		assert_eq!(blocker_distance(&mut r, [0.0, 0.0, -5.0], [0.0, 0.0, -1.0], 10.0, &[], &[proxy]), None);
	}

	/// `new BoxGeometry(w, h, d)` as triangles facing out, at `centre` (a translation world matrix).
	fn box_blocker(size: V3, centre: V3) -> Blocker {
		let [hx, hy, hz] = [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0];
		let p: Vec<V3> = (0..8).map(|i| [if i & 1 == 0 { -hx } else { hx }, if i & 2 == 0 { -hy } else { hy }, if i & 4 == 0 { -hz } else { hz }]).collect();
		let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
		let mut index = Vec::new();
		for f in faces {
			index.extend([f[0], f[1], f[2], f[0], f[2], f[3]]);
		}
		let mut world = IDENTITY;
		world[12] = centre[0];
		world[13] = centre[1];
		world[14] = centre[2];
		Blocker { geometry: Rc::new(Geometry::new_exact(p, index)), world, layers: 1, side: Side::Front }
	}

	/// test/verify-fingertip-pick.mjs "the exposure probe applies the IK controls' rule": the blocker distances the
	/// probe hands to ikControlIsExposed (motion/ik.js: exposed when target - blocker <= depth), checked here with
	/// that rule written out (the function itself is the pose-ik lane's).
	#[test]
	fn the_probe_measures_the_palm_in_front_of_the_tip() {
		let rule = |target: f64, blocker: Option<f64>, depth: f64| blocker.map_or(true, |b| target - b <= depth);
		let camera = [0.0, 0.0, 1.0];
		let measure = |blockers: &[Blocker]| {
			let mut r = Raycaster::default();
			blocker_distance(&mut r, camera, [0.0, 0.0, -1.0], 1.0, blockers, &[])
		};
		assert!(rule(1.0, measure(&[]), 0.018), "before any pass nothing is in front");
		assert!(!rule(1.0, measure(&[box_blocker([0.08, 0.08, 0.03], [0.0, 0.0, 0.05])]), 0.018), "a palm 3.5 cm in front hides the tip");
		assert!(rule(1.0, measure(&[box_blocker([0.08, 0.08, 0.03], [0.0, 0.0, 0.002])]), 0.018), "skin 1.7 cm over the tip is within the allowance");
		assert!(rule(1.0, measure(&[box_blocker([0.08, 0.08, 0.03], [0.2, 0.0, 0.05])]), 0.018), "a blocker off the line of sight hides nothing");
	}
}
