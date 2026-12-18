//! Port of `src/camera-travel.js` (203 lines), lane page-camera (started as a stub by lane screen-camera): a camera
//! that travels with its subjects through a shot (frame_shot over: "travel"). Pure over the subjects' posed joints per
//! frame and the scene's boxes (`sightline::Subjects`). The JS is the specification (PORT-BIND.md): same inputs, same
//! outputs; what looks wrong is ported as it is and listed in the lane's diff file.
//!
//! The JS's callbacks come as data: `opts.aimAt(frame)` as `aims` (`{ frame: { x, y, z } | null }`) and
//! travelTrack's `aimAt(id, frame)` as a table `{ "<id>|<frame>": { x, y, z } | null }`; the page fills both with
//! camera-direction.js castAimPoint before the call. A body's own solid (solid-shape.js) is answered by the page
//! (sightline.rs `Solids`): `opts.solids` is `{ ids, hits }`.

use super::camera_direction::{build_shot_camera_tracks, TrackInputs};
use super::camera_follow::build_rail;
use super::camera_move::Filmback;
use super::sightline::{blockers_at, Solids, Subjects, HIDDEN_SHARE};
use super::speed_envelope::{create_timing, ENVELOPE_POINTS};
use super::three_math::{js_max, js_min};
use crate::handles::object_patch::to_fixed;
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;
const MARGIN: f64 = 1.1;
const PAD: f64 = 0.12;
const CLEAR: f64 = 0.25;
const TOLERANCE: f64 = 0.05;
const MAX_POINTS: usize = 512;
const MAX_MARKS: usize = 8;
const MAX_CUTS: f64 = 7.0;
/// speed-envelope.js `CUT_MIN_GAP`.
const CUT_MIN_GAP: f64 = 0.02;

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
	js_max(lo, js_min(hi, v))
}

fn max_of(v: impl IntoIterator<Item = f64>) -> f64 {
	v.into_iter().fold(f64::NEG_INFINITY, js_max)
}

fn min_of(v: impl IntoIterator<Item = f64>) -> f64 {
	v.into_iter().fold(f64::INFINITY, js_min)
}

/// JS `smooth(v, w)`: the mean over `w` either side, over fewer toward the ends.
fn smooth(v: &[f64], w: f64) -> Vec<f64> {
	let n = v.len();
	(0..n)
		.map(|i| {
			let h = (w as usize).min(i).min(n - 1 - i);
			let mut s = 0.0;
			for x in &v[i - h..=i + h] {
				s += x;
			}
			s / (2 * h + 1) as f64
		})
		.collect()
}

/// One row of `pathOf`: the subjects' middle on the floor, their lowest point and height at a frame.
#[derive(Debug, Clone)]
struct Row<'a> {
	f: f64,
	x: f64,
	z: f64,
	low: f64,
	height: f64,
	p: &'a [[f64; 3]],
}

fn path_of<'a>(out: &'a Subjects, frames: &[f64]) -> Vec<Option<Row<'a>>> {
	frames
		.iter()
		.map(|&f| {
			let p = out.joints_at(f);
			if p.is_empty() {
				return None;
			}
			let mid = |k: usize| (min_of(p.iter().map(|q| q[k])) + max_of(p.iter().map(|q| q[k]))) / 2.0;
			let (lo, hi) = (min_of(p.iter().map(|q| q[1])), max_of(p.iter().map(|q| q[1])));
			Some(Row { f, x: mid(0), z: mid(2), low: lo, height: hi - lo, p })
		})
		.collect()
}

fn mean(v: &[f64]) -> f64 {
	v.iter().fold(0.0, |a, b| a + b) / v.len() as f64
}

