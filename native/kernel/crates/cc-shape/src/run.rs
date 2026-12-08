//! The case runner (lane shapes-surface): what `tools/oracle/shapes/oracle.mjs` `runCase` does with the JS, done
//! with this crate, written in the oracle's forms so `compare.mjs` can compare the two (`src/bin/shape-oracle.rs`).
//! Every geometry and instance array is written in full (the JS writes digests for untraced cases; `compare.mjs`
//! digests the full side).

use crate::buffer::Geometry;
use crate::group::{group_box, truthy, try_build_sculpt_group_with, GroupMesh, GroupSteps};
use crate::oracle::{CaseWriter, Tv};
use crate::scatter::part_id;
use crate::Json;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// The word `shape-oracle` prints in its closing line when this runner made the cases (the case files carry only
/// the JS oracle's keys).
pub const RUNNER_SIGN: &str = "cc-shape-run-case";

fn obj(fields: Vec<(&str, Tv)>) -> Tv {
	Tv::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn nums(values: &[f64]) -> Tv {
	Tv::Arr(values.iter().map(|&x| Tv::Num(x)).collect())
}

fn json(v: &Json) -> Tv {
	Tv::from_value(v)
}

fn panic_text(payload: Box<dyn std::any::Any + Send>) -> String {
	if let Some(s) = payload.downcast_ref::<&str>() {
		s.to_string()
	} else if let Some(s) = payload.downcast_ref::<String>() {
		s.clone()
	} else {
		"panic".into()
	}
}

/// `fn()` run where the JS wraps a call in try/catch: a panic becomes the `Err` the JS's throw is.
fn catching<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
	match catch_unwind(AssertUnwindSafe(f)) {
		Ok(r) => r,
		Err(payload) => Err(panic_text(payload)),
	}
}

/// The oracle's `attempt(fn)`: `{ ok: value }` or `{ threw: message }`.
fn attempt<T>(f: impl FnOnce() -> Result<T, String>, form: impl FnOnce(T) -> Tv) -> Tv {
	match catching(f) {
		Ok(v) => obj(vec![("ok", form(v))]),
		Err(message) => obj(vec![("threw", Tv::Str(message))]),
	}
}

fn points3(points: &[[f64; 3]]) -> Tv {
	Tv::Arr(points.iter().map(|p| nums(p)).collect())
}

fn mat(m: &crate::buffer::Mat4) -> Tv {
	nums(m)
}

/// The look's transmission (`lookMaterial(part).transmission`, `src/material-look.js`, picture group): the material
/// presets whose physical look has a transmission (`src/material-presets.js`: glass, 1); a name the presets do not
/// hold is clay. Only what `castShadow` reads (PORT-shapes.md, "Interface needs" 2).
pub fn preset_transmission(part: &Json) -> f64 {
	match part.get("material").and_then(Json::as_str) {
		Some("glass") => 1.0,
		_ => 0.0,
	}
}

/// The default steps: this crate's part geometry, solid steps and repeat copies.
pub fn crate_steps() -> GroupSteps<'static> {
	GroupSteps::crate_steps(&preset_transmission)
}

/// `meshData(mesh, parts)` with full arrays.
fn mesh_data(mesh: &GroupMesh) -> Tv {
	let mut row = vec![
		("name", Tv::Str(mesh.name.clone())),
		("kind", Tv::Str(if mesh.instanced { "instanced" } else { "mesh" }.into())),
		("position", nums(&mesh.position)),
		("quaternion", nums(&mesh.quaternion)),
		("scale", nums(&mesh.scale)),
		("castShadow", Tv::Bool(mesh.cast_shadow)),
		("receiveShadow", Tv::Bool(mesh.receive_shadow)),
		("vertexColors", Tv::Arr(vec![Tv::Bool(mesh.vertex_colors)])),
		("solidSteps", Tv::Arr(mesh.solid_steps.iter().cloned().map(Tv::Str).collect())),
		("geometry", CaseWriter::geometry(&mesh.geometry)),
	];
	if let Some(i) = &mesh.instances {
		row.push((
			"instances",
			obj(vec![
				("count", Tv::Num(i.count as f64)),
				("matrix", Tv::F32(i.matrix.clone())),
				("color", i.color.clone().map(Tv::F32).unwrap_or(Tv::Null)),
				("boundingBox", obj(vec![("min", nums(&i.bounding_box.min)), ("max", nums(&i.bounding_box.max))])),
			]),
		));
	}
	obj(row)
}

