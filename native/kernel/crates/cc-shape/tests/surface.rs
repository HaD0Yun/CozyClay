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
			// the thumbnail's box (Box3.setFromObject of the group)
			let b = cc_shape::group::group_box(&mine);
			let v = |a: &[f64]| Tv::Arr(a.iter().map(|&x| Tv::Num(x)).collect());
			let mine_box = if b.is_empty() { Tv::Null } else { Tv::Obj(vec![("min".into(), v(&b.min)), ("max".into(), v(&b.max))]) };
			diff(case.at(&["thumb", "box"]).unwrap(), &mine_box, "/thumb/box", out, 8);
		});
	}
}

/// `buildSculptGroup(recipe, { materialFor })`, the flat display mode, against the JS's digests of it
/// ($CC_SHAPE_FLAT/<set>/<id>.json, written by the reviewer's `flat.mjs` for every traced case): no gradient
/// colours and no instance tints, vertexColors off, castShadow from the given material (no transmission). The part
/// geometry, solid answers and repeat copies come from the trace as in `group_from_traced_steps`.
#[test]
fn group_flat_from_traced_steps() {
	let Ok(flat) = std::env::var("CC_SHAPE_FLAT") else {
		eprintln!("CC_SHAPE_FLAT is not set: the flat display mode is not checked");
		return;
	};
	for set in ["objects", "calls", "csg"] {
		each_case(set, true, |id, case, out| {
			let Ok(text) = std::fs::read_to_string(format!("{flat}/{set}/{id}.json")) else { return };
			let js = Tv::from_value(&cc_doc::json::parse(&text).expect("flat json"));
			let Some(js_meshes) = js.get("meshes").and_then(Tv::arr) else { return };
			let parts = expanded_parts(case);
			let traced = traced_parts(case);
			let row = |id: &str| traced.iter().find(|r| r.get("id").and_then(Tv::str) == Some(id));
			let part_geometry = |p: &cc_shape::Json| -> Result<Geometry, String> {
				let r = row(p.get("id").and_then(cc_shape::Json::as_str).unwrap()).ok_or("not traced")?;
				r.get("detailed").or(r.get("raw")).and_then(Tv::geometry).ok_or_else(|| "no geometry".to_string())
			};
			let cut = |g: Geometry, p: &cc_shape::Json, _: &[cc_shape::Json], _: &mut Vec<String>| -> Geometry {
				match row(p.get("id").and_then(cc_shape::Json::as_str).unwrap()).and_then(|r| r.get("solid")) {
					Some(s) => s.get("output").and_then(Tv::geometry).unwrap(),
					None => g,
				}
			};
			let transmission = |_: &cc_shape::Json| 0.0;
			let repeat_copies = |p: &cc_shape::Json| -> Vec<cc_shape::buffer::Mat4> {
				let copies = row(p.get("id").and_then(cc_shape::Json::as_str).unwrap()).and_then(|r| r.at(&["repeatCopies", "ok"])).and_then(Tv::arr).unwrap_or(&[]);
				copies.iter().map(|m| { let v = m.nums().unwrap(); let mut o = [0.0; 16]; o.copy_from_slice(&v[..16]); o }).collect()
			};
			let steps = cc_shape::group::GroupSteps { part_geometry: &part_geometry, cut: &cut, transmission: &transmission, repeat_copies: &repeat_copies };
			let mine = cc_shape::group::try_build_sculpt_group_flat_with(&parts, &steps, &mut Vec::new()).expect("flat group");
			if mine.len() != js_meshes.len() {
				out.push(format!("/flat: js {} meshes rust {}", js_meshes.len(), mine.len()));
				return;
			}
			for (j, m) in js_meshes.iter().zip(&mine) {
				let path = format!("/flat/{}", m.name);
				diff(j.get("name").unwrap(), &Tv::Str(m.name.clone()), &path, out, 8);
				diff(j.get("kind").unwrap(), &Tv::Str(if m.instanced { "instanced" } else { "mesh" }.into()), &format!("{path}/kind"), out, 8);
				diff(j.get("castShadow").unwrap(), &Tv::Bool(m.cast_shadow), &format!("{path}/castShadow"), out, 8);
				diff(j.get("vertexColors").unwrap(), &Tv::Bool(m.vertex_colors), &format!("{path}/vertexColors"), out, 8);
				let tint = m.instances.as_ref().and_then(|i| i.color.as_ref()).map(|_| Tv::Str("set".into())).unwrap_or(Tv::Null);
				diff(j.get("instanceColor").unwrap(), &tint, &format!("{path}/instanceColor"), out, 8);
				let Some(Tv::Obj(attributes)) = j.at(&["geometry", "digest", "attributes"]) else { continue };
				let js_names: Vec<&String> = attributes.iter().map(|(k, _)| k).collect();
				let rs_names: Vec<&String> = m.geometry.attributes.iter().map(|(k, _)| k).collect();
				if js_names != rs_names {
					out.push(format!("{path}/attributes: js {js_names:?} rust {rs_names:?}"));
					continue;
				}
				for (name, a) in &m.geometry.attributes {
					diff_digest(j.at(&["geometry", "digest", "attributes", name, "digest"]).unwrap(), &a.array, a.size, &format!("{path}/{name}"), out);
				}
			}
		});
	}
}

