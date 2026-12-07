//! Every number a `view` fact tells, computed again from pictures: for each shot of each document of a corpus, at
//! its sampled frames, for each visible person and named object, the renderer's per-pixel coverage
//! (cc_render::coverage) through a camera of the same pose with three times the field (so the picture holds the frame
//! in its middle third and what lies around it), once with the thing alone and once with everything:
//! - share in frame = the thing's pixels in the middle third / all its pixels
//! - height share = the rows its pixels span / the rows of the middle third
//! - cut edges = its pixels beyond each side of the middle third
//! - hidden share = 1 - its pixels seen with everything / its pixels alone, in the middle third.
//!   cargo run --release -p cc-render --example check_views -- <corpus dir> [documents]
//! Prints the spread of the differences per number; with CHECK_VIEWS_LIST=1 also each case where the fact and the
//! pixels disagree on whether the thing is in the frame.

use cc_doc::math;
use cc_doc::model::Document;
use cc_doc::Value;
use cc_measure::{camera, shot, Set};
use cc_render::coverage;

/// Pixels across the wide picture (the frame is a third of it).
const WIDE: u32 = 1200;

fn spread(name: &str, mut d: Vec<f64>) {
	if d.is_empty() {
		println!("{name}: no cases");
		return;
	}
	d.sort_by(|a, b| a.partial_cmp(b).unwrap());
	let at = |q: f64| d[((d.len() - 1) as f64 * q) as usize];
	println!("{name}: {} cases, |difference| median {:.4}, p95 {:.4}, p99 {:.4}, max {:.4}; over 0.02: {}, over 0.05: {}", d.len(), at(0.5), at(0.95), at(0.99), d[d.len() - 1], d.iter().filter(|v| **v > 0.02).count(), d.iter().filter(|v| **v > 0.05).count());
}

