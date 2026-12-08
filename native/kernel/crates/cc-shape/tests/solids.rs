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
#[ignore = "shapes-solids: remove when part_geometry.rs, geometry_shapes.rs and the three generators are ported"]
fn raw_geometry() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, true, |_, case, out| {
			for row in traced_parts(case) {
				let Some(js) = row.get("raw").and_then(Tv::geometry) else { continue };
				let id = row.get("id").and_then(Tv::str).unwrap();
				let part = expanded_part(case, id).unwrap();
				let shape = part.get("shape").and_then(cc_shape::Json::as_str).unwrap();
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
					_ => cc_shape::part_geometry::build_raw(&part).expect("a builder"),
				};
				diff_geometry(&js, &mine, &format!("/{id}/raw"), out);
			}
		});
	}
}