/// `mesh.mjs` `arrayDigest(array, size)`: count and per component min, max, sum, sum of squares (float64 sums).
fn digest(array: &[f32], size: usize) -> (usize, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
	let n = size.max(1);
	let (mut min, mut max, mut sum, mut sumsq) = (vec![f64::INFINITY; n], vec![f64::NEG_INFINITY; n], vec![0.0; n], vec![0.0; n]);
	for (i, &v) in array.iter().enumerate() {
		let (k, v) = (i % n, v as f64);
		if v < min[k] {
			min[k] = v;
		}
		if v > max[k] {
			max[k] = v;
		}
		sum[k] += v;
		sumsq[k] += v * v;
	}
	(if size == 0 { array.len() } else { array.len() / size }, min, max, sum, sumsq)
}

/// `compare.mjs` `diffDigest`: a JS digest against the Rust array's.
fn diff_digest(js: &Tv, rs: &[f32], size: usize, path: &str, out: &mut Vec<String>) {
	let (count, min, max, sum, sumsq) = digest(rs, size);
	if js.get("count").and_then(Tv::num) != Some(count as f64) {
		out.push(format!("{path}/count: js {:?} rust {count}", js.get("count")));
		return;
	}
	let (jmin, jmax) = (js.get("min").unwrap().nums().unwrap(), js.get("max").unwrap().nums().unwrap());
	let largest = jmin.iter().chain(&jmax).fold(0f64, |m, v| m.max(v.abs()));
	let near = |a: f64, b: f64, scale: f64| a == b || (a - b).abs() <= support::TOL * scale.max(a.abs()).max(b.abs());
	for (name, j, r, scale) in [("min", &jmin, &min, 1.0), ("max", &jmax, &max, 1.0), ("sum", &js.get("sum").unwrap().nums().unwrap(), &sum, count as f64 * largest), ("sumsq", &js.get("sumsq").unwrap().nums().unwrap(), &sumsq, count as f64 * largest * largest)] {
		for (i, (a, b)) in j.iter().zip(r.iter()).enumerate() {
			if !near(*a, *b, scale.max(1.0)) {
				out.push(format!("{path}/{name}/{i}: js {a} rust {b}"));
			}
		}
	}
}

