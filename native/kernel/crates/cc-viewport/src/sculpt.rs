//! The sculpt recipe, its reports and its silhouette compare for the page, the MCP server and the agent's sidecar:
//! cc-shape's ports of `src/sculpt-*.js`, one thin method each (arguments in, the cc-shape function, its answer out in
//! the JS's shape). The page's glue is `src/kernel/sculpt-kernel.js`.
//!
//! Pictures travel as `{ width, height, rgba }` with the RGBA bytes in base64; in an answer every picture's `data` and
//! every mask's `mask` array are base64 text the glue turns back into bytes.
//!
//! - `sculpt.constants` {}: `{ shapes, keys, limits, mirrorSuffix, exampleNames, examples, viewWeights,
//!   viewRatioTolerance }` (SCULPT_SHAPES, SCULPT_SHAPE_KEYS, SCULPT_LIMITS, SCULPT_MIRROR_SUFFIX,
//!   SCULPT_EXAMPLE_NAMES, sculptExamplePart's parts, VIEW_WEIGHTS, VIEW_RATIO_TOLERANCE).
//! - `sculpt.normalize` { recipe }, `sculpt.patch` { recipe, edits }, `sculpt.normalizeKeeping` { recipe },
//!   `sculpt.patchKeeping` { recipe, edits }: the `{ ok, recipe, ... }` or refusal answers.
//! - `sculpt.expand` { recipe }: the drawn parts; `sculpt.bounds`, `sculpt.standingBox` { recipe };
//!   `sculpt.repeatCopies` { part }: the copies' matrices (16 numbers each).
//! - `sculpt.refusalPath` { path }, `sculpt.refusalExample` { name }: text.
//! - `sculpt.buildReport`, `sculpt.surfaceReport` { recipe, limit? }: text.
//! - `sculpt.viewPolygons` { recipe, yaw?, elevation? }; `sculpt.referenceMask` { image, tolerance?, size? };
//!   `sculpt.compare` { recipe, image, yaw?, elevation? }; `sculpt.bestView` { recipe, image, yaws?, elevation? };
//!   `sculpt.scoreReference` { recipe, image, yaw?, elevation?, candidates? }; `sculpt.scoreViews` { recipe,
//!   views: [{ yaw, image, weight? }], elevation?, candidates? }; `sculpt.rankingRow` { label, report, current }
//!   (current: the current sculpt's report); `sculpt.outline` { image, rows? }; `sculpt.viewWeights` { views: [{ yaw,
//!   weight?, heightToWidth }] }; `sculpt.viewOfYaw` { yaw }.
//! - `sculpt.blueprintViews` { image, layout }: `{ views: [{ view, label, yaw, image, mask: { source, box } }],
//!   notices }`; `sculpt.cropPanel` { image, panel }: the picture.
//! - `sculpt.framing` { object, size, view?, fovDeg? }: `sculptFraming` (src/sculpt-mode.js): `{ target, position,
//!   radius, floorY }`.
use cc_doc::json::Value;
use cc_shape::blueprint::{crop_blueprint_panel, crop_blueprint_views, Panel};
use cc_shape::compare::{self, Candidate, Image};
use cc_shape::views::{self, View, ViewShape};
use cc_shape::{recipe, recipe_partial, refusal_path, report, shape_examples, shapes};

pub const METHODS: [&str; 26] = [
	"sculpt.constants",
	"sculpt.normalize",
	"sculpt.patch",
	"sculpt.normalizeKeeping",
	"sculpt.patchKeeping",
	"sculpt.expand",
	"sculpt.bounds",
	"sculpt.standingBox",
	"sculpt.repeatCopies",
	"sculpt.refusalPath",
	"sculpt.refusalExample",
	"sculpt.buildReport",
	"sculpt.surfaceReport",
	"sculpt.viewPolygons",
	"sculpt.referenceMask",
	"sculpt.compare",
	"sculpt.bestView",
	"sculpt.scoreReference",
	"sculpt.scoreViews",
	"sculpt.rankingRow",
	"sculpt.outline",
	"sculpt.viewWeights",
	"sculpt.viewOfYaw",
	"sculpt.blueprintViews",
	"sculpt.cropPanel",
	"sculpt.framing",
];