/// JS `travelSpan(out, frames)`: `(extentM, middle)`; None without poses.
pub fn travel_span(out: &Subjects, frames: &[f64]) -> Option<(f64, [f64; 3])> {
	let rows: Vec<Row> = path_of(out, frames).into_iter().flatten().collect();
	if rows.is_empty() {
		return None;
	}
	let xs: Vec<f64> = rows.iter().map(|r| r.x).collect();
	let zs: Vec<f64> = rows.iter().map(|r| r.z).collect();
	let ys: Vec<f64> = rows.iter().map(|r| r.low + r.height / 2.0).collect();
	let extent = math::hypot(max_of(xs.iter().copied()) - min_of(xs.iter().copied()), max_of(zs.iter().copied()) - min_of(zs.iter().copied()));
	Some((extent, [mean(&xs), mean(&ys), mean(&zs)]))
}

#[derive(Debug, Clone, Copy)]
struct Pt {
	x: f64,
	z: f64,
}

/// JS `shapeOf(points, tolerance, most)`: the indices that carry a line's shape.
fn shape_of(points: &[Pt], tolerance: f64, most: usize) -> Vec<usize> {
	let off = |p: Pt, a: Pt, b: Pt| {
		let (ux, uz) = (b.x - a.x, b.z - a.z);
		let l = ux * ux + uz * uz;
		let t = if l > 0.0 { clamp(((p.x - a.x) * ux + (p.z - a.z) * uz) / l, 0.0, 1.0) } else { 0.0 };
		math::hypot(p.x - a.x - t * ux, p.z - a.z - t * uz)
	};
	let last = points.len() - 1;
	let mut eps = tolerance;
	loop {
		let mut kept = vec![0, last];
		let mut stack = vec![(0, last)];
		while let Some((a, b)) = stack.pop() {
			let mut worst = eps;
			let mut at: Option<usize> = None;
			for i in a + 1..b {
				let d = off(points[i], points[a], points[b]);
				if d > worst {
					worst = d;
					at = Some(i);
				}
			}
			if let Some(at) = at.filter(|&at| at > 0) {
				kept.push(at);
				stack.push((a, at));
				stack.push((at, b));
			}
		}
		kept.sort_unstable();
		kept.dedup();
		if kept.len() <= most {
			return kept;
		}
		eps *= 1.5;
	}
}

/// JS `walked(path)`: a path as it is walked.
struct Walked {
	path: Vec<Pt>,
	cum: Vec<f64>,
	total: f64,
	weight: Vec<f64>,
}

impl Walked {
	fn new(path: Vec<Pt>) -> Walked {
		let n = path.len();
		let mut cum = vec![0.0];
		for i in 1..n {
			cum.push(cum[i - 1] + math::hypot(path[i].x - path[i - 1].x, path[i].z - path[i - 1].z));
		}
		let total = cum[n - 1];
		let weight = (0..n).map(|i| (cum[(n - 1).min(i + 1)] - cum[i.saturating_sub(1)]) / 2.0).collect();
		Walked { path, cum, total, weight }
	}

	fn first(&self, s: f64) -> usize {
		let (mut lo, mut hi) = (0usize, self.cum.len() - 1);
		while hi - lo > 1 {
			let m = (lo + hi) >> 1;
			if self.cum[m] <= s {
				lo = m;
			} else {
				hi = m;
			}
		}
		lo
	}

	fn at(&self, s: f64) -> Pt {
		let n = self.path.len();
		let lo = self.first(s);
		let hi = (n - 1).min(lo + 1);
		let span = self.cum[hi] - self.cum[lo];
		let t = if span > 0.0 { clamp((s - self.cum[lo]) / span, 0.0, 1.0) } else { 0.0 };
		let (a, b) = (self.path[lo], self.path[hi]);
		Pt { x: a.x + (b.x - a.x) * t, z: a.z + (b.z - a.z) * t }
	}

	fn within(&self, s: f64, reach: f64) -> (usize, usize) {
		let n = self.path.len();
		(self.first(js_max(0.0, s - reach)), (n - 1).min(self.first(js_min(self.total, s + reach)) + 1))
	}

