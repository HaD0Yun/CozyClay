//! The camera calls of lane page-camera behind `view.camera` (page/slots/camera_modules.rs hands it every op it does
//! not know): camera-travel.js, camera-performance.js and the take of use-rail-recording.jsx, by the JS name, over the
//! JS arguments as JSON. A JS throw is an error with the JS's words.
//!
//! - `travelSpan(out, frames)`, `planTravel(out, frames, opts)`, `travelChecks(out, cams, { aspect })`: `out` is the
//!   compile as `{ f0, frames: [[[x, y, z]...]...], boxes: [{ id: box }...] }` (sightline.rs `Subjects`); `opts.aims`
//!   is `opts.aimAt` as a table; `opts.solids` is `{ ids, hits }` (sightline.rs `Solids`). Where a sight line crosses
//!   the box of a record with a solid and the page has not answered it, the answer is `{ $needs: [[id, frame, eye,
//!   p]...] }`: the page answers each with the record's solid and calls again with them in `hits`.
//! - `travelTrack({ shot, frameCount, fps, aimAt, filmback, fovDeg })`: `aimAt` is a table `{ "<id>|<frame>": point }`.
//! - `framingFromCamera(camera, look)`, `cameraPerformanceKeys(samples, range)`.
//! - `cameraPerformance({ id, call, now, framing?, range? })`: the recorder `createCameraPerformance` keeps, by `id`
//!   (`call`: start, tick, stop, cancel, active); the page's animation frame calls `tick`.
//! - `railTake({ id, call, ... })`: a rail take by `id` (`call`: start with `initial`, `perPixel`, `smoothing`,
//!   `start`, `end`; move with `dx`, `dy`; tick with `local`, `fps`; samples; end): answers the shown angle, and on
//!   save the samples; the take stays until `end`.
//! - `cameraPerformanceRun(steps)`, `railTakeRun(take, steps)`: the same driven by a list of steps (the measure's form).
use super::camera_performance::{camera_performance_keys, framing_from_camera, run_steps as run_performance, Recorder};
use super::camera_travel::{plan_travel, travel_checks_value, travel_span_value, travel_track, TravelOpts};
use super::sightline::{Solids, Subjects};
use super::use_rail_recording::{run_steps as run_take, RailTake, TickEnd};
use cc_doc::json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
	static RECORDERS: RefCell<BTreeMap<String, Recorder>> = const { RefCell::new(BTreeMap::new()) };
	static TAKES: RefCell<BTreeMap<String, RailTake>> = const { RefCell::new(BTreeMap::new()) };
}

/// The ops this file answers.
pub const OPS: [&str; 11] = ["travelSpan", "planTravel", "travelTrack", "travelChecks", "framingFromCamera", "cameraPerformanceKeys", "cameraPerformance", "cameraPerformanceRun", "railTake", "railTakeRun", "pageCameraSign"];

fn frames_of(v: Option<&Value>) -> Vec<f64> {
	v.and_then(Value::as_arr).unwrap_or(&[]).iter().map(|f| f.as_f64().unwrap_or(f64::NAN)).collect()
}

