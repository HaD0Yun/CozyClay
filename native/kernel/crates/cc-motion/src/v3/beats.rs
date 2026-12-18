//! Port of `src/motion3/beats.js` (116 lines). C11. What a beats contact sheet shows and what a trace plots, read
//! from one compile of the installed take (pipeline.rs compile_spec: out, qa, timeline, the expanded spec). Frames are
//! absolute timeline frames (a whole compile has f0 = 0).
use super::edit_lanes::{CompiledOut, Lanes};
use super::edit_vals::{arr, entries, finite, get, s, text};
use super::refs::{frame_index, ref_distance, ref_point};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::V;

const NEAR: f64 = 3.0;
const MAX_SERIES: usize = 6;
// A limb past FAST m/s relative to the hips is an action (a kick, a throw); peaks keep PEAK_GAP frames apart; STILL:
// below this a body has not started moving (metres or rotation-matrix sum).
const FAST: f64 = 2.5;
const PEAK_GAP: i64 = 12;
const MAX_PEAKS: usize = 2;
const MAX_STARTS: usize = 2;
const STILL: f64 = 0.002;
const LIMBS: [&str; 4] = ["LeftHand", "RightHand", "LeftFoot", "RightFoot"];
pub const TRACE_COLORS: [&str; 6] = ["#d1495b", "#2e86ab", "#edae49", "#66a182", "#a06cd5", "#f28f3b"];
fn round3(v: f64) -> f64 {
	crate::math::round(v * 1000.0) / 1000.0
}

/// A picked frame and why: { f, why }.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
	pub f: f64,
	pub why: String,
}

/// `grabReleases(timeline, objects)`: grab and release frames, the timeline's events (lane C), then the spec.objects
/// grab/release fields (C3), sorted by frame (stable).
pub fn grab_releases(timeline: &[Value], objects: &Value) -> Vec<Pick> {
	let mut rows = Vec::new();
	for entry in timeline {
		for e in arr(get(entry, "events")) {
			let ev = text(get(e, "event"));
			if ev == "grab" || ev == "release" {
				rows.push(Pick { f: get(e, "f").as_f64().unwrap_or(f64::NAN), why: format!("{ev} {}", text(get(e, "object"))) });
			}
		}
	}
	for (id, o) in entries(objects) {
		for event in ["grab", "release"] {
			if let Some(f) = finite(get(o, event)) {
				rows.push(Pick { f, why: format!("{event} {id}") });
			}
		}
	}
	js_sort(&mut rows, |a, b| a.f - b.f);
	rows
}

/// Array.prototype.sort with a numeric comparator (stable; NaN compares as equal).
fn js_sort<T>(v: &mut [T], cmp: impl Fn(&T, &T) -> f64) {
	v.sort_by(|a, b| {
		let d = cmp(a, b);
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
}

/// `actionFrames(out, [lo, hi], fps)`: the frames where something happens that no key names: a scene body starts
/// moving, a limb peaks. Starts first.
pub fn action_frames<L: Lanes>(_l: &L, out: &L::Out, lo: i64, hi: i64, fps: f64) -> Vec<Pick> {
	let f0 = out.f0();
	let first = lo.max(f0);
	let last = hi.min(f0 + out.frames_len() as i64 - 1);
	let mut rows = Vec::new();
	if last <= first {
		return rows;
	}
	let mut moved: Vec<String> = Vec::new();
	let jump = |a: &super::edit_lanes::Body, b: &super::edit_lanes::Body| {
		let mut sum = 0.0;
		for i in 0..3 {
			sum += (a.pos[i] - b.pos[i]).abs();
		}
		for i in 0..3 {
			for j in 0..3 {
				sum += (a.r[i][j] - b.r[i][j]).abs();
			}
		}
		sum
	};
	let mut f = first + 1;
	while f <= last && moved.len() < MAX_STARTS {
		let was = out.objects_at(f - 1).unwrap_or_default();
		let now = out.objects_at(f).unwrap_or_default();
		for (id, b) in &now {
			let w = was.iter().find(|(k, _)| k == id).map(|(_, x)| x);
			if moved.contains(id) || b.carried || w.is_some_and(|w| w.carried) || !b.has_r || !w.is_some_and(|w| w.has_r) || jump(b, w.unwrap()) <= STILL {
				continue;
			}
			moved.push(id.clone());
			rows.push(Pick { f: f as f64, why: format!("{id} starts moving") });
		}
		f += 1;
	}
	let sk = out.sk();
	let hips = sk.idx("Hips");
	let mut peaks: Vec<(f64, f64, String)> = Vec::new();
	for name in LIMBS {
		let Some(j) = sk.idx(name) else { continue };
		let at = |f: i64| -> V {
			let s = frame_index(out, f).and_then(|i| out.state(i));
			let p = s.and_then(|s| s.p.get(j).copied().flatten()).unwrap_or([f64::NAN; 3]);
			let h = s.and_then(|s| hips.and_then(|h| s.p.get(h).copied().flatten())).unwrap_or([f64::NAN; 3]);
			[p[0] - h[0], p[1] - h[1], p[2] - h[2]]
		};
		let speed = |f: i64| {
			let (a, b) = (at(f), at(f - 1));
			crate::math::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2]) * fps
		};
		let (mut before, mut now) = (0.0, speed(first + 1));
		for f in first + 1..=last {
			let next = if f < last { speed(f + 1) } else { 0.0 };
			if now >= FAST && now >= before && now > next {
				peaks.push((f as f64, now, format!("{name} peaks at {} m/s", crate::math::to_fixed(now, 1))));
			}
			before = now;
			now = next;
		}
	}
	js_sort(&mut peaks, |a, b| b.1 - a.1);
	let mut kept: Vec<(f64, f64, String)> = Vec::new();
	for peak in peaks {
		if kept.len() < MAX_PEAKS && kept.iter().all(|k| (k.0 - peak.0).abs() > PEAK_GAP as f64) {
			kept.push(peak);
		}
	}
	rows.extend(kept.into_iter().map(|(f, _, why)| Pick { f, why }));
	rows
}

