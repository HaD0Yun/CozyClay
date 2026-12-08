//! Port of `src/motion/collision-blockers.js` (290 lines at 7ce50923), lane pose-collide.
//!
//! External blockers in the static-blocker vocabulary detectPenetrations (fix-collisions.js) accepts: the other cast
//! members' body capsules and the scene objects as upright boxes, world space and already posed. Ids are namespaced
//! (`obj:<id>`, `char:<characterId>:<capsuleId>`) so a penetration label reads unambiguously.
#![allow(clippy::all)]
use crate::m::motion_fix_collisions::{collision_capsules, Blocker};
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = std::f64::consts::PI / 180.0;
const OBJECT_BLOCKER_PREFIX: &str = "obj:";
const CHARACTER_BLOCKER_PREFIX: &str = "char:";

/// `objectBlockerId`: `obj:<sceneObjectId>`.
pub fn object_blocker_id(scene_object_id: &str) -> String {
	format!("{OBJECT_BLOCKER_PREFIX}{scene_object_id}")
}

/// `characterBlockerId`: `char:<characterId>:<capsuleId>`.
pub fn character_blocker_id(character_id: &str, capsule_id: &str) -> TVal {
	TVal::Str(format!("{CHARACTER_BLOCKER_PREFIX}{character_id}:{capsule_id}"))
}

/// `blockerCharacterId`: the character id a `char:` blocker belongs to, or null (cut at the last colon).
pub fn blocker_character_id(blocker_id: &str) -> TVal {
	match blocker_character_id_of(blocker_id) {
		Some(s) => TVal::Str(s.to_string()),
		None => TVal::Null,
	}
}

/// `blockerCharacterId` typed.
pub fn blocker_character_id_of(blocker_id: &str) -> Option<&str> {
	let rest = blocker_id.strip_prefix(CHARACTER_BLOCKER_PREFIX)?;
	// lastIndexOf counts UTF-16 units; `cut > 0` only asks for a non-empty head, the same in bytes
	let cut = rest.rfind(':')?;
	(cut > 0).then(|| &rest[..cut])
}

fn finite(v: Option<&Value>) -> Option<f64> {
	match v {
		Some(Value::Num(n)) if n.is_finite() => Some(*n),
		_ => None,
	}
}

fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		_ => true,
	}
}

/// `resolveSize`: the object's world size through objectSize, falling back to the library entry of its renderer.
fn resolve_size(object: &Value, library: Option<&[Value]>) -> Option<[f64; 3]> {
	use cc_view::scene::js::object_size;
	if truthy(object.get("footprint")) && finite(object.get("height")).is_some() {
		return Some(object_size(object));
	}
	let renderer = object.get("renderer");
	let entry = library?.iter().find(|each| each.get("kind") == renderer || (each.get("kind").is_none() && renderer.is_none()))?;
	let mut merged = object.clone();
	let footprint = match object.get("footprint") {
		None | Some(Value::Null) => entry.get("footprint").cloned().unwrap_or(Value::Null),
		Some(f) => f.clone(),
	};
	merged.set("footprint", footprint);
	let height = match finite(object.get("height")) {
		Some(h) => Value::Num(h),
		None => entry.get("height").cloned().unwrap_or(Value::Null),
	};
	merged.set("height", height);
	Some(object_size(&merged))
}

/// What `sceneObjectBlockers` reads from its options.
#[derive(Default)]
pub struct SceneBlockerOptions<'a> {
	/// OBJECT_LIBRARY, for records with no footprint.
	pub library: Option<&'a [Value]>,
	/// Absolute timeline frame: travel paths are sampled at it (with `frame_count`).
	pub frame: Option<f64>,
	/// The take's frame count (objectTransformAt's take; cc-view samples a path at 24 fps).
	pub frame_count: Option<f64>,
	pub skip_ids: Option<Vec<String>>,
	pub characters: Vec<Value>,
}

