//! `src/sculpt-csg.js` (288 lines). Lane shapes-cut.
//! The solid steps: a part's geometry joined, cut or clipped by its op children with the solid kernel (`solid/`),
//! each step skipped with the JS's warning where the JS skips it.
//!
//! The JS runs the solid library as WASM; here the same steps run on `solid/`. The JS's `scoped` (freeing WASM
//! memory) and `dispose` calls have nothing to do in Rust and are left out.

use std::collections::{BTreeSet, HashMap};

use crate::buffer::{mat4_invert, mat4_premultiply, Attribute, Geometry, Mat4};
use crate::solid::manifold::Manifold;
use crate::solid::types::{Error, MeshGL, OpType};
use crate::Json;

/// `OPERATIONS`: the recipe's op word to the kernel's operation.
fn operation(op: &str) -> Option<OpType> {
	match op {
		"union" => Some(OpType::Add),
		"subtract" => Some(OpType::Subtract),
		"intersect" => Some(OpType::Intersect),
		_ => None,
	}
}

/// `CARRIED`: carried through a boolean when both sides have them at the same item size, so every vertex has the
/// same properties; the rest are dropped.
const CARRIED: [&str; 4] = ["position", "normal", "uv", "color"];

/// The status word the JS binding gives (`Manifold.status()`, the library's enum names).
fn status_word(e: Error) -> &'static str {
	match e {
		Error::NoError => "NoError",
		Error::NonFiniteVertex => "NonFiniteVertex",
		Error::NotManifold => "NotManifold",
		Error::VertexOutOfBounds => "VertexOutOfBounds",
		Error::PropertiesWrongLength => "PropertiesWrongLength",
		Error::MissingPositionProperties => "MissingPositionProperties",
		Error::MergeVectorsDifferentLengths => "MergeVectorsDifferentLengths",
		Error::MergeIndexOutOfBounds => "MergeIndexOutOfBounds",
		Error::TransformWrongLength => "TransformWrongLength",
		Error::RunIndexWrongLength => "RunIndexWrongLength",
		Error::FaceIdWrongLength => "FaceIDWrongLength",
		Error::InvalidConstruction => "InvalidConstruction",
		Error::ResultTooLarge => "ResultTooLarge",
		Error::InvalidTangents => "InvalidTangents",
		Error::Cancelled => "Cancelled",
		Error::NotClosed => "NotClosed",
	}
}

/// `Module.ManifoldError`'s message for a status code (the JS binding's table; "Unknown error" otherwise).
fn error_message(code: &str) -> &'static str {
	match code {
		"NonFiniteVertex" => "Non-finite vertex",
		"NotManifold" => "Not manifold",
		"VertexOutOfBounds" => "Vertex index out of bounds",
		"PropertiesWrongLength" => "Properties have wrong length",
		"MissingPositionProperties" => "Less than three properties",
		"MergeVectorsDifferentLengths" => "Merge vectors have different lengths",
		"MergeIndexOutOfBounds" => "Merge index out of bounds",
		"TransformWrongLength" => "Transform vector has wrong length",
		"RunIndexWrongLength" => "Run index vector has wrong length",
		"FaceIDWrongLength" => "Face ID vector has wrong length",
		"InvalidConstruction" => "Manifold constructed with invalid parameters",
		"ResultTooLarge" => "Result exceeds maximum size",
		"InvalidTangents" => "Invalid halfedge tangents",
		_ => "Unknown error",
	}
}

/// A value as a JS template literal writes it (`${value}`).
fn text(v: Option<&Json>) -> String {
	match v {
		None => "undefined".to_string(),
		Some(Json::Str(s)) => s.clone(),
		Some(Json::Num(n)) => cc_doc::json::fmt_number(*n),
		Some(Json::Bool(b)) => b.to_string(),
		Some(Json::Null) => "null".to_string(),
		Some(other) => format!("{other:?}"),
	}
}

/// `new THREE.Matrix4().fromArray(part.matrix)` (missing entries read as undefined: NaN here).
fn matrix_of(part: &Json) -> Mat4 {
	let mut m = [f64::NAN; 16];
	if let Some(Json::Arr(items)) = part.get("matrix") {
		for (k, slot) in m.iter_mut().enumerate() {
			if let Some(x) = items.get(k).and_then(Json::as_f64) {
				*slot = x;
			}
		}
	}
	m
}

