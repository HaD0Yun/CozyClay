//! Port of `src/sculpt-part-edit.js` (the part gizmo's arithmetic, deleted from the page after 148f70a2;
//! the JS at 148f70a2 is the specification). Pure: no page, no draw. A part's `position` and `rotation` are written in
//! its PARENT's frame (the object frame for a root part), so a gizmo that moves the part in the world is read back
//! through the parent: world = objectWorld x parent x local. A mirrored copy is edited through the part the recipe
//! holds: the copy's own local values reflected across x = 0 of the same frame.
//!
//! Matrices are three.js's (column-major, f64), quaternions `[x, y, z, w]`, angles of the recipe in degrees.
use crate::handles::sculpt_pick::{SculptPart, SCULPT_MIRROR_SUFFIX};
use crate::scene::three_object::{self as t, M4, Q, V3};
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;
/// The recipe keeps 1e-4 (tidy); a field the drag left within that is unchanged.
const SAME: f64 = 1e-4;
const IDENTITY: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// sculpt-recipe-read.js `tidy`.
pub fn tidy(value: f64) -> f64 {
	cc_shape::recipe_read::tidy(value)
}

fn wrap(deg: f64) -> f64 {
	let out = (((deg + 180.0) % 360.0) + 360.0) % 360.0 - 180.0;
	if out == -180.0 {
		180.0
	} else {
		out
	}
}

fn angle_gap(a: f64, b: f64) -> f64 {
	wrap(a - b).abs()
}

fn v3_of(v: Option<&Value>) -> V3 {
	let a = v.and_then(Value::as_arr).unwrap_or(&[]);
	let n = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
	[n(0), n(1), n(2)]
}

fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// `sculptPartFrame(recipe, selected)`: where the selected part is drawn, as the gizmo needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct PartFrame {
	/// The drawn mesh id (the copy's for a mirrored selection).
	pub mesh_id: String,
	/// The object-frame matrix of the frame the part's values are written in (column-major).
	pub parent: M4,
	pub position: V3,
	/// Degrees, XYZ.
	pub rotation: V3,
	pub size: V3,
}

/// Local values in a part's frame: position, rotation (degrees XYZ), scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Local {
	pub position: V3,
	pub rotation: V3,
	pub scale: Option<V3>,
}

/// `sculptPartFrame(recipe, selected)`: None when the recipe has no such drawn part (a cutter is never drawn).
pub fn sculpt_part_frame(recipe: &Value, selected: Option<&SculptPart>) -> Option<PartFrame> {
	let selected = selected?;
	// `!recipe?.parts || !selected?.partId`
	let parts = recipe.get("parts").and_then(Value::as_arr)?;
	if selected.part_id.is_empty() {
		return None;
	}
	if parts.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(selected.part_id.as_str())).is_some_and(|p| truthy(p.get("op"))) {
		return None;
	}
	let drawn = cc_shape::recipe::expand_sculpt_parts(recipe);
	let mesh_id = if selected.mirrored { format!("{}{SCULPT_MIRROR_SUFFIX}", selected.part_id) } else { selected.part_id.clone() };
	let row = drawn.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(mesh_id.as_str()))?;
	let parent = match row.get("parent") {
		None => IDENTITY,
		Some(p) => {
			let entry = drawn.iter().find(|r| r.get("id") == Some(p))?;
			cc_shape::recipe::part_matrix(entry)
		}
	};
	Some(PartFrame { mesh_id, parent, position: v3_of(row.get("position")), rotation: v3_of(row.get("rotation")), size: v3_of(row.get("size")) })
}

/// A local transform (position, rotation in degrees XYZ, scale) as a matrix.
fn local_matrix(local: &Local) -> M4 {
	let q = t::q_from_euler([local.rotation[0] * DEG, local.rotation[1] * DEG, local.rotation[2] * DEG], t::Order::Xyz);
	t::compose(local.position, q, local.scale.unwrap_or([1.0, 1.0, 1.0]))
}

/// `partParentWorld(objectWorld, frame)`: objectWorld x parent.
pub fn part_parent_world(object_world: &M4, frame: &PartFrame) -> M4 {
	t::mul(object_world, &frame.parent)
}

/// `partWorldMatrix(objectWorld, frame, local)`.
pub fn part_world_matrix(object_world: &M4, frame: &PartFrame, local: Option<&Local>) -> M4 {
	let own = Local { position: frame.position, rotation: frame.rotation, scale: None };
	t::mul(&part_parent_world(object_world, frame), &local_matrix(local.unwrap_or(&own)))
}

/// three.js `Euler.setFromQuaternion(q, "XYZ")` (through the rotation matrix).
fn euler_xyz(q: Q) -> V3 {
	let te = t::compose([0.0; 3], q, [1.0, 1.0, 1.0]);
	let (m11, m12, m13) = (te[0], te[4], te[8]);
	let (m22, m23) = (te[5], te[9]);
	let (m32, m33) = (te[6], te[10]);
	let y = math::asin(m13.clamp(-1.0, 1.0));
	if m13.abs() < 0.9999999 {
		[math::atan2(-m23, m33), y, math::atan2(-m12, m11)]
	} else {
		[math::atan2(m32, m22), y, 0.0]
	}
}

