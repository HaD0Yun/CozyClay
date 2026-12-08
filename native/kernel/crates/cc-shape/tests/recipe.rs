//! Lane shapes-recipe against the JS original's traces. Remove an `#[ignore]` when its module is ported.
//!   CC_SHAPE_ORACLE=<corpus>/js-a cargo test -j 2 -p cc-shape --test recipe
mod support;

use cc_shape::oracle::Tv;
use cc_shape::{recipe, recipe_partial, refusal_path, report, shape_examples};
use support::{diff, each_case, expanded_parts, traced_parts};

fn tv(v: &cc_shape::Json) -> Tv {
	Tv::from_value(v)
}

#[test]
#[ignore = "shapes-recipe: remove when recipe.rs, recipe_partial.rs, refusal_path.rs and shape_examples.rs are ported"]
fn normalize_and_refusals() {
	// The input recipe of a case is read from the cases file beside the oracle output (cases-<set>.jsonl).
	for set in ["objects", "calls", "csg"] {
		let Some(dir) = cc_shape::oracle::oracle_dir(set) else { return eprintln!("CC_SHAPE_ORACLE is not set") };
		let cases_file = dir.parent().unwrap().parent().unwrap().join(format!("cases-{set}.jsonl"));
		let text = std::fs::read_to_string(&cases_file).expect("cases file beside the oracle folder");
		let inputs: std::collections::BTreeMap<String, Tv> = text.lines().filter(|l| !l.is_empty()).map(|l| {
			let v = Tv::from_value(&cc_doc::json::parse(l).unwrap());
			(v.get("id").and_then(Tv::str).unwrap().to_string(), v)
		}).collect();
		each_case(set, false, |id, case, out| {
			let c = &inputs[id];
			let recipe_in = c.at(&["input", "recipe"]).map(Tv::to_value).unwrap_or(cc_shape::Json::Null);
			let result = match c.at(&["input", "edits"]) {
				Some(edits) => {
					let edits = edits.to_value();
					diff(case.get("patch").unwrap(), &tv(&recipe::patch_sculpt_recipe(&recipe_in, &edits)), "/patch", out, 8);
					recipe_partial::patch_sculpt_recipe_keeping(&recipe_in, &edits)
				}
				None => {
					diff(case.get("normalize").unwrap(), &tv(&recipe::normalize_sculpt_recipe(&recipe_in)), "/normalize", out, 8);
					recipe_partial::normalize_sculpt_recipe_keeping(&recipe_in)
				}
			};
			diff(case.get(if c.at(&["input", "edits"]).is_some() { "patchKeeping" } else { "keeping" }).unwrap(), &tv(&result), "/keeping", out, 8);
			let refusal = |r: &cc_shape::Json| Tv::Obj(vec![
				("path".into(), Tv::Str(refusal_path::sculpt_refusal_path(r.get("path").and_then(cc_shape::Json::as_str)))),
				("example".into(), Tv::Str(shape_examples::sculpt_refusal_example(r.get("example").and_then(cc_shape::Json::as_str)))),
			]);
			let ok = result.get("ok").and_then(cc_shape::Json::as_bool) == Some(true);
			let mine = Tv::Obj(vec![
				("result".into(), if ok { Tv::Null } else { refusal(&result) }),
				("skipped".into(), Tv::Arr(result.get("skipped").and_then(cc_shape::Json::as_arr).unwrap_or(&[]).iter().map(refusal).collect())),
			]);
			diff(case.get("refusals").unwrap(), &mine, "/refusals", out, 8);
		});
	}
}

#[test]
#[ignore = "shapes-recipe: remove when recipe.rs (expand, bounds, standing box) and report.rs are ported"]
fn expand_box_report() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, false, |_, case, out| {
			let Some(recipe_out) = case.get("keeping").or(case.get("patchKeeping")).and_then(|r| r.get("recipe")).map(Tv::to_value) else { return };
			let expanded: Vec<Tv> = recipe::expand_sculpt_parts(&recipe_out).iter().map(tv).collect();
			diff(case.get("expand").unwrap(), &Tv::Arr(expanded), "/expand", out, 8);
			diff(case.at(&["box", "bounds"]).unwrap(), &tv(&recipe::sculpt_bounds(&recipe_out)), "/box/bounds", out, 8);
			diff(case.at(&["box", "standing"]).unwrap(), &tv(&recipe::sculpt_standing_box(&recipe_out)), "/box/standing", out, 8);
			diff(case.at(&["report", "build"]).unwrap(), &Tv::Str(report::sculpt_build_report(&recipe_out, None)), "/report/build", out, 8);
			diff(case.at(&["report", "build120"]).unwrap(), &Tv::Str(report::sculpt_build_report(&recipe_out, Some(120))), "/report/build120", out, 8);
			diff(case.at(&["report", "surface"]).unwrap(), &Tv::Str(report::sculpt_surface_report(&recipe_out, None)), "/report/surface", out, 8);
		});
	}
}

