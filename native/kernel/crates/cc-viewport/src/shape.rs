//! The shape maker's meshes for the page's three.js picture rig and measures (`src/sculpt-geometry.js`): a sculpt
//! recipe built by cc-shape (`group::try_build_sculpt_group_with`, the flat look's `try_build_sculpt_group_flat_with`,
//! or one part's `part_geometry::sculpt_part_geometry`), answered as arrays the page turns into three.js objects.
//! Float32 and uint32 arrays travel as one block of little-endian bytes beside the JSON answer (`take_bytes`, the
//! page module's `shape_bytes`): an array is `[byte offset, item count]` in it, so every stored value arrives as it is.

use cc_doc::json::Value;
use cc_shape::buffer::Geometry;
use cc_shape::group::GroupMesh;
use std::cell::RefCell;

thread_local! {
	/// The arrays of the last answer, every one starting on a 4-byte boundary.
	static BYTES: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The arrays' bytes of the last `shape.*` answer, handed over once.
pub fn take_bytes() -> Vec<u8> {
	BYTES.with(|b| std::mem::take(&mut *b.borrow_mut()))
}

/// The methods this file answers (web.rs `call`).
pub const METHODS: [&str; 2] = ["shape.group", "shape.part"];

/// `shape.group { recipe, flat }`: the meshes of `buildSculptGroup(recipe)` (flat: a caller's display material, so no
/// gradient or scatter tint) and the console.warn lines; `shape.part { part }`: one part's geometry with its detail.
/// An error where the JS throws.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	BYTES.with(|b| b.borrow_mut().clear());
	match method {
		"shape.group" => {
			let recipe = params.get("recipe").cloned().unwrap_or(Value::Null);
			let flat = matches!(params.get("flat"), Some(Value::Bool(true)));
			let parts = cc_shape::recipe::expand_sculpt_parts(&recipe);
			let steps = cc_shape::run::crate_steps();
			let mut warn = vec![];
			let meshes = if flat {
				cc_shape::group::try_build_sculpt_group_flat_with(&parts, &steps, &mut warn)?
			} else {
				cc_shape::group::try_build_sculpt_group_with(&parts, &steps, &mut warn)?
			};
			Ok(Value::obj(vec![("meshes", Value::Arr(meshes.iter().map(mesh_value).collect())), ("warnings", Value::Arr(warn.into_iter().map(Value::Str).collect()))]))
		}
		"shape.part" => {
			let part = params.get("part").cloned().unwrap_or(Value::Null);
			let geometry = cc_shape::part_geometry::sculpt_part_geometry(&part)?;
			Ok(Value::obj(vec![("geometry", geometry_value(&geometry))]))
		}
		other => Err(format!("unknown shape method \"{other}\"")),
	}
}

fn nums(values: &[f64]) -> Value {
	Value::Arr(values.iter().map(|v| Value::Num(*v)).collect())
}

fn mesh_value(mesh: &GroupMesh) -> Value {
	let instances = match &mesh.instances {
		None => Value::Null,
		Some(i) => Value::obj(vec![
			("count", Value::Num(i.count as f64)),
			("matrix", f32s(&i.matrix)),
			("color", i.color.as_ref().map_or(Value::Null, |c| f32s(c))),
			("box", Value::Arr(vec![nums(&i.bounding_box.min), nums(&i.bounding_box.max)])),
		]),
	};
	Value::obj(vec![
		("name", Value::str(&mesh.name)),
		("instanced", Value::Bool(mesh.instanced)),
		("position", nums(&mesh.position)),
		("quaternion", nums(&mesh.quaternion)),
		("scale", nums(&mesh.scale)),
		("receiveShadow", Value::Bool(mesh.receive_shadow)),
		("vertexColors", Value::Bool(mesh.vertex_colors)),
		("geometry", geometry_value(&mesh.geometry)),
		("instances", instances),
	])
}

fn geometry_value(g: &Geometry) -> Value {
	let attributes = g
		.attributes
		.iter()
		.map(|(name, a)| Value::obj(vec![("name", Value::str(name)), ("size", Value::Num(a.size as f64)), ("normalized", Value::Bool(a.normalized)), ("array", f32s(&a.array))]))
		.collect();
	let index = g.index.as_ref().map_or(Value::Null, |i| u32s(i));
	let groups = g.groups.iter().map(|gr| nums(&[gr.start as f64, gr.count as f64, gr.material_index as f64])).collect();
	let draw_range = Value::Arr(vec![Value::Num(g.draw_range.0 as f64), g.draw_range.1.map_or(Value::Null, |c| Value::Num(c as f64))]);
	Value::obj(vec![("attributes", Value::Arr(attributes)), ("index", index), ("groups", Value::Arr(groups)), ("drawRange", draw_range)])
}

/// `[byte offset, count]` of values appended to the answer's bytes.
fn put(bytes: impl Iterator<Item = [u8; 4]>, count: usize) -> Value {
	BYTES.with(|b| {
		let mut b = b.borrow_mut();
		let at = b.len();
		for chunk in bytes {
			b.extend_from_slice(&chunk);
		}
		Value::Arr(vec![Value::Num(at as f64), Value::Num(count as f64)])
	})
}

fn f32s(values: &[f32]) -> Value {
	put(values.iter().map(|v| v.to_le_bytes()), values.len())
}

fn u32s(values: &[u32]) -> Value {
	put(values.iter().map(|v| v.to_le_bytes()), values.len())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_box_answers_its_mesh() {
		let recipe = cc_doc::json::parse(r##"{"version":1,"parts":[{"id":"a","shape":"box","size":[1,1,1],"position":[0,0.5,0],"rotation":[0,0,0],"color":"#ffffff","roundness":0}]}"##).unwrap();
		let answer = call("shape.group", &Value::obj(vec![("recipe", recipe)])).unwrap();
		let meshes = answer.get("meshes").and_then(Value::as_arr).unwrap();
		assert_eq!(meshes.len(), 1);
		assert_eq!(meshes[0].get("name").and_then(Value::as_str), Some("a"));
		// a box: 24 corners of 3 floats; the position array starts the bytes
		let position = &meshes[0].get("geometry").unwrap().get("attributes").and_then(Value::as_arr).unwrap()[0];
		assert_eq!(position.get("array").unwrap().to_json(), "[0,72]");
		let bytes = take_bytes();
		assert_eq!(&bytes[0..4], &0.5f32.to_le_bytes());
		assert!(take_bytes().is_empty());
	}
}
