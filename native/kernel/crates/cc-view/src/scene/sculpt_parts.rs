//! A sculpt's drawn parts as the stage places them: `expandSculptParts` (src/sculpt-recipe.js 252-275) with
//! `composeMatrix` and `multiply` (src/sculpt-matrix.js) and the part filter and placement of `buildSculptGroup`
//! (src/sculpt-geometry.js 137-167). These are the shape group's modules; only the part list, the names and the
//! matrices are ported here, so the draw holds each part as an item with its owner, kind and world. The part's
//! geometry (builders, cutters, repeats, detail) is the shape group's mesh (cc-shape): until it lands the item carries
//! an empty geometry, and the join replaces this file by cc-shape's expansion.
//! Not ported: the shapes' own `mirror` hooks (they reflect shape data such as loft sections and convex points, not
//! the matrix) and a part whose shape name is an Object prototype key (the JS builder lookup reads it as a builder).

use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;
/// sculpt-recipe.js SCULPT_MIRROR_SUFFIX.
pub const SCULPT_MIRROR_SUFFIX: &str = ".mirror";
/// sculpt-geometry.js BUILDERS (with LOFT_CONVEX_BUILDERS).
const BUILDERS: [&str; 10] = ["blob", "box", "cylinder", "torus", "frame", "lathe", "tube", "extrude", "loft", "convex"];
/// sculpt-geometry.js MESH_BUILDERS.
const MESH_BUILDERS: [&str; 1] = ["scatter"];

/// One part `expandSculptParts` gives: the source part (its fields), the placed id, and its object-frame matrix.
#[derive(Debug, Clone)]
pub struct Drawn<'a> {
	pub part: &'a Value,
	pub id: String,
	pub matrix: [f64; 16],
}

/// JS truthiness of a value.
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// sculpt-recipe-read.js tidy: Math.round(value * 1e4) / 1e4, minus zero read as 0.
fn tidy(value: f64) -> f64 {
	let x = value * 1e4;
	let f = x.floor();
	let r = if x - f >= 0.5 { f + 1.0 } else { f };
	let rounded = r / 1e4;
	if rounded == 0.0 {
		0.0
	} else {
		rounded
	}
}

fn vec3(v: Option<&Value>) -> Option<[f64; 3]> {
	let a = v?.as_arr()?;
	let n = |k: usize| a.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	Some([n(0), n(1), n(2)])
}

/// sculpt-matrix.js composeMatrix (scale 1): a rotation that is not an array reads as none.
pub fn compose_matrix(position: [f64; 3], rotation_deg: Option<[f64; 3]>) -> [f64; 16] {
	let [x, y, z] = rotation_deg.unwrap_or([0.0; 3]).map(|d| d * DEG);
	let (a, b) = (math::cos(x), math::sin(x));
	let (c, d) = (math::cos(y), math::sin(y));
	let (e, f) = (math::cos(z), math::sin(z));
	let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
	let s = 1.0;
	[
		s * c * e,
		s * (af + be * d),
		s * (bf - ae * d),
		0.0,
		s * -c * f,
		s * (ae - bf * d),
		s * (be + af * d),
		0.0,
		s * d,
		s * -b * c,
		s * a * c,
		0.0,
		position[0],
		position[1],
		position[2],
		1.0,
	]
}

/// sculpt-matrix.js multiply (column-major, the sum in k order).
pub fn multiply(m: &[f64; 16], n: &[f64; 16]) -> [f64; 16] {
	let mut out = [0.0; 16];
	for col in 0..4 {
		for row in 0..4 {
			let mut sum = 0.0;
			for k in 0..4 {
				sum += m[k * 4 + row] * n[col * 4 + k];
			}
			out[col * 4 + row] = sum;
		}
	}
	out
}

/// The placed numbers of a part: as authored, or reflected across x = 0 (mirroredPart).
fn placed(part: &Value, reflect: bool) -> ([f64; 3], Option<[f64; 3]>) {
	let p = vec3(part.get("position")).unwrap_or([f64::NAN; 3]);
	let r = vec3(part.get("rotation"));
	if reflect {
		let r = r.unwrap_or([f64::NAN; 3]);
		([tidy(-p[0]), p[1], p[2]], Some([r[0], tidy(-r[1]), tidy(-r[2])]))
	} else {
		(p, r)
	}
}

