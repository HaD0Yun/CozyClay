//! Lane shapes-cut against the JS original's traces: the solid steps (each tool's geometry and matrix from the
//! trace), loft and convex geometry (points from the trace). Remove an `#[ignore]` when its module is ported.
//!   CC_SHAPE_ORACLE=<corpus>/js-a cargo test -j 2 -p cc-shape --test cut
//! The surface distance of a solid step (every vertex within 1e-4 of the diagonal of the other's surface) is
//! measured by compare.mjs on the runner's output; this test checks the rest of the solid pass line.
mod support;

use cc_shape::buffer::Geometry;
use cc_shape::oracle::Tv;
use support::{diff, diff_geometry, diff_solid, each_case, expanded_part, expanded_parts, traced_parts};

#[test]
fn solid_steps() {
	// every set is run and summed before the first difference fails the test
	let mut failed = Vec::new();
	for set in ["csg", "objects", "calls"] {
		// per set: solid parts, parts that pass, parts with the JS's vertex and triangle counts, time in the kernel
		let (mut solids, mut pass, mut same_counts, mut time) = (0usize, 0usize, 0usize, std::time::Duration::ZERO);
		let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| each_case(set, true, |_, case, out| {
			let parts = expanded_parts(case);
			for row in traced_parts(case) {
				let Some(solid) = row.get("solid") else { continue };
				let id = row.get("id").and_then(Tv::str).unwrap();
				let part = expanded_part(case, id).unwrap();
				let input = row.get("detailed").or(row.get("raw")).and_then(Tv::geometry).unwrap();
				let tools = solid.get("tools").and_then(Tv::arr).unwrap();
				// each tool's own geometry (before its matrix) as the JS built it
				let build = |step: &cc_shape::Json| -> Result<Geometry, String> {
					let sid = step.get("id").and_then(cc_shape::Json::as_str).unwrap();
					let t = tools.iter().find(|t| t.get("id").and_then(Tv::str) == Some(sid)).ok_or("no tool")?;
					t.get("geometry").and_then(Tv::geometry).ok_or_else(|| t.at(&["geometry", "threw"]).and_then(Tv::str).unwrap_or("no geometry").to_string())
				};
				let mut warn = Vec::new();
				let started = std::time::Instant::now();
				let mine = cc_shape::csg::cut_sculpt_geometry(input, &part, &parts, &build, &mut warn);
				time += started.elapsed();
				let before = out.len();
				diff(solid.get("warnings").unwrap(), &Tv::Arr(warn.into_iter().map(Tv::Str).collect()), &format!("/{id}/warnings"), out, 8);
				let js = solid.get("output").and_then(Tv::geometry).unwrap();
				diff_solid(&js, &mine, &format!("/{id}/output"), out);
				solids += 1;
				pass += (out.len() == before) as usize;
				let counts = |g: &Geometry| (g.attribute("position").map_or(0, |a| a.count()), g.index.as_ref().map_or(0, |i| i.len() / 3));
				same_counts += (counts(&js) == counts(&mine)) as usize;
			}
		})));
		if run.is_err() {
			failed.push(set);
		}
		eprintln!("{set}: solid parts {solids}, pass {pass}, same vertex and triangle counts {same_counts}, kernel time {:.2} s", time.as_secs_f64());
	}
	assert!(failed.is_empty(), "sets with differences: {failed:?}");
}

#[test]
fn loft_and_convex() {
	for set in ["objects", "calls", "csg"] {
		// per set: loft and convex parts checked
		let (mut lofts, mut convexes) = (0usize, 0usize);
		each_case(set, true, |_, case, out| {
			for row in traced_parts(case) {
				let Some(js) = row.get("raw").and_then(Tv::geometry) else { continue };
				let id = row.get("id").and_then(Tv::str).unwrap();
				let part = expanded_part(case, id).unwrap();
				let p3 = |t: &Tv| t.arr().unwrap().iter().map(|p| { let n = p.nums().unwrap(); [n[0], n[1], n[2]] }).collect::<Vec<_>>();
				let mine = match part.get("shape").and_then(cc_shape::Json::as_str) {
					Some("loft") => {
						let traced = row.at(&["points", "loftRings", "ok"]).unwrap();
						let rings = cc_shape::loft_rings::LoftRings {
							rings: traced.get("rings").unwrap().arr().unwrap().iter().map(p3).collect(),
							at: traced.get("at").unwrap().nums().unwrap().into_iter().map(|a| a as usize).collect(),
						};
						lofts += 1;
						cc_shape::geometry_loft_convex::loft_geometry_with(&part, &rings)
					}
					Some("convex") => {
						convexes += 1;
						cc_shape::geometry_loft_convex::convex_geometry_with(&part, &p3(row.at(&["points", "convexPoints", "ok"]).unwrap()))
					}
					_ => continue,
				};
				diff_geometry(&js, &mine, &format!("/{id}/raw"), out);
			}
		});
		eprintln!("{set}: loft parts {lofts}, convex parts {convexes}");
	}
}