/// `partLocalOf({ position, quaternion, scale })`.
pub fn part_local_of(position: V3, quaternion: Q, scale: V3) -> Local {
	let e = euler_xyz(quaternion);
	Local { position, rotation: [e[0] / DEG, e[1] / DEG, e[2] / DEG], scale: Some(scale) }
}

/// `partLocalFromWorld(objectWorld, frame, world)`.
pub fn part_local_from_world(object_world: &M4, frame: &PartFrame, world: &M4) -> Local {
	let local = t::mul(&t::invert(&part_parent_world(object_world, frame)), world);
	let (p, q, s) = t::decompose(&local);
	part_local_of(p, q, s)
}

/// `uniformScale(scale)`: every axis takes the factor of the axis that moved furthest from 1.
pub fn uniform_scale(scale: V3) -> V3 {
	let lead = scale.iter().fold(1.0, |best: f64, &v| if (v - 1.0).abs() > (best - 1.0).abs() { v } else { best });
	[lead, lead, lead]
}

fn reflect(position: V3, rotation: V3) -> (V3, V3) {
	([-position[0], position[1], position[2]], [rotation[0], -rotation[1], -rotation[2]])
}

fn nums(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

/// `sculptPartEdit(recipe, selected, local)`: the one `object.sculpt` edit a finished drag writes (`{ set, position?,
/// rotation?, size? }`, only the fields the drag changed), or None when it changed nothing. Nothing is clamped.
pub fn sculpt_part_edit(recipe: &Value, selected: Option<&SculptPart>, local: &Local) -> Option<Value> {
	let frame = sculpt_part_frame(recipe, selected)?;
	let selected = selected?;
	let (moved_p, moved_r) = if selected.mirrored { reflect(local.position, local.rotation) } else { (local.position, local.rotation) };
	let (auth_p, auth_r) = if selected.mirrored { reflect(frame.position, frame.rotation) } else { (frame.position, frame.rotation) };
	let mut edit: Vec<(&str, Value)> = vec![("set", Value::str(selected.part_id.clone()))];
	let position = moved_p.map(tidy);
	if (0..3).any(|a| (position[a] - auth_p[a]).abs() >= SAME) {
		edit.push(("position", nums(&position)));
	}
	let rotation = moved_r.map(|d| tidy(wrap(d)));
	if (0..3).any(|a| angle_gap(rotation[a], auth_r[a]) >= SAME) {
		edit.push(("rotation", nums(&rotation)));
	}
	let scale = local.scale;
	let size: Vec<f64> = (0..3).map(|a| tidy(frame.size[a] * scale.map_or(1.0, |s| s[a]))).collect();
	if (0..3).any(|a| (size[a] - frame.size[a]).abs() >= SAME) {
		edit.push(("size", nums(&size)));
	}
	if edit.len() > 1 {
		Some(Value::obj(edit))
	} else {
		None
	}
}

/// One drawn part after an edit: its object-frame matrix and how much its size grew per axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
	pub id: String,
	pub matrix: M4,
	pub ratio: V3,
}

