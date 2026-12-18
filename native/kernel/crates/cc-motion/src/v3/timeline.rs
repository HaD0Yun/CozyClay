//! Port of `src/motion3/timeline.js` (127 lines). C4. The compiled motion as beats, for the agent (output.timeline) and
//! the beats contact sheet. At most 12 entries, ordered by f[0]:
//!   { beat: skill name | "walk" | "keys", src: "use[i]" | "generators[i]" | "keys",
//!     f: [first, last] (inclusive, absolute frames),
//!     end: { root: [x,y,z], yaw, hand_l: [x,y,z], hand_r: [x,y,z], on_l: ref | null, on_r: ref | null },
//!     planted: { l: [[f0, f1], ...], r: [...] },   // at most 4 per foot
//!     events: [{ f, object, event: "grab" | "release" | "show" | "hide" }] }
//! Metres to 3 decimals, degrees to 1. end is the pose at f[1]; planted = the heel or the ball below QA_LIMITS.plantH
//! over the ground and still, for 3 frames or more; events: grab/release when an object enters or leaves a hand,
//! show/hide when a visibility channel crosses 0.5.
use super::edit_lanes::{CompiledOut, Lanes};
use super::edit_vals::{arr, entries, finite, get, list, nums, obj, s, text};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::V;

const MAX_BEATS: usize = 12;
const PER_FOOT: usize = 4;
const MIN_PLANT: i64 = 3;
const STILL_Y: f64 = 0.0005;
fn r3(v: f64) -> f64 {
	crate::math::round(v * 1000.0) / 1000.0
}
fn r1(v: f64) -> f64 {
	crate::math::round(v * 10.0) / 10.0
}
fn vec3(p: V) -> Value {
	nums(&p.map(r3))
}

/// A beat before its poses are read.
#[derive(Clone, Debug)]
struct Beat {
	beat: Value,
	src: String,
	f: [f64; 2],
}

/// The beats' frame ranges: [{ beat, src, f }].
fn beats_of<O: CompiledOut + ?Sized>(out: &O, used: &[Value], spec: &Value) -> Vec<Beat> {
	let last = out.frame_count() as f64 - 1.0;
	let mut beats: Vec<Beat> = used.iter().enumerate().map(|(i, u)| {
		let f0 = get(u, "f0").as_f64().unwrap_or(f64::NAN);
		let end = match get(u, "end") {
			Value::Null => f0,
			e => e.as_f64().unwrap_or(f64::NAN),
		};
		Beat { beat: get(u, "skill").clone(), src: format!("use[{i}]"), f: [f0, end] }
	}).collect();
	for (i, g) in arr(get(spec, "generators")).iter().enumerate() {
		let f0 = get(g, "f0").as_f64().unwrap_or(f64::NAN);
		let steps = get(g, "steps").as_f64().unwrap_or(8.0);
		let period = get(g, "period").as_f64().unwrap_or(20.0);
		beats.push(Beat { beat: get(g, "type").clone(), src: format!("generators[{i}]"), f: [f0, f0 + 16.0 + steps * period + 18.0] });
	}
	let covered = |beats: &[Beat], f: f64| beats.iter().any(|b| f >= b.f[0] && f <= b.f[1]);
	let mut loose: Vec<f64> = Vec::new();
	for k in arr(get(spec, "keys")) {
		if let Some(f) = finite(get(k, "f")) {
			if !loose.contains(&f) && !covered(&beats, f) {
				loose.push(f);
			}
		}
	}
	loose.sort_by(|a, b| a.partial_cmp(b).unwrap());
	let mut run: Option<usize> = None;
	for f in loose {
		let extend = run.is_some_and(|r| {
			let end = beats[r].f[1];
			!beats.iter().any(|b| b.src != "keys" && b.f[1] > end && b.f[0] < f)
		});
		if extend {
			beats[run.unwrap()].f[1] = f;
		} else {
			beats.push(Beat { beat: s("keys"), src: "keys".into(), f: [f, f] });
			run = Some(beats.len() - 1);
		}
	}
	let clamp = |f: f64| crate::math::max(0.0, crate::math::min(last, crate::math::round(out.time_map(f).unwrap_or(f))));
	for b in beats.iter_mut() {
		b.f = [clamp(b.f[0]), clamp(b.f[1])];
	}
	beats.sort_by(|a, b| a.f[0].partial_cmp(&b.f[0]).unwrap_or(std::cmp::Ordering::Equal));
	beats.truncate(MAX_BEATS);
	beats
}