/// Every scatter mesh of every case (traced or not: untraced ones against the JS digests): the instance matrices,
/// colours and fitted box, the item geometry and vertexColors. Needs only the expanded part.
#[test]
fn scatter_every_case() {
	for set in ["objects", "calls", "csg"] {
		each_case(set, false, |_, case, out| {
			let Some(group) = case.get("group").and_then(Tv::arr) else { return };
			for mesh in group.iter().filter(|m| m.get("kind").and_then(Tv::str) == Some("instanced")) {
				let name = mesh.get("name").and_then(Tv::str).unwrap();
				let part = expanded_part(case, name).unwrap();
				let s = cc_shape::scatter::scatter_mesh(&part);
				let color = cc_shape::colours::instance_colours(&s.matrices, s.count, &part);
				let ji = mesh.get("instances").unwrap();
				let path = format!("/group/{name}/instances");
				for (key, mine, size) in [("matrix", &s.matrices, 16), ("color", &color, 3)] {
					match ji.get(key).unwrap() {
						Tv::F32(a) => diff(&Tv::F32(a.clone()), &Tv::F32(mine.clone()), &format!("{path}/{key}"), out, 8),
						other => diff_digest(other.get("digest").unwrap(), mine, size, &format!("{path}/{key}"), out),
					}
				}
				let v = |a: &[f64]| Tv::Arr(a.iter().map(|&x| Tv::Num(x)).collect());
				diff(ji.get("boundingBox").unwrap(), &Tv::Obj(vec![("min".into(), v(&s.bounding_box.min)), ("max".into(), v(&s.bounding_box.max))]), &format!("{path}/boundingBox"), out, 8);
				diff(ji.get("count").unwrap(), &Tv::Num(s.count as f64), &format!("{path}/count"), out, 8);
				diff(mesh.get("vertexColors").unwrap(), &Tv::Arr(vec![Tv::Bool(s.geometry.has_attribute("color"))]), &format!("/group/{name}/vertexColors"), out, 8);
				let geometry = mesh.get("geometry").unwrap();
				if part.get("repeat").is_none() {
					match geometry.geometry() {
						Some(js) => support::diff_geometry(&js, &s.geometry, &format!("/group/{name}/geometry"), out),
						None => {
							for (attr, a) in &s.geometry.attributes {
								let Some(d) = geometry.at(&["digest", "attributes", attr, "digest"]) else {
									out.push(format!("/group/{name}/geometry/{attr}: not in js"));
									continue;
								};
								diff_digest(d, &a.array, a.size, &format!("/group/{name}/geometry/{attr}"), out);
							}
						}
					}
				}
			}
		});
	}
}

/// Times (run by hand with `--ignored --nocapture`): apply_sculpt_detail on every traced part with detail, and
/// scatter_mesh + instance_colours on every scatter mesh of every case, the inputs the JS timing (notes) uses.
#[test]
#[ignore = "timing, run by hand"]
fn timing() {
	let (mut detail, mut detail_n, mut scatter, mut scatter_n) = (std::time::Duration::ZERO, 0, std::time::Duration::ZERO, 0);
	for set in ["objects", "calls", "csg"] {
		each_case(set, false, |_, case, _| {
			for row in traced_parts(case) {
				let (Some(raw), Some(_)) = (row.get("raw").and_then(Tv::geometry), row.get("detailed")) else { continue };
				let part = expanded_part(case, row.get("id").and_then(Tv::str).unwrap()).unwrap();
				let t = std::time::Instant::now();
				std::hint::black_box(cc_shape::detail::apply_sculpt_detail(raw, &part));
				detail += t.elapsed();
				detail_n += 1;
			}
			for mesh in case.get("group").and_then(Tv::arr).unwrap_or(&[]).iter().filter(|m| m.get("kind").and_then(Tv::str) == Some("instanced")) {
				let part = expanded_part(case, mesh.get("name").and_then(Tv::str).unwrap()).unwrap();
				let t = std::time::Instant::now();
				let s = cc_shape::scatter::scatter_mesh(&part);
				std::hint::black_box(cc_shape::colours::instance_colours(&s.matrices, s.count, &part));
				scatter += t.elapsed();
				scatter_n += 1;
			}
		});
	}
	eprintln!("detail: {detail_n} parts {} ms; scatter: {scatter_n} meshes {} ms", detail.as_millis(), scatter.as_millis());
}