fn arg<'a>(params: &'a Value, key: &str) -> &'a Value {
	static NULL: Value = Value::Null;
	params.get(key).unwrap_or(&NULL)
}

/// A number the JS reads with a default (`{ yaw = 0 } = {}`): missing or null is the default.
fn number_or(params: &Value, key: &str, fallback: f64) -> f64 {
	match params.get(key) {
		None | Some(Value::Null) => fallback,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	}
}

fn optional_number(params: &Value, key: &str) -> Option<f64> {
	match params.get(key) {
		None | Some(Value::Null) => None,
		Some(v) => Some(v.as_f64().unwrap_or(f64::NAN)),
	}
}

fn text_of(value: &Value) -> Option<String> {
	match value {
		Value::Null => None,
		Value::Str(s) => Some(s.clone()),
		other => Some(cc_shape::recipe_read::js_to_string(Some(other))),
	}
}

fn limit_of(params: &Value) -> Option<usize> {
	optional_number(params, "limit").map(|n| if n > 0.0 { n as usize } else { 0 })
}

fn nums(values: &[f64]) -> Value {
	Value::Arr(values.iter().map(|v| Value::Num(*v)).collect())
}

/// `{ width, height, rgba }` as an owned picture: whole positive sizes and at least width x height x 4 bytes (a short
/// buffer is refused here, where the JS would read past its end).
fn image_of(value: &Value) -> Result<Image, String> {
	let size = |key: &str| value.get(key).and_then(Value::as_f64).filter(|v| *v >= 1.0 && v.fract() == 0.0).map(|v| v as usize);
	let (Some(width), Some(height)) = (size("width"), size("height")) else {
		return Err("an image is { width, height, rgba } with whole positive sizes".into());
	};
	let bytes = value.get("rgba").and_then(Value::as_str).and_then(cc_shape::model_import::base64).ok_or("an image's rgba is its bytes in base64")?;
	let need = width * height * 4;
	if bytes.len() < need {
		return Err(format!("an image of {width} x {height} needs {need} bytes, got {}", bytes.len()));
	}
	let mut data = bytes;
	data.truncate(need);
	Ok(Image { width, height, data })
}

/// The answer's picture and mask byte arrays as base64 text.
fn pack(value: Value) -> Value {
	match value {
		Value::Obj(fields) => Value::Obj(
			fields
				.into_iter()
				.map(|(key, v)| {
					let packed = match (&*key, v) {
						("data" | "mask", Value::Arr(items)) if items.iter().all(|i| matches!(i, Value::Num(_))) => {
							let bytes: Vec<u8> = items.iter().map(|i| i.as_f64().unwrap_or(0.0) as u8).collect();
							Value::Str(cc_told::records::codec::to_base64(&bytes))
						}
						(_, v) => pack(v),
					};
					(key, packed)
				})
				.collect(),
		),
		Value::Arr(items) => Value::Arr(items.into_iter().map(pack).collect()),
		other => other,
	}
}

fn picture_value(image: &Image) -> Value {
	Value::obj(vec![("width", Value::Num(image.width as f64)), ("height", Value::Num(image.height as f64)), ("data", Value::Str(cc_told::records::codec::to_base64(&image.data)))])
}

fn candidates_of(params: &Value) -> Option<Vec<Candidate>> {
	params.get("candidates").and_then(Value::as_arr).map(|list| list.iter().map(|c| Candidate { label: arg(c, "label").clone(), edits: arg(c, "edits").clone() }).collect())
}

fn panel_of(value: &Value) -> Panel {
	let n = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
	let s = |key: &str| value.get(key).map(|v| text_of(v).unwrap_or_default()).unwrap_or_default();
	Panel { view: s("view"), label: s("label"), x: n("x"), y: n("y"), width: n("width"), height: n("height") }
}