/// `lendColours(geometry, tool)`: a parent with vertex colours (a gradient look) would lose them against a tool
/// without any, so the tool borrows their mean. The parent keeps its colours, and the tool's faces take its
/// average tone.
pub fn lend_colours(geometry: &Geometry, tool: &mut Geometry) {
	let Some(colour) = geometry.attribute("color") else { return };
	if tool.has_attribute("color") {
		return;
	}
	let (count, item_size) = (colour.count(), colour.size);
	let mean: Vec<f64> = (0..item_size)
		.map(|k| {
			let mut sum = 0.0;
			for i in 0..count {
				sum += colour.get(i, k);
			}
			sum / count as f64
		})
		.collect();
	let n = tool.attribute("position").map_or(0, Attribute::count);
	let mut lent = Attribute { size: item_size, normalized: colour.normalized, array: vec![0.0; n * item_size] };
	for i in 0..n {
		for (k, m) in mean.iter().enumerate() {
			lent.set(i, k, *m);
		}
	}
	tool.set_attribute("color", lent);
}

/// The kernel's mesh arrays (`{ vertProperties, triVerts }`).
struct Arrays {
	vert_properties: Vec<f32>,
	tri_verts: Vec<u32>,
}

/// A thrown kernel error: its code (`error.code`) and message.
struct Thrown {
	code: Option<String>,
	message: String,
}

/// `attempt(arrays)`: a kernel mesh, merged, made a solid (the binding's constructor throws on a bad status).
fn attempt(num_prop: usize, arrays: &Arrays) -> Result<Manifold, Thrown> {
	let mut mesh = MeshGL { num_prop: num_prop as u32, vert_properties: arrays.vert_properties.clone(), tri_verts: arrays.tri_verts.clone(), ..Default::default() };
	mesh.merge();
	let m = Manifold::from_mesh_gl(&mesh);
	match m.status() {
		Error::NoError => Ok(m),
		e => {
			let code = status_word(e);
			Err(Thrown { code: Some(code.to_string()), message: error_message(code).to_string() })
		}
	}
}

/// `solid(geometry, layout, keep)`: the geometry as a kernel mesh, `layout` attributes interleaved per vertex,
/// coincident positions marked to merge. Errs with the JS's reason when it is not a closed solid.
fn solid(geometry: &Geometry, layout: &[&str]) -> Result<Manifold, String> {
	let attributes: Vec<&Attribute> = layout.iter().map(|name| geometry.attribute(name).unwrap()).collect();
	let Some(first) = attributes.first() else {
		return Err("Cannot read properties of undefined (reading 'count')".to_string());
	};
	let num_prop: usize = attributes.iter().map(|a| a.size).sum();
	let count = first.count();
	let mut vert_properties = Vec::with_capacity(count * num_prop);
	for i in 0..count {
		for attribute in &attributes {
			for k in 0..attribute.size {
				vert_properties.push(attribute.array[i * attribute.size + k]);
			}
		}
	}
	let start = geometry.draw_range.0;
	let total = match &geometry.index {
		Some(index) => index.len(),
		None => count,
	};
	let end = match geometry.draw_range.1 {
		Some(c) => total.min(start + c),
		None => total,
	};
	let n = (end.saturating_sub(start) / 3) * 3;
	let tri_verts: Vec<u32> = (0..n)
		.map(|i| match &geometry.index {
			Some(index) => index[start + i],
			None => (start + i) as u32,
		})
		.collect();
	if !vert_properties.iter().all(|v| v.is_finite()) {
		return Err("it has non-finite points".to_string());
	}
	let arrays = Arrays { vert_properties, tri_verts };
	let outcome = match attempt(num_prop, &arrays) {
		Ok(m) => Ok(m),
		Err(error) => {
			let split = if error.code.as_deref() == Some("NotManifold") { split_at_seams(&arrays.vert_properties, num_prop, &arrays.tri_verts) } else { None };
			match split {
				None => Err(error),
				Some(split) => attempt(num_prop, &split),
			}
		}
	};
	outcome.map_err(|error| if error.code.as_deref() == Some("NotManifold") { "its shape is not closed".to_string() } else { format!("the kernel refused it: {}", error.message) })
}

