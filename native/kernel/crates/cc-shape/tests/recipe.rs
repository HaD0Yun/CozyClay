//! Lane shapes-recipe against the JS original's traces. Remove an `#[ignore]` when its module is ported.
//!   CC_SHAPE_ORACLE=<corpus>/js-a cargo test -j 2 -p cc-shape --test recipe
mod support;

use cc_shape::oracle::Tv;
use cc_shape::{recipe, recipe_partial, refusal_path, report, shape_examples};
use support::{diff, each_case, expanded_parts, traced_parts};

/// The case sets to check: `CC_SHAPE_SETS` (comma separated), else the corpus's three.
fn sets() -> Vec<String> {
	std::env::var("CC_SHAPE_SETS").unwrap_or_else(|_| "objects,calls,csg".into()).split(',').map(str::to_string).collect()
}

fn tv(v: &cc_shape::Json) -> Tv {
	Tv::from_value(v)
}

#[test]
fn normalize_and_refusals() {
	// The input recipe of a case is read from the cases file beside the oracle output (cases-<set>.jsonl).
	for set in &sets() {
		let Some(dir) = cc_shape::oracle::oracle_dir(set) else { return eprintln!("CC_SHAPE_ORACLE is not set") };
		let cases_file = dir.parent().unwrap().parent().unwrap().join(format!("cases-{set}.jsonl"));
		let text = std::fs::read_to_string(&cases_file).expect("cases file beside the oracle folder");
		let inputs: std::collections::BTreeMap<String, Tv> = text.lines().filter(|l| !l.is_empty()).map(|l| {
			let v = Tv::from_value(&cc_doc::json::parse(l).unwrap());
			(v.get("id").and_then(Tv::str).unwrap().to_string(), v)
		}).collect();
		each_case(set, false, |id, case, out| {
			// the oracle's `scatter-items` row (shard 0) has no input recipe
			let Some(c) = inputs.get(id) else { return };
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
fn expand_box_report() {
	for set in &sets() {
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
fn points_and_copies() {
	for set in &sets() {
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
fn views_and_reference() {
	for set in &sets() {
		each_case(set, true, |_, case, out| {
			let Some(recipe_out) = case.get("keeping").or(case.get("patchKeeping")).and_then(|r| r.get("recipe")).map(Tv::to_value) else { return };
			for view in case.at(&["trace", "views"]).and_then(Tv::arr).unwrap_or(&[]) {
				let (yaw, elevation) = (view.get("yaw").unwrap().num().unwrap(), view.get("elevation").unwrap().num().unwrap());
				let Some(js) = view.at(&["polygons", "ok"]) else { continue };
				// sculptViewPolygons answers { id, polygon, hole } per sample group
				let mine = cc_shape::compare::sculpt_view_polygons(&recipe_out, yaw, elevation);
				diff(js, &Tv::Arr(mine.iter().map(|p| tv(&p.to_json())).collect()), &format!("/views/{yaw}/{elevation}"), out, 8);
			}
			let Some(reference) = case.at(&["trace", "reference"]) else { return };
			let image = reference.get("image").unwrap();
			let Tv::U8(data) = image.get("data").unwrap() else { panic!("image data") };
			let picture = cc_shape::compare::Picture { width: image.get("width").unwrap().num().unwrap() as usize, height: image.get("height").unwrap().num().unwrap() as usize, data };
			if let Some(js) = reference.at(&["mask", "ok"]) {
				diff(js, &tv(&cc_shape::compare::reference_mask(&picture, 40.0, 256).unwrap().to_json()), "/reference/mask", out, 8);
			}
			if let Some(js) = reference.at(&["outline", "ok"]) {
				diff(js, &tv(&cc_shape::compare::measure_reference_outline(&picture, 12).unwrap()), "/reference/outline", out, 8);
			}
			if let Some(js) = reference.at(&["compare", "ok"]) {
				diff(js, &tv(&cc_shape::compare::compare_sculpt_to_reference(&recipe_out, &picture, 0.0, 0.0).unwrap().to_json()), "/reference/compare", out, 8);
			}
			if let Some(js) = reference.at(&["best", "ok"]) {
				diff(js, &tv(&cc_shape::compare::best_view_for_reference(&recipe_out, &picture, &[-45.0, -30.0, -15.0, 0.0, 15.0, 30.0, 45.0], 0.0).unwrap().unwrap().to_json()), "/reference/best", out, 8);
			}
		});
	}
}

/// The reference compare and the multi-view score against the JS original on drawn pictures. The map's oracle draws
/// its reference picture from polygon objects as if they were point lists (every picture blank, every check
/// "threw"), so its traces compare nothing here; `CC_SHAPE_REFERENCE` names a file written by the lane's
/// reference-oracle.mjs (the JS original on the same traced cases, the pictures drawn from the polygons).
#[test]
fn reference_pictures() {
	use cc_shape::compare::{self, Candidate, Comparison, Image};
	let Some(file) = std::env::var_os("CC_SHAPE_REFERENCE") else { return eprintln!("CC_SHAPE_REFERENCE is not set") };
	let text = std::fs::read_to_string(file).expect("reference file");
	let fnv = |bytes: &[u8]| bytes.iter().fold(0x811c9dc5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x01000193));
	let digest = |bytes: &[u8]| Tv::Obj(vec![("n".into(), Tv::Num(bytes.len() as f64)), ("sum".into(), Tv::Num(bytes.iter().map(|&b| b as f64).sum())), ("fnv".into(), Tv::Num(fnv(bytes) as f64))]);
	let sheet = |c: &Comparison| {
		let mut fields = vec![("width".into(), Tv::Num(c.sheet.width as f64)), ("height".into(), Tv::Num(c.sheet.height as f64))];
		if let Tv::Obj(d) = digest(&c.sheet.data) {
			fields.extend(d);
		}
		Tv::Obj(fields)
	};
	let comparison = |c: &Comparison| Tv::Obj(vec![("report".into(), tv(&c.report)), ("sheet".into(), sheet(c))]);
	let attempt = |r: Result<Tv, String>| match r {
		Ok(v) => Tv::Obj(vec![("ok".into(), v)]),
		Err(e) => Tv::Obj(vec![("threw".into(), Tv::Str(e))]),
	};
	let (mut checked, mut failed) = (0, Vec::new());
	for line in text.lines().filter(|l| !l.is_empty()) {
		let row = Tv::from_value(&cc_doc::json::parse(line).unwrap());
		let recipe = row.get("recipe").unwrap().to_value();
		let pictures: Vec<(f64, Image)> = row
			.get("pictures")
			.and_then(Tv::arr)
			.unwrap()
			.iter()
			.map(|p| {
				let data = base64(p.get("data").and_then(Tv::str).unwrap());
				(p.get("yaw").unwrap().num().unwrap(), Image { width: p.get("width").unwrap().num().unwrap() as usize, height: p.get("height").unwrap().num().unwrap() as usize, data })
			})
			.collect();
		let front = pictures[0].1.picture();
		let mut out = Vec::new();
		let mask = attempt(compare::reference_mask(&front, 40.0, 256).map(|m| {
			let mut image = vec![("width".into(), Tv::Num(m.image.width as f64)), ("height".into(), Tv::Num(m.image.height as f64))];
			if let Tv::Obj(d) = digest(&m.image.data) {
				image.extend(d);
			}
			Tv::Obj(vec![
				("width".into(), Tv::Num(m.width as f64)),
				("height".into(), Tv::Num(m.height as f64)),
				("source".into(), Tv::Str(m.source.into())),
				("mask".into(), digest(&m.mask)),
				("image".into(), Tv::Obj(image)),
			])
		}));
		diff(row.get("mask").unwrap(), &mask, "/mask", &mut out, 8);
		diff(row.get("outline").unwrap(), &attempt(compare::measure_reference_outline(&front, 12).map(|o| tv(&o))), "/outline", &mut out, 8);
		diff(row.get("compare").unwrap(), &attempt(compare::compare_sculpt_to_reference(&recipe, &front, 0.0, 0.0).map(|c| comparison(&c))), "/compare", &mut out, 8);
		diff(
			row.get("best").unwrap(),
			&attempt(compare::best_view_for_reference(&recipe, &front, &compare::DEFAULT_YAWS, 0.0).map(|c| c.as_ref().map_or(Tv::Null, comparison))),
			"/best",
			&mut out,
			8,
		);
		let parts = recipe.get("parts").and_then(cc_shape::Json::as_arr).unwrap();
		let last = parts.last().unwrap().get("id").cloned().unwrap();
		let first_root = parts.iter().find(|p| p.get("parent").is_none()).and_then(|p| p.get("id")).cloned().unwrap_or(cc_shape::Json::Null);
		let edits = |e: &str| cc_doc::json::parse(e).unwrap();
		let candidates = [
			Candidate { label: cc_shape::Json::str("smaller"), edits: cc_doc::json::parse(&format!("[{{\"remove\":{}}}]", last.to_json())).unwrap() },
			Candidate { label: cc_shape::Json::str("bad"), edits: edits(r#"[{"set":"no-such-part","size":[1,1,1]}]"#) },
			Candidate { label: cc_shape::Json::str("root"), edits: cc_doc::json::parse(&format!("[{{\"remove\":{}}}]", first_root.to_json())).unwrap() },
		];
		let views: Vec<cc_shape::views::View> = pictures.iter().map(|(yaw, image)| cc_shape::views::View { yaw: *yaw, image: image.clone(), weight: None }).collect();
		let scored = cc_shape::views::score_sculpt_against_views(&recipe, &views, 0.0, Some(&candidates)).map(|s| {
			let result = |r: &cc_shape::Json| {
				let report = r.get("report").unwrap();
				let sheet = r.get("sheet").unwrap();
				let data: Vec<u8> = sheet.get("data").and_then(cc_shape::Json::as_arr).unwrap().iter().map(|v| v.as_f64().unwrap() as u8).collect();
				let mut fields = vec![("width".into(), tv(sheet.get("width").unwrap())), ("height".into(), tv(sheet.get("height").unwrap()))];
				if let Tv::Obj(d) = digest(&data) {
					fields.extend(d);
				}
				Tv::Obj(vec![("report".into(), tv(report)), ("sheet".into(), Tv::Obj(fields))])
			};
			let ranked = s.get("ranked").and_then(cc_shape::Json::as_arr).unwrap().iter().map(|r| Tv::Obj(vec![("label".into(), tv(r.get("label").unwrap())), ("result".into(), result(r.get("result").unwrap()))])).collect();
			Tv::Obj(vec![("result".into(), result(s.get("result").unwrap())), ("ranked".into(), Tv::Arr(ranked)), ("refused".into(), tv(s.get("refused").unwrap()))])
		});
		diff(row.get("views").unwrap(), &attempt(scored), "/views", &mut out, 8);
		checked += 1;
		if !out.is_empty() {
			failed.push(format!("{}: {}", row.get("id").and_then(Tv::str).unwrap(), out.join(" | ")));
		}
	}
	eprintln!("reference: {checked} cases checked, {} differ", failed.len());
	assert!(failed.is_empty(), "{} of {checked} differ:\n{}", failed.len(), failed.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
}

fn base64(text: &str) -> Vec<u8> {
	let value = |c: u8| match c {
		b'A'..=b'Z' => c - b'A',
		b'a'..=b'z' => c - b'a' + 26,
		b'0'..=b'9' => c - b'0' + 52,
		b'+' => 62,
		_ => 63,
	};
	let clean: Vec<u8> = text.bytes().filter(|&c| c != b'=').collect();
	let mut out = Vec::with_capacity(clean.len() * 3 / 4);
	for chunk in clean.chunks(4) {
		let v: Vec<u32> = chunk.iter().map(|&c| value(c) as u32).collect();
		let n = v.iter().enumerate().fold(0u32, |acc, (i, &x)| acc | (x << (18 - 6 * i)));
		for k in 0..chunk.len() - 1 {
			out.push((n >> (16 - 8 * k)) as u8);
		}
	}
	out
}

/// Time of the lane's modules over every case of the three sets (the same steps the lane's notes time in the JS
/// original with time-recipe.mjs): keeping read, refusal path and example, then on a kept recipe the box, the two
/// reports, the expansion and every drawn part's samples and repeat copies.
///   CC_SHAPE_CASES=<corpus> cargo test -j 2 --release -p cc-shape --test recipe timing -- --ignored --nocapture
#[test]
#[ignore = "timing: run by hand with CC_SHAPE_CASES"]
fn timing() {
	use cc_shape::Json;
	let Some(dir) = std::env::var_os("CC_SHAPE_CASES") else { return eprintln!("CC_SHAPE_CASES is not set") };
	for set in &sets() {
		let text = std::fs::read_to_string(std::path::Path::new(&dir).join(format!("cases-{set}.jsonl"))).unwrap();
		let cases: Vec<Json> = text.lines().filter(|l| !l.is_empty()).map(|l| cc_doc::json::parse(l).unwrap()).collect();
		let started = std::time::Instant::now();
		let mut kept = 0;
		for c in &cases {
			let input = c.get("input").unwrap();
			let recipe_in = input.get("recipe").cloned().unwrap_or(Json::Null);
			let result = match input.get("edits") {
				Some(edits) => recipe_partial::patch_sculpt_recipe_keeping(&recipe_in, edits),
				None => recipe_partial::normalize_sculpt_recipe_keeping(&recipe_in),
			};
			for r in result.get("skipped").and_then(Json::as_arr).unwrap_or(&[]).iter().chain(std::iter::once(&result)) {
				std::hint::black_box((refusal_path::sculpt_refusal_path(r.get("path").and_then(Json::as_str)), shape_examples::sculpt_refusal_example(r.get("example").and_then(Json::as_str))));
			}
			let Some(recipe) = result.get("recipe").filter(|_| result.get("ok") == Some(&Json::Bool(true))) else { continue };
			kept += 1;
			std::hint::black_box((recipe::sculpt_bounds(recipe), recipe::sculpt_standing_box(recipe)));
			std::hint::black_box((report::sculpt_build_report(recipe, None), report::sculpt_build_report(recipe, Some(120)), report::sculpt_surface_report(recipe, None)));
			for part in recipe::expand_sculpt_parts(recipe) {
				let shape = part.get("shape").and_then(Json::as_str).unwrap();
				std::hint::black_box(((cc_shape::shapes::shape_spec(shape).unwrap().samples)(&part), cc_shape::repeat::repeat_copies(&part)));
			}
		}
		eprintln!("timing {set}: {} cases, {kept} kept, {} ms", cases.len(), started.elapsed().as_millis());
	}
}