	fn over(&self, values: &[f64], reach: f64) -> Vec<f64> {
		self.cum
			.iter()
			.enumerate()
			.map(|(i, &s)| {
				let (mut sum, mut all) = (0.0, 0.0);
				let (k0, end) = self.within(s, reach);
				for k in k0..=end {
					sum += values[k] * self.weight[k];
					all += self.weight[k];
				}
				if all > 1e-9 {
					sum / all
				} else {
					values[i]
				}
			})
			.collect()
	}

	fn spread(&self, values: &[f64]) -> Vec<f64> {
		let most = max_of(values.iter().copied());
		self.cum
			.iter()
			.enumerate()
			.map(|(i, &s)| {
				let mut v = values[i];
				let (k0, end) = self.within(s, most);
				for k in k0..=end {
					v = js_max(v, values[k] - (self.cum[k] - s).abs());
				}
				v
			})
			.collect()
	}

	fn headings(&self, reach: f64) -> Option<Vec<f64>> {
		let n = self.path.len();
		let raw: Vec<Option<f64>> = self
			.cum
			.iter()
			.map(|&s| {
				let a = self.at(js_max(0.0, s - reach));
				let b = self.at(js_min(self.total, s + reach));
				let (dx, dz) = (b.x - a.x, b.z - a.z);
				(math::hypot(dx, dz) > 1e-6).then(|| math::atan2(dx, dz) / DEG)
			})
			.collect();
		let known: Vec<(f64, usize)> = raw.iter().enumerate().filter_map(|(i, h)| h.map(|h| (h, i))).collect();
		if known.is_empty() {
			return None;
		}
		let mut filled: Vec<f64> = raw
			.iter()
			.enumerate()
			.map(|(i, h)| {
				h.unwrap_or_else(|| {
					let mut best = known[0];
					for k in &known[1..] {
						if (k.1 as f64 - i as f64).abs() < (best.1 as f64 - i as f64).abs() {
							best = *k;
						}
					}
					best.0
				})
			})
			.collect();
		for i in 1..n {
			filled[i] = filled[i - 1] + math::modulo(filled[i] - filled[i - 1] + 180.0, 360.0) - 180.0;
		}
		Some(self.over(&self.over(&filled, reach / 2.0), reach / 2.0))
	}
}

/// planTravel's options (`opts`), the callbacks as data.
#[derive(Debug)]
pub struct TravelOpts {
	pub tan_v: f64,
	pub aspect: f64,
	pub fraction: f64,
	pub level_share: f64,
	pub turn_deg: f64,
	pub fps: Option<f64>,
	pub limit: Option<f64>,
	pub max_height: Option<f64>,
	/// `aimAt(frame)`; None where the JS callback is absent or answers nothing.
	pub aims: Option<Vec<(f64, Option<[f64; 3]>)>>,
	/// `opts.solids`.
	pub solids: Solids,
}

fn opt_num(v: &Value, k: &str) -> Option<f64> {
	// `opts.x ?? d`: absent and null take the default
	match v.get(k) {
		None | Some(Value::Null) => None,
		Some(x) => Some(x.as_f64().unwrap_or(f64::NAN)),
	}
}

fn point3(v: &Value) -> Option<[f64; 3]> {
	if v.is_null() {
		return None;
	}
	let n = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	Some([n("x"), n("y"), n("z")])
}

impl TravelOpts {
	pub fn from_value(v: &Value) -> TravelOpts {
		let n = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
		let aims = v.get("aims").and_then(Value::as_obj).map(|a| a.iter().map(|(f, p)| (f.parse::<f64>().unwrap_or(f64::NAN), point3(p))).collect());
		TravelOpts {
			tan_v: n("tanV"),
			aspect: n("aspect"),
			fraction: n("fraction"),
			level_share: n("levelShare"),
			turn_deg: n("turnDeg"),
			fps: opt_num(v, "fps"),
			limit: opt_num(v, "limit"),
			max_height: opt_num(v, "maxHeight"),
			aims,
			solids: Solids::from_value(v.get("solids")),
		}
	}

	fn aim_at(&self, f: f64) -> Option<[f64; 3]> {
		self.aims.as_ref()?.iter().find(|(g, _)| *g == f).and_then(|(_, p)| *p)
	}
}