/// `sceneObjectBlockers`: one upright box per scene object, world space (hidden, attached, sizeless and skipped
/// objects left out).
pub fn scene_object_blockers(scene_objects: &[Value], options: &SceneBlockerOptions) -> Vec<Blocker> {
	let mut out = Vec::new();
	for object in scene_objects {
		if !matches!(object, Value::Obj(_)) {
			continue;
		}
		let Some(id) = object.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) else { continue };
		if options.skip_ids.as_ref().is_some_and(|s| s.iter().any(|x| x == id)) {
			continue;
		}
		if cc_view::scene::scene_objects::is_effectively_hidden(object, scene_objects, &options.characters) {
			continue;
		}
		if truthy(object.get("attach")) {
			continue;
		}
		let Some(size) = resolve_size(object, options.library) else { continue };
		if !(size[0] > 0.0) || !(size[2] > 0.0) || !(size[1] > 0.0) {
			continue;
		}
		let num = |k: &str| match object.get(k) {
			None | Some(Value::Null) => 0.0,
			Some(Value::Num(n)) => *n,
			_ => f64::NAN,
		};
		let (mut x, mut y, mut z, mut rot) = (num("x"), num("y"), num("z"), num("rot"));
		if let Some(frame) = options.frame.filter(|f| f.is_finite()) {
			if truthy(object.get("path")) {
				let frame_count = math::round(options.frame_count.unwrap_or(1.0)).max(1.0);
				if let Some(at) = cc_view::scene::object_path::object_transform_at(object, frame, frame_count) {
					x = at.x;
					y = at.y;
					z = at.z;
					if let Some(r) = at.rot {
						rot = r;
					}
				}
			}
		}
		out.push(Blocker::Box { id: object_blocker_id(id), center: [x, y + size[1] / 2.0, z], half_extents: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0], yaw: rot * DEG });
	}
	out
}

/// `rigEntries`: a plain `{ [characterId]: rig }` object or a Map, as (id, rig) pairs.
fn rig_entries(rigs: &TVal) -> Vec<(String, &TVal)> {
	let key = |k: &TVal| match k {
		TVal::Str(s) => Some(s.clone()),
		TVal::Num(n) => Some(cc_doc::json::fmt_number(*n)),
		_ => None,
	};
	match rigs {
		TVal::Map(e) => e.iter().filter_map(|(k, v)| key(k).map(|k| (k, v))).collect(),
		TVal::Obj(f) => f.iter().map(|(k, v)| (k.clone(), v)).collect(),
		// Object.entries of an array: its indices as keys
		TVal::Arr(a) => a.iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
		_ => Vec::new(),
	}
}

/// `isFingerCapsule`: a capsule def marked `optional: true` or carrying a `handId` string.
fn is_finger_def(def: &TVal) -> bool {
	matches!(def.get("optional"), TVal::Bool(true)) || matches!(def.get("handId"), TVal::Str(_))
}

/// The items of an iterable the JS spreads (`[...characterIds]`).
fn items(v: &TVal) -> Vec<&TVal> {
	match v {
		TVal::Arr(a) | TVal::Set(a) => a.iter().collect(),
		_ => Vec::new(),
	}
}

/// `characterIdSet`: the cast's ids (ids or records), or None for "no opinion".
fn character_id_set(character_ids: &TVal) -> Option<Vec<String>> {
	if !character_ids.truthy() {
		return None;
	}
	Some(
		items(character_ids)
			.into_iter()
			.map(|each| match each {
				TVal::Str(_) => each.clone(),
				_ => each.get("id").clone(),
			})
			.filter(|id| id.truthy())
			.filter_map(|id| match id {
				TVal::Str(s) => Some(s),
				_ => None,
			})
			.collect(),
	)
}

/// One character's capsules as characterBlockers reads them: (capsule id, is a finger, a, b, radius). Inside a
/// trace check buildCollisionCapsules answers from the recording (its own samples check the port).
fn capsules_of(rig: &TVal, radii: &TVal) -> Option<Vec<(String, bool, V3, V3, f64)>> {
	#[cfg(test)]
	tests::RADII_SEEN.with(|r| r.borrow_mut().push(radii.clone()));
	if let Some(rec) = trace::answer("motion/fix-collisions.js#buildCollisionCapsules") {
		let TVal::Map(entries) = rec else { return None };
		return Some(
			entries
				.iter()
				.map(|(k, v)| (k.str().to_string(), is_finger_def(v.get("def")), trace::v3(v.get("a")), trace::v3(v.get("b")), v.get("radius").num()))
				.collect(),
		);
	}
	let caps = collision_capsules(rig, radii)?;
	Some(caps.list.iter().map(|c| (c.def.id.clone(), c.def.optional || c.def.hand_id.is_some(), c.a, c.b, c.radius)).collect())
}

