//! Model files read for the page's importers (lane fbx): `src/scene-mesh.js` measures an FBX file's box and
//! `src/character-import.js` reads a file's object tree for its skeleton. The file is read by cc-shape
//! (`sh_assets::load`: a glTF binary, an OBJ or an FBX file as three.js r187's loaders build it). The page's glue is
//! `src/kernel/model-file-kernel.js`.
//!
//! - `model.bounds` { type, bytes }: the file's world box, `root.updateMatrixWorld(true)` then
//!   `new Box3().setFromObject(root)` (src/scene-fbx.js `parseFbxBounds`): { min: { x, y, z }, max } (an empty box
//!   answers its infinite corners as null), or null where the loader refuses the bytes.
//! - `model.nodes` { type, bytes }: the objects of the loaded tree in `traverse` order (the root first), as
//!   character-import.js read them from the three.js scene: { nodes: [{ name, parent (index, -1 for the root),
//!   position, quaternion, scale, bone }] }. A file the loader refuses is an error with the loader's message.
//!
//! `bytes` is the file as base64.
use cc_doc::json::Value;
use cc_shape::sh_assets::{self, Kind, Model};

pub const METHODS: [&str; 2] = ["model.bounds", "model.nodes"];

fn load(params: &Value) -> Result<Model, String> {
	let kind = params.get("type").and_then(Value::as_str).unwrap_or("");
	let bytes = sh_assets::base64(params.get("bytes").and_then(Value::as_str).unwrap_or("")).ok_or("the bytes are not base64")?;
	sh_assets::load(kind, &bytes)
}

fn nums(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

fn point(p: [f64; 3]) -> Value {
	Value::obj(vec![("x", Value::Num(p[0])), ("y", Value::Num(p[1])), ("z", Value::Num(p[2]))])
}

/// The object tree of a loaded file, in `traverse` order.
pub fn nodes(model: &Model) -> Value {
	let order = model.traverse();
	let mut at = vec![usize::MAX; model.nodes.len()];
	for (k, i) in order.iter().enumerate() {
		at[*i] = k;
	}
	Value::Arr(
		order
			.iter()
			.map(|&i| {
				let n = &model.nodes[i];
				let (p, q, s) = n.trs();
				let parent = n.parent.map_or(-1.0, |p| at[p] as f64);
				Value::obj(vec![("name", Value::str(n.name.clone())), ("parent", Value::Num(parent)), ("position", nums(&p)), ("quaternion", nums(&q)), ("scale", nums(&s)), ("bone", Value::Bool(n.kind == Kind::Bone))])
			})
			.collect(),
	)
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"model.bounds" => Ok(match load(params) {
			Ok(model) => {
				let (min, max) = model.bounds();
				Value::obj(vec![("min", point(min)), ("max", point(max))])
			}
			Err(_) => Value::Null,
		}),
		"model.nodes" => Ok(Value::obj(vec![("nodes", nodes(&load(params)?))])),
		other => Err(format!("unknown method {other}")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn bounds_and_nodes_of_an_obj_file() {
		let text = "v 0 0 0\nv 1 2 3\nv 1 0 0\nf 1 2 3\n";
		let bytes = Value::str(base64_text(text.as_bytes()));
		let params = Value::obj(vec![("type", Value::str("model/obj")), ("bytes", bytes)]);
		let b = call("model.bounds", &params).unwrap();
		assert_eq!(b.get("max").and_then(|m| m.get("y")).and_then(Value::as_f64), Some(2.0));
		let n = call("model.nodes", &params).unwrap();
		let list = n.get("nodes").and_then(Value::as_arr).unwrap();
		assert_eq!(list[0].get("parent").and_then(Value::as_f64), Some(-1.0));
		assert_eq!(list[1].get("parent").and_then(Value::as_f64), Some(0.0));
		assert_eq!(list[1].get("bone"), Some(&Value::Bool(false)));
		let bad = Value::obj(vec![("type", Value::str("model/fbx")), ("bytes", Value::str(base64_text(b"not a model")))]);
		assert_eq!(call("model.bounds", &bad).unwrap(), Value::Null);
		assert!(call("model.nodes", &bad).is_err());
	}

	fn base64_text(bytes: &[u8]) -> String {
		const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
		let mut out = String::new();
		for c in bytes.chunks(3) {
			let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
			for k in 0..4 {
				out.push(if k <= c.len() { A[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
			}
		}
		out
	}
}