fn xz(p: Pt) -> Value {
	Value::obj(vec![("x", Value::Num(p.x)), ("z", Value::Num(p.z))])
}

/// JS `planTravel(out, frames, opts)` as the JS's answer (null without poses).
pub fn plan_travel(out: &Subjects, frames: &[f64], opts: &TravelOpts) -> Value {
	let rows: Vec<Option<Row>> = path_of(out, frames);
	let n = rows.len();
	if n == 0 || rows.iter().any(Option::is_none) {
		return Value::Null;
	}
	let rows: Vec<Row> = rows.into_iter().map(Option::unwrap).collect();
	let h = js_max(max_of(rows.iter().map(|r| r.height)), 0.1);
	let extent_m = travel_span(out, frames).map(|s| s.0).unwrap_or(f64::NAN);
	let holds_m = (h / opts.fraction) * opts.aspect * 0.5;
	if extent_m <= holds_m {
		return Value::obj(vec![("travels", Value::Bool(false)), ("extentM", Value::Num(extent_m)), ("holdsM", Value::Num(holds_m))]);
	}
	let w = js_max(2.0, math::round(opts.fps.unwrap_or(24.0) / 2.0));
	let aims: Vec<[f64; 3]> = rows.iter().map(|r| opts.aim_at(r.f).unwrap_or([r.x, r.low + r.height / 2.0, r.z])).collect();
	let cx = smooth(&aims.iter().map(|a| a[0]).collect::<Vec<_>>(), w);
	let cz = smooth(&aims.iter().map(|a| a[2]).collect::<Vec<_>>(), w);
	let low = smooth(&rows.iter().map(|r| r.low).collect::<Vec<_>>(), w);
	let path = Walked::new(cx.iter().zip(&cz).map(|(&x, &z)| Pt { x, z }).collect());
	let size_distance = h / (2.0 * opts.fraction * opts.tan_v);
	let mut distance_m = size_distance;
	let mut az: Vec<f64> = Vec::new();
	for _pass in 0..2 {
		let Some(travel) = path.headings(distance_m) else { return Value::Null };
		az = travel.iter().map(|t| t + opts.turn_deg).collect();
		distance_m = max_of(rows.iter().enumerate().map(|(i, row)| {
			let back = [math::sin(az[i] * DEG), math::cos(az[i] * DEG)];
			let right = [back[1], -back[0]];
			let aim = aims[i];
			let mut most = size_distance;
			for p in row.p {
				let v = (p[0] - aim[0]) * back[0]
					+ (p[2] - aim[2]) * back[1]
					+ MARGIN * js_max((((p[0] - aim[0]) * right[0] + (p[2] - aim[2]) * right[1]).abs() + PAD) / (opts.aspect * opts.tan_v), ((p[1] - aim[1]).abs() + PAD) / opts.tan_v);
				most = js_max(most, v);
			}
			most
		}));
	}
	let max_height = opts.max_height.unwrap_or(240.0);
	let eye_at = |i: usize, d: f64| [cx[i] + math::sin(az[i] * DEG) * d, clamp(low[i] + h * opts.level_share, 0.1, max_height), cz[i] + math::cos(az[i] * DEG) * d];
	let mut blocked = vec![0.0; n];
	let step = 1usize.max(math::round(n as f64 / 48.0) as usize);
	let mut i = 0;
	while i < n {
		let shows = |d: f64| blockers_at(out, eye_at(i, d), rows[i].f, &opts.solids).0 < CLEAR;
		if !shows(distance_m) {
			if let Some(k) = [0.85, 0.7, 0.55, 0.4, 0.3].into_iter().find(|&scale| shows(distance_m * scale)) {
				for j in (i + 1).saturating_sub(step)..n.min(i + step) {
					blocked[j] = js_max(blocked[j], distance_m * (1.0 - k));
				}
			}
		}
		i += step;
	}
	let near = path.spread(&blocked);
	let limit = opts.limit.unwrap_or(f64::INFINITY) - 0.1;
	let mut clamped = false;
	let eyes: Vec<[f64; 3]> = (0..n)
		.map(|i| {
			let e = eye_at(i, distance_m - near[i]);
			let (x, z) = (clamp(e[0], -limit, limit), clamp(e[2], -limit, limit));
			clamped = clamped || x != e[0] || z != e[2];
			[x, e[1], z]
		})
		.collect();
	let kept = shape_of(&eyes.iter().map(|e| Pt { x: e[0], z: e[2] }).collect::<Vec<_>>(), TOLERANCE * distance_m, MAX_POINTS);
	let points: Vec<Pt> = kept.iter().map(|&i| Pt { x: to_fixed(eyes[i][0], 3), z: to_fixed(eyes[i][2], 3) }).collect();
	let Some(rail) = build_rail(&points.iter().map(|p| (p.x, p.z)).collect::<Vec<_>>(), 0.05) else { return Value::Null };
	let mut mark = vec![0usize];
	let mut j = 0usize;
	for p in &points[1..] {
		while j < rail.points.len() - 1 && math::hypot(rail.points[j].0 - p.x, rail.points[j].1 - p.z) > 1e-6 {
			j += 1;
		}
		mark.push(j);
	}
	let mut along: Vec<f64> = Vec::with_capacity(n);
	for k in 0..kept.len() - 1 {
		let from = if k > 0 { kept[k] + 1 } else { 0 };
		for i in from..=kept[k + 1] {
			let mut best = f64::INFINITY;
			let mut place = rail.cum_len[mark[k]];
			for j in mark[k]..mark[k + 1] {
				let (a, b) = (rail.points[j], rail.points[j + 1]);
				let (ux, uz) = (b.0 - a.0, b.1 - a.1);
				let l = ux * ux + uz * uz;
				let t = if l > 0.0 { clamp(((eyes[i][0] - a.0) * ux + (eyes[i][2] - a.1) * uz) / l, 0.0, 1.0) } else { 0.0 };
				let off = math::hypot(eyes[i][0] - a.0 - t * ux, eyes[i][2] - a.1 - t * uz);
				if off < best {
					best = off;
					place = rail.cum_len[j] + t * (rail.cum_len[j + 1] - rail.cum_len[j]);
				}
			}
			along.push(js_max(along.last().copied().unwrap_or(0.0), place));
		}
	}
	let d: Vec<f64> = along.iter().map(|s| s / rail.length).collect();
	let d_at = |k: usize| d.get(k).copied().unwrap_or(f64::NAN);
	let at = |u: f64| {
		let x = clamp(u, 0.0, 1.0) * (n - 1) as f64;
		let lo = math::floor(x);
		let hi = ((n - 1) as f64).min(lo + 1.0);
		d_at(lo as usize) + (d_at(hi as usize) - d_at(lo as usize)) * (x - lo)
	};
	let mut cuts: Vec<(f64, f64)> = Vec::new();
	let segments = clamp(math::round((n - 1) as f64 / ENVELOPE_POINTS as f64), 1.0, MAX_CUTS + 1.0) as usize;
	for k in 1..segments {
		let i = math::round((k * (n - 1)) as f64 / segments as f64) as usize;
		let t = i as f64 / (n - 1) as f64;
		let last = cuts.last().copied().unwrap_or((0.0, 0.0));
		if d_at(i) > last.1 + 0.01 && d_at(i) < 0.99 && t > last.0 + CUT_MIN_GAP && t < 1.0 - CUT_MIN_GAP {
			cuts.push((t, d_at(i)));
		}
	}
	let mut bounds = vec![0.0];
	bounds.extend(cuts.iter().map(|c| c.0));
	bounds.push(1.0);
	let envelopes: Vec<Value> = (1..bounds.len())
		.map(|k| {
			let (b0, b1) = (bounds[k - 1], bounds[k]);
			Value::Arr(
				(0..ENVELOPE_POINTS)
					.map(|j| {
						let spacing = (b1 - b0) / (ENVELOPE_POINTS - 1) as f64;
						let u = b0 + spacing * j as f64;
						let hh = js_max(0.5 / js_max(1.0, (n - 1) as f64), spacing / 2.0);
						let (from, to) = (js_max(0.0, u - hh), js_min(1.0, u + hh));
						Value::Num(js_max(0.0, (at(to) - at(from)) / (to - from)))
					})
					.collect(),
			)
		})
		.collect();
	let ys: Vec<f64> = eyes.iter().map(|e| e[1]).collect();
	let flat = max_of(ys.iter().copied()) - min_of(ys.iter().copied()) < TOLERANCE * distance_m;
	let crane: Vec<(f64, f64)> = if flat {
		Vec::new()
	} else {
		let marks: Vec<(f64, f64)> = shape_of(&eyes.iter().enumerate().map(|(i, e)| Pt { x: d_at(i) * rail.length, z: e[1] }).collect::<Vec<_>>(), TOLERANCE * distance_m, MAX_MARKS)
			.into_iter()
			.map(|i| (clamp(d_at(i), 0.0, 1.0), ys[i]))
			.collect();
		marks.iter().enumerate().filter(|(k, m)| *k == 0 || m.0 > marks[k - 1].0 + 1e-3).map(|(_, m)| *m).collect()
	};
	let near_idx: Vec<usize> = near.iter().enumerate().filter(|(_, v)| **v > 0.05).map(|(i, _)| i).collect();
	let nearer_m = js_max(0.0, max_of(near.iter().copied()));
	let timing_input = Value::obj(vec![
		("cuts", Value::Arr(cuts.iter().map(|(t, d)| Value::obj(vec![("t", Value::Num(*t)), ("d", Value::Num(*d))])).collect())),
		("envelopes", Value::Arr(envelopes)),
	]);
	let timing = create_timing(&timing_input).map_or(Value::Null, |t| {
		Value::obj(vec![
			("cuts", Value::Arr(t.cuts.iter().map(|(t, d)| Value::obj(vec![("t", Value::Num(*t)), ("d", Value::Num(*d))])).collect())),
			("envelopes", Value::Arr(t.envelopes.iter().map(|e| Value::Arr(e.iter().map(|v| Value::Num(*v)).collect())).collect())),
		])
	});
	let height = if crane.len() < 2 {
		Value::Num(ys[0])
	} else {
		Value::Arr(crane.iter().map(|(t, hgt)| Value::obj(vec![("t", Value::Num(*t)), ("height", Value::Num(*hgt))])).collect())
	};
	Value::obj(vec![
		("travels", Value::Bool(true)),
		("points", Value::Arr(points.iter().map(|p| xz(*p)).collect())),
		("height", height),
		("dollyTiming", timing),
		("distanceM", Value::Num(distance_m)),
		("extentM", Value::Num(extent_m)),
		("holdsM", Value::Num(holds_m)),
		("nearerM", Value::Num(nearer_m)),
		("nearerFrames", if near_idx.is_empty() { Value::Null } else { Value::Arr(vec![Value::Num(rows[near_idx[0]].f), Value::Num(rows[*near_idx.last().unwrap()].f)]) }),
		("clamped", Value::Bool(clamped)),
	])
}