#[test]
#[ignore = "shapes-recipe: remove when shapes_curved.rs, loft_rings.rs, shapes_loft_convex.rs, shapes.rs (samples) and repeat.rs are ported"]
fn points_and_copies() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, true, |_, case, out| {
			let parts = expanded_parts(case);
			for row in traced_parts(case) {
				let id = row.get("id").and_then(Tv::str).unwrap();
				let part = parts.iter().find(|p| p.get("id").and_then(cc_shape::Json::as_str) == Some(id)).unwrap();
				let path = format!("/{id}");
				let ok = |k: &str| row.at(&["points", k, "ok"]);
				let pts2 = |v: Vec<[f64; 2]>| Tv::Arr(v.iter().map(|p| Tv::Arr(p.iter().map(|&x| Tv::Num(x)).collect())).collect());
				let pts3 = |v: &[[f64; 3]]| Tv::Arr(v.iter().map(|p| Tv::Arr(p.iter().map(|&x| Tv::Num(x)).collect())).collect());
				if let Some(js) = ok("latheRows") {
					let steps = (120.0 / (part.get("profile").and_then(cc_shape::Json::as_arr).unwrap().len() as f64 - 1.0)).ceil().min(12.0) as usize;
					diff(js, &pts2(cc_shape::shapes_curved::lathe_rows(part, steps)), &format!("{path}/latheRows"), out, 8);
				}
				if let Some(js) = ok("tubeCentre") {
					let n = part.get("path").and_then(cc_shape::Json::as_arr).unwrap().len() as f64;
					let segments = if part.get("closed").and_then(cc_shape::Json::as_bool) == Some(true) { n } else { n - 1.0 };
					let steps = (128.0 / segments).ceil().max(4.0).min(24.0) as usize;
					let centre = cc_shape::shapes_curved::tube_centre(part, steps);
					diff(js, &pts3(&centre), &format!("{path}/tubeCentre"), out, 8);
					if let Some(r) = ok("tubeRadii") {
						diff(r, &Tv::Arr(cc_shape::shapes_curved::tube_radii(part, &centre).into_iter().map(Tv::Num).collect()), &format!("{path}/tubeRadii"), out, 8);
					}
				}
				if let Some(js) = ok("loftRings") {
					let rings = cc_shape::loft_rings::loft_rings(part);
					let mine = Tv::Obj(vec![("rings".into(), Tv::Arr(rings.rings.iter().map(|r| pts3(r)).collect())), ("at".into(), Tv::Arr(rings.at.iter().map(|&a| Tv::Num(a as f64)).collect()))]);
					diff(js, &mine, &format!("{path}/loftRings"), out, 8);
				}
				if let Some(js) = ok("convexPoints") {
					diff(js, &pts3(&cc_shape::shapes_loft_convex::convex_points(part)), &format!("{path}/convexPoints"), out, 8);
				}
				if let Some(js) = ok("samples") {
					let shape = part.get("shape").and_then(cc_shape::Json::as_str).unwrap();
					let samples = (cc_shape::shapes::shape_spec(shape).unwrap().samples)(part);
					diff(js, &Tv::Arr(samples.iter().map(|g| pts3(g)).collect()), &format!("{path}/samples"), out, 8);
				}
				if let Some(js) = row.at(&["repeatCopies", "ok"]) {
					let copies = cc_shape::repeat::repeat_copies(part);
					diff(js, &Tv::Arr(copies.iter().map(|m| Tv::Arr(m.iter().map(|&x| Tv::Num(x)).collect())).collect()), &format!("{path}/repeatCopies"), out, 8);
				}
			}
		});
	}
}

#[test]
#[ignore = "shapes-recipe: remove when compare.rs and views.rs are ported"]
fn views_and_reference() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, true, |_, case, out| {
			let Some(recipe_out) = case.get("keeping").or(case.get("patchKeeping")).and_then(|r| r.get("recipe")).map(Tv::to_value) else { return };
			for view in case.at(&["trace", "views"]).and_then(Tv::arr).unwrap_or(&[]) {
				let (yaw, elevation) = (view.get("yaw").unwrap().num().unwrap(), view.get("elevation").unwrap().num().unwrap());
				let Some(js) = view.at(&["polygons", "ok"]) else { continue };
				let mine = cc_shape::compare::sculpt_view_polygons(&recipe_out, yaw, elevation);
				diff(js, &Tv::Arr(mine.iter().map(|p| Tv::Arr(p.iter().map(|q| Tv::Arr(vec![Tv::Num(q[0]), Tv::Num(q[1])])).collect())).collect()), &format!("/views/{yaw}/{elevation}"), out, 8);
			}
			let Some(reference) = case.at(&["trace", "reference"]) else { return };
			let image = reference.get("image").unwrap();
			let Tv::U8(data) = image.get("data").unwrap() else { panic!("image data") };
			let picture = cc_shape::compare::Picture { width: image.get("width").unwrap().num().unwrap() as usize, height: image.get("height").unwrap().num().unwrap() as usize, data };
			if let Some(js) = reference.at(&["mask", "ok"]) {
				diff(js, &tv(&cc_shape::compare::reference_mask(&picture, 40.0, 256)), "/reference/mask", out, 8);
			}
			if let Some(js) = reference.at(&["outline", "ok"]) {
				diff(js, &tv(&cc_shape::compare::measure_reference_outline(&picture, 12)), "/reference/outline", out, 8);
			}
			if let Some(js) = reference.at(&["compare", "ok"]) {
				diff(js, &tv(&cc_shape::compare::compare_sculpt_to_reference(&recipe_out, &picture, 0.0, 0.0)), "/reference/compare", out, 8);
			}
			if let Some(js) = reference.at(&["best", "ok"]) {
				diff(js, &tv(&cc_shape::compare::best_view_for_reference(&recipe_out, &picture, &[-45.0, -30.0, -15.0, 0.0, 15.0, 30.0, 45.0], 0.0)), "/reference/best", out, 8);
			}
		});
	}
}
