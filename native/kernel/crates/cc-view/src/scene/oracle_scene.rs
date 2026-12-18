//! The lane's own measure (PORT-screen.md part `draw`, restricted to what this lane draws): every draw the JS page
//! recorded (start draws and frame steps) against `draw_at` + `summary` of the same document, frame and cameras.
//! Compared: the items this lane draws (owner `sceneObjectId` or `characterPick`, or a layer-1 item with no owner:
//! the floor), in traverse order, item by item by the pass line's rule; the lights; background and fog. A sculpt
//! part's item is compared without its geometry summary (its mesh is the shape group's). The other lanes' items (key-light puck,
//! gizmos, editor handles, plan board, camera marks) are not this lane's and are left out on both sides.
//!
//!   CC_VIEW_ORACLE=<corpus>/js-a cargo test -j 2 -p cc-view --lib scene::oracle_scene -- --nocapture
#![allow(dead_code)]

use crate::oracle::{diff, parse_cam, read_json};
use crate::scene::{draw_at, summary, EditorShow};
use crate::types::{Setup, ViewCams};
use cc_doc::json::Value;
use std::collections::BTreeMap;

fn category(item: &Value, doc: &Value) -> Option<String> {
	let owner = item.get("owner").unwrap_or(&Value::Null);
	let scene = doc.get("scene").unwrap_or(&Value::Null);
	if let Some(id) = owner.get("sceneObjectId").and_then(Value::as_str) {
		let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
		let renderer = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id)).and_then(|o| o.get("renderer")).and_then(Value::as_str).unwrap_or("?");
		if renderer == "sculpt" && item.get("layers").and_then(Value::as_f64) == Some(32.0) {
			return Some("object:sculpt-cage".into());
		}
		return Some(format!("object:{renderer}"));
	}
	if let Some(id) = owner.get("characterPick").and_then(Value::as_str) {
		let chars = scene.get("stage").and_then(|s| s.get("characters")).and_then(Value::as_arr).unwrap_or(&[]);
		let model = chars.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id)).and_then(|c| c.get("model")).and_then(Value::as_str).unwrap_or("?");
		return Some(format!("cast:{model}"));
	}
	// the effects' particles (EffectsLayer, an InstancedMesh with no owner) are the picture group's
	if owner.as_obj().map_or(false, |o| o.is_empty()) && item.get("layers").and_then(Value::as_f64) == Some(1.0) && item.get("kind").and_then(Value::as_str) != Some("InstancedMesh") {
		return Some(format!("floor:{}", item.get("kind").and_then(Value::as_str).unwrap_or("")));
	}
	None
}

/// Materials are the picture group's; a sculpt part's geometry is the shape group's mesh (compared once cc-shape
/// lands), so a sculpt part is compared on kind, name, layers, owner, world, shadows, render order and instances.
fn strip(item: &Value, category: &str) -> Value {
	let mut i = item.clone();
	i.remove("materials");
	if category == "object:sculpt" {
		i.remove("geometry");
	}
	i
}