/// `sculptRefusalPath` and `sculptRefusalExample` of a refusal (`{ path, example }`).
fn refusal(r: &Json) -> Tv {
	obj(vec![
		("path", Tv::Str(crate::refusal_path::sculpt_refusal_path(r.get("path").and_then(Json::as_str)))),
		("example", Tv::Str(crate::shape_examples::sculpt_refusal_example(r.get("example").and_then(Json::as_str)))),
	])
}

/// `(part.shape)` a shape the table knows (`SCULPT_SHAPE_SPECS[part.shape]`).
fn has_spec(part: &Json) -> bool {
	part.get("shape").and_then(Json::as_str).is_some_and(|s| crate::shapes::shape_spec(s).is_some())
}

/// `builds(part)`: a shape the table knows and not scatter.
fn builds(part: &Json) -> bool {
	has_spec(part) && part.get("shape").and_then(Json::as_str) != Some("scatter")
}

fn shape_is(part: &Json, shape: &str) -> bool {
	part.get("shape").and_then(Json::as_str) == Some(shape)
}

fn array_len(part: &Json, key: &str) -> f64 {
	part.get(key).and_then(Json::as_arr).map(|a| a.len() as f64).unwrap_or(f64::NAN)
}

/// `LATHE_STEPS(part)` (sculpt-geometry-shapes.js latheGeometry).
fn lathe_steps(part: &Json) -> usize {
	(120.0 / (array_len(part, "profile") - 1.0)).ceil().min(12.0) as usize
}

/// `TUBE_STEPS(part)` (tubeGeometry).
fn tube_steps(part: &Json) -> usize {
	let n = array_len(part, "path");
	let spans = if truthy(part.get("closed")) { n } else { n - 1.0 };
	(128.0 / spans).ceil().max(4.0).min(24.0) as usize
}

/// The steps of the given op parts whose parent is `part`.
fn steps_of<'a>(parts: &'a [Json], part: &Json) -> Vec<&'a Json> {
	let id = part_id(part);
	parts.iter().filter(|s| truthy(s.get("op")) && s.get("parent").and_then(Json::as_str) == Some(id)).collect()
}

fn geometry_or_threw(r: Result<Geometry, String>) -> Tv {
	match r {
		Ok(g) => CaseWriter::geometry(&g),
		Err(message) => obj(vec![("threw", Tv::Str(message))]),
	}
}

fn part_geometry(part: &Json) -> Result<Geometry, String> {
	catching(|| crate::part_geometry::sculpt_part_geometry(part))
}