fn main() {
	let mut args = std::env::args().skip(1);
	let dir = args.next().expect("corpus dir");
	let limit: usize = args.next().map(|n| n.parse().unwrap()).unwrap_or(150);
	let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".cclayproject")).collect();
	names.sort();
	names.truncate(limit);
	let (mut d_share, mut d_height, mut d_hidden) = (Vec::new(), Vec::new(), Vec::new());
	let (mut in_frame_same, mut in_frame_differ, mut edges_same, mut edges_differ, mut skipped_wide, mut tiny) = (0, 0, 0, 0, 0, 0);
	let mut worst: Vec<(f64, String)> = Vec::new();
	// CHECK_VIEWS_LIST=1 prints every case where the fact and the pixels disagree on in frame or not
	let list_all = std::env::var("CHECK_VIEWS_LIST").is_ok();
	for name in &names {
		let doc = Document::parse(&std::fs::read_to_string(format!("{dir}/{name}")).unwrap()).unwrap();
		let set = Set::of(&doc);
		for s in doc.shots() {
			for frame in shot::sampled_frames(&s, &[]) {
				let Ok(cam) = camera::camera_at(&doc, &s.id, frame as f64) else { continue };
				let mut wide = cam;
				wide.fov_deg = 2.0 * math::atan(3.0 * math::tan(cam.fov_deg * math::PI / 360.0)) * 180.0 / math::PI;
				let (w, h) = (WIDE, (math::round(WIDE as f64 / cam.aspect) as u32).max(48));
				let (x0, x1, y0, y1) = (w / 3, w - w / 3, h / 3, h - h / 3);
				let (ids_all, all) = coverage(&doc, &wide, frame, w, h, None).unwrap();
				for (id, _, fields) in shot::views_at(&doc, &set, frame, &cam) {
					let field = |k: &str| fields.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()).unwrap();
					let (_, alone) = coverage(&doc, &wide, frame, w, h, Some(&id)).unwrap();
					let (mut total, mut inside, mut seen) = (0u64, 0u64, 0u64);
					let (mut top, mut bottom) = (u32::MAX, 0u32);
					let (mut left_out, mut right_out, mut top_out, mut bottom_out, mut border) = (false, false, false, false, false);
					let me = ids_all.iter().position(|x| *x == id).map(|i| i as u32);
					for y in 0..h {
						for x in 0..w {
							let i = (y * w + x) as usize;
							if alone[i].is_none() {
								continue;
							}
							total += 1;
							top = top.min(y);
							bottom = bottom.max(y);
							if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
								border = true;
							}
							let mid = x >= x0 && x < x1 && y >= y0 && y < y1;
							if mid {
								inside += 1;
								if all[i] == me && me.is_some() {
									seen += 1;
								}
							} else {
								left_out |= x < x0;
								right_out |= x >= x1;
								top_out |= y < y0;
								bottom_out |= y >= y1;
							}
						}
					}
					if border {
						// the thing reaches past the wide picture: its share and height are not all on it
						skipped_wide += 1;
						continue;
					}
					let told_share = field("share").as_f64().unwrap();
					let told_in = field("inFrame").as_bool().unwrap();
					if (inside > 0) == told_in {
						in_frame_same += 1;
					} else {
						in_frame_differ += 1;
						if list_all {
							println!("  in frame differs: {name} {} f{frame} {id}: told {told_in} (share {told_share}, height {}), pixels {inside} in the frame of {total}", s.id, field("heightShare").to_json());
						}
					}
					if total < 200 {
						// under 200 pixels in the wide picture (about 22 in the frame's own): pixel rounding dominates
						tiny += 1;
						continue;
					}
					let share = inside as f64 / total as f64;
					d_share.push((share - told_share).abs());
					if (share - told_share).abs() > 0.05 {
						worst.push(((share - told_share).abs(), format!("{name} {} f{frame} {id}: share told {told_share} pixels {share:.3} ({inside}/{total})", s.id)));
					}
					let height = (bottom - top + 1) as f64 / (y1 - y0) as f64;
					let cut: Vec<String> = field("cut").as_arr().unwrap().iter().filter_map(|v| v.as_str().map(str::to_string)).filter(|e| e != "camera").collect();
					if !field("cut").as_arr().unwrap().iter().any(|v| v.as_str() == Some("camera")) {
						d_height.push((height - field("heightShare").as_f64().unwrap()).abs());
					}
					let mine: Vec<&str> = [("left", left_out), ("right", right_out), ("top", top_out), ("bottom", bottom_out)].iter().filter(|(_, on)| *on).map(|(e, _)| *e).collect();
					if mine == cut.iter().map(String::as_str).collect::<Vec<_>>() {
						edges_same += 1;
					} else {
						edges_differ += 1;
						if edges_differ <= 5 {
							worst.push((0.0, format!("{name} {} f{frame} {id}: edges told {cut:?} pixels {mine:?}", s.id)));
						}
					}
					if inside >= 200 {
						if let Value::Num(told) = field("hiddenShare") {
							let hidden = 1.0 - seen as f64 / inside as f64;
							d_hidden.push((hidden - told).abs());
							if (hidden - told).abs() > 0.05 {
								worst.push(((hidden - told).abs(), format!("{name} {} f{frame} {id}: hidden told {told} pixels {hidden:.3} ({seen}/{inside})", s.id)));
							}
						}
					}
				}
			}
		}
	}
	println!("{} documents", names.len());
	println!("in frame or not: {in_frame_same} same, {in_frame_differ} differ; cut edges: {edges_same} same, {edges_differ} differ");
	println!("left out: {skipped_wide} reach past the wide picture, {tiny} under 200 pixels");
	spread("share of the box in frame", d_share);
	spread("height share (no part behind the lens)", d_height);
	spread("hidden share (200+ pixels in frame)", d_hidden);
	worst.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
	for (_, line) in worst.iter().take(12) {
		println!("  {line}");
	}
}