/// `splitAtSeams(vertProperties, numProp, triVerts)`: a surface that is closed in space but not in its triangles:
/// a corner lying on another triangle's edge (a T-junction, as a cap triangulated across collinear hole corners
/// leaves). Each open edge with such corners on it is split there, so the faces on both sides share edges.
/// `None` when there is nothing to split.
fn split_at_seams(vert_properties: &[f32], num_prop: usize, tri_verts: &[u32]) -> Option<Arrays> {
	let count = vert_properties.len() / num_prop;
	let at = |v: usize, k: usize| vert_properties[v * num_prop + k] as f64;
	let mut extent: f64 = 0.0;
	for k in 0..3 {
		let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
		for v in 0..count {
			lo = lo.min(at(v, k));
			hi = hi.max(at(v, k));
		}
		extent = extent.max(hi - lo);
	}
	let eps = extent.max(1e-9) * 1e-6;
	// one id per position (the JS keys a Map by the number text; equal numbers give equal text, and -0 and 0
	// give the same text "0")
	let key = |v: usize| {
		let f = |x: f64| if x == 0.0 { 0u64 } else { x.to_bits() };
		(f(at(v, 0)), f(at(v, 1)), f(at(v, 2)))
	};
	let mut ids: HashMap<(u64, u64, u64), usize> = HashMap::new();
	let mut weld = vec![0usize; count];
	for v in 0..count {
		let id = *ids.entry(key(v)).or_insert(v);
		weld[v] = id;
	}
	let next_of = |i: usize| i - (i % 3) + ((i + 1) % 3);
	let mut half_edges: HashMap<(usize, usize), usize> = HashMap::new();
	for i in 0..tri_verts.len() {
		let k = (weld[tri_verts[i] as usize], weld[tri_verts[next_of(i)] as usize]);
		*half_edges.entry(k).or_insert(0) += 1;
	}
	let mut open = Vec::new();
	// a JS Set keeps insertion order
	let mut corners: Vec<usize> = Vec::new();
	let mut corner_seen: BTreeSet<usize> = BTreeSet::new();
	for i in 0..tri_verts.len() {
		let (a, b) = (tri_verts[i] as usize, tri_verts[next_of(i)] as usize);
		let back = half_edges.get(&(weld[b], weld[a])).copied().unwrap_or(0);
		if back == half_edges[&(weld[a], weld[b])] {
			continue;
		}
		open.push(i);
		for c in [weld[a], weld[b]] {
			if corner_seen.insert(c) {
				corners.push(c);
			}
		}
	}
	if open.is_empty() {
		return None;
	}
	// the corners strictly inside each open edge, in order from its start, each a new vertex whose properties run
	// along the edge (so a cap keeps its own normal there)
	let mut added: Vec<Vec<f64>> = Vec::new();
	let mut inside: Vec<(usize, Vec<usize>)> = Vec::new();
	for &i in &open {
		let (a, b) = (tri_verts[i] as usize, tri_verts[next_of(i)] as usize);
		let d = [at(b, 0) - at(a, 0), at(b, 1) - at(a, 1), at(b, 2) - at(a, 2)];
		let length2 = d[0].powi(2) + d[1].powi(2) + d[2].powi(2);
		if length2 <= eps * eps {
			continue;
		}
		let mut on: Vec<(f64, usize)> = Vec::new();
		for &c in &corners {
			if c == weld[a] || c == weld[b] {
				continue;
			}
			let w = [at(c, 0) - at(a, 0), at(c, 1) - at(a, 1), at(c, 2) - at(a, 2)];
			let t = (w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / length2;
			if t <= 0.0 || t >= 1.0 {
				continue;
			}
			let mut gap2 = 0.0;
			for k in 0..3 {
				gap2 += (w[k] - t * d[k]).powi(2);
			}
			if gap2 <= eps * eps {
				on.push((t, c));
			}
		}
		if !on.is_empty() {
			// Array.prototype.sort is stable; p[0] - q[0] as the comparator
			on.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));
			let verts = on
				.into_iter()
				.map(|(t, c)| {
					added.push((0..num_prop).map(|k| if k < 3 { at(c, k) } else { at(a, k) + t * (at(b, k) - at(a, k)) }).collect());
					count + added.len() - 1
				})
				.collect();
			match inside.iter_mut().find(|(e, _)| *e == i) {
				Some(slot) => slot.1 = verts,
				None => inside.push((i, verts)),
			}
		}
	}
	if inside.is_empty() {
		return None;
	}
	let inside_of = |e: usize| inside.iter().find(|(x, _)| *x == e).map(|(_, v)| v);
	// a triangle with one split edge fans from the corner opposite it; with more, from a new centre vertex
	let mut out: Vec<u32> = Vec::new();
	let mut t = 0;
	while t < tri_verts.len() {
		let split: Vec<usize> = (0..3).filter(|k| inside_of(t + k).is_some()).collect();
		if split.is_empty() {
			out.extend_from_slice(&[tri_verts[t], tri_verts[t + 1], tri_verts[t + 2]]);
			t += 3;
			continue;
		}
		let mut ring: Vec<u32> = Vec::new();
		for k in 0..3 {
			ring.push(tri_verts[t + k]);
			if let Some(vs) = inside_of(t + k) {
				ring.extend(vs.iter().map(|&v| v as u32));
			}
		}
		if split.len() == 1 {
			let opposite = tri_verts[t + ((split[0] + 2) % 3)];
			let from = ring.iter().position(|&v| v == opposite).unwrap();
			let n = ring.len();
			let mut j = 1;
			while j + 1 < n {
				out.extend_from_slice(&[ring[from], ring[(from + j) % n], ring[(from + j + 1) % n]]);
				j += 1;
			}
			t += 3;
			continue;
		}
		added.push((0..num_prop).map(|k| (at(tri_verts[t] as usize, k) + at(tri_verts[t + 1] as usize, k) + at(tri_verts[t + 2] as usize, k)) / 3.0).collect());
		let centre = (count + added.len() - 1) as u32;
		let n = ring.len();
		for j in 0..n {
			out.extend_from_slice(&[centre, ring[j], ring[(j + 1) % n]]);
		}
		t += 3;
	}
	let mut properties = Vec::with_capacity(vert_properties.len() + added.len() * num_prop);
	properties.extend_from_slice(vert_properties);
	for row in &added {
		properties.extend(row.iter().map(|&x| x as f32));
	}
	Some(Arrays { vert_properties: properties, tri_verts: out })
}