/// `characterBlockers` typed: capsule blockers for every cast member except `active_id` (fingers left out; a rig
/// the capsule table cannot describe is skipped). `radii`: an override per character id (a Map or an object) or
/// shared; `character_ids`: the current cast (ids or records), ids outside it ignored.
pub fn character_blocker_list(rigs: &TVal, active_id: Option<&str>, radii: &TVal, character_ids: &TVal) -> Vec<Blocker> {
	let cast = character_id_set(character_ids);
	let hidden_cast: Vec<String> = items(character_ids)
		.into_iter()
		.filter(|each| matches!(each, TVal::Obj(_) | TVal::Inst(..)) && matches!(each.get("hidden"), TVal::Bool(true)))
		.filter_map(|each| match each.get("id") {
			TVal::Str(s) => Some(s.clone()),
			_ => None,
		})
		.collect();
	let mut out = Vec::new();
	for (character_id, rig) in rig_entries(rigs) {
		if !rig.truthy() || Some(character_id.as_str()) == active_id {
			continue;
		}
		if let Some(cast) = &cast {
			if !cast.contains(&character_id) {
				continue;
			}
		}
		if hidden_cast.contains(&character_id) {
			continue;
		}
		let over = match radii {
			TVal::Map(e) => e.iter().find(|(k, _)| k.str() == character_id).map(|(_, v)| v.clone()).filter(|v| !v.is_nullish()).unwrap_or(TVal::Null),
			TVal::Undef | TVal::Null => TVal::Null,
			_ => {
				let own = radii.get(&character_id);
				if own.is_nullish() {
					radii.clone()
				} else {
					own.clone()
				}
			}
		};
		let Some(capsules) = capsules_of(rig, &over) else { continue };
		for (capsule_id, finger, a, b, radius) in capsules {
			if finger {
				continue;
			}
			let TVal::Str(id) = character_blocker_id(&character_id, &capsule_id) else { unreachable!() };
			out.push(Blocker::Capsule { id, a, b, radius });
		}
	}
	out
}

/// `characterBlockers(rigs, activeId, { radii, characterIds })` (motion/collision-blockers.js): the JS records.
pub fn character_blockers(rigs: &TVal, active_id: &str, arg2: &TVal) -> TVal {
	let list = character_blocker_list(rigs, Some(active_id), arg2.get("radii"), arg2.get("characterIds"));
	TVal::Arr(list.iter().map(Blocker::to_tval).collect())
}

/// A plain JS value (no three.js parts) as a document value; undefined fields are left out.
fn plain(v: &TVal) -> Value {
	match v {
		TVal::Null | TVal::Undef => Value::Null,
		TVal::Bool(b) => Value::Bool(*b),
		TVal::Num(n) => Value::Num(*n),
		TVal::Str(s) => Value::Str(s.clone()),
		TVal::Arr(a) | TVal::Set(a) => Value::Arr(a.iter().map(plain).collect()),
		TVal::Obj(f) | TVal::Inst(_, f) => Value::Obj(f.iter().filter(|(_, x)| *x != TVal::Undef).map(|(k, x)| (k.clone(), plain(x))).collect()),
		TVal::V3(a) => Value::obj(vec![("x", Value::Num(a[0])), ("y", Value::Num(a[1])), ("z", Value::Num(a[2]))]),
		_ => Value::Null,
	}
}

/// `collisionBlockers({ rigs, activeId, characterIds, sceneObjects, library })`: the other cast members as they
/// stand now, then the scene's objects.
pub fn collision_blockers(rigs: &TVal, active_id: Option<&str>, character_ids: &TVal, scene_objects: &[Value], library: Option<&[Value]>) -> Vec<Blocker> {
	let mut out = character_blocker_list(rigs, active_id, &TVal::Null, character_ids);
	let characters = match plain(character_ids) {
		Value::Arr(a) => a,
		_ => Vec::new(),
	};
	out.extend(scene_object_blockers(scene_objects, &SceneBlockerOptions { library, characters, ..Default::default() }));
	out
}