/// planted[side][f]: the heel or the ball low and still at absolute frame f (false outside the window).
fn planted_flags<L: Lanes>(l: &L, out: &L::Out) -> [Vec<u8>; 2] {
	let n = out.frame_count();
	let a = out.f0();
	let mut flags = [vec![0u8; n], vec![0u8; n]];
	let plant_h = l.qa_limit("plantH");
	let slide = l.qa_limit("slide");
	for (k, side) in ["Left", "Right"].iter().enumerate() {
		let sole: Vec<Option<(V, V)>> = (0..out.frames_len()).map(|i| out.state(i).and_then(|_| l.ground_sole(out, i, side))).collect();
		for (i, p) in sole.iter().enumerate() {
			let q = if i > 0 { sole.get(i - 1) } else { sole.get(i + 1) }.cloned().flatten();
			let (Some(p), Some(q)) = (p, q) else { continue };
			let ok = [(p.0, q.0), (p.1, q.1)].iter().any(|(pk, qk)| pk[1] < plant_h && (pk[1] - qk[1]).abs() < STILL_Y && crate::math::hypot2(pk[0] - qk[0], pk[2] - qk[2]) <= slide);
			let at = a + i as i64;
			if at >= 0 && (at as usize) < n {
				flags[k][at as usize] = ok as u8;
			}
		}
	}
	flags
}

fn planted_in(flags: &[u8], f0: f64, f1: f64) -> Vec<[f64; 2]> {
	let mut runs: Vec<[f64; 2]> = Vec::new();
	let mut start: Option<i64> = None;
	let (f0, f1) = (f0 as i64, f1 as i64);
	for f in f0..=f1 + 1 {
		let on = f <= f1 && f >= 0 && flags.get(f as usize) == Some(&1);
		if on && start.is_none() {
			start = Some(f);
		}
		if !on {
			if let Some(s0) = start {
				if f - s0 >= MIN_PLANT {
					runs.push([s0 as f64, (f - 1) as f64]);
				}
				start = None;
			}
		}
	}
	if runs.len() <= PER_FOOT {
		return runs;
	}
	let mut inner = runs[1..runs.len() - 1].to_vec();
	inner.sort_by(|x, y| ((y[1] - y[0]) - (x[1] - x[0])).partial_cmp(&0.0).unwrap().then(x[0].partial_cmp(&y[0]).unwrap()));
	inner.truncate(PER_FOOT - 2);
	let mut out = vec![runs[0]];
	out.extend(inner);
	out.push(runs[runs.len() - 1]);
	out.sort_by(|x, y| x[0].partial_cmp(&y[0]).unwrap());
	out
}

/// Every grab/release/show/hide of the take, by absolute frame: (f, object, event).
fn events_of<L: Lanes>(l: &L, out: &L::Out, spec: &Value) -> Vec<(f64, String, &'static str)> {
	let n = out.frame_count() as i64;
	let mut events = Vec::new();
	let objects = entries(get(spec, "objects"));
	for (id, o) in objects {
		for f in 1..n {
			let (was, is) = (l.in_hand_at(o, f - 1), l.in_hand_at(o, f));
			if is && !was {
				events.push((f as f64, id.clone(), "grab"));
			}
			if was && !is {
				events.push(((f - 1) as f64, id.clone(), "release"));
			}
		}
	}
	// every object a channel shows (a carry's or a switch's visible) gets its own event
	let mut owners: Vec<(String, Vec<String>)> = Vec::new();
	for (id, o) in objects {
		if let Value::Str(ch) = get(o, "visible") {
			match owners.iter_mut().find(|(k, _)| k == ch) {
				Some(slot) => slot.1.push(id.clone()),
				None => owners.push((ch.clone(), vec![id.clone()])),
			}
		}
	}
	let mut channels: Vec<String> = owners.iter().map(|(k, _)| k.clone()).collect();
	for c in out.baked_channels() {
		if c.ends_with("_vis") && !channels.contains(&c) {
			channels.push(c);
		}
	}
	for ch in channels {
		let Some(v) = out.baked(&ch) else { continue };
		for f in 1..n as usize {
			let was = v.get(f - 1).is_some_and(|x| *x > 0.5);
			let is = v.get(f).is_some_and(|x| *x > 0.5);
			if was != is {
				let who = owners.iter().find(|(k, _)| *k == ch).map(|(_, ids)| ids.clone()).unwrap_or_else(|| vec![ch.clone()]);
				for object in who {
					events.push((f as f64, object, if is { "show" } else { "hide" }));
				}
			}
		}
	}
	events.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
	events
}