fn constants() -> Value {
	let examples = shape_examples::sculpt_example_names()
		.into_iter()
		.map(|name| (name, shape_examples::sculpt_example_part(name).and_then(|text| cc_doc::json::parse(text).ok()).unwrap_or(Value::Null)))
		.collect::<Vec<_>>();
	let strs = |list: Vec<&str>| Value::Arr(list.into_iter().map(Value::str).collect());
	Value::obj(vec![
		("shapes", strs(shapes::sculpt_shapes())),
		("keys", strs(shapes::sculpt_shape_keys())),
		(
			"limits",
			Value::obj(vec![
				("maxParts", Value::Num(recipe::MAX_PARTS as f64)),
				("minExtent", Value::Num(recipe::MIN_EXTENT)),
				("maxExtent", Value::Num(recipe::MAX_EXTENT)),
				("maxOffset", Value::Num(recipe::MAX_OFFSET)),
				("maxDepth", Value::Num(recipe::MAX_DEPTH as f64)),
				("maxScatterItems", Value::Num(recipe::MAX_SCATTER_ITEMS)),
				("maxRepeatCopies", Value::Num(recipe::MAX_REPEAT_COPIES)),
			]),
		),
		("mirrorSuffix", Value::str(cc_shape::noise::SCULPT_MIRROR_SUFFIX)),
		("exampleNames", strs(shape_examples::sculpt_example_names())),
		("examples", Value::obj(examples)),
		("viewWeights", Value::obj(["front", "side", "back"].into_iter().map(|v| (v, Value::Num(views::view_weight(v)))).collect())),
		("viewRatioTolerance", Value::Num(views::VIEW_RATIO_TOLERANCE)),
	])
}

/// `sculptFraming(object, size, view, fovDeg)` (src/sculpt-mode.js): the orbit target and camera position that frame
/// the object from front (0), side (90) or back (180) of its own yaw through a `fov_deg` vertical lens.
pub fn sculpt_framing(object: &Value, size: &Value, view: &str, fov_deg: f64) -> Value {
	use cc_doc::math::{cos, sin, PI};
	use cc_shape::recipe_read::js_max;
	let read = |from: &Value, key: &str, fallback: f64| match from.get(key) {
		None | Some(Value::Null) => fallback,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	};
	let height = js_max(0.05, read(size, "height", 1.0));
	let radius = 0.5 * cc_doc::math::hypot_of(&[read(size, "width", 1.0), height, read(size, "depth", 1.0)]);
	let base = read(object, "y", 0.0);
	let target = [read(object, "x", 0.0), base + height / 2.0, read(object, "z", 0.0)];
	let distance = (radius / sin(((fov_deg / 2.0) * PI) / 180.0)) * 1.15;
	let turn = match view {
		"side" => 90.0,
		"back" => 180.0,
		_ => 0.0,
	};
	let azimuth = ((read(object, "rot", 0.0) + turn) * PI) / 180.0;
	let lift = distance * 0.18;
	Value::obj(vec![
		("target", nums(&target)),
		("position", nums(&[target[0] + sin(azimuth) * distance, target[1] + lift, target[2] + cos(azimuth) * distance])),
		("radius", Value::Num(radius)),
		("floorY", Value::Num(base)),
	])
}