fn id_of(part: &Value) -> &str {
	part.get("id").and_then(Value::as_str).unwrap_or("")
}

/// sculpt-recipe.js expandSculptParts: every part, parent before child, with its object-frame matrix; a mirrored
/// part brings its whole subtree.
pub fn expand_sculpt_parts(recipe: &Value) -> Vec<Drawn<'_>> {
	let parts = recipe.get("parts").and_then(Value::as_arr).unwrap_or(&[]);
	// children by parent key (a Map: `part.parent ?? ""`, keys by SameValueZero), each list in part order
	let empty = Value::str("");
	let key = |p: &'_ Value| -> Value { p.get("parent").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| empty.clone()) };
	let children = move |id: &Value| -> Vec<&Value> { parts.iter().filter(|p| &key(p) == id).collect() };
	let identity = compose_matrix([0.0; 3], Some([0.0; 3]));
	let mut out = Vec::new();
	fn visit<'a>(part: &'a Value, parent: &[f64; 16], reflect: bool, children: &dyn Fn(&Value) -> Vec<&'a Value>, out: &mut Vec<Drawn<'a>>) {
		let id = if reflect { format!("{}{SCULPT_MIRROR_SUFFIX}", id_of(part)) } else { id_of(part).to_string() };
		let (p, r) = placed(part, reflect);
		let matrix = multiply(parent, &compose_matrix(p, r));
		out.push(Drawn { part, id, matrix });
		for child in children(part.get("id").unwrap_or(&Value::Null)) {
			visit(child, &matrix, reflect, children, out);
		}
		if truthy(part.get("mirror")) && !reflect {
			let (p, r) = placed(part, true);
			let mirror = multiply(parent, &compose_matrix(p, r));
			out.push(Drawn { part, id: format!("{}{SCULPT_MIRROR_SUFFIX}", id_of(part)), matrix: mirror });
			for child in children(part.get("id").unwrap_or(&Value::Null)) {
				visit(child, &mirror, true, children, out);
			}
		}
	}
	for root in children(&Value::str("")) {
		visit(root, &identity, false, &children, &mut out);
	}
	out
}

/// buildSculptGroup's parts: known shapes only (a cutter's shape must have a builder), and no cutter is drawn.
pub fn drawn_parts(recipe: &Value) -> Vec<Drawn<'_>> {
	expand_sculpt_parts(recipe)
		.into_iter()
		.filter(|d| {
			let shape = d.part.get("shape").and_then(Value::as_str).unwrap_or("");
			BUILDERS.contains(&shape) || (!truthy(d.part.get("op")) && MESH_BUILDERS.contains(&shape))
		})
		.filter(|d| !truthy(d.part.get("op")))
		.collect()
}

/// Whether buildSculptGroup's part is a scatter (an InstancedMesh of `count` items).
pub fn is_scatter(part: &Value) -> bool {
	part.get("shape").and_then(Value::as_str).map_or(false, |s| MESH_BUILDERS.contains(&s))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::oracle::read_json;

	/// Seeded recipes (tools/sculpt-ref.mjs) expanded by the JS expandSculptParts and the buildSculptGroup filter:
	///   CC_VIEW_SCULPT_REF=<notes>/sculpt-ref.json cargo test -j 2 -p cc-view --lib sculpt_parts -- --nocapture
	#[test]
	fn parts_as_the_js() {
		let Ok(path) = std::env::var("CC_VIEW_SCULPT_REF") else { return };
		let cases = read_json(std::path::Path::new(&path));
		let cases = cases.as_arr().unwrap();
		let mut same = 0;
		for (k, c) in cases.iter().enumerate() {
			let want = c.get("drawn").and_then(Value::as_arr).unwrap();
			let got: Vec<Value> = drawn_parts(c.get("recipe").unwrap()).iter().map(|d| Value::obj(vec![("id", Value::str(d.id.clone())), ("matrix", Value::Arr(d.matrix.iter().map(|v| Value::Num(*v)).collect()))])).collect();
			match crate::oracle::diff(&Value::Arr(want.to_vec()), &Value::Arr(got), "drawn", 1e-9) {
				None => same += 1,
				Some(d) => println!("  case {k}: {d:?}"),
			}
		}
		println!("sculpt parts: {same} of {} recipes the same", cases.len());
		assert_eq!(same, cases.len());
	}
}