/// "object:<id>" held by hand k at f, else the "anchor:<a>" with the largest weight > 0.5, else null.
fn on_of<L: Lanes>(l: &L, spec: &Value, c: &[(String, f64)], k: &str, f: i64) -> Value {
	for (id, o) in entries(get(spec, "objects")) {
		let prop = text(get(o, "prop"));
		if text(get(get(get(spec, "props"), &prop), "hand")) == k && l.in_hand_at(o, f) {
			return s(format!("object:{id}"));
		}
	}
	let (mut best, mut bw) = (None, 0.5);
	for (ch, w) in c {
		let Some(rest) = ch.strip_prefix("w_") else { continue };
		let Some((name, side)) = rest.rsplit_once('_') else { continue };
		if !name.is_empty() && side == k && *w > bw {
			best = Some(name.to_string());
			bw = *w;
		}
	}
	best.map(|b| s(format!("anchor:{b}"))).unwrap_or(Value::Null)
}

fn end_of<L: Lanes>(l: &L, out: &L::Out, spec: &Value, f: f64) -> Value {
	let i = f as i64 - out.f0();
	if i < 0 || i as usize >= out.frames_len() {
		return Value::Null;
	}
	let Some(st) = out.state(i as usize) else { return Value::Null };
	let c = out.channels(i as usize);
	let sk = out.sk();
	let joint = |n: &str| sk.idx(n).and_then(|j| st.p.get(j).copied().flatten()).unwrap_or([f64::NAN; 3]);
	let yaw = c.iter().find(|(k, _)| k == "yaw").map(|(_, v)| *v).unwrap_or(0.0);
	obj(vec![
		("root", vec3(joint("Hips"))),
		("yaw", Value::Num(r1(yaw))),
		("hand_l", vec3(joint("LeftHand"))),
		("hand_r", vec3(joint("RightHand"))),
		("on_l", on_of(l, spec, &c, "l", f as i64)),
		("on_r", on_of(l, spec, &c, "r", f as i64)),
	])
}

/// `timelineOf(out, { used, spec })`: used = the skills expandUse ran, spec = the expanded spec.
pub fn timeline_of<L: Lanes>(l: &L, out: &L::Out, used: &Value, spec: &Value) -> Vec<Value> {
	let beats = beats_of(out, arr(used), spec);
	if beats.is_empty() {
		return Vec::new();
	}
	let flags = planted_flags(l, out);
	let events = events_of(l, out, spec);
	let runs = |v: Vec<[f64; 2]>| list(v.into_iter().map(|r| nums(&r)).collect());
	beats
		.into_iter()
		.map(|b| {
			obj(vec![
				("beat", b.beat),
				("src", s(b.src)),
				("f", nums(&b.f)),
				("end", end_of(l, out, spec, b.f[1])),
				("planted", obj(vec![("l", runs(planted_in(&flags[0], b.f[0], b.f[1]))), ("r", runs(planted_in(&flags[1], b.f[0], b.f[1])))])),
				("events", list(events.iter().filter(|e| e.0 >= b.f[0] && e.0 <= b.f[1]).map(|e| obj(vec![("f", Value::Num(e.0)), ("object", s(e.1.clone())), ("event", s(e.2))])).collect())),
			])
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn planted_runs_keep_first_last_and_longest() {
		let mut flags = vec![0u8; 40];
		for r in [[0, 3], [6, 8], [10, 20], [22, 24], [26, 27], [30, 39]] {
			for f in r[0]..=r[1] {
				flags[f] = 1;
			}
		}
		// runs of 3 frames or more: [0,3] [6,8] [10,20] [22,24] [30,39]; 5 > 4: first, last, the 2 longest inner
		assert_eq!(planted_in(&flags, 0.0, 39.0), vec![[0.0, 3.0], [6.0, 8.0], [10.0, 20.0], [30.0, 39.0]]);
		assert_eq!(planted_in(&flags, 10.0, 15.0), vec![[10.0, 15.0]]);
	}
}