/// `traceCase(recipe, parts, next)`: the modules one by one.
fn trace_case(recipe: &Json, parts: &[Json], next: Option<&Json>) -> Tv {
	let mut rows = Vec::new();
	for part in parts.iter().filter(|p| has_spec(p)) {
		let mut row = vec![("id", json(part.get("id").unwrap_or(&Json::Null))), ("shape", json(part.get("shape").unwrap_or(&Json::Null))), ("op", json(part.get("op").unwrap_or(&Json::Null)))];
		let mut points = Vec::new();
		if shape_is(part, "lathe") {
			points.push(("latheRows", attempt(|| Ok(crate::shapes_curved::lathe_rows(part, lathe_steps(part))), |rows: Vec<[f64; 2]>| Tv::Arr(rows.iter().map(|r| nums(r)).collect()))));
		}
		if shape_is(part, "tube") {
			let centre = catching(|| Ok(crate::shapes_curved::tube_centre(part, tube_steps(part))));
			match centre {
				Ok(c) => {
					points.push(("tubeCentre", obj(vec![("ok", points3(&c))])));
					points.push(("tubeRadii", attempt(|| Ok(crate::shapes_curved::tube_radii(part, &c)), |r: Vec<f64>| nums(&r))));
				}
				Err(message) => points.push(("tubeCentre", obj(vec![("threw", Tv::Str(message))]))),
			}
		}
		if shape_is(part, "loft") {
			points.push((
				"loftRings",
				attempt(|| Ok(crate::loft_rings::loft_rings(part)), |l: crate::loft_rings::LoftRings| {
					obj(vec![("rings", Tv::Arr(l.rings.iter().map(|r| points3(r)).collect())), ("at", Tv::Arr(l.at.iter().map(|&a| Tv::Num(a as f64)).collect()))])
				}),
			));
		}
		if shape_is(part, "convex") {
			points.push(("convexPoints", attempt(|| Ok(crate::shapes_loft_convex::convex_points(part)), |p: Vec<[f64; 3]>| points3(&p))));
		}
		let shape = part.get("shape").and_then(Json::as_str).unwrap_or("");
		points.push((
			"samples",
			attempt(|| Ok((crate::shapes::shape_spec(shape).unwrap().samples)(part)), |groups: Vec<Vec<[f64; 3]>>| Tv::Arr(groups.iter().map(|g| points3(g)).collect())),
		));
		row.push(("points", obj(points)));
		row.push(("repeatCopies", attempt(|| Ok(crate::repeat::repeat_copies(part)), |copies: Vec<crate::buffer::Mat4>| Tv::Arr(copies.iter().map(mat).collect()))));
		if builds(part) {
			let mut bare = part.clone();
			bare.remove("detail");
			let raw = part_geometry(&bare);
			row.push(("raw", geometry_or_threw(raw.clone())));
			let amount = part.path(&["detail", "amount"]).and_then(Json::as_f64).unwrap_or(0.0);
			if amount > 0.0 {
				if let Ok(raw) = raw {
					row.push(("detailed", CaseWriter::geometry(&crate::detail::apply_sculpt_detail(raw, part))));
				}
			}
		}
		if !truthy(part.get("op")) && shape_is(part, "scatter") {
			let s = crate::scatter::scatter_mesh(part);
			let color = crate::colours::instance_colours(&s.matrices, s.count, part);
			row.push((
				"scatter",
				obj(vec![
					("count", Tv::Num(s.count as f64)),
					("matrix", Tv::F32(s.matrices.clone())),
					("boundingBox", obj(vec![("min", nums(&s.bounding_box.min)), ("max", nums(&s.bounding_box.max))])),
					("color", Tv::F32(color)),
				]),
			));
		}
		let steps = steps_of(parts, part);
		if !truthy(part.get("op")) && builds(part) && !steps.is_empty() {
			let tools: Vec<Tv> = steps
				.iter()
				.map(|step| {
					obj(vec![
						("id", json(step.get("id").unwrap_or(&Json::Null))),
						("op", json(step.get("op").unwrap_or(&Json::Null))),
						("matrix", json(step.get("matrix").unwrap_or(&Json::Null))),
						("geometry", geometry_or_threw(part_geometry(step))),
					])
				})
				.collect();
			if let Ok(base) = part_geometry(part) {
				let mut warnings = Vec::new();
				let output = crate::csg::cut_sculpt_geometry(base, part, parts, &crate::part_geometry::sculpt_part_geometry, &mut warnings);
				row.push((
					"solid",
					obj(vec![
						("partMatrix", json(part.get("matrix").unwrap_or(&Json::Null))),
						("input", Tv::Str("the part's geometry: detailed, or raw when it has no detail".into())),
						("tools", Tv::Arr(tools)),
						("output", CaseWriter::geometry(&output)),
						("warnings", Tv::Arr(warnings.into_iter().map(Tv::Str).collect())),
					]),
				));
			}
		}
		if !truthy(part.get("op")) && builds(part) && truthy(part.get("gradient")) {
			if let Ok(mut g) = part_geometry(part) {
				crate::colours::apply_gradient_colours(&mut g, part);
				row.push(("colours", Tv::F32(g.attribute("color").map(|a| a.array.clone()).unwrap_or_default())));
			}
		}
		rows.push(obj(row));
	}
	let views = [(0.0, 0.0), (35.0, 15.0), (90.0, 0.0), (180.0, 0.0)]
		.iter()
		.map(|&(yaw, elevation)| obj(vec![("yaw", Tv::Num(yaw)), ("elevation", Tv::Num(elevation)), ("polygons", attempt(|| Ok(crate::compare::sculpt_view_polygons(recipe, yaw, elevation)), |p| view_polygons(&p)))]))
		.collect();
	let mut trace = vec![("parts", Tv::Arr(rows)), ("views", Tv::Arr(views))];
	if let Some(next) = next {
		if let Ok(polygons) = catching(|| Ok(crate::compare::sculpt_view_polygons(next, 0.0, 0.0))) {
			let (width, height, data) = silhouette_picture(&polygons);
			let picture = crate::compare::Picture { width, height, data: &data };
			let json_attempt = |f: &dyn Fn() -> Result<Json, String>| attempt(f, |v: Json| json(&v));
			let mask = json_attempt(&|| crate::compare::reference_mask(&picture, 40.0, 256).map(|m| m.to_json()));
			let outline = json_attempt(&|| crate::compare::measure_reference_outline(&picture, 12));
			let compare = json_attempt(&|| crate::compare::compare_sculpt_to_reference(recipe, &picture, 0.0, 0.0).map(|c| c.to_json()));
			let best = json_attempt(&|| crate::compare::best_view_for_reference(recipe, &picture, &[-45.0, -30.0, -15.0, 0.0, 15.0, 30.0, 45.0], 0.0).map(|b| b.map_or(Json::Null, |c| c.to_json())));
			trace.push((
				"reference",
				obj(vec![
					("image", obj(vec![("width", Tv::Num(width as f64)), ("height", Tv::Num(height as f64)), ("data", Tv::U8(data.clone()))])),
					("mask", mask),
					("outline", outline),
					("compare", compare),
					("best", best),
				]),
			));
		}
	}
	obj(trace)
}