/// One `sculpt.*` method (web.rs `call`).
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let r = || arg(params, "recipe");
	match method {
		"sculpt.constants" => Ok(constants()),
		"sculpt.normalize" => Ok(recipe::normalize_sculpt_recipe(r())),
		"sculpt.patch" => Ok(recipe::patch_sculpt_recipe(r(), arg(params, "edits"))),
		"sculpt.normalizeKeeping" => Ok(recipe_partial::normalize_sculpt_recipe_keeping(r())),
		"sculpt.patchKeeping" => Ok(recipe_partial::patch_sculpt_recipe_keeping(r(), arg(params, "edits"))),
		"sculpt.expand" => Ok(Value::Arr(recipe::expand_sculpt_parts(r()))),
		"sculpt.bounds" => Ok(recipe::sculpt_bounds(r())),
		"sculpt.standingBox" => Ok(recipe::sculpt_standing_box(r())),
		"sculpt.repeatCopies" => Ok(Value::Arr(cc_shape::repeat::repeat_copies(arg(params, "part")).iter().map(|m| nums(m)).collect())),
		"sculpt.refusalPath" => Ok(Value::Str(refusal_path::sculpt_refusal_path(text_of(arg(params, "path")).as_deref()))),
		"sculpt.refusalExample" => Ok(Value::Str(shape_examples::sculpt_refusal_example(text_of(arg(params, "name")).as_deref()))),
		"sculpt.buildReport" => Ok(Value::Str(report::sculpt_build_report(r(), limit_of(params)))),
		"sculpt.surfaceReport" => Ok(Value::Str(report::sculpt_surface_report(r(), limit_of(params)))),
		"sculpt.viewPolygons" => Ok(Value::Arr(compare::sculpt_view_polygons(r(), number_or(params, "yaw", 0.0), number_or(params, "elevation", 0.0)).iter().map(|p| p.to_json()).collect())),
		"sculpt.referenceMask" => {
			let image = image_of(arg(params, "image"))?;
			let size = number_or(params, "size", 256.0);
			let size = if size >= 1.0 { size as usize } else { 1 };
			Ok(pack(compare::reference_mask(&image.picture(), number_or(params, "tolerance", 40.0), size)?.to_json()))
		}
		"sculpt.compare" => {
			let image = image_of(arg(params, "image"))?;
			Ok(pack(compare::compare_sculpt_to_reference(r(), &image.picture(), number_or(params, "yaw", 0.0), number_or(params, "elevation", 0.0))?.to_json()))
		}
		"sculpt.bestView" => {
			let image = image_of(arg(params, "image"))?;
			let yaws: Vec<f64> = match params.get("yaws").and_then(Value::as_arr) {
				Some(list) => list.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect(),
				None => compare::DEFAULT_YAWS.to_vec(),
			};
			let best = compare::best_view_for_reference(r(), &image.picture(), &yaws, number_or(params, "elevation", 0.0))?;
			Ok(best.map_or(Value::Null, |b| pack(b.to_json())))
		}
		"sculpt.scoreReference" => {
			let image = image_of(arg(params, "image"))?;
			let candidates = candidates_of(params);
			let scored = compare::score_sculpt_against_reference(r(), &image.picture(), optional_number(params, "yaw"), number_or(params, "elevation", 0.0), candidates.as_deref())?;
			Ok(pack(scored))
		}
		"sculpt.scoreViews" => {
			let list = params.get("views").and_then(Value::as_arr).unwrap_or(&[]);
			let views = list
				.iter()
				.map(|v| Ok(View { yaw: v.get("yaw").and_then(Value::as_f64).unwrap_or(f64::NAN), image: image_of(arg(v, "image"))?, weight: optional_number(v, "weight") }))
				.collect::<Result<Vec<_>, String>>()?;
			let candidates = candidates_of(params);
			Ok(pack(views::score_sculpt_against_views(r(), &views, number_or(params, "elevation", 0.0), candidates.as_deref())?))
		}
		"sculpt.rankingRow" => Ok(compare::ranking_row(arg(params, "label"), arg(params, "report"), arg(params, "current"))),
		"sculpt.outline" => {
			let image = image_of(arg(params, "image"))?;
			let rows = number_or(params, "rows", 12.0);
			compare::measure_reference_outline(&image.picture(), if rows >= 0.0 { rows as usize } else { 0 })
		}
		"sculpt.viewWeights" => {
			let shapes: Vec<ViewShape> = params
				.get("views")
				.and_then(Value::as_arr)
				.unwrap_or(&[])
				.iter()
				.map(|v| ViewShape { yaw: v.get("yaw").and_then(Value::as_f64).unwrap_or(f64::NAN), weight: optional_number(v, "weight"), height_to_width: number_or(v, "heightToWidth", f64::NAN) })
				.collect();
			Ok(Value::Arr(
				views::view_weights(&shapes)
					.into_iter()
					.map(|w| {
						let mut row = Value::obj(vec![("weight", Value::Num(w.weight))]);
						if let Some(excluded) = w.excluded {
							row.set("excluded", Value::Str(excluded));
						}
						row
					})
					.collect(),
			))
		}
		"sculpt.viewOfYaw" => Ok(Value::str(views::view_of_yaw(number_or(params, "yaw", f64::NAN)))),
		"sculpt.blueprintViews" => {
			let image = image_of(arg(params, "image"))?;
			let layout: Vec<Panel> = params.get("layout").and_then(Value::as_arr).unwrap_or(&[]).iter().map(panel_of).collect();
			let (views, notices) = crop_blueprint_views(&image.picture(), &layout)?;
			Ok(Value::obj(vec![
				(
					"views",
					Value::Arr(
						views
							.iter()
							.map(|v| {
								Value::obj(vec![
									("view", Value::str(&v.view)),
									("label", Value::str(&v.label)),
									("yaw", v.yaw.map_or(Value::Null, Value::Num)),
									("image", picture_value(&v.image)),
									(
										"mask",
										Value::obj(vec![
											("source", Value::str(v.source)),
											("box", Value::obj(vec![("x", Value::Num(v.bbox[0])), ("y", Value::Num(v.bbox[1])), ("width", Value::Num(v.bbox[2])), ("height", Value::Num(v.bbox[3]))])),
										]),
									),
								])
							})
							.collect(),
					),
				),
				("notices", Value::Arr(notices.into_iter().map(Value::Str).collect())),
			]))
		}
		"sculpt.cropPanel" => {
			let image = image_of(arg(params, "image"))?;
			Ok(picture_value(&crop_blueprint_panel(&image.picture(), &panel_of(arg(params, "panel")))?))
		}
		"sculpt.framing" => {
			let view = arg(params, "view").as_str().unwrap_or("front");
			Ok(sculpt_framing(arg(params, "object"), arg(params, "size"), view, number_or(params, "fovDeg", 35.0)))
		}
		other => Err(format!("unknown sculpt method \"{other}\"")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn ask(method: &str, params: &str) -> Value {
		call(method, &parse(params).unwrap()).unwrap()
	}

	fn rgba(width: usize, height: usize, inside: impl Fn(usize, usize) -> bool) -> String {
		let mut data = vec![0u8; width * height * 4];
		for y in 0..height {
			for x in 0..width {
				let i = (y * width + x) * 4;
				let c = if inside(x, y) { [60, 120, 140] } else { [154, 220, 254] };
				data[i..i + 3].copy_from_slice(&c);
				data[i + 3] = 255;
			}
		}
		cc_told::records::codec::to_base64(&data)
	}

	#[test]
	fn every_method_is_answered() {
		for method in METHODS {
			assert_ne!(call(method, &Value::obj(Vec::<(&str, Value)>::new())), Err(format!("unknown sculpt method \"{method}\"")));
		}
	}

	#[test]
	fn constants_carry_the_js_tables() {
		let c = ask("sculpt.constants", "{}");
		assert_eq!(c.path(&["limits", "maxParts"]).and_then(Value::as_f64), Some(48.0));
		assert_eq!(c.get("mirrorSuffix").and_then(Value::as_str), Some(".mirror"));
		assert_eq!(c.get("shapes").and_then(Value::as_arr).map(|s| s[0].as_str()), Some(Some("blob")));
		assert_eq!(c.path(&["examples", "box", "id"]).and_then(Value::as_str), Some("board"));
		assert_eq!(c.path(&["viewWeights", "side"]).and_then(Value::as_f64), Some(0.25));
	}

	#[test]
	fn a_recipe_normalizes_bounds_and_refuses_with_its_path() {
		let ok = ask("sculpt.normalize", r#"{"recipe":{"parts":[{"id":"b","shape":"box","size":[1,2,1],"position":[0,1,0]}]}}"#);
		assert_eq!(ok.get("ok"), Some(&Value::Bool(true)));
		let recipe = ok.get("recipe").unwrap().to_json();
		let standing = ask("sculpt.standingBox", &format!(r#"{{"recipe":{recipe}}}"#));
		assert_eq!(standing.get("height").and_then(Value::as_f64), Some(2.0));
		let bounds = ask("sculpt.bounds", &format!(r#"{{"recipe":{recipe}}}"#));
		assert_eq!(bounds.get("min").unwrap().to_json(), "[-0.5,0,-0.5]");
		let refused = ask("sculpt.normalize", r#"{}"#);
		assert_eq!(refused.get("path").and_then(Value::as_str), Some("recipe"));
		assert_eq!(ask("sculpt.refusalPath", r#"{"path":"parts[eye].size[1]"}"#).as_str(), Some("$.args.recipe.parts[].size[]"));
		assert_eq!(ask("sculpt.refusalExample", r#"{}"#).as_str(), Some(""));
		let patched = ask("sculpt.patch", &format!(r#"{{"recipe":{recipe},"edits":[{{"set":"b","size":[2,2,2]}}]}}"#));
		assert_eq!(patched.get("changed").unwrap().to_json(), r#"["b"]"#);
	}

	#[test]
	fn a_box_scores_against_its_own_rectangle() {
		let image = rgba(100, 100, |x, y| (30..70).contains(&x) && (10..90).contains(&y));
		let recipe = r##"{"version":1,"parts":[{"id":"b","shape":"box","size":[0.5,1,0.2],"position":[0,0.5,0],"rotation":[0,0,0],"color":"#c2c6c8","roundness":0}]}"##;
		let done = ask("sculpt.compare", &format!(r#"{{"recipe":{recipe},"image":{{"width":100,"height":100,"rgba":"{image}"}}}}"#));
		assert!(done.path(&["report", "iou"]).and_then(Value::as_f64).unwrap() > 0.95);
		assert!(done.path(&["sheet", "data"]).and_then(Value::as_str).is_some(), "the sheet's bytes are base64");
		let outline = ask("sculpt.outline", &format!(r#"{{"image":{{"width":100,"height":100,"rgba":"{image}"}}}}"#));
		assert_eq!(outline.get("rows").and_then(Value::as_arr).map(<[Value]>::len), Some(12));
		assert!(call("sculpt.compare", &parse(r#"{"image":{"width":4,"height":4,"rgba":"AAAA"}}"#).unwrap()).is_err(), "a short buffer is refused");
	}

	#[test]
	fn framing_matches_the_js() {
		// node: sculptFraming({ x: 1, y: 0, z: 2, rot: 90 }, { width: 1, height: 2, depth: 1 }, "side")
		let f = sculpt_framing(&parse(r#"{"x":1,"y":0,"z":2,"rot":90}"#).unwrap(), &parse(r#"{"width":1,"height":2,"depth":1}"#).unwrap(), "side", 35.0);
		let radius = 0.5 * 6f64.sqrt();
		assert_eq!(f.get("radius").and_then(Value::as_f64), Some(radius));
		let target = f.get("target").unwrap().to_json();
		assert_eq!(target, "[1,1,2]");
		let position = f.get("position").and_then(Value::as_arr).unwrap();
		let distance = radius / cc_doc::math::sin(17.5 * cc_doc::math::PI / 180.0) * 1.15;
		assert!((position[2].as_f64().unwrap() - (2.0 - distance)).abs() < 1e-12);
		assert!((position[1].as_f64().unwrap() - (1.0 + distance * 0.18)).abs() < 1e-12);
	}
}