/// JS `travelTrack({ shot, frameCount, fps, aimAt, filmback, fovDeg })`: `[{ frame, fovDeg, pos, yaw, pitch, ... }]`,
/// with `aimAt` a table `{ "<id>|<frame>": point | null }` (an id or frame not in it answers nothing).
pub fn travel_track(args: &Value) -> Value {
	let shot = args.get("shot").cloned().unwrap_or(Value::Null);
	let frame_count = args.get("frameCount").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
	let fps = args.get("fps").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let fov_deg = args.get("fovDeg").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let table: Vec<(String, Option<[f64; 3]>)> = args.get("aimAt").and_then(Value::as_obj).unwrap_or(&[]).iter().map(|(k, v)| (k.clone(), point3(v))).collect();
	let aim_at = |id: &str, f: f64| -> Option<[f64; 3]> {
		let key = format!("{id}|{}", cc_doc::json::fmt_number(f));
		table.iter().find(|(k, _)| *k == key).and_then(|(_, p)| *p)
	};
	let fb = args.get("filmback").cloned().unwrap_or(Value::Null);
	let filmback = Filmback { sensor_id: fb.get("sensorId").and_then(Value::as_str).map(str::to_string), aspect_ratio: fb.get("aspectRatio").and_then(Value::as_f64) };
	let first_id = shot.get("subjectIds").and_then(Value::as_arr).and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("undefined").to_string();
	// `aimAt(id, f) ?? { x: 0, z: 0 }`: a missing aim stands at the origin with no height
	let subject_track: Vec<Option<[f64; 3]>> = (0..frame_count).map(|f| Some(aim_at(&first_id, f as f64).unwrap_or([0.0, f64::NAN, 0.0]))).collect();
	let yaw_of = |_: &Value| 0.0;
	let body_at = |_: f64| None;
	let inputs = TrackInputs { subject_track: &subject_track, fps, yaw_deg_of: &yaw_of, aim_at: &aim_at, filmback, body_at: &body_at, fov_deg };
	let combined = build_shot_camera_tracks(std::slice::from_ref(&shot), &inputs);
	let start = shot.get("startFrame").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let end = shot.get("endFrame").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let mut rows = Vec::new();
	let mut f = start;
	while f <= end {
		if let Some(Some(s)) = (f >= 0.0).then(|| combined.get(f as usize)).flatten() {
			let mut fields = vec![
				("frame".to_string(), Value::Num(f)),
				("fovDeg".to_string(), Value::Num(fov_deg)),
				("pos".to_string(), Value::obj(vec![("x", Value::Num(s.pos.x)), ("y", Value::Num(s.pos.y)), ("z", Value::Num(s.pos.z))])),
				("yaw".to_string(), Value::Num(s.yaw)),
				("pitch".to_string(), Value::Num(s.pitch)),
			];
			if let Some(v) = s.s {
				fields.push(("s".into(), Value::Num(v)));
			}
			if let Some(v) = s.fov_deg {
				fields[1].1 = Value::Num(v);
			}
			if let Some(v) = s.roll_deg {
				fields.push(("rollDeg".into(), Value::Num(v)));
			}
			rows.push(Value::Obj(fields));
		}
		f += 1.0;
	}
	Value::Arr(rows)
}

