//! Entry slot `view.camera` (page/entry.rs). Owner: lane bind-camera (PORT-BIND.md).
//!
//! `{ op, args, ids?, stamp? }`: one function of the camera modules, by the JS name (`cutAtFrame` or
//! `cuts.cutAtFrame`), called with the JS's arguments as JSON; answers `{ value }`. A JS throw is an error with the JS's
//! words. `ids` (`{ shot: [...], "camera-key": [...] }`) are the ids the editors take first for what they make, and
//! `stamp` is the caller's clock in base 36 for any further one (cuts.rs). Bound: cuts.js (15 functions), shot-lens.js
//! `shotWithLens`, camera-move.js (`cameraPresetFraming`, `captureFraming`, `classifyMove`, `moveSlate`,
//! `cameraMoveAt`, `interpolateFraming`, `moveSequenceSlate`, `moveSequencePhrase`, `shortestArc`, `easeInOut`) and
//! camera-block.js (`createCameraBlock`, `updateCameraBlock`, which the editors call). Not bound (PORT-BIND.md
//! lane bind-camera): camera-travel.js, use-rail-recording.jsx, sculpt-stage.jsx.
use crate::camera::{camera_block, camera_move, cuts, shot_lens};
use crate::page::session::Studio;
use cc_doc::json::Value;

/// The ops `view.camera` answers, by the JS function name.
pub const OPS: [&str; 28] = [
	"createShot",
	"initialShots",
	"shotIndexAtFrame",
	"shotAtFrame",
	"cutAtFrame",
	"addShotAtFrame",
	"appendShotGrowingTake",
	"resizeShot",
	"removeShot",
	"renameShot",
	"reorderShot",
	"duplicateShot",
	"moveCameraKey",
	"removeCameraKey",
	"cameraAtFrame",
	"shotWithLens",
	"cameraPresetFraming",
	"captureFraming",
	"classifyMove",
	"moveSlate",
	"cameraMoveAt",
	"interpolateFraming",
	"moveSequenceSlate",
	"moveSequencePhrase",
	"shortestArc",
	"easeInOut",
	"createCameraBlock",
	"updateCameraBlock",
];

pub fn call(s: &mut Studio, params: &Value) -> Result<Value, String> {
	let op = params.get("op").and_then(Value::as_str).ok_or("view.camera needs \"op\"")?;
	let args = params.get("args").and_then(Value::as_arr).unwrap_or(&[]);
	if let Some(stamp) = params.get("stamp").and_then(Value::as_str) {
		cuts::set_id_stamp(stamp);
	}
	cuts::set_given_ids(params.get("ids"));
	// lane page-modes: the camera modes on the session (camera/page_modes.rs)
	let value = crate::camera::page_modes::answer(s, op.rsplit('.').next().unwrap_or(op), args).unwrap_or_else(|| answer(op, args));
	cuts::set_given_ids(None);
	Ok(Value::obj(vec![("value", value?)]))
}

fn num(x: f64) -> Value {
	Value::Num(x)
}