/// `previewSculptParts(recipe, edit)`: every drawn part's object-frame matrix after `edit`, and the edited part's
/// size ratio (its meshes scale by that until the rebuilt sculpt lands). The edit's fields are spread over the part
/// as the JS does (`{ ...part, ...edit }`, its `set` key included).
pub fn preview_sculpt_parts(recipe: &Value, edit: Option<&Value>) -> Vec<Preview> {
	let parts = recipe.get("parts").and_then(Value::as_arr).unwrap_or(&[]);
	let set = edit.and_then(|e| e.get("set"));
	let changed: Vec<Value> = parts
		.iter()
		.map(|part| {
			if set.is_some() && part.get("id") == set {
				let mut p = part.clone();
				for (k, v) in edit.and_then(Value::as_obj).unwrap_or(&[]) {
					p.set(k, v.clone());
				}
				p
			} else {
				part.clone()
			}
		})
		.collect();
	let mut whole = recipe.clone();
	whole.set("parts", Value::Arr(changed));
	// `new Map(parts.map((part) => [part.id, part.size]))`: a later part of the same id wins
	let sizes: Vec<(Option<&Value>, Option<&Value>)> = parts.iter().map(|p| (p.get("id"), p.get("size"))).collect();
	let mut out = Vec::new();
	for row in cc_shape::recipe::expand_sculpt_parts(&whole) {
		let id = row.get("id").and_then(Value::as_str).unwrap_or("").to_string();
		let source = id.strip_suffix(SCULPT_MIRROR_SUFFIX).unwrap_or(&id).to_string();
		let size = v3_of(row.get("size"));
		let before = sizes.iter().rfind(|(k, _)| k.and_then(Value::as_str) == Some(source.as_str())).and_then(|(_, s)| *s).map(|s| v3_of(Some(s))).unwrap_or(size);
		let ratio = [0, 1, 2].map(|a| if before[a] != 0.0 && !before[a].is_nan() { size[a] / before[a] } else { 1.0 });
		out.push(Preview { id, matrix: cc_shape::recipe::part_matrix(&row), ratio });
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn an_unmoved_part_writes_nothing_and_a_move_writes_its_position() {
		let recipe = cc_doc::json::parse(r#"{"version":1,"parts":[{"id":"a","shape":"box","size":[1,1,1],"position":[0,0.5,0],"rotation":[0,0,0]},{"id":"b","shape":"box","size":[0.2,0.2,0.2],"position":[0.4,0.2,0],"rotation":[0,30,0],"parent":"a","mirror":true}]}"#).unwrap();
		let sel = SculptPart { part_id: "b".into(), mirrored: true };
		let f = sculpt_part_frame(&recipe, Some(&sel)).unwrap();
		assert_eq!(f.mesh_id, "b.mirror");
		let q = t::q_from_euler([f.rotation[0] * DEG, f.rotation[1] * DEG, f.rotation[2] * DEG], t::Order::Xyz);
		let still = part_local_of(f.position, q, [1.0, 1.0, 1.0]);
		assert_eq!(sculpt_part_edit(&recipe, Some(&sel), &still), None);
		let moved = Local { position: [f.position[0] - 0.1, f.position[1], f.position[2]], ..still };
		let e = sculpt_part_edit(&recipe, Some(&sel), &moved).unwrap();
		assert_eq!(e.to_json(), r#"{"set":"b","position":[0.5,0.2,0]}"#);
	}

	/// The JS original over the corpus's recipes (notes tool edit-record.mjs): `CC_SM_PARTS_EDIT=<edit-js.json>`.
	/// Prints `SM-PARTS-KERNEL EDIT same n of N` per kind.
	#[test]
	fn the_js_edit_corpus() {
		let Ok(path) = std::env::var("CC_SM_PARTS_EDIT") else { return };
		let text = std::fs::read_to_string(path).unwrap();
		let all = cc_doc::json::parse(&text).unwrap();
		let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0) || (a.is_nan() && b.is_nan());
		let nums = |v: Option<&Value>| -> Vec<f64> { v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default() };
		let same = |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| close(*x, *y));
		let mut counts = std::collections::BTreeMap::<&str, (u64, u64)>::new();
		let mut bump = |k: &'static str, ok: bool| {
			let e = counts.entry(k).or_insert((0, 0));
			e.1 += 1;
			if ok {
				e.0 += 1;
			}
		};
		let started = std::time::Instant::now();
		for c in all.get("cases").and_then(Value::as_arr).unwrap() {
			let recipe = c.get("recipe").unwrap();
			let sel = c.get("selected").unwrap();
			let selected = SculptPart { part_id: sel.get("partId").and_then(Value::as_str).unwrap_or("").to_string(), mirrored: sel.get("mirrored").and_then(Value::as_bool).unwrap_or(false) };
			let frame = sculpt_part_frame(recipe, Some(&selected));
			let js = c.get("frame").filter(|f| !f.is_null());
			let ok = match (&frame, js) {
				(None, None) => true,
				(Some(f), Some(j)) => j.get("meshId").and_then(Value::as_str) == Some(f.mesh_id.as_str()) && same(&f.parent, &nums(j.get("parent"))) && same(&f.position, &nums(j.get("position"))) && same(&f.rotation, &nums(j.get("rotation"))) && same(&f.size, &nums(j.get("size"))),
				_ => false,
			};
			bump("frame", ok);
			for e in c.get("edits").and_then(Value::as_arr).unwrap() {
				let input = e.get("in").unwrap();
				let p = nums(input.get("position"));
				let q = nums(input.get("quaternion"));
				let sc = nums(input.get("scale"));
				let local = part_local_of([p[0], p[1], p[2]], [q[0], q[1], q[2], q[3]], [sc[0], sc[1], sc[2]]);
				let jl = e.get("local").unwrap();
				bump("local", same(&local.position, &nums(jl.get("position"))) && same(&local.rotation, &nums(jl.get("rotation"))) && same(&local.scale.unwrap(), &nums(jl.get("scale"))));
				let edit = sculpt_part_edit(recipe, Some(&selected), &local);
				let je = e.get("edit").filter(|v| !v.is_null());
				bump("edit", edit.as_ref().map(Value::to_json) == je.map(Value::to_json));
				let preview = preview_sculpt_parts(recipe, je);
				let jp = e.get("preview").and_then(Value::as_arr).unwrap();
				bump("preview", preview.len() == jp.len() && preview.iter().zip(jp).all(|(a, b)| {
					let b = b.as_arr().unwrap();
					b[0].as_str() == Some(a.id.as_str()) && same(&a.matrix, &nums(Some(&b[1]))) && same(&a.ratio, &nums(Some(&b[2])))
				}));
			}
		}
		for (k, (n, total)) in &counts {
			println!("SM-PARTS-KERNEL EDIT {k} same {n} of {total}");
		}
		println!("SM-PARTS-KERNEL EDIT rust {} ms, js {} ms", started.elapsed().as_millis(), all.get("ms").and_then(Value::as_f64).unwrap_or(0.0).round());
		assert!(counts.values().all(|(n, t)| n == t), "{counts:?}");
	}
}
