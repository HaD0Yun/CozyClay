//! Port of `src/motion3/scene.js` (61 lines). Scene records -> what the motion compiler and QA collide with: each
//! drawable object as an oriented box on its base pivot (bottom centre), sized by objectSize (object-size.js, cc-view
//! `handles::object_size`) and turned by the renderer's Euler XYZ (rotX, rot, rotZ). Every entry lists its `ancestors`
//! (parent ids, nearest group first) and their poses (`ancestorPoses`), so a group (an Empty, which has no box of its
//! own) is known by its parts and by its root pose. `others` lists the records with no box (an Empty, a light, an
//! effect, a plane) by id with their renderer and ancestors. A body that glows says so (`glow: true`); a record's grasp
//! sockets (record.grasp) ride along for the hand (sockets.rs).
use super::edit_vals::{arr, entries, get, list, m3_value, nums, plain, s, truthy, v3_of};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{mul, rx, ry, rz, M3, V};

const NO_BODY: [&str; 3] = ["empty", "plane", "cutout"];

fn id_of(o: &Value) -> &Value {
	get(o, "id")
}

/// Parent records of a record, nearest first (stops at a cycle, a missing parent or an attached record).
fn ancestors_of<'a>(o: &Value, objects: &'a [Value]) -> Vec<&'a Value> {
	let by_id = |id: &Value| -> Option<&'a Value> {
		if id.is_null() {
			return None;
		}
		// Map(objects.map(o => [o.id, o])): the last record with an id wins
		objects.iter().rev().find(|x| plain(x) && id_of(x) == id)
	};
	let mut out: Vec<&'a Value> = Vec::new();
	let mut p = by_id(get(o, "parent"));
	while let Some(rec) = p {
		if out.iter().any(|x| std::ptr::eq(*x, rec)) || truthy(get(rec, "attach")) {
			break;
		}
		out.push(rec);
		p = by_id(get(rec, "parent"));
	}
	out
}

fn num_or(o: &Value, k: &str, d: f64) -> f64 {
	match get(o, k) {
		Value::Null => d,
		v => v.as_f64().unwrap_or(f64::NAN),
	}
}

/// A record's pose: { pos: [x, y, z], R: Rx(rotX) Ry(rot) Rz(rotZ) }.
fn pose_of(o: &Value) -> (V, M3) {
	([num_or(o, "x", 0.0), num_or(o, "y", 0.0), num_or(o, "z", 0.0)], mul(&rx(num_or(o, "rotX", 0.0)), &mul(&ry(num_or(o, "rot", 0.0)), &rz(num_or(o, "rotZ", 0.0)))))
}