/// `drawable(mesh, layout, sizes)`: the kernel's answer as an indexed geometry with `layout` attributes. Faces
/// from the back of a source (a subtracted tool's) get their normal turned.
fn drawable(mesh: &MeshGL, layout: &[&str], sizes: &[usize]) -> Geometry {
	let num_prop = mesh.num_prop as usize;
	let (vert_properties, tri_verts) = (&mesh.vert_properties, &mesh.tri_verts);
	let normal_at: Option<usize> = layout.iter().position(|n| *n == "normal").map(|i| sizes[..i].iter().sum());
	let verts = vert_properties.len() / num_prop;
	let tris = tri_verts.len() / 3;
	let mut flipped = vec![false; tris];
	if normal_at.is_some() {
		for run in 0..mesh.run_flags.len() {
			if mesh.run_flags[run] & 1 != 0 {
				// Uint8Array.fill(1, start, end) with the run's bounds as triangles (a missing end reads as the
				// array's end, as fill takes undefined)
				let from = (mesh.run_index[run] / 3) as usize;
				let to = mesh.run_index.get(run + 1).map_or(tris, |&e| (e / 3) as usize);
				for f in flipped.iter_mut().take(to.min(tris)).skip(from) {
					*f = true;
				}
			}
		}
	}
	// A vertex used by turned and unturned faces is split, so each side keeps its own normal.
	let mut remap = vec![-1i64; 2 * verts];
	let mut rows = vec![0usize; 2 * verts];
	let mut index = vec![0u32; tri_verts.len()];
	let mut used = 0usize;
	for t in 0..tris {
		for k in 0..3 {
			let key = tri_verts[3 * t + k] as usize + if flipped[t] { verts } else { 0 };
			if remap[key] < 0 {
				remap[key] = used as i64;
				rows[used] = key;
				used += 1;
			}
			index[3 * t + k] = remap[key] as u32;
		}
	}
	let mut geometry = Geometry::new();
	let mut offset = 0;
	for (slot, name) in layout.iter().enumerate() {
		let size = sizes[slot];
		let mut array = vec![0f32; used * size];
		for row in 0..used {
			let key = rows[row];
			let vert = key % verts;
			let turn = key >= verts && Some(offset) == normal_at;
			for k in 0..size {
				let v = vert_properties[vert * num_prop + offset + k];
				array[row * size + k] = if turn { -v } else { v };
			}
		}
		geometry.set_attribute(name, Attribute::new(size, array));
		offset += size;
	}
	geometry.index = Some(index);
	geometry
}