/// One camera-module call: `op` (the JS name, a `module.` prefix allowed) over the JS arguments.
pub fn answer(op: &str, args: &[Value]) -> Result<Value, String> {
	let op = op.rsplit('.').next().unwrap_or(op);
	let a = |i: usize| args.get(i);
	Ok(match op {
		"createShot" => cuts::create_shot_value(a(0), a(1), a(2), a(3), a(4)),
		"initialShots" => cuts::initial_shots(),
		"shotIndexAtFrame" => num(cuts::shot_index_at_frame_value(a(0), a(1)) as f64),
		"shotAtFrame" => {
			let i = cuts::shot_index_at_frame_value(a(0), a(1));
			if i < 0 {
				Value::Null
			} else {
				a(0).and_then(Value::as_arr).unwrap()[i as usize].clone()
			}
		}
		"cutAtFrame" => cuts::cut_at_frame(a(0), a(1), a(2), a(3))?,
		"addShotAtFrame" => cuts::add_shot_at_frame(a(0), a(1), a(2), a(3), a(4)),
		"appendShotGrowingTake" => cuts::append_shot_growing_take(a(0), a(1), a(2), a(3)),
		"resizeShot" => cuts::resize_shot(a(0), a(1), a(2), a(3), a(4))?,
		"removeShot" => cuts::remove_shot(a(0), a(1))?,
		"renameShot" => cuts::rename_shot(a(0), a(1), a(2))?,
		"reorderShot" => cuts::reorder_shot(a(0), a(1), a(2), a(3))?,
		"duplicateShot" => cuts::duplicate_shot(a(0), a(1), a(2))?,
		"moveCameraKey" => cuts::move_camera_key(a(0), a(1), a(2))?,
		"removeCameraKey" => cuts::remove_camera_key(a(0), a(1))?,
		"cameraAtFrame" => cuts::camera_at_frame(a(0), a(1), a(2), a(3))?,
		"shotWithLens" => shot_lens::shot_with_lens(a(0), a(1), a(2), a(3)),
		"cameraPresetFraming" => camera_move::camera_preset_framing(a(0), a(1), a(2))?,
		"captureFraming" => camera_move::capture_framing(a(0))?,
		"classifyMove" => camera_move::classify_move(a(0), a(1), a(2), a(3))?,
		"moveSlate" => Value::Str(camera_move::move_slate(a(0).ok_or("Cannot read properties of undefined (reading 'from')")?)),
		"cameraMoveAt" => camera_move::camera_move_at_value(a(0), a(1), a(2), a(3))?,
		// the oracle calls it with the default ease (a function cannot travel as JSON); a 6th argument names one of EASES
		"interpolateFraming" => {
			if args.len() >= 6 {
				camera_move::interpolate_framing_value(a(0), a(1), a(2), a(3), a(4).and_then(Value::as_str), a(5))?
			} else {
				camera_move::interpolate_framing_value(a(0), a(1), a(2), a(3), None, a(4))?
			}
		}
		"moveSequenceSlate" => Value::Str(camera_move::move_sequence_slate(a(0).and_then(Value::as_arr).ok_or("Cannot read properties of undefined (reading 'length')")?)),
		"moveSequencePhrase" => Value::Str(camera_move::move_sequence_phrase(a(0).and_then(Value::as_arr).ok_or("Cannot read properties of undefined (reading 'map')")?)),
		"shortestArc" => num(camera_move::shortest_arc(cuts::js_num(a(0)), cuts::js_num(a(1)))),
		"easeInOut" => num(camera_move::ease_in_out(cuts::js_num(a(0)))),
		"createCameraBlock" => camera_block::create_camera_block_value(a(0)),
		"updateCameraBlock" => camera_block::update_camera_block_value(a(0), a(1).unwrap_or(&Value::Null)),
		// lane page-camera: camera-travel.js, camera-performance.js, the rail take (camera/page_ops.rs)
		_ => return crate::camera::page_ops::answer(op, args)
			// lane tr-camera: the page's camera, travel and placement modules (camera/tr_camera.rs)
			.or_else(|| crate::camera::tr_camera::answer(op, args))
			.unwrap_or_else(|| Err(format!("view.camera: \"{op}\" is not a camera module function"))),
	})
}

#[cfg(test)]
mod tests {
	//! The lane's measure (PORT-BIND.md lane bind-camera, measure 1): every line of the corpus `camera-modules.jsonl`
	//! (tools/oracle/bind/camera-modules.mjs) answered here, compared by PORT-FULL.md line 1 (numbers 1e-5, keys exact,
	//! generated ids as `<collection>-#n`) and line 2 (texts byte for byte). The file comes from `CC_CAMERA_MODULES`;
	//! without it the test reads nothing and passes.
	use super::answer;
	use cc_doc::json::{self, Value};
	use std::collections::{BTreeMap, HashMap};