/// `blockerSummary`: a JSON-safe view of a blocker list (plain numbers only).
pub fn blocker_summary(blockers: &[Blocker]) -> Value {
	Value::Arr(
		blockers
			.iter()
			.map(|b| match b {
				Blocker::Box { id, center, half_extents, yaw } => Value::obj(vec![
					("id", Value::str(id.clone())),
					("kind", Value::str("box")),
					("cx", Value::Num(center[0])),
					("cy", Value::Num(center[1])),
					("cz", Value::Num(center[2])),
					("hx", Value::Num(half_extents[0])),
					("hy", Value::Num(half_extents[1])),
					("hz", Value::Num(half_extents[2])),
					("yaw", Value::Num(*yaw)),
				]),
				Blocker::Capsule { id, a, b, radius } => Value::obj(vec![
					("id", Value::str(id.clone())),
					("kind", Value::str("capsule")),
					("ax", Value::Num(a[0])),
					("ay", Value::Num(a[1])),
					("az", Value::Num(a[2])),
					("bx", Value::Num(b[0])),
					("by", Value::Num(b[1])),
					("bz", Value::Num(b[2])),
					("radius", Value::Num(*radius)),
				]),
			})
			.collect(),
	)
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("characterBlockerId", |c: &mut Call| -> Res<TVal> { Ok(character_blocker_id(trace::string(c.arg(0)), trace::string(c.arg(1)))) }),
	("blockerCharacterId", |c: &mut Call| -> Res<TVal> {
		Ok(match c.arg(0) {
			TVal::Str(s) => blocker_character_id(s),
			_ => TVal::Null,
		})
	}),
	("characterBlockers", |c: &mut Call| -> Res<TVal> {
		let active = match c.arg(1) {
			TVal::Str(s) => Some(s.as_str()),
			_ => None,
		};
		let list = character_blocker_list(c.arg(0), active, c.arg(2).get("radii"), c.arg(2).get("characterIds"));
		Ok(TVal::Arr(list.iter().map(Blocker::to_tval).collect()))
	}),
];

#[cfg(test)]
mod tests {
	use super::*;

	fn value_of(v: &TVal) -> Value {
		plain(v)
	}

	/// sceneObjectBlockers and blockerSummary against the JS original on seeded records (hidden, attached,
	/// parented, library-sized, flat and unknown objects; the lane's collide-ref.mjs writes the cases).
	#[test]
	fn scene_object_blockers_as_the_js() {
		let Some(dir) = std::env::var_os("CC_POSE_COLLIDE_REF") else { return };
		let adapters: &[(&str, trace::Adapter)] = &[("sceneObjectCases", |c: &mut Call| -> Res<TVal> {
			let objects = match value_of(c.arg(0)) {
				Value::Arr(a) => a,
				_ => Vec::new(),
			};
			let library = match value_of(c.arg(1)) {
				Value::Arr(a) => a,
				_ => Vec::new(),
			};
			let characters = match value_of(c.arg(2)) {
				Value::Arr(a) => a,
				_ => Vec::new(),
			};
			let skip_ids = match c.arg(3) {
				TVal::Arr(a) => Some(a.iter().map(|x| x.str().to_string()).collect()),
				_ => None,
			};
			let list = scene_object_blockers(&objects, &SceneBlockerOptions { library: Some(&library), characters, skip_ids, ..Default::default() });
			Ok(tval_of(&blocker_summary(&list)))
		})];
		let r = trace::check_module(std::path::Path::new(&dir), "motion/collision-blockers.js", adapters);
		println!("sceneObjectCases: {} of {} samples pass ({} not checked here)", r.pass, r.samples, r.not_ported);
		for d in r.differ.iter().take(10) {
			println!("  differ: {d}");
		}
		assert_eq!(r.pass + r.not_ported, r.samples);
	}