/// `sculptViewPolygons` as the oracle writes it. The JS answers one `{ id, polygon, hole }` per sample group; the
/// map's Rust signature (lane shapes-recipe) gives the polygons only, written here as `{ polygon }` rows until the
/// join gives the ids and holes.
fn view_polygons(polygons: &[crate::compare::ViewPolygon]) -> Tv {
	Tv::Arr(polygons.iter().map(|p| json(&p.to_json())).collect())
}

/// The oracle's `silhouettePicture(polygons)`, 96 x 96 RGBA. Ported as it runs: the oracle hands it
/// `sculptViewPolygons`' rows (`{ id, polygon, hole }` objects) where it reads point arrays, so no pixel falls inside
/// and the picture is the light ground (alpha 255), or all 245 when there are no rows.
fn silhouette_picture(polygons: &[crate::compare::ViewPolygon]) -> (usize, usize, Vec<u8>) {
	let (width, height) = (96, 96);
	let mut data = vec![245u8; width * height * 4];
	if polygons.is_empty() {
		return (width, height, data);
	}
	for k in 0..width * height {
		data[k * 4 + 3] = 255;
	}
	(width, height, data)
}

/// One case of `cases-<set>.jsonl` to its oracle value (same keys as the JS oracle writes; full arrays).
pub fn run_case(case: &Tv) -> Tv {
	run_case_with_next(case, None)
}