	/// An id the oracle rewrites: `<kind>-#<n>` or `<kind>-<6+ of [0-9a-z]>-<digits>`; answers the kind.
	fn id_kind(token: &str) -> Option<&str> {
		let parts: Vec<&str> = token.split('-').collect();
		if parts.len() < 2 {
			return None;
		}
		let last = parts[parts.len() - 1];
		if let Some(d) = last.strip_prefix('#') {
			if !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) {
				let kind = &token[..token.len() - last.len() - 1];
				return kind.bytes().next().filter(u8::is_ascii_lowercase).map(|_| kind);
			}
			return None;
		}
		if parts.len() >= 3 && !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()) {
			let mid = parts[parts.len() - 2];
			if mid.len() >= 6 && mid.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()) {
				let kind = &token[..token.len() - last.len() - mid.len() - 2];
				if kind.bytes().next().is_some_and(|b| b.is_ascii_lowercase()) && kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
					return Some(kind);
				}
			}
		}
		None
	}

	/// Every id token renamed `<kind>-#<n>` by its first appearance (objects walked in sorted key order).
	fn canon(v: &Value, seen: &mut HashMap<String, String>) -> Value {
		match v {
			Value::Str(s) => {
				let out: Vec<String> = s
					.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '#'))
					.map(|t| t.to_string())
					.collect();
				let mut text = String::new();
				let mut rest = s.as_str();
				for token in out {
					let at = rest.find(&token).unwrap_or(0);
					text.push_str(&rest[..at]);
					rest = &rest[at + token.len()..];
					match id_kind(&token) {
						Some(kind) => {
							let n = seen.len();
							let name = seen.entry(token.clone()).or_insert_with(|| format!("{kind}-#{n}")).clone();
							text.push_str(&name);
						}
						None => text.push_str(&token),
					}
				}
				text.push_str(rest);
				Value::Str(text)
			}
			Value::Arr(items) => Value::Arr(items.iter().map(|i| canon(i, seen)).collect()),
			Value::Obj(fields) => {
				let sorted: BTreeMap<&String, &Value> = fields.iter().map(|(k, v)| (k, v)).collect();
				Value::Obj(sorted.into_iter().map(|(k, v)| (k.clone(), canon(v, seen))).collect())
			}
			other => other.clone(),
		}
	}

	/// The oracle writes a non-finite number as its text ("NaN", "Infinity").
	fn as_oracle(v: &Value) -> Value {
		match v {
			Value::Num(n) if !n.is_finite() => Value::Str(crate::camera::cuts::js_number_text(*n)),
			Value::Arr(items) => Value::Arr(items.iter().map(as_oracle).collect()),
			Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), as_oracle(v))).collect()),
			other => other.clone(),
		}
	}

	/// PORT-FULL.md line 1: the first difference (a path and what differs), None when the same.
	fn differ(a: &Value, b: &Value, path: &str) -> Option<String> {
		match (a, b) {
			(Value::Num(x), Value::Num(y)) => {
				let same = (x.is_nan() && y.is_nan()) || x == y || (x.is_finite() && y.is_finite() && (x - y).abs() <= 1e-5 * 1f64.max(x.abs()).max(y.abs()));
				(!same).then(|| format!("{path}: {x} vs {y}"))
			}
			(Value::Arr(p), Value::Arr(q)) => {
				if p.len() != q.len() {
					return Some(format!("{path}: length {} vs {}", p.len(), q.len()));
				}
				p.iter().zip(q).enumerate().find_map(|(i, (x, y))| differ(x, y, &format!("{path}[{i}]")))
			}
			(Value::Obj(p), Value::Obj(q)) => {
				let kp: Vec<&String> = p.iter().map(|(k, _)| k).collect();
				let kq: Vec<&String> = q.iter().map(|(k, _)| k).collect();
				if kp != kq {
					return Some(format!("{path}: keys {kp:?} vs {kq:?}"));
				}
				p.iter().zip(q).find_map(|((k, x), (_, y))| differ(x, y, &format!("{path}.{k}")))
			}
			(x, y) => (x != y).then(|| format!("{path}: {} vs {}", x.to_json(), y.to_json())),
		}
	}

	/// Every object's keys in the same order (what a saved document's bytes show).
	fn same_order(a: &Value, b: &Value) -> bool {
		match (a, b) {
			(Value::Arr(p), Value::Arr(q)) => p.len() == q.len() && p.iter().zip(q).all(|(x, y)| same_order(x, y)),
			(Value::Obj(p), Value::Obj(q)) => p.len() == q.len() && p.iter().zip(q).all(|((k, x), (l, y))| k == l && same_order(x, y)),
			_ => true,
		}
	}

	#[test]
	fn given_ids_come_first() {
		use crate::camera::cuts;
		let shots = json::parse(r#"[{"id":"shot-a","name":"A","startFrame":0,"endFrame":9,"cameraKeys":[{"id":"camera-key-a","frame":2,"framing":{"pos":{"x":0,"y":1,"z":3},"yaw":0,"pitch":0,"fovDeg":40}}],"camera":null}]"#).unwrap();
		let ids = json::parse(r#"{"shot":["shot-page-1"],"camera-key":["camera-key-page-2"]}"#).unwrap();
		cuts::set_given_ids(Some(&ids));
		let out = answer("duplicateShot", &[shots, Value::str("shot-a"), Value::Num(40.0)]).unwrap();
		cuts::set_given_ids(None);
		let copy = &out.as_arr().unwrap()[1];
		assert_eq!(copy.get("id").and_then(Value::as_str), Some("shot-page-1"));
		assert_eq!(copy.get("cameraKeys").and_then(Value::as_arr).unwrap()[0].get("id").and_then(Value::as_str), Some("camera-key-page-2"));
		// past the given ids, the kernel's own
		let more = cuts::create_stable_item_id("shot");
		assert!(more.starts_with("shot-") && more != "shot-page-1");
	}

	#[test]
	fn camera_modules_corpus() {
		let Ok(path) = std::env::var("CC_CAMERA_MODULES") else { return };
		let text = std::fs::read_to_string(&path).expect("the corpus file");
		let mut by: BTreeMap<String, (u32, u32, u32)> = BTreeMap::new();
		let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
		let mut shown = 0;
		// CC_CAMERA_SHOW: how many differences to print (12); CC_CAMERA_FN: only that function's lines.
		let show: usize = std::env::var("CC_CAMERA_SHOW").ok().and_then(|v| v.parse().ok()).unwrap_or(12);
		let only = std::env::var("CC_CAMERA_FN").ok();
		let mut ordered = 0;
		let started = std::time::Instant::now();
		let mut answer_time = std::time::Duration::ZERO;
		for line in text.lines().filter(|l| !l.is_empty()) {
			let row = json::parse(line).expect("a corpus line");
			let fname = row.get("fn").and_then(Value::as_str).unwrap().to_string();
			if only.as_deref().is_some_and(|f| f != fname) {
				continue;
			}
			let args = row.get("args").and_then(Value::as_arr).unwrap();
			let expected = row.get("out").unwrap();
			let t = std::time::Instant::now();
			let got = answer(&fname, args);
			answer_time += t.elapsed();
			let got = match got {
				Ok(v) => Value::obj(vec![("value", as_oracle(&v))]),
				Err(e) => Value::obj(vec![("error", Value::Str(e))]),
			};
			if same_order(&got, expected) {
				ordered += 1;
			}
			let (mut s1, mut s2) = (HashMap::new(), HashMap::new());
			let (cg, ce) = (canon(&got, &mut s1), canon(expected, &mut s2));
			let entry = by.entry(fname.clone()).or_default();
			entry.0 += 1;
			match differ(&cg, &ce, "") {
				None => entry.1 += 1,
				Some(d) => {
					entry.2 += 1;
					let kind = format!("{fname} {}", d.split(':').next().unwrap_or(""));
					*kinds.entry(kind).or_default() += 1;
					if shown < show {
						shown += 1;
						eprintln!("DIFF {fname} {d}");
						if only.is_some() {
							let text = Value::Arr(args.to_vec()).to_json();
							eprintln!("  args {}", &text[..text.len().min(1500)]);
							let (g, e) = (got.to_json(), expected.to_json());
							eprintln!("  got {}\n  js  {}", &g[..g.len().min(300)], &e[..e.len().min(300)]);
						}
					}
				}
			}
		}
		let (mut all, mut same) = (0, 0);
		for (f, (n, s, d)) in &by {
			eprintln!("{f}: {n} calls, {s} same, {d} different");
			all += n;
			same += s;
		}
		for (k, n) in &kinds {
			eprintln!("kind {k}: {n}");
		}
		eprintln!("key order the same as the JS: {ordered} of {all}");
		eprintln!("CAMERA-MODULES-RUST {same} of {all} same; answers {:.3} s, whole {:.3} s", answer_time.as_secs_f64(), started.elapsed().as_secs_f64());
		// CC_CAMERA_LIMIT: differences a run may keep (the listed limits of a widened corpus); 0 for the recorded one
		let limit: u32 = std::env::var("CC_CAMERA_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
		assert!(all - same <= limit, "the measure: {} lines differ from the JS, {limit} allowed", all - same);
	}
}