/// `beatFrames`'s answer: the frames ascending and the picks with why.
#[derive(Clone, Debug, PartialEq)]
pub struct BeatFrames {
	pub frames: Vec<f64>,
	pub picks: Vec<Pick>,
}

/// `beatFrames({ range, even, timeline, groups, objects, actions, count })`: up to `count` frames inside [lo, hi], in
/// this order: grab and release frames, actions, beat starts (timeline f[0]), the worstFrame of the top 2 QA groups,
/// then even fill: the `even` frames, then any frame, each time the one farthest from the frames picked so far. A frame
/// within +-3 of a pick is dropped. Deterministic.
pub fn beat_frames(lo: i64, hi: i64, even: &[f64], timeline: &[Value], groups: &[Value], objects: &Value, actions: &[Pick], count: usize) -> BeatFrames {
	let mut picks: Vec<Pick> = Vec::new();
	let gap = |picks: &[Pick], f: f64| picks.iter().fold(f64::INFINITY, |d, p| crate::math::min(d, (p.f - f).abs()));
	let offer = |picks: &mut Vec<Pick>, f: Option<f64>, why: String| {
		let Some(f) = f.filter(|f| f.is_finite()) else { return };
		let f = crate::math::round(f);
		if picks.len() < count && f >= lo as f64 && f <= hi as f64 && gap(picks, f) > NEAR {
			picks.push(Pick { f, why });
		}
	};
	for row in grab_releases(timeline, objects) {
		offer(&mut picks, Some(row.f), row.why);
	}
	for row in actions {
		offer(&mut picks, Some(row.f), row.why.clone());
	}
	for entry in timeline {
		offer(&mut picks, super::edit_vals::at(get(entry, "f"), 0).as_f64(), format!("start {}", text(get(entry, "beat"))));
	}
	for g in groups.iter().take(2) {
		let subject = text(get(g, "subject"));
		offer(&mut picks, get(g, "worstFrame").as_f64(), format!("worst {} {}", text(get(g, "kind")), subject.split(": ").next().unwrap_or("")));
	}
	let every: Vec<f64> = (lo..=hi).map(|f| f as f64).collect();
	let even_in: Vec<f64> = even.iter().copied().filter(|f| *f >= lo as f64 && *f <= hi as f64).collect();
	for pool in [even_in, every] {
		while picks.len() < count {
			let (mut best, mut far) = (None, NEAR);
			for &f in &pool {
				let d = gap(&picks, f);
				if d > far {
					best = Some(f);
					far = d;
				}
			}
			let Some(best) = best else { break };
			picks.push(Pick { f: best, why: "even".into() });
		}
	}
	js_sort(&mut picks, |a, b| a.f - b.f);
	BeatFrames { frames: picks.iter().map(|p| p.f).collect(), picks }
}

/// A trace series: { name, color, unit, min, minAt, max, maxAt, values }.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
	pub name: String,
	pub color: &'static str,
	pub unit: &'static str,
	pub min: f64,
	pub min_at: i64,
	pub max: f64,
	pub max_at: i64,
	pub values: Vec<Option<f64>>,
}