	fn tval_of(v: &Value) -> TVal {
		match v {
			Value::Null => TVal::Null,
			Value::Bool(b) => TVal::Bool(*b),
			Value::Num(n) => TVal::Num(*n),
			Value::Str(s) => TVal::Str(s.clone()),
			Value::Arr(a) => TVal::Arr(a.iter().map(tval_of).collect()),
			Value::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), tval_of(x))).collect()),
		}
	}

	thread_local! {
		/// The radii each buildCollisionCapsules call of characterBlockers was given (the JS records them too).
		pub(super) static RADII_SEEN: std::cell::RefCell<Vec<TVal>> = std::cell::RefCell::new(Vec::new());
	}

	fn summary(list: &[Blocker]) -> TVal {
		tval_of(&blocker_summary(list))
	}

	/// characterEdges, sceneEdges, blockersWhole: the option shapes and records the runs never passed (the lane's
	/// blocker-edges.mjs writes the cases). `CC_POSE_COLLIDE_REF=<corpus/pose-collide/traces>`
	#[test]
	fn blocker_edges_as_the_js() {
		let Some(dir) = std::env::var_os("CC_POSE_COLLIDE_REF") else { return };
		let adapters: &[(&str, trace::Adapter)] = &[
			("characterEdges", |c: &mut Call| -> Res<TVal> {
				RADII_SEEN.with(|r| r.borrow_mut().clear());
				let active = match c.arg(1) {
					TVal::Str(s) => Some(s.clone()),
					_ => None,
				};
				let list = character_blocker_list(c.arg(0), active.as_deref(), c.arg(2).get("radii"), c.arg(2).get("characterIds"));
				let radii = RADII_SEEN.with(|r| r.borrow().iter().map(|x| if x.is_nullish() { TVal::Null } else { x.clone() }).collect());
				Ok(TVal::Obj(vec![("blockers".into(), summary(&list)), ("radii".into(), TVal::Arr(radii))]))
			}),
			("sceneEdges", |c: &mut Call| -> Res<TVal> {
				let arr = |v: &TVal| match value_of(v) {
					Value::Arr(a) => a,
					_ => Vec::new(),
				};
				let (objects, library, characters) = (arr(c.arg(0)), arr(c.arg(1)), arr(c.arg(2)));
				let skip_ids = match c.arg(3) {
					TVal::Arr(a) | TVal::Set(a) => Some(a.iter().map(|x| x.str().to_string()).collect()),
					_ => None,
				};
				let frame = match c.arg(4) {
					TVal::Num(n) => Some(*n),
					_ => None,
				};
				let frame_count = match c.arg(5).get("frameCount") {
					TVal::Num(n) => Some(*n),
					_ => None,
				};
				let list = scene_object_blockers(&objects, &SceneBlockerOptions { library: Some(&library), frame, frame_count, skip_ids, characters });
				Ok(summary(&list))
			}),
			("blockersWhole", |c: &mut Call| -> Res<TVal> {
				let o = c.arg(0).clone();
				let arr = |v: &TVal| match value_of(v) {
					Value::Arr(a) => a,
					_ => Vec::new(),
				};
				let (objects, library) = (arr(o.get("sceneObjects")), arr(o.get("library")));
				let active = match o.get("activeId") {
					TVal::Str(s) => Some(s.clone()),
					_ => None,
				};
				let list = collision_blockers(o.get("rigs"), active.as_deref(), o.get("characterIds"), &objects, Some(&library));
				Ok(summary(&list))
			}),
		];
		let r = trace::check_module(std::path::Path::new(&dir), "motion/collision-blockers.js", adapters);
		println!("characterEdges, sceneEdges, blockersWhole: {} of {} samples pass ({} not checked here)", r.pass, r.samples, r.not_ported);
		for d in r.differ.iter().take(20) {
			println!("  differ: {d}");
		}
		// the one known difference: a path sampled at a frame with a take whose fps is not 24 (cc-view's
		// object_transform_at samples at 24 fps; no caller passes `frame`)
		assert!(r.differ.iter().all(|d| d.contains("fps 30")), "a difference other than the fps limit");
		assert!(r.pass + r.not_ported + r.differ.len() == r.samples);
	}

	#[test]
	fn blocker_ids_as_the_js() {
		assert_eq!(object_blocker_id("chair"), "obj:chair");
		assert_eq!(blocker_character_id("char:a:b:torso"), TVal::Str("a:b".into()));
		assert_eq!(blocker_character_id("char::torso"), TVal::Null);
		assert_eq!(blocker_character_id("obj:chair"), TVal::Null);
		assert_eq!(blocker_character_id("char:abc"), TVal::Null);
	}
}