fn num(v: &Value, k: &str) -> f64 {
	v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// One call by its JS name; None when the op is not one of these.
pub fn answer(op: &str, args: &[Value]) -> Option<Result<Value, String>> {
	let a = |i: usize| args.get(i);
	let null = Value::Null;
	Some(match op {
		"travelSpan" => Ok(travel_span_value(&Subjects::from_value(a(0).unwrap_or(&null)), &frames_of(a(1)))),
		"planTravel" => {
			let opts = TravelOpts::from_value(a(2).unwrap_or(&null));
			let value = plan_travel(&Subjects::from_value(a(0).unwrap_or(&null)), &frames_of(a(1)), &opts);
			Ok(opts.solids.needs_value().map_or(value, |needs| Value::obj(vec![("$needs", needs)])))
		}
		"travelTrack" => Ok(travel_track(a(0).unwrap_or(&null))),
		"travelChecks" => {
			let cams = a(1).and_then(Value::as_arr).unwrap_or(&[]);
			let solids = Solids::from_value(a(2).and_then(|o| o.get("solids")));
			let value = travel_checks_value(&Subjects::from_value(a(0).unwrap_or(&null)), cams, a(2).map_or(f64::NAN, |o| num(o, "aspect")), &solids);
			match solids.needs_value() {
				Some(needs) => Ok(Value::obj(vec![("$needs", needs)])),
				None => value,
			}
		}
		"framingFromCamera" => framing_from_camera(a(0), a(1)),
		"cameraPerformanceKeys" => camera_performance_keys(a(0), a(1)),
		"cameraPerformanceRun" => run_performance(a(0).and_then(Value::as_arr).unwrap_or(&[])),
		"railTakeRun" => Ok(run_take(a(0).unwrap_or(&null), a(1).and_then(Value::as_arr).unwrap_or(&[]))),
		"cameraPerformance" => performance(a(0).unwrap_or(&null)),
		"railTake" => Ok(rail_take(a(0).unwrap_or(&null))),
		// what a run shows when this file answered: the page and the tests print it
		"pageCameraSign" => Ok(Value::str("PAGE-CAMERA-KERNEL")),
		_ => return None,
	})
}

fn performance(p: &Value) -> Result<Value, String> {
	let id = p.get("id").and_then(Value::as_str).unwrap_or("").to_string();
	let now = num(p, "now");
	RECORDERS.with(|all| {
		let mut all = all.borrow_mut();
		let rec = all.entry(id.clone()).or_default();
		let out = match p.get("call").and_then(Value::as_str).unwrap_or("") {
			"start" => Value::Bool(rec.start(p.get("range"), now, p.get("framing"))),
			"tick" => rec.tick(now, p.get("framing")).unwrap_or(Value::Null),
			"stop" => rec.stop(now, p.get("framing"))?,
			"cancel" => {
				rec.cancel();
				Value::Null
			}
			"dispose" => {
				all.remove(&id);
				return Ok(Value::Null);
			}
			_ => Value::Bool(rec.active()),
		};
		Ok(out)
	})
}

fn rail_take(p: &Value) -> Value {
	let id = p.get("id").and_then(Value::as_str).unwrap_or("").to_string();
	TAKES.with(|all| {
		let mut all = all.borrow_mut();
		match p.get("call").and_then(Value::as_str).unwrap_or("") {
			"start" => {
				let initial = p.get("initial").cloned().unwrap_or(Value::Null);
				all.insert(id, RailTake::new((num(&initial, "yaw"), num(&initial, "pitch")), num(p, "perPixel"), num(p, "smoothing"), num(p, "start"), num(p, "end")));
				Value::Bool(true)
			}
			"move" => {
				if let Some(t) = all.get_mut(&id) {
					t.move_by(num(p, "dx"), num(p, "dy"));
				}
				Value::Null
			}
			"tick" => {
				let Some(t) = all.get_mut(&id) else { return Value::Null };
				let fps = p.get("fps").and_then(Value::as_f64).unwrap_or(24.0);
				let end = t.tick(num(p, "local"), fps);
				let shown = Value::obj(vec![("yaw", Value::Num(t.yaw)), ("pitch", Value::Num(t.pitch))]);
				let out = match end {
					TickEnd::Running => Value::obj(vec![("shown", shown), ("done", Value::Null)]),
					TickEnd::Saved => Value::obj(vec![("shown", shown), ("done", Value::str("saved")), ("samples", t.samples_value())]),
					TickEnd::Discarded => Value::obj(vec![("shown", Value::Null), ("done", Value::str("discarded"))]),
				};
				out
			}
			"samples" => all.get(&id).map_or(Value::Null, RailTake::samples_value),
			_ => {
				all.remove(&id);
				Value::Null
			}
		}
	})
}

#[cfg(test)]
mod tests {
	//! The lane's measure (PORT-BIND.md lane page-camera): every line of the recorded corpus
	//! (tools/oracle/bind/camera-page-record.mjs: `calls.jsonl` and `subjects.jsonl` in `CC_PAGE_CAMERA`) answered
	//! here and compared by PORT-FULL.md line 1 (numbers 1e-5, keys exact) and line 2 (texts byte for byte). Without the
	//! variable the test reads nothing and passes.
	use super::answer;
	use cc_doc::json::{self, Value};
	use std::collections::{BTreeMap, HashMap};

	fn base64(text: &str) -> Vec<u8> {
		let val = |c: u8| match c {
			b'A'..=b'Z' => c - b'A',
			b'a'..=b'z' => c - b'a' + 26,
			b'0'..=b'9' => c - b'0' + 52,
			b'+' => 62,
			_ => 63,
		};
		let bytes: Vec<u8> = text.bytes().filter(|&c| c != b'=').collect();
		let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
		for chunk in bytes.chunks(4) {
			let v: Vec<u32> = chunk.iter().map(|&c| val(c) as u32).collect();
			let n = v.iter().enumerate().fold(0u32, |acc, (i, x)| acc | (x << (18 - 6 * i)));
			for i in 0..chunk.len() - 1 {
				out.push((n >> (16 - 8 * i)) as u8);
			}
		}
		out
	}

	/// A subjects line as the page sends a compile: `{ f0, frames, boxes }`.
	fn subjects_value(line: &Value) -> Value {
		let bytes = base64(line.get("P").and_then(Value::as_str).unwrap());
		let nums: Vec<f64> = bytes.chunks(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect();
		let mut k = 0;
		let frames: Vec<Value> = line
			.get("counts")
			.and_then(Value::as_arr)
			.unwrap()
			.iter()
			.map(|c| {
				let n = c.as_f64().unwrap() as usize;
				let joints = (0..n).map(|j| Value::Arr((0..3).map(|a| Value::Num(nums[k + 3 * j + a])).collect())).collect();
				k += 3 * n;
				Value::Arr(joints)
			})
			.collect();
		let sets = line.get("boxSets").and_then(Value::as_arr).unwrap();
		let boxes = line.get("boxAt").and_then(Value::as_arr).unwrap().iter().map(|i| sets[i.as_f64().unwrap() as usize].clone()).collect();
		Value::obj(vec![("f0", line.get("f0").cloned().unwrap_or(Value::Num(0.0))), ("frames", Value::Arr(frames)), ("boxes", Value::Arr(boxes))])
	}

	/// The corpus's references made whole: `{ $out }` the compile, `{ $frames: [a, b] }` the frames a..=b, `{ $line }`
	/// that line's answer, `{ $solids }` none (the kernel reads no solids).
	fn expand(v: &Value, subjects: &HashMap<String, Value>, answers: &[Value]) -> Value {
		if let Some(key) = v.get("$out").and_then(Value::as_str) {
			return subjects[key].clone();
		}
		if let Some(r) = v.get("$frames").and_then(Value::as_arr) {
			let (a, b) = (r[0].as_f64().unwrap() as i64, r[1].as_f64().unwrap() as i64);
			return Value::Arr((a..=b).map(|f| Value::Num(f as f64)).collect());
		}
		if let Some(i) = v.get("$line").and_then(Value::as_f64) {
			return answers[i as usize].get("value").cloned().unwrap_or(Value::Null);
		}
		if let Some(ids) = v.get("$solids") {
			// the records with a solid and what their solids answered in the JS (camera-page-widen.mjs); the recorded
			// corpus carries none: no sight line of it crossed such a box (count.json solidCalls)
			let hits = v.get("hits").map_or(Value::Arr(Vec::new()), |h| expand(h, subjects, answers));
			// CC_PAGE_CAMERA_BOXES: every record hides by its box (what the answers would be without the page's solids)
			if std::env::var("CC_PAGE_CAMERA_BOXES").is_ok() {
				return Value::Obj(Vec::new());
			}
			return Value::obj(vec![("ids", ids.clone()), ("hits", hits)]);
		}
		match v {
			Value::Arr(items) => Value::Arr(items.iter().map(|i| expand(i, subjects, answers)).collect()),
			Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, x)| (k.clone(), expand(x, subjects, answers))).collect()),
			// the recorder writes a non-finite number as its text
			Value::Str(s) if s == "NaN" => Value::Num(f64::NAN),
			Value::Str(s) if s == "Infinity" => Value::Num(f64::INFINITY),
			Value::Str(s) if s == "-Infinity" => Value::Num(f64::NEG_INFINITY),
			other => other.clone(),
		}
	}

	fn as_oracle(v: &Value) -> Value {
		match v {
			Value::Num(n) if !n.is_finite() => Value::Str(crate::camera::cuts::js_number_text(*n)),
			Value::Arr(items) => Value::Arr(items.iter().map(as_oracle).collect()),
			Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), as_oracle(v))).collect()),
			other => other.clone(),
		}
	}

	fn sorted(v: &Value) -> Value {
		match v {
			Value::Arr(items) => Value::Arr(items.iter().map(sorted).collect()),
			Value::Obj(fields) => {
				let m: BTreeMap<&String, &Value> = fields.iter().map(|(k, v)| (k, v)).collect();
				Value::Obj(m.into_iter().map(|(k, v)| (k.clone(), sorted(v))).collect())
			}
			other => other.clone(),
		}
	}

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

	fn same_order(a: &Value, b: &Value) -> bool {
		match (a, b) {
			(Value::Arr(p), Value::Arr(q)) => p.len() == q.len() && p.iter().zip(q).all(|(x, y)| same_order(x, y)),
			(Value::Obj(p), Value::Obj(q)) => p.len() == q.len() && p.iter().zip(q).all(|((k, x), (l, y))| k == l && same_order(x, y)),
			_ => true,
		}
	}

	/// A path with its indices dropped: the kind of a difference.
	fn kind_of(path: &str) -> String {
		let mut out = String::new();
		let mut skip = false;
		for c in path.chars() {
			match c {
				'[' => {
					skip = true;
					out.push_str("[]");
				}
				']' => skip = false,
				_ if !skip => out.push(c),
				_ => {}
			}
		}
		out
	}

	#[test]
	fn page_camera_corpus() {
		let Ok(dir) = std::env::var("CC_PAGE_CAMERA") else { return };
		let mut subjects: HashMap<String, Value> = HashMap::new();
		let loaded = std::time::Instant::now();
		for line in std::fs::read_to_string(format!("{dir}/subjects.jsonl")).expect("subjects.jsonl").lines().filter(|l| !l.is_empty()) {
			let row = json::parse(line).expect("a subjects line");
			subjects.insert(row.get("key").and_then(Value::as_str).unwrap().to_string(), subjects_value(&row));
		}
		eprintln!("subjects: {} in {:.1} s", subjects.len(), loaded.elapsed().as_secs_f64());
		let text = std::fs::read_to_string(format!("{dir}/calls.jsonl")).expect("calls.jsonl");
		let only = std::env::var("CC_CAMERA_FN").ok();
		let show: usize = std::env::var("CC_CAMERA_SHOW").ok().and_then(|v| v.parse().ok()).unwrap_or(12);
		let (mut shown, mut ordered) = (0, 0);
		let mut answers: Vec<Value> = Vec::new();
		let mut by: BTreeMap<String, (u32, u32, u32, f64)> = BTreeMap::new();
		let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
		for line in text.lines().filter(|l| !l.is_empty()) {
			let row = json::parse(line).expect("a call line");
			let expected = row.get("out").cloned().unwrap();
			answers.push(expected.clone());
			let fname = row.get("fn").and_then(Value::as_str).unwrap().to_string();
			if only.as_deref().is_some_and(|f| f != fname) {
				continue;
			}
			let args = expand(row.get("args").unwrap(), &subjects, &answers);
			let args = args.as_arr().unwrap();
			let t = std::time::Instant::now();
			let got = answer(&fname, args).expect("an op of page_ops");
			let took = t.elapsed().as_secs_f64();
			let got = match got {
				Ok(v) => Value::obj(vec![("value", as_oracle(&v))]),
				Err(e) => Value::obj(vec![("error", Value::Str(e))]),
			};
			if same_order(&got, &expected) {
				ordered += 1;
			}
			let entry = by.entry(fname.clone()).or_default();
			entry.0 += 1;
			entry.3 += took;
			match differ(&sorted(&got), &sorted(&expected), "") {
				None => entry.1 += 1,
				Some(d) => {
					entry.2 += 1;
					*kinds.entry(format!("{fname} {}", kind_of(d.split(':').next().unwrap_or("")))).or_default() += 1;
					if shown < show {
						shown += 1;
						eprintln!("DIFF {fname} {d}");
						let (g, e) = (got.to_json(), expected.to_json());
						eprintln!("  got {}\n  js  {}", &g[..g.len().min(400)], &e[..e.len().min(400)]);
					}
				}
			}
		}
		let (mut all, mut same) = (0, 0);
		for (f, (n, s, d, t)) in &by {
			eprintln!("{f}: {n} calls, {s} same, {d} different, answers {t:.3} s");
			all += n;
			same += s;
		}
		for (k, n) in &kinds {
			eprintln!("kind {k}: {n}");
		}
		eprintln!("key order the same as the JS: {ordered} of {all}");
		let sign = answer("pageCameraSign", &[]).unwrap().unwrap();
		eprintln!("{} RUST {same} of {all} same", sign.as_str().unwrap());
		let limit: u32 = std::env::var("CC_CAMERA_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
		assert!(all - same <= limit, "the measure: {} lines differ from the JS, {limit} allowed", all - same);
	}
}