/// What a trace plots, by name: a ref's height, or the distance between two refs.
enum Def {
	Height(&'static str),
	Pair(String, String),
}

/// `traceDefs(spec)`: both hand heights, the distance of every `near` goal and every distance probe the spec carries,
/// and each carried object's prop origin to the object's surface (at most MAX_SERIES).
fn trace_defs(spec: &Value) -> Vec<(String, Def)> {
	let mut defs = vec![("hand_l.y".to_string(), Def::Height("joint:LeftHand")), ("hand_r.y".to_string(), Def::Height("joint:RightHand"))];
	let pair = |v: &Value| -> Option<(String, String)> {
		let a = v.as_arr()?;
		Some((text(a.first().unwrap_or(&Value::Null)), text(a.get(1).unwrap_or(&Value::Null))))
	};
	for (i, g) in arr(get(spec, "goals")).iter().enumerate() {
		if let Some((a, b)) = pair(get(g, "near")) {
			let name = match get(g, "name") {
				Value::Null => format!("goals[{i}]"),
				n => text(n),
			};
			defs.push((format!("near {name}"), Def::Pair(a, b)));
		}
	}
	for (i, p) in arr(get(spec, "probes")).iter().enumerate() {
		if let Some((a, b)) = pair(get(p, "distance")) {
			let name = match get(p, "name") {
				Value::Null => format!("probes[{i}]"),
				n => text(n),
			};
			defs.push((name, Def::Pair(a, b)));
		}
	}
	for (id, o) in entries(get(spec, "objects")) {
		if let Value::Str(prop) = get(o, "prop") {
			defs.push((format!("{prop} to {id}"), Def::Pair(format!("prop:{prop}.origin"), format!("object:{id}"))));
		}
	}
	defs.truncate(MAX_SERIES);
	defs
}

/// `traceSeries(out, spec, [lo, hi])`: series over absolute frames lo..hi (clamped to the compiled frames), values[i]
/// the value at frame first + i or None; a series with no value anywhere is left out. -> (range, series)
pub fn trace_series<L: Lanes>(l: &L, out: &L::Out, spec: &Value, lo: i64, hi: i64) -> ([i64; 2], Vec<Series>) {
	let f0 = out.f0();
	let last = hi.min(f0 + out.frames_len() as i64 - 1);
	let first = lo.max(f0);
	let mut series = Vec::new();
	for (name, def) in trace_defs(spec) {
		let mut values = Vec::new();
		let (mut min, mut min_at, mut max, mut max_at) = (f64::INFINITY, None, f64::NEG_INFINITY, None);
		for f in first..=last {
			let raw = match &def {
				Def::Height(r) => ref_point(l, out, f, r).map(|p| p[1]),
				Def::Pair(a, b) => ref_distance(l, out, f, a, b),
			};
			let v = raw.filter(|x| x.is_finite()).map(round3);
			values.push(v);
			let Some(v) = v else { continue };
			if v < min {
				min = v;
				min_at = Some(f);
			}
			if v > max {
				max = v;
				max_at = Some(f);
			}
		}
		if let Some(min_at) = min_at {
			series.push(Series { name, color: TRACE_COLORS[series.len()], unit: "m", min, min_at, max, max_at: max_at.unwrap_or(min_at), values });
		}
	}
	([first, last], series)
}

/// A pick as the JS writes it: { f, why }.
pub fn pick_value(p: &Pick) -> Value {
	Value::obj(vec![("f", Value::Num(p.f)), ("why", s(p.why.clone()))])
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn beat_frames_orders_and_spaces_picks() {
		let timeline = parse(r#"[{"beat":"walkTo","f":[0,40],"events":[{"f":20,"object":"cup","event":"grab"}]},{"beat":"keys","f":[41,60],"events":[]}]"#).unwrap();
		let groups = parse(r#"[{"kind":"REACH","subject":"arm_miss_l: cup","worstFrame":22},{"kind":"POP","subject":"hips","worstFrame":50.4}]"#).unwrap();
		let objects = parse(r#"{"cup":{"grab":20,"release":45}}"#).unwrap();
		let b = beat_frames(0, 60, &[], arr(&timeline), arr(&groups), &objects, &[], 6);
		assert_eq!(b.frames, vec![0.0, 10.0, 20.0, 41.0, 45.0, 50.0]);
		assert_eq!(b.picks[2].why, "grab cup");
		assert_eq!(b.picks[5].why, "worst POP hips");
		assert_eq!(b.picks[1].why, "even");
		// nothing to read: even frames
		let b = beat_frames(0, 10, &[0.0, 5.0, 10.0], &[], &[], &Value::Null, &[], 3);
		assert_eq!(b.frames, vec![0.0, 5.0, 10.0]);
	}

	#[test]
	fn grab_releases_reads_both_sources() {
		let timeline = parse(r#"[{"events":[{"f":9,"object":"a","event":"release"},{"f":3,"object":"a","event":"show"}]}]"#).unwrap();
		let objects = parse(r#"{"b":{"grab":4}}"#).unwrap();
		let rows = grab_releases(arr(&timeline), &objects);
		assert_eq!(rows, vec![Pick { f: 4.0, why: "grab b".into() }, Pick { f: 9.0, why: "release a".into() }]);
	}
}