/// The camera of one travelTrack row.
struct Cam {
	frame: f64,
	pos: [f64; 3],
	yaw: f64,
	pitch: f64,
	fov_deg: Option<f64>,
}

fn cam_of(v: &Value) -> Cam {
	let n = |x: Option<&Value>| x.and_then(Value::as_f64).unwrap_or(f64::NAN);
	let pos = v.get("pos");
	Cam {
		frame: n(v.get("frame")),
		pos: [n(pos.and_then(|p| p.get("x"))), n(pos.and_then(|p| p.get("y"))), n(pos.and_then(|p| p.get("z")))],
		yaw: n(v.get("yaw")),
		pitch: n(v.get("pitch")),
		fov_deg: match v.get("fovDeg") {
			None | Some(Value::Null) => None,
			Some(x) => Some(x.as_f64().unwrap_or(f64::NAN)),
		},
	}
}

/// JS `travelChecks(out, cams, { aspect })`: what a camera track shows of the joints, frame by frame.
pub fn travel_checks(out: &Subjects, cams: &[Value], aspect: f64, solids: &Solids) -> Value {
	let (mut clipped, mut behind, mut hidden, mut fractions) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	let every = 1usize.max(math::round(cams.len() as f64 / 24.0) as usize);
	let mut sampled = 0;
	for (k, cam) in cams.iter().map(cam_of).enumerate() {
		let p = out.joints_at(cam.frame);
		if p.is_empty() {
			continue;
		}
		let tan_v = math::tan((cam.fov_deg.unwrap_or(45.0) * DEG) / 2.0);
		let cp = math::cos(cam.pitch);
		let ahead = [-math::sin(cam.yaw) * cp, math::sin(cam.pitch), -math::cos(cam.yaw) * cp];
		let right = [math::cos(cam.yaw), 0.0, -math::sin(cam.yaw)];
		let up = [right[1] * ahead[2] - right[2] * ahead[1], right[2] * ahead[0] - right[0] * ahead[2], right[0] * ahead[1] - right[1] * ahead[0]];
		let eye = cam.pos;
		let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
		let screen: Vec<(f64, f64, f64)> = p
			.iter()
			.map(|q| {
				let rel = [q[0] - eye[0], q[1] - eye[1], q[2] - eye[2]];
				let depth = dot(rel, ahead);
				(depth, dot(rel, right) / (js_max(depth, 1e-6) * tan_v * aspect), dot(rel, up) / (js_max(depth, 1e-6) * tan_v))
			})
			.collect();
		if screen.iter().any(|s| s.0 <= 0.0) {
			behind.push(cam.frame);
		}
		if screen.iter().any(|s| s.0 <= 0.0 || s.1.abs() > 1.0 || s.2.abs() > 1.0) {
			clipped.push(cam.frame);
		}
		fractions.push((max_of(screen.iter().map(|s| s.2)) - min_of(screen.iter().map(|s| s.2))) / 2.0);
		if k % every != 0 {
			continue;
		}
		sampled += 1;
		if blockers_at(out, eye, cam.frame, solids).0 >= HIDDEN_SHARE {
			hidden.push(cam.frame);
		}
	}
	let mut sorted = fractions.clone();
	// JS sort((a, b) => a - b): a NaN comparison counts as equal
	sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	let middle = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
	let sizes = [("extreme close-up", 2.8), ("close-up", 1.6), ("medium close-up", 1.15), ("medium shot", 0.8), ("medium-wide shot", 0.52), ("wide shot", 0.3), ("extreme wide shot", 0.0)];
	let derived = sizes.iter().find(|(_, x)| middle >= *x).map(|(s, _)| Value::str(*s));
	let Some(derived) = derived else {
		return Value::Null;
	};
	let nums = |v: &[f64]| Value::Arr(v.iter().take(6).map(|x| Value::Num(*x)).collect());
	Value::obj(vec![
		("frames", Value::Num(fractions.len() as f64)),
		("inPicture", Value::Num((fractions.len() - clipped.len()) as f64)),
		("clipped", nums(&clipped)),
		("behindCamera", nums(&behind)),
		("hidden", nums(&hidden)),
		("hiddenFrames", Value::Num(hidden.len() as f64)),
		("sampled", Value::Num(sampled as f64)),
		("screenFraction", if sorted.is_empty() { Value::Arr(vec![Value::Num(0.0), Value::Num(0.0)]) } else { Value::Arr(vec![Value::Num(to_fixed(sorted[0], 2)), Value::Num(to_fixed(*sorted.last().unwrap(), 2))]) }),
		("middle", Value::Num(to_fixed(middle, 3))),
		("derivedSize", derived),
	])
}

/// `travelChecks` throws where `.find` finds no size (a NaN middle): `Cannot read properties of undefined (reading '0')`.
pub fn travel_checks_value(out: &Subjects, cams: &[Value], aspect: f64, solids: &Solids) -> Result<Value, String> {
	match travel_checks(out, cams, aspect, solids) {
		Value::Null => Err("Cannot read properties of undefined (reading '0')".into()),
		v => Ok(v),
	}
}

/// travelSpan's answer as the JS gives it.
pub fn travel_span_value(out: &Subjects, frames: &[f64]) -> Value {
	match travel_span(out, frames) {
		None => Value::Null,
		Some((extent, middle)) => Value::obj(vec![("extentM", Value::Num(extent)), ("middle", Value::Arr(middle.iter().map(|v| Value::Num(*v)).collect()))]),
	}
}