#[test]
fn scene_draws_against_the_js() {
	let Ok(js) = std::env::var("CC_VIEW_ORACLE") else { return };
	let only = std::env::var("CC_VIEW_ONLY").unwrap_or_default();
	let mut names: Vec<String> = std::fs::read_dir(&js).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.ends_with(".json") && !n.starts_with("log-") && n.starts_with(&only)).collect();
	names.sort();
	let setup = Setup { window: [0.0; 2], dpr: 1.0, canvas: [0.0; 4], buffer: [0.0; 2], main_pane: [0.0; 4], inset_pane: [0.0; 4], look_through_shot: false, frame_count: 0 };
	let (mut draws, mut draws_same) = (0, 0);
	let mut cat: BTreeMap<String, (usize, usize)> = BTreeMap::new();
	let (mut lights_same, mut atmo_same) = (0, 0);
	let mut shown = 0;
	let mut order_diff = 0;
	let started = std::time::Instant::now();
	let mut draw_time = 0.0f64;
	for name in &names {
		let out = read_json(&std::path::Path::new(&js).join(name));
		let start = out.get("start").unwrap();
		let mut list: Vec<(Value, Value, Value)> = Vec::new();
		for d in out.get("draws").and_then(Value::as_arr).unwrap_or(&[]) {
			list.push((d.clone(), start.get("doc").unwrap().clone(), start.clone()));
		}
		let mut doc = start.get("doc").unwrap().clone();
		for s in out.get("steps").and_then(Value::as_arr).unwrap_or(&[]) {
			let st = s.get("state").unwrap();
			if st.get("doc").and_then(Value::as_str) != Some("same") {
				doc = st.get("doc").unwrap().clone();
			}
			if let Some(d) = s.get("draw") {
				list.push((d.clone(), doc.clone(), st.clone()));
			}
		}
		for (js_draw, doc, state) in list {
			draws += 1;
			let cams = js_draw.get("cameras").unwrap();
			let view = ViewCams { editor: parse_cam(cams.get("editor").unwrap()).unwrap(), shot: parse_cam(cams.get("shot").unwrap()).unwrap(), look_through_shot: state.get("lookThroughShot").and_then(Value::as_bool).unwrap_or(false) };
			let show = EditorShow { selection: state.get("selection").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|s| s.as_str().map(str::to_string)).collect(), ..Default::default() };
			let frame = js_draw.get("frame").and_then(Value::as_f64).unwrap_or(0.0) as u32;
			let t0 = std::time::Instant::now();
			let got = std::panic::catch_unwind(|| summary(&draw_at(&doc, frame, &view, &setup, &show)));
			draw_time += t0.elapsed().as_secs_f64();
			let Ok(got) = got else {
				if shown < 20 {
					println!("  {name} frame {frame}: panicked");
					shown += 1;
				}
				continue;
			};
			let mut same = true;
			if diff(js_draw.get("lights").unwrap(), got.get("lights").unwrap(), "lights", 1e-5).is_none() {
				lights_same += 1;
			} else {
				same = false;
				if shown < 20 {
					println!("  {name} frame {frame}: {:?}", diff(js_draw.get("lights").unwrap(), got.get("lights").unwrap(), "lights", 1e-5));
					shown += 1;
				}
			}
			let atmo = |d: &Value| Value::obj(vec![("background", d.get("background").cloned().unwrap_or(Value::Null)), ("fog", d.get("fog").cloned().unwrap_or(Value::Null))]);
			if diff(&atmo(&js_draw), &atmo(&got), "atmosphere", 1e-5).is_none() {
				atmo_same += 1;
			} else {
				same = false;
				if shown < 20 {
					println!("  {name} frame {frame}: {:?}", diff(&atmo(&js_draw), &atmo(&got), "atmosphere", 1e-5));
					shown += 1;
				}
			}
			let want: Vec<(String, Value)> = js_draw.get("items").and_then(Value::as_arr).unwrap().iter().filter_map(|i| category(i, &doc).map(|c| (c.clone(), strip(i, &c)))).collect();
			let mine: Vec<(String, Value)> = got.get("items").and_then(Value::as_arr).unwrap().iter().filter_map(|i| category(i, &doc).map(|c| (c.clone(), strip(i, &c)))).collect();
			// traverse order of the lane's items, across categories: the same sequence of categories on both sides
			let seq = |v: &Vec<(String, Value)>| v.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>();
			if seq(&want) != seq(&mine) {
				same = false;
				order_diff += 1;
				if shown < 40 {
					println!("  {name} frame {frame}: the lane's items in another order");
					shown += 1;
				}
			}
			// align by category runs: compare item k of a category with item k of the same category
			let mut by_cat: BTreeMap<String, (Vec<Value>, Vec<Value>)> = BTreeMap::new();
			for (c, i) in want {
				by_cat.entry(c).or_default().0.push(i);
			}
			for (c, i) in mine {
				by_cat.entry(c).or_default().1.push(i);
			}
			for (c, (w, m)) in by_cat {
				let e = cat.entry(c.clone()).or_default();
				for k in 0..w.len().max(m.len()) {
					e.0 += 1;
					let d = match (w.get(k), m.get(k)) {
						(Some(a), Some(b)) => diff(a, b, &format!("{c}[{k}]"), 1e-5),
						(Some(_), None) => Some((format!("{c}[{k}]"), "item".into(), "missing".into())),
						(None, Some(_)) => Some((format!("{c}[{k}]"), "missing".into(), "item".into())),
						(None, None) => None,
					};
					match d {
						None => e.1 += 1,
						Some(d) => {
							same = false;
							if shown < 40 {
								println!("  {name} frame {frame}: {d:?}");
								shown += 1;
							}
						}
					}
				}
			}
			if same {
				draws_same += 1;
			}
		}
	}
	println!("scene part: {draws_same} of {draws} draws the same on this lane's items; lights {lights_same}, background and fog {atmo_same}; {:.1} s (draw_at + summary {:.3} s, {:.2} ms a draw)", started.elapsed().as_secs_f64(), draw_time, draw_time * 1000.0 / draws.max(1) as f64);
	println!("lane items in another traverse order: {order_diff} draws");
	println!("SCENE-DRAW-PARITY {draws_same}/{draws}");
	for (c, (n, s)) in &cat {
		println!("  {c}: {s} of {n} items the same");
	}
}
