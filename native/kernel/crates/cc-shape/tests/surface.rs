//! Lane shapes-surface against the JS original's traces: detail, gradient colours, scatter instances and items,
//! the thumbnail camera, the group assembly (other lanes' steps given from the trace). Remove an `#[ignore]` when
//! its module is ported.
//!   CC_SHAPE_ORACLE=<corpus>/js-a cargo test -j 2 -p cc-shape --test surface
mod support;

use cc_shape::buffer::Geometry;
use cc_shape::oracle::Tv;
use support::{diff, diff_geometry, diff_solid, each_case, expanded_part, expanded_parts, traced_parts};

#[test]
fn detail() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, true, |_, case, out| {
			for row in traced_parts(case) {
				let (Some(raw), Some(js)) = (row.get("raw").and_then(Tv::geometry), row.get("detailed").and_then(Tv::geometry)) else { continue };
				let id = row.get("id").and_then(Tv::str).unwrap();
				let part = expanded_part(case, id).unwrap();
				diff_geometry(&js, &cc_shape::detail::apply_sculpt_detail(raw, &part), &format!("/{id}/detailed"), out);
			}
		});
	}
}

#[test]
fn colours_and_scatter() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, true, |_, case, out| {
			for row in traced_parts(case) {
				let id = row.get("id").and_then(Tv::str).unwrap();
				let part = expanded_part(case, id).unwrap();
				if let Some(js) = row.get("colours") {
					let mut g = row.get("detailed").or(row.get("raw")).and_then(Tv::geometry).unwrap();
					cc_shape::colours::apply_gradient_colours(&mut g, &part);
					diff(js, &Tv::F32(g.attribute("color").map(|a| a.array.clone()).unwrap_or_default()), &format!("/{id}/colours"), out, 8);
				}
				if let Some(js) = row.get("scatter") {
					let s = cc_shape::scatter::scatter_mesh(&part);
					diff(js.get("matrix").unwrap(), &Tv::F32(s.matrices.clone()), &format!("/{id}/scatter/matrix"), out, 8);
					let b = Tv::Obj(vec![("min".into(), Tv::Arr(s.bounding_box.min.iter().map(|&x| Tv::Num(x)).collect())), ("max".into(), Tv::Arr(s.bounding_box.max.iter().map(|&x| Tv::Num(x)).collect()))]);
					diff(js.get("boundingBox").unwrap(), &b, &format!("/{id}/scatter/box"), out, 8);
					if let Some(c) = js.get("color").filter(|c| !matches!(c, Tv::Null)) {
						diff(c, &Tv::F32(cc_shape::colours::instance_colours(&s.matrices, s.count, &part)), &format!("/{id}/scatter/color"), out, 8);
					}
				}
			}
		});
	}
	let Some(dir) = cc_shape::oracle::oracle_dir("objects") else { return };
	let items = cc_shape::oracle::read_case(&dir, "scatter-items").expect("scatter-items case");
	let mut out = Vec::new();
	for name in cc_shape::scatter_shape::SCATTER_ITEMS {
		let js = items.at(&["items", name]).unwrap();
		let mine = cc_shape::scatter_items::scatter_item(name);
		diff_geometry(&js.get("geometry").and_then(Tv::geometry).unwrap(), &mine.geometry, &format!("/{name}/geometry"), &mut out);
		diff(js.get("points").unwrap(), &Tv::F64(mine.points.clone()), &format!("/{name}/points"), &mut out, 8);
	}
	assert!(out.is_empty(), "{}", out.join("\n"));
}

#[test]
fn thumb_camera() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, false, |_, case, out| {
			let Some(thumb) = case.get("thumb") else { return };
			let bounds = thumb.get("box").filter(|b| !matches!(b, Tv::Null)).map(|b| {
				let (min, max) = (b.get("min").unwrap().nums().unwrap(), b.get("max").unwrap().nums().unwrap());
				([min[0], min[1], min[2]], [max[0], max[1], max[2]])
			});
			let c = cc_shape::thumb::sculpt_thumb_camera(bounds, 35.0, 15.0, 30.0);
			let v = |a: &[f64]| Tv::Arr(a.iter().map(|&x| Tv::Num(x)).collect());
			let mine = Tv::Obj(vec![("position".into(), v(&c.position)), ("target".into(), v(&c.target)), ("fov".into(), Tv::Num(c.fov)), ("near".into(), Tv::Num(c.near)), ("far".into(), Tv::Num(c.far))]);
			diff(thumb.get("camera").unwrap(), &mine, "/thumb/camera", out, 8);
		});
	}
}

