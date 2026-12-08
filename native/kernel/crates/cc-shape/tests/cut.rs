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
#[ignore = "shapes-cut: remove when csg.rs and solid/ are ported"]
fn solid_steps() {
	for set in ["csg", "objects", "calls"] {
		each_case(set, true, |_, case, out| {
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
				let mine = cc_shape::csg::cut_sculpt_geometry(input, &part, &parts, &build, &mut warn);
				diff(solid.get("warnings").unwrap(), &Tv::Arr(warn.into_iter().map(Tv::Str).collect()), &format!("/{id}/warnings"), out, 8);
				let js = solid.get("output").and_then(Tv::geometry).unwrap();
				diff_solid(&js, &mine, &format!("/{id}/output"), out);
			}
		});
	}
}

#[test]
#[ignore = "shapes-cut: remove when geometry_loft_convex.rs, three_loft.rs and three_convex.rs are ported"]
fn loft_and_convex() {
	for set in ["objects", "calls", "csg"] {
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
						cc_shape::geometry_loft_convex::loft_geometry_with(&part, &rings)
					}
					Some("convex") => cc_shape::geometry_loft_convex::convex_geometry_with(&part, &p3(row.at(&["points", "convexPoints", "ok"]).unwrap())),
					_ => continue,
				};
				diff_geometry(&js, &mine, &format!("/{id}/raw"), out);
			}
		});
	}
}