/// `runCase(c, n, cases)`: `next` is the first later case of the file without edits (the reference picture of a
/// traced case is drawn from it).
pub fn run_case_with_next(case: &Tv, next: Option<&Tv>) -> Tv {
	let mut row = vec![("id", case.get("id").cloned().unwrap_or(Tv::Undef)), ("set", case.get("set").cloned().unwrap_or(Tv::Undef))];
	let input = case.get("input").map(Tv::to_value).unwrap_or(Json::Null);
	let recipe_in = input.get("recipe").cloned().unwrap_or(Json::Null);
	let result = match input.get("edits") {
		Some(edits) => {
			row.push(("patch", json(&crate::recipe::patch_sculpt_recipe(&recipe_in, edits))));
			let r = crate::recipe_partial::patch_sculpt_recipe_keeping(&recipe_in, edits);
			row.push(("patchKeeping", json(&r)));
			r
		}
		None => {
			row.push(("normalize", json(&crate::recipe::normalize_sculpt_recipe(&recipe_in))));
			let r = crate::recipe_partial::normalize_sculpt_recipe_keeping(&recipe_in);
			row.push(("keeping", json(&r)));
			r
		}
	};
	let ok = truthy(result.get("ok"));
	let skipped: Vec<Tv> = result.get("skipped").and_then(Json::as_arr).unwrap_or(&[]).iter().map(refusal).collect();
	row.push(("refusals", obj(vec![("result", if ok { Tv::Null } else { refusal(&result) }), ("skipped", Tv::Arr(skipped))])));
	if !ok {
		return obj(row);
	}
	let recipe = result.get("recipe").cloned().unwrap_or(Json::Null);
	let mut bx = vec![("bounds", json(&crate::recipe::sculpt_bounds(&recipe))), ("standing", json(&crate::recipe::sculpt_standing_box(&recipe)))];
	if let Some(stored) = case.get("stored").filter(|s| truthy(Some(&s.to_value()))) {
		bx.push(("stored", stored.clone()));
	}
	row.push(("box", obj(bx)));
	row.push((
		"report",
		obj(vec![
			("build", Tv::Str(crate::report::sculpt_build_report(&recipe, None))),
			("build120", Tv::Str(crate::report::sculpt_build_report(&recipe, Some(120)))),
			("surface", Tv::Str(crate::report::sculpt_surface_report(&recipe, None))),
		]),
	));
	let parts = crate::recipe::expand_sculpt_parts(&recipe);
	row.push(("expand", Tv::Arr(parts.iter().map(json).collect())));
	let mut warnings = Vec::new();
	let steps = crate_steps();
	let built = catching(|| try_build_sculpt_group_with(&parts, &steps, &mut warnings));
	row.push(("warnings", Tv::Arr(warnings.into_iter().map(Tv::Str).collect())));
	match built {
		Err(message) => row.push(("groupThrew", Tv::Str(message))),
		Ok(meshes) => {
			row.push(("group", Tv::Arr(meshes.iter().map(mesh_data).collect())));
			let b = group_box(&meshes);
			let bounds = if b.is_empty() { None } else { Some((b.min, b.max)) };
			let camera = crate::thumb::sculpt_thumb_camera(bounds, crate::thumb::THUMB_YAW, crate::thumb::THUMB_ELEVATION, crate::thumb::THUMB_FOV);
			row.push((
				"thumb",
				obj(vec![
					("box", bounds.map(|(min, max)| obj(vec![("min", nums(&min)), ("max", nums(&max))])).unwrap_or(Tv::Null)),
					(
						"camera",
						obj(vec![("position", nums(&camera.position)), ("target", nums(&camera.target)), ("fov", Tv::Num(camera.fov)), ("near", Tv::Num(camera.near)), ("far", Tv::Num(camera.far))]),
					),
				]),
			));
		}
	}
	if matches!(case.get("trace"), Some(Tv::Bool(true))) {
		let next_recipe = next.and_then(|n| {
			let r = crate::recipe::normalize_sculpt_recipe(&n.at(&["input", "recipe"]).map(Tv::to_value).unwrap_or(Json::Null));
			if truthy(r.get("ok")) { r.get("recipe").cloned() } else { None }
		});
		row.push(("trace", trace_case(&recipe, &parts, next_recipe.as_ref())));
	}
	obj(row)
}

/// The scatter items case (`scatter-items`) the oracle writes once in shard 0.
pub fn scatter_items_case() -> Tv {
	let items = crate::scatter_shape::SCATTER_ITEMS
		.iter()
		.map(|&name| {
			let item = crate::scatter_items::scatter_item(name);
			(
				name.to_string(),
				obj(vec![
					("stand", Tv::Bool(item.stand)),
					("tilt", Tv::Num(item.tilt)),
					("cover", Tv::Num(item.cover)),
					("points", Tv::F64(item.points.clone())),
					("geometry", CaseWriter::geometry(&item.geometry)),
					("boundingBox", obj(vec![("min", nums(&item.bounding_box.min)), ("max", nums(&item.bounding_box.max))])),
				]),
			)
		})
		.collect();
	obj(vec![("id", Tv::Str("scatter-items".into())), ("set", Tv::Str("items".into())), ("items", Tv::Obj(items))])
}
