//! Lane shapes-solids against the JS original's traces: each traced part's geometry before detail (`raw`), with
//! the point lists of lane shapes-recipe taken from the trace. Remove the `#[ignore]` when ported.
//!   CC_SHAPE_ORACLE=<corpus>/js-a cargo test -j 2 -p cc-shape --test solids
mod support;

use cc_shape::geometry_shapes;
use cc_shape::oracle::Tv;
use support::{diff_geometry, each_case, expanded_part, traced_parts};

fn points2(t: &Tv) -> Vec<[f64; 2]> {
	t.arr().unwrap().iter().map(|p| { let n = p.nums().unwrap(); [n[0], n[1]] }).collect()
}
fn points3(t: &Tv) -> Vec<[f64; 3]> {
	t.arr().unwrap().iter().map(|p| { let n = p.nums().unwrap(); [n[0], n[1], n[2]] }).collect()
}

#[test]
fn raw_geometry() {
	let started = std::time::Instant::now();
	let mut tally: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
	let mut failures = Vec::new();
	let mut building = std::time::Duration::ZERO;
	for set in ["objects", "calls", "csg"] {
		let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| each_case(set, true, |_, case, out| {
			for row in traced_parts(case) {
				let Some(raw) = row.get("raw") else { continue };
				let id = row.get("id").and_then(Tv::str).unwrap();
				let part = expanded_part(case, id).unwrap();
				let shape = part.get("shape").and_then(cc_shape::Json::as_str).unwrap();
				let Some(js) = raw.geometry() else {
					// The JS threw: the Rust answers the same message as an error.
					let Some(threw) = raw.get("threw").and_then(Tv::str) else { continue };
					if matches!(shape, "lathe" | "tube" | "loft" | "convex") {
						continue;
					}
					let entry = tally.entry(format!("{set} {shape} (JS threw)")).or_default();
					match cc_shape::part_geometry::build_raw(&part) {
						Err(text) if text == threw => entry.0 += 1,
						other => {
							entry.1 += 1;
							out.push(format!("/{id}/raw: the JS threw {threw:?}, the Rust gave {}", match other { Ok(_) => "a geometry".to_string(), Err(t) => format!("{t:?}") }));
						}
					}
					continue;
				};
				let built = std::time::Instant::now();
				let mine = match shape {
					// lathe and tube: the points come from the trace (lane shapes-recipe's functions)
					"lathe" => { let rows = points2(row.at(&["points", "latheRows", "ok"]).unwrap()); geometry_shapes::lathe_geometry_with(&part, &|_| rows.clone()) }
					"tube" => {
						let centre = points3(row.at(&["points", "tubeCentre", "ok"]).unwrap());
						let radii = row.at(&["points", "tubeRadii", "ok"]).unwrap().nums().unwrap();
						geometry_shapes::tube_geometry_with(&part, &|_| centre.clone(), &|_| radii.clone())
					}
					// loft and convex are lane shapes-cut's
					"loft" | "convex" => continue,
					_ => match cc_shape::part_geometry::build_raw(&part) {
						Ok(g) => g,
						Err(text) => {
							tally.entry(format!("{set} {shape}")).or_default().1 += 1;
							out.push(format!("/{id}/raw: the JS built a geometry, the Rust gave {text:?}"));
							continue;
						}
					},
				};
				building += built.elapsed();
				let mut part_out = Vec::new();
				diff_geometry(&js, &mine, &format!("/{id}/raw"), &mut part_out);
				let entry = tally.entry(format!("{set} {shape}")).or_default();
				if part_out.is_empty() { entry.0 += 1 } else { entry.1 += 1 }
				out.extend(part_out);
			}
		})));
		if let Err(e) = run {
			failures.push(e);
		}
	}
	// The sign of this lane: one line per set and shape kind, printed only when the ported builders ran.
	for (key, (same, differ)) in &tally {
		eprintln!("solids-raw {key}: same {same} differ {differ}");
	}
	eprintln!("solids-raw time {:.2} s (building the geometry {:.3} s)", started.elapsed().as_secs_f64(), building.as_secs_f64());
	if let Some(e) = failures.into_iter().next() {
		std::panic::resume_unwind(e);
	}
}

/// The ear cutter on generated polygons the traced parts do not reach (more than 80 points, several holes, snapped
/// coordinates), against the answers of the JS original in `$CC_SHAPE_EARCUT` (a JSON list of
/// `{ data, holes, triangles }`): the same triangle list, index for index.
#[test]
fn earcut_generated() {
	let Ok(file) = std::env::var("CC_SHAPE_EARCUT") else {
		eprintln!("CC_SHAPE_EARCUT is not set: no ear cutting cases checked");
		return;
	};
	let text = std::fs::read_to_string(file).expect("earcut cases");
	let cases = cc_doc::json::parse(&text).expect("earcut json");
	let nums = |v: &cc_shape::Json| v.as_arr().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<f64>>();
	let (mut same, mut differ) = (0, Vec::new());
	for (k, case) in cases.as_arr().unwrap().iter().enumerate() {
		let data = nums(case.get("data").unwrap());
		let holes: Vec<usize> = nums(case.get("holes").unwrap()).into_iter().map(|h| h as usize).collect();
		let js: Vec<usize> = nums(case.get("triangles").unwrap()).into_iter().map(|t| t as usize).collect();
		if cc_shape::earcut::earcut(&data, &holes, 2) == Ok(js) { same += 1 } else { differ.push(k) }
	}
	eprintln!("solids-earcut generated: same {same} differ {}", differ.len());
	assert!(differ.is_empty(), "differ: {differ:?}");
}