/// `cutSculptGeometry(geometry, part, parts, build)`: the part's geometry after its steps, warnings in `warn`
/// (the console.warn lines, word for word). Shared boundary: lane shapes-surface (group).
///
/// `geometry` (built for `part`, in its own frame) joined, cut or clipped by every part with an `op` whose parent
/// is `part`, in recipe order. `parts` is expandSculptParts' list and `build(tool)` makes a tool's geometry. The
/// part stays a solid in the kernel from the first step to the last and comes back as a geometry once; a step that
/// fails is skipped and the next one starts from the solid before it.
///
/// A `build` that errs is where the JS's `build(step)` throws out of the whole function (and the object's build);
/// this signature cannot throw, so the part comes back uncut with no warning (listed in PORT-shapes.md).
pub fn cut_sculpt_geometry(geometry: Geometry, part: &Json, parts: &[Json], build: &dyn Fn(&Json) -> Result<Geometry, String>, warn: &mut Vec<String>) -> Geometry {
	let id = part.get("id");
	let truthy = |v: Option<&Json>| match v {
		None | Some(Json::Null) => false,
		Some(Json::Bool(b)) => *b,
		Some(Json::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Json::Str(s)) => !s.is_empty(),
		Some(_) => true,
	};
	let steps: Vec<&Json> = parts.iter().filter(|step| truthy(step.get("op")) && step.get("parent") == id).collect();
	if steps.is_empty() {
		return geometry;
	}
	let part_id = text(id);
	let mut skip = |step: &Json, reason: &str| {
		let op = text(step.get("op"));
		let what = if op == "union" { "join" } else { "cut" };
		warn.push(format!("sculpt: skipped {op} \"{}\" on \"{part_id}\" ({reason}); the part is drawn without that {what}", text(step.get("id"))));
	};
	let parent_inverse = mat4_invert(&matrix_of(part));
	let mut tools = Vec::with_capacity(steps.len());
	for step in &steps {
		let Ok(mut tool) = build(step) else { return geometry };
		tool.apply_matrix4(&mat4_premultiply(&matrix_of(step), &parent_inverse));
		tools.push(tool);
	}
	for tool in tools.iter_mut() {
		if tool.has_attribute("position") {
			lend_colours(&geometry, tool);
		}
	}
	let drawn: Vec<&Geometry> = tools.iter().filter(|t| t.has_attribute("position")).collect();
	// the properties every solid of this part has at the same size, so every vertex carries the same ones
	let layout: Vec<&str> = CARRIED
		.iter()
		.copied()
		.filter(|name| match geometry.attribute(name) {
			Some(a) => drawn.iter().all(|t| t.attribute(name).map(|b| b.size) == Some(a.size)),
			None => false,
		})
		.collect();
	let sizes: Vec<usize> = layout.iter().map(|name| geometry.attribute(name).unwrap().size).collect();
	let mut current = match solid(&geometry, &layout) {
		Ok(m) => m,
		Err(message) => {
			for step in &steps {
				skip(step, &message);
			}
			return geometry;
		}
	};
	let mut applied: Vec<&Json> = Vec::new();
	for (i, step) in steps.iter().enumerate() {
		let outcome = (|| -> Result<Manifold, String> {
			if !tools[i].has_attribute("position") {
				return Err("it has no points".to_string());
			}
			// the method is looked up first, then the argument is made, then the call fails when there is no method
			let tool = solid(&tools[i], &layout)?;
			let Some(op) = step.get("op").and_then(Json::as_str).and_then(operation) else {
				return Err("current[OPERATIONS[step.op]] is not a function".to_string());
			};
			let next = current.boolean(&tool, op);
			if next.status() != Error::NoError {
				return Err(format!("the kernel answered {}", status_word(next.status())));
			}
			if next.is_empty() {
				return Err("it leaves nothing".to_string());
			}
			Ok(next)
		})();
		match outcome {
			Ok(next) => {
				current = next;
				applied.push(step);
			}
			Err(message) => skip(step, &message),
		}
	}
	if applied.is_empty() {
		return geometry;
	}
	let mut out = drawable(&current.get_mesh_gl(-1), &layout, &sizes);
	if !out.attribute("position").unwrap().array.iter().all(|v| v.is_finite()) {
		for step in &applied {
			skip(step, "it yields non-finite points");
		}
		return geometry;
	}
	if !out.has_attribute("normal") {
		out.compute_vertex_normals();
	}
	out
}