#[test]
fn group_from_traced_steps() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, true, |_, case, out| {
			let Some(js_group) = case.get("group").and_then(Tv::arr) else { return };
			let parts = expanded_parts(case);
			let traced = traced_parts(case);
			let row = |id: &str| traced.iter().find(|r| r.get("id").and_then(Tv::str) == Some(id));
			// the part geometry (lane shapes-solids, with detail) and its solid steps' answer (lane shapes-cut) from the trace
			let part_geometry = |p: &cc_shape::Json| -> Result<Geometry, String> {
				let id = p.get("id").and_then(cc_shape::Json::as_str).unwrap();
				let r = row(id).ok_or("not traced")?;
				r.get("detailed").or(r.get("raw")).and_then(Tv::geometry).ok_or_else(|| "no geometry".to_string())
			};
			let cut = |g: Geometry, p: &cc_shape::Json, _: &[cc_shape::Json], warn: &mut Vec<String>| -> Geometry {
				let id = p.get("id").and_then(cc_shape::Json::as_str).unwrap();
				match row(id).and_then(|r| r.get("solid")) {
					Some(s) => {
						for w in s.get("warnings").and_then(Tv::arr).unwrap_or(&[]) {
							warn.push(w.str().unwrap().to_string());
						}
						s.get("output").and_then(Tv::geometry).unwrap()
					}
					None => g,
				}
			};
			let transmission = |p: &cc_shape::Json| if p.get("material").and_then(cc_shape::Json::as_str) == Some("glass") { 1.0 } else { 0.0 };
			// the repeat copies (lane shapes-recipe) from the trace
			let repeat_copies = |p: &cc_shape::Json| -> Vec<cc_shape::buffer::Mat4> {
				let id = p.get("id").and_then(cc_shape::Json::as_str).unwrap();
				let copies = row(id).and_then(|r| r.at(&["repeatCopies", "ok"])).and_then(Tv::arr).unwrap_or(&[]);
				copies.iter().map(|m| { let v = m.nums().unwrap(); let mut out = [0.0; 16]; out.copy_from_slice(&v[..16]); out }).collect()
			};
			let steps = cc_shape::group::GroupSteps { part_geometry: &part_geometry, cut: &cut, transmission: &transmission, repeat_copies: &repeat_copies };
			let mut warn = Vec::new();
			let mine = cc_shape::group::build_sculpt_group_with(&parts, &steps, &mut warn);
			if mine.len() != js_group.len() {
				out.push(format!("/group: js {} meshes rust {}", js_group.len(), mine.len()));
				return;
			}
			for (js, m) in js_group.iter().zip(&mine) {
				let path = format!("/group/{}", m.name);
				let v = |a: &[f64]| Tv::Arr(a.iter().map(|&x| Tv::Num(x)).collect());
				diff(js.get("name").unwrap(), &Tv::Str(m.name.clone()), &path, out, 8);
				diff(js.get("position").unwrap(), &v(&m.position), &format!("{path}/position"), out, 8);
				diff(js.get("quaternion").unwrap(), &v(&m.quaternion), &format!("{path}/quaternion"), out, 8);
				diff(js.get("scale").unwrap(), &v(&m.scale), &format!("{path}/scale"), out, 8);
				diff(js.get("castShadow").unwrap(), &Tv::Bool(m.cast_shadow), &format!("{path}/castShadow"), out, 8);
				diff(js.get("receiveShadow").unwrap(), &Tv::Bool(m.receive_shadow), &format!("{path}/receiveShadow"), out, 8);
				diff(js.get("kind").unwrap(), &Tv::Str(if m.instanced { "instanced" } else { "mesh" }.into()), &format!("{path}/kind"), out, 8);
				diff(js.get("vertexColors").unwrap(), &Tv::Arr(vec![Tv::Bool(m.vertex_colors)]), &format!("{path}/vertexColors"), out, 8);
				diff(js.get("solidSteps").unwrap(), &Tv::Arr(m.solid_steps.iter().cloned().map(Tv::Str).collect()), &format!("{path}/solidSteps"), out, 8);
				if let (Some(ji), Some(mi)) = (js.get("instances"), &m.instances) {
					let b = Tv::Obj(vec![("min".into(), v(&mi.bounding_box.min)), ("max".into(), v(&mi.bounding_box.max))]);
					let mine = Tv::Obj(vec![("count".into(), Tv::Num(mi.count as f64)), ("matrix".into(), Tv::F32(mi.matrix.clone())), ("color".into(), mi.color.clone().map(Tv::F32).unwrap_or(Tv::Null)), ("boundingBox".into(), b)]);
					diff(ji, &mine, &format!("{path}/instances"), out, 8);
				} else if js.get("instances").is_some() != m.instances.is_some() {
					out.push(format!("{path}/instances: js {} rust {}", js.get("instances").is_some(), m.instances.is_some()));
				}
				let js_geometry = js.get("geometry").and_then(Tv::geometry).unwrap();
				if m.solid_steps.is_empty() { diff_geometry(&js_geometry, &m.geometry, &format!("{path}/geometry"), out) } else { diff_solid(&js_geometry, &m.geometry, &format!("{path}/geometry"), out) }
			}
			diff(case.get("warnings").unwrap(), &Tv::Arr(warn.into_iter().map(Tv::Str).collect()), "/warnings", out, 8);
		});
	}
}