/// `groupsOf(scene)`: the groups of a motion scene, rebuilt from its body entries: { id: { pos, R, ancestors,
/// children } }. A group is body-less; `children` lists its direct children (bodies and groups).
pub fn groups_of(scene: &Value) -> Value {
	let mut groups: Vec<(String, Value)> = Vec::new();
	for (id, o) in entries(get(scene, "objects")) {
		let ancestors = arr(get(o, "ancestors"));
		for (i, g) in ancestors.iter().enumerate() {
			let g = super::edit_vals::text(g);
			let pose = super::edit_vals::at(get(o, "ancestorPoses"), i);
			if !groups.iter().any(|(k, _)| *k == g) {
				let pos = match get(pose, "pos") {
					Value::Null => nums(&[0.0, 0.0, 0.0]),
					p => p.clone(),
				};
				let r = match get(pose, "R") {
					Value::Null => m3_value(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
					r => r.clone(),
				};
				groups.push((g.clone(), Value::obj(vec![("pos", pos), ("R", r), ("ancestors", list(ancestors[i + 1..].to_vec())), ("children", list(Vec::new()))])));
			}
			let child = if i > 0 { ancestors[i - 1].clone() } else { s(id.clone()) };
			let slot = &mut groups.iter_mut().find(|(k, _)| *k == g).unwrap().1;
			if let Some(Value::Arr(children)) = slot.get_mut("children") {
				if !children.contains(&child) {
					children.push(child);
				}
			}
		}
	}
	Value::Obj(groups)
}

/// `motionScene(objects)`: { objects: { id: body entry }, groups (groupsOf), others: { id: { renderer, ancestors,
/// grasp? } } }.
pub fn motion_scene(objects: &[Value]) -> Value {
	let mut out: Vec<(String, Value)> = Vec::new();
	let mut others: Vec<(String, Value)> = Vec::new();
	let put = |list: &mut Vec<(String, Value)>, id: String, v: Value| match list.iter_mut().find(|(k, _)| *k == id) {
		Some(slot) => slot.1 = v,
		None => list.push((id, v)),
	};
	for o in objects {
		if !truthy(o) || truthy(get(o, "hidden")) {
			continue;
		}
		let size = cc_view::handles::object_size(o);
		let up = ancestors_of(o, objects);
		let up_ids = list(up.iter().map(|p| id_of(p).clone()).collect());
		let renderer = get(o, "renderer");
		let id = super::edit_vals::text(id_of(o));
		if NO_BODY.iter().any(|r| renderer.as_str() == Some(r)) || !(size[0] > 0.0 && size[1] > 0.0 && size[2] > 0.0) {
			let mut e: Vec<(&str, Value)> = o.get("renderer").map(|r| vec![("renderer", r.clone())]).unwrap_or_default();
			e.push(("ancestors", up_ids));
			if truthy(get(o, "grasp")) {
				e.push(("grasp", get(o, "grasp").clone()));
			}
			put(&mut others, id, Value::obj(e));
			continue;
		}
		let (pos, r) = pose_of(o);
		// { name: o.name, renderer: o.renderer, ... }: an undefined field is left out (JSON)
		let mut e: Vec<(&str, Value)> = ["name", "renderer"].iter().filter_map(|k| o.get(k).map(|v| (*k, v.clone()))).collect();
		e.extend(vec![("pos", nums(&pos)), ("R", m3_value(&r)), ("half", nums(&[size[0] / 2.0, size[1] / 2.0, size[2] / 2.0])), ("ancestors", up_ids)]);
		if !up.is_empty() {
			e.push(("ancestorPoses", list(up.iter().map(|p| {
				let (pos, r) = pose_of(p);
				Value::obj(vec![("pos", nums(&pos)), ("R", m3_value(&r))])
			}).collect())));
		}
		if truthy(get(o, "glow")) {
			e.push(("glow", Value::Bool(true)));
		}
		if truthy(get(o, "grasp")) {
			e.push(("grasp", get(o, "grasp").clone()));
		}
		put(&mut out, id, Value::obj(e));
	}
	let objects = Value::Obj(out);
	let groups = groups_of(&Value::obj(vec![("objects", objects.clone())]));
	Value::obj(vec![("objects", objects), ("groups", groups), ("others", Value::Obj(others))])
}

/// The pose of a scene entry or group (`{ pos, R }`), when it has both.
pub fn entry_pose(e: &Value) -> Option<(V, M3)> {
	Some((v3_of(get(e, "pos"))?, super::edit_vals::m3_of(get(e, "R"))?))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn records_become_boxes_and_groups() {
		let records = parse(r#"[
			{"id":"g","renderer":"empty","x":1,"y":0,"z":0},
			{"id":"t","name":"table","renderer":"box","parent":"g","x":1,"y":0,"z":2,"rot":90,"height":0.8,"footprint":{"width":1.2,"depth":0.6}},
			{"id":"h","renderer":"box","hidden":true},
			{"id":"lamp","renderer":"sphere","glow":true,"height":0.2,"footprint":{"width":0.2,"depth":0.2},"grasp":{"top":{"at":[0,0.2,0]}}}
		]"#).unwrap();
		let scene = motion_scene(arr(&records));
		let t = get(get(&scene, "objects"), "t");
		assert_eq!(get(t, "half"), &nums(&[0.6, 0.4, 0.3]));
		assert_eq!(get(t, "ancestors"), &parse(r#"["g"]"#).unwrap());
		assert_eq!(get(get(t, "ancestorPoses"), "0"), &Value::Null);
		assert_eq!(get(super::super::edit_vals::at(get(t, "ancestorPoses"), 0), "pos"), &nums(&[1.0, 0.0, 0.0]));
		let r = super::super::edit_vals::m3_of(get(t, "R")).unwrap();
		assert!((r[0][2] - 1.0).abs() < 1e-12 && (r[2][0] + 1.0).abs() < 1e-12);
		assert_eq!(get(get(&scene, "others"), "g"), &parse(r#"{"renderer":"empty","ancestors":[]}"#).unwrap());
		assert!(get(get(&scene, "objects"), "h").is_null());
		assert_eq!(get(get(get(&scene, "objects"), "lamp"), "glow"), &Value::Bool(true));
		assert_eq!(get(get(get(&scene, "groups"), "g"), "children"), &parse(r#"["t"]"#).unwrap());
	}
}
