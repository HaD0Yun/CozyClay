//! src/motion3/compiler/channels.js: keyed channels -> per-frame values. A channel is interpolated only through the
//! keys that set it; before its first key and after its last it holds. Numbers, number arrays and { preset: weight }
//! objects; `step` keys jump at their frame. Flow (spec.flow): the placing channels are monotone cubic (PCHIP) and on
//! time; the body's own swing carries its speed through a key (Catmull-Rom, the overshoot bounded) and trails the body;
//! flow fades out as an arm goes onto its IK. Overlap (overlap.rs) breaks each change along the chains on top.
use std::collections::HashMap;

use super::overlap::{contact_gap, ik_gap, overlap_delay, settle_bump, side_trail, Curve, TrailList, OVERLAP_SLOPE};
use super::pose::{Ch, Chans};
use crate::js::JsVal;
use crate::math as jm;

/// A key: { f, set: { channel: value }, step?: [channel], src? } (and fill: a key MotionBricks filled in).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Key {
	pub f: f64,
	pub set: Chans,
	pub step: Option<Vec<String>>,
	pub src: Option<String>,
	pub fill: bool,
}
impl Key {
	pub fn new(f: f64, set: Chans, src: Option<String>) -> Key {
		Key { f, set, step: None, src, fill: false }
	}
	/// A spec key as the JS object holds it.
	pub fn from_js(v: &JsVal) -> Key {
		let set = match v.get("set") {
			JsVal::Obj(fields) => Chans(fields.iter().map(|(k, x)| (k.clone(), Ch::from_js(x))).collect()),
			_ => Chans::default(),
		};
		Key {
			f: v.get("f").num().unwrap_or(f64::NAN),
			set,
			step: v.get("step").arr().map(|a| a.iter().filter_map(|x| x.str().map(String::from)).collect()),
			src: v.get("src").str().map(String::from),
			fill: v.get("fill").bool().unwrap_or(false),
		}
	}
	pub fn to_js(&self) -> JsVal {
		let mut fields = vec![("f".to_string(), JsVal::Num(self.f)), ("set".to_string(), self.set.to_js())];
		if let Some(step) = &self.step {
			fields.push(("step".into(), JsVal::array(step.iter().map(|s| JsVal::Str(s.clone())).collect())));
		}
		if let Some(src) = &self.src {
			fields.push(("src".into(), JsVal::Str(src.clone())));
		}
		if self.fill {
			fields.push(("fill".into(), JsVal::Bool(true)));
		}
		JsVal::object(fields)
	}
}

/// One key of one channel: { f, value, step, src }.
#[derive(Clone, Debug, PartialEq)]
pub struct Pt {
	pub f: f64,
	pub value: Ch,
	pub step: bool,
	pub src: Option<String>,
}

/// The baked channels: per channel, one value a frame, in the order the JS object holds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Baked {
	names: Vec<String>,
	series: Vec<Vec<Ch>>,
	index: HashMap<String, usize>,
}
impl Baked {
	pub fn get(&self, ch: &str) -> Option<&Vec<Ch>> {
		self.index.get(ch).map(|&i| &self.series[i])
	}
	/// A numeric channel's values (a non-number reads NaN).
	pub fn nums(&self, ch: &str) -> Option<Vec<f64>> {
		self.get(ch).map(|v| v.iter().map(|x| x.as_num().unwrap_or(f64::NAN)).collect())
	}
	/// baked[ch][f] as a number (None: no such channel; NaN: not a number or past the end).
	pub fn num_at(&self, ch: &str, f: usize) -> Option<f64> {
		self.get(ch).map(|v| v.get(f).and_then(Ch::as_num).unwrap_or(f64::NAN))
	}
	pub fn v3_at(&self, ch: &str, f: usize) -> Option<[f64; 3]> {
		self.get(ch).and_then(|v| v.get(f)).and_then(Ch::as_v3)
	}
	pub fn has(&self, ch: &str) -> bool {
		self.index.contains_key(ch)
	}
	/// baked[ch] = values, keeping the channel's place when it is there.
	pub fn set(&mut self, ch: &str, values: Vec<Ch>) {
		match self.index.get(ch) {
			Some(&i) => self.series[i] = values,
			None => {
				self.index.insert(ch.to_string(), self.names.len());
				self.names.push(ch.to_string());
				self.series.push(values);
			}
		}
	}
	pub fn set_nums(&mut self, ch: &str, values: Vec<f64>) {
		self.set(ch, values.into_iter().map(Ch::Num).collect());
	}
	pub fn names(&self) -> &[String] {
		&self.names
	}
	pub fn iter(&self) -> impl Iterator<Item = (&String, &Vec<Ch>)> {
		self.names.iter().zip(self.series.iter())
	}
}

fn pchip_slopes(x: &[f64], y: &[f64]) -> Vec<f64> {
	let n = y.len();
	let mut m = vec![0.0; n];
	for i in 1..n.saturating_sub(1) {
		let h0 = x[i] - x[i - 1];
		let h1 = x[i + 1] - x[i];
		let d0 = (y[i] - y[i - 1]) / h0;
		let d1 = (y[i + 1] - y[i]) / h1;
		if d0 * d1 > 0.0 {
			let w1 = 2.0 * h1 + h0;
			let w2 = h1 + 2.0 * h0;
			m[i] = (w1 + w2) / (w1 / d0 + w2 / d1);
		}
	}
	m
}

fn pchip_eval(x: &[f64], y: &[f64], m: &[f64], q: f64) -> f64 {
	if x.len() == 1 || q <= x[0] {
		return y[0];
	}
	if q >= x[x.len() - 1] {
		return y[y.len() - 1];
	}
	let mut i = 0;
	while q > x[i + 1] {
		i += 1;
	}
	let h = x[i + 1] - x[i];
	let t = (q - x[i]) / h;
	let t2 = t * t;
	let t3 = t2 * t;
	(2.0 * t3 - 3.0 * t2 + 1.0) * y[i] + (t3 - 2.0 * t2 + t) * h * m[i] + (-2.0 * t3 + 3.0 * t2) * y[i + 1] + (t3 - t2) * h * m[i + 1]
}

fn sided<'a>(ch: &'a str) -> Option<&'a str> {
	ch.strip_suffix("_l").or_else(|| ch.strip_suffix("_r"))
}
fn trunk_axis(ch: &str, bases: &[&str]) -> bool {
	bases.iter().any(|b| ch.strip_prefix(b).and_then(|r| r.strip_prefix('_')).is_some_and(|r| matches!(r, "yaw" | "pitch" | "roll")))
}
/// FLOW_SMOOTH: /^(spine|chest|head)_(yaw|pitch|roll)$|^(aswing|abend)_[lr]$/
fn flow_smooth(ch: &str) -> bool {
	trunk_axis(ch, &["spine", "chest", "head"]) || matches!(sided(ch), Some("aswing" | "abend"))
}
/// ARM: /^(hand|armw|elbow|aswing|abend|wflex|wtwist)_[lr]$/
fn arm_channel(ch: &str) -> bool {
	matches!(sided(ch), Some("hand" | "armw" | "elbow" | "aswing" | "abend" | "wflex" | "wtwist"))
}
const OVER_FRAC: f64 = 0.15;
const OVER_MAX: f64 = 6.0;
const HEAD_LEAD: f64 = 5.0;
fn ik_sides(ch: &str) -> Vec<&'static str> {
	if ch.starts_with("spine_") || ch.starts_with("chest_") || ch.starts_with("head_") {
		vec!["l", "r"]
	} else if matches!(sided(ch), Some("aswing" | "abend" | "wflex" | "wtwist")) {
		vec![if ch.ends_with('l') { "l" } else { "r" }]
	} else {
		vec![]
	}
}
fn lag_family(ch: &str) -> Option<&'static str> {
	if ch.starts_with("spine_") || ch.starts_with("chest_") {
		Some("spine")
	} else if ch.starts_with("head_") {
		Some("head")
	} else if matches!(sided(ch), Some("aswing" | "abend")) {
		Some("arms")
	} else {
		None
	}
}
/// /^w_.+_[lr]$/
pub fn is_weight_channel(ch: &str) -> bool {
	ch.starts_with("w_") && sided(ch).is_some_and(|b| b.len() > 2)
}

/// flowOptions: spec.flow -> { smooth, lag: { spine, head, arms }, overlap, headLead, seed, hands }.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
	pub smooth: bool,
	/// lag by family (spine, head, arms; and any other key a spec's lag object names)
	pub lag: Vec<(String, f64)>,
	pub overlap: f64,
	pub head_lead: f64,
	pub seed: String,
	/// [l, r]: the frames each hand works on something.
	pub hands: [Vec<(f64, f64)>; 2],
}
impl Flow {
	fn lag_of(&self, family: Option<&str>) -> f64 {
		let name = family.unwrap_or("null");
		self.lag.iter().find(|(k, _)| k == name).map(|(_, v)| *v).unwrap_or(0.0)
	}
}
impl Default for Flow {
	fn default() -> Self {
		flow_options(&JsVal::Undef, "", [Vec::new(), Vec::new()])
	}
}

pub fn flow_options(flow: &JsVal, seed: &str, hands: [Vec<(f64, f64)>; 2]) -> Flow {
	let lag3 = |v: f64| vec![("spine".to_string(), v), ("head".to_string(), v), ("arms".to_string(), v)];
	if matches!(flow, JsVal::Bool(false)) {
		return Flow { smooth: false, lag: lag3(0.0), overlap: 0.0, head_lead: 0.0, seed: seed.into(), hands };
	}
	let f = flow;
	let lag = if matches!(f.get("lag"), JsVal::Bool(false)) { JsVal::Num(0.0) } else { f.get("lag").clone() };
	let each = match &lag {
		JsVal::Num(v) => lag3(*v),
		other => {
			let mut l = vec![("spine".to_string(), 0.0), ("head".to_string(), 2.0), ("arms".to_string(), 3.0)];
			if let JsVal::Obj(fields) = other {
				for (k, v) in fields.iter() {
					// a non-number lag reads as `?? 0` would (undefined) or as NaN
					let x = match v {
						JsVal::Num(x) => *x,
						JsVal::Undef | JsVal::Null => f64::NAN,
						_ => f64::NAN,
					};
					match l.iter_mut().find(|(n, _)| n == k) {
						Some(slot) => slot.1 = x,
						None => l.push((k.clone(), x)),
					}
				}
			}
			l
		}
	};
	let overlap = match f.get("overlap") {
		JsVal::Bool(false) => 0.0,
		JsVal::Num(x) => *x,
		_ => 1.0,
	};
	let head_lead = match f.get("headLead") {
		JsVal::Bool(false) => 0.0,
		JsVal::Num(x) => jm::round(*x),
		_ => HEAD_LEAD,
	};
	Flow { smooth: !matches!(f.get("smooth"), JsVal::Bool(false)), lag: each, overlap, head_lead, seed: seed.into(), hands }
}

/// Catmull-Rom slopes, flat at a hold and at the ends, each segment's overshoot bounded.
fn smooth_slopes(x: &[f64], y: &[f64]) -> Vec<f64> {
	let n = y.len();
	let mut m = vec![0.0; n];
	for i in 1..n.saturating_sub(1) {
		if y[i] != y[i - 1] && y[i] != y[i + 1] {
			m[i] = (y[i + 1] - y[i - 1]) / (x[i + 1] - x[i - 1]);
		}
	}
	for i in 0..n.saturating_sub(1) {
		let h = x[i + 1] - x[i];
		let lo = jm::min(y[i], y[i + 1]);
		let hi = jm::max(y[i], y[i + 1]);
		let limit = jm::min(OVER_MAX, OVER_FRAC * (hi - lo));
		for _ in 0..12 {
			let mut over: f64 = 0.0;
			for k in 1..16 {
				let v = pchip_eval(&[x[i], x[i + 1]], &[y[i], y[i + 1]], &[m[i], m[i + 1]], x[i] + (h * k as f64) / 16.0);
				over = jm::max_of(&[over, v - hi, lo - v]);
			}
			if over <= limit + 1e-9 {
				break;
			}
			m[i] *= 0.7;
			m[i + 1] *= 0.7;
		}
	}
	m
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
	Num,
	Vec,
	Map,
}
fn shape_of(v: &Ch) -> Shape {
	match v {
		Ch::Vec(_) => Shape::Vec,
		Ch::Map(_) => Shape::Map,
		Ch::Num(_) => Shape::Num,
	}
}

/// One channel baked: its frames and, for a flowing body channel, its keyed frames (plain).
struct BakedOne {
	frames: Vec<Ch>,
	plain: Option<Vec<f64>>,
}

/// keys -> { channel: values a frame }; flow: flowOptions(spec.flow).
pub fn bake_channels(keys: &[Key], frame_count: usize, flow: &Flow) -> Baked {
	let mut sorted: Vec<&Key> = keys.iter().collect();
	sorted.sort_by(|a, b| {
		let d = a.f - b.f;
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	let mut by_channel: Vec<(String, Vec<Pt>)> = Vec::new();
	let mut slot: HashMap<String, usize> = HashMap::new();
	for key in sorted {
		for (ch, value) in &key.set.0 {
			let i = *slot.entry(ch.clone()).or_insert_with(|| {
				by_channel.push((ch.clone(), Vec::new()));
				by_channel.len() - 1
			});
			by_channel[i].1.push(Pt { f: key.f, value: value.clone(), step: key.step.as_ref().is_some_and(|s| s.contains(ch)), src: key.src.clone() });
		}
	}
	// the top spine bone's share breaks after the two below it (pose.js), so it is baked as its own channel
	let overlap = flow.overlap;
	let mut entries: Vec<(String, Vec<Pt>)> = by_channel.clone();
	if overlap > 0.0 {
		for (ch, list) in &by_channel {
			if ch.starts_with("spine_") {
				entries.push((ch.replacen("spine", "chest", 1), list.clone()));
			}
		}
	}
	let n = frame_count;
	let mut pre: Vec<(String, BakedOne)> = Vec::new();
	let mut trails: [Option<Curve>; 2] = [None, None];
	let ctx = BakeCtx { frame_count: n, flow, overlap };
	if overlap > 0.0 {
		for (ch, list) in &entries {
			if is_weight_channel(ch) {
				pre.push((ch.clone(), ctx.bake_one(ch, list, None, &trails)));
			}
		}
		let mut touch: Vec<Vec<f64>> = Vec::new();
		for (si, k) in ["l", "r"].iter().enumerate() {
			let ws: Vec<Vec<f64>> = pre.iter().filter(|(ch, _)| ch.ends_with(&format!("_{k}"))).map(|(_, b)| b.frames.iter().map(|x| x.as_num().unwrap_or(f64::NAN)).collect()).collect();
			touch.push(contact_gap(&flow.hands[si], &ws, n));
		}
		for (si, k) in ["l", "r"].iter().enumerate() {
			let lists: Vec<TrailList> = by_channel.iter().filter(|(ch, _)| arm_channel(ch) && ch.ends_with(&format!("_{k}"))).map(|(ch, list)| TrailList { pts: list, weight: ch.starts_with("armw_") }).collect();
			trails[si] = side_trail(&lists, k, overlap, &flow.seed, Some(&touch[si]));
		}
		for (ch, list) in &entries {
			if ch == "armw_l" || ch == "armw_r" {
				let b = ctx.bake_one(ch, list, None, &trails);
				match pre.iter_mut().find(|(c, _)| c == ch) {
					Some(s) => s.1 = b,
					None => pre.push((ch.clone(), b)),
				}
			}
		}
	}
	let mut near: HashMap<String, Vec<f64>> = HashMap::new();
	let mut out = Baked::default();
	let mut plain: Vec<(String, Vec<f64>)> = Vec::new();
	for (ch, list) in &entries {
		let baked = match pre.iter().find(|(c, _)| c == ch) {
			Some((_, b)) => BakedOne { frames: b.frames.clone(), plain: b.plain.clone() },
			None => {
				let sides: Vec<&str> = ik_sides(ch).into_iter().filter(|k| pre.iter().any(|(c, _)| *c == format!("armw_{k}"))).collect();
				let gap = if sides.is_empty() {
					None
				} else {
					let key = sides.join("");
					if !near.contains_key(&key) {
						let ws: Vec<Vec<f64>> = sides.iter().map(|k| pre.iter().find(|(c, _)| *c == format!("armw_{k}")).unwrap().1.frames.iter().map(|x| x.as_num().unwrap_or(f64::NAN)).collect()).collect();
						near.insert(key.clone(), ik_gap(&ws, n));
					}
					near.get(&key).cloned()
				};
				ctx.bake_one(ch, list, gap.as_deref(), &trails)
			}
		};
		out.set(ch, baked.frames);
		if let Some(p) = baked.plain {
			match plain.iter_mut().find(|(c, _)| c == ch) {
				Some(s) => s.1 = p,
				None => plain.push((ch.clone(), p)),
			}
		}
	}
	// flow fades out as the arm goes onto its IK (the spine with either arm)
	for (ch, keyed) in &plain {
		let ws: Vec<Vec<f64>> = ik_sides(ch).iter().filter_map(|k| out.nums(&format!("armw_{k}"))).collect();
		if ws.is_empty() {
			continue;
		}
		let cur = out.nums(ch).unwrap_or_default();
		let next: Vec<f64> = cur
			.iter()
			.enumerate()
			.map(|(f, v)| {
				let mut vals = vec![0.0];
				vals.extend(ws.iter().map(|a| a.get(f).copied().unwrap_or(f64::NAN)));
				let w = jm::min(1.0, 4.0 * jm::max_of(&vals));
				v + (keyed[f] - v) * w * (2.0 - w)
			})
			.collect();
		out.set_nums(ch, next);
	}
	out
}

struct BakeCtx<'a> {
	frame_count: usize,
	flow: &'a Flow,
	overlap: f64,
}

impl BakeCtx<'_> {
	fn bake_one(&self, ch: &str, list: &[Pt], gap: Option<&[f64]>, trails: &[Option<Curve>; 2]) -> BakedOne {
		let frame_count = self.frame_count;
		let fc = frame_count as f64;
		// later keys at the same frame win (at the first one's place)
		let mut pts: Vec<Pt> = Vec::new();
		for k in list {
			match pts.iter_mut().find(|p| p.f == k.f) {
				Some(p) => *p = k.clone(),
				None => pts.push(k.clone()),
			}
		}
		let shape = shape_of(&pts[0].value);
		let x: Vec<f64> = pts.iter().map(|p| p.f).collect();
		let series: Vec<(String, Vec<f64>)> = match shape {
			Shape::Num => vec![(String::new(), pts.iter().map(|p| p.value.as_num().unwrap_or(f64::NAN)).collect())],
			Shape::Vec => {
				let comps = match &pts[0].value {
					Ch::Vec(v) => v.len(),
					_ => 0,
				};
				(0..comps)
					.map(|i| (String::new(), pts.iter().map(|p| match &p.value {
						Ch::Vec(v) => v.get(i).copied().unwrap_or(f64::NAN),
						_ => f64::NAN,
					}).collect()))
					.collect()
			}
			Shape::Map => {
				let mut names: Vec<String> = Vec::new();
				for p in &pts {
					if let Ch::Map(m) = &p.value {
						for (k, _) in m {
							if !names.contains(k) {
								names.push(k.clone());
							}
						}
					}
				}
				names
					.into_iter()
					.map(|name| {
						let y = pts.iter().map(|p| match &p.value {
							Ch::Map(m) => m.iter().find(|(k, _)| *k == name).map(|(_, v)| *v).unwrap_or(0.0),
							_ => 0.0,
						}).collect();
						(name, y)
					})
					.collect()
			}
		};
		let smooth = self.flow.smooth && flow_smooth(ch);
		let lag = self.flow.lag_of(lag_family(ch));
		let delay = if shape == Shape::Num { overlap_delay(ch, &pts, self.overlap, &self.flow.seed, gap) } else { None };
		let trail = if arm_channel(ch) { trails[if ch.ends_with('l') { 0 } else { 1 }].as_ref() } else { None };
		let most = lag + delay.as_ref().map(|d| d.max).unwrap_or(0.0);
		let gap_at = |f: f64| -> f64 {
			match gap {
				Some(g) => {
					let i = jm::round(f);
					if i >= 0.0 && (i as usize) < g.len() {
						g[i as usize]
					} else {
						f64::NAN
					}
				}
				None => f64::INFINITY,
			}
		};
		let delay_at = |f: f64| match &delay {
			Some(d) => jm::min(d.at(f), if gap.is_some() { OVERLAP_SLOPE * gap_at(f) } else { f64::INFINITY }),
			None => 0.0,
		};
		let end = |f: f64, d: f64| jm::min(1.0, (fc - 1.0 - f) / (2.0 * d));
		let keyed_at = |f: f64| match trail {
			Some(t) => f - t.at(f) * end(f, t.max),
			None => f,
		};
		let at = |f: f64| keyed_at(f) - if most > 0.0 { (lag + delay_at(f)) * end(f, most) } else { 0.0 };
		// a settle near an arm's IK would be cut by the fade below: none within its span and a few frames
		let clear = |a: f64, b: f64| -> bool {
			let Some(g) = gap else { return true };
			let lo = jm::max(0.0, jm::floor(a));
			let hi = jm::min(fc - 1.0, jm::ceil(b + most));
			let mut f = lo;
			while f <= hi {
				if g[f as usize] < 2.0 {
					return false;
				}
				f += 1.0;
			}
			true
		};
		// evalSeries(y, flowing) over every frame of the take
		let eval_series = |y: &[f64], flowing: bool| -> Vec<f64> {
			let m = if smooth && flowing { smooth_slopes(&x, y) } else { pchip_slopes(&x, y) };
			let bump = if flowing && shape == Shape::Num { settle_bump(ch, &pts, y, self.overlap, fc - 1.0, &clear) } else { None };
			(0..frame_count)
				.map(|q| {
					let q = q as f64;
					let f = if flowing { at(q) } else { keyed_at(q) };
					// a step key holds the previous value right up to its frame
					for i in 1..pts.len() {
						if pts[i].step && f >= x[i - 1] && f < x[i] {
							return y[i - 1];
						}
					}
					pchip_eval(&x, y, &m, f) + bump.as_ref().map(|b| b.at(f)).unwrap_or(0.0)
				})
				.collect()
		};
		let mut frames: Vec<Ch> = Vec::with_capacity(frame_count);
		match shape {
			Shape::Num => frames.extend(eval_series(&series[0].1, true).into_iter().map(Ch::Num)),
			Shape::Vec => {
				let es: Vec<Vec<f64>> = series.iter().map(|(_, y)| eval_series(y, true)).collect();
				for f in 0..frame_count {
					frames.push(Ch::Vec(es.iter().map(|e| e[f]).collect()));
				}
			}
			Shape::Map => {
				let es: Vec<(String, Vec<f64>)> = series.iter().map(|(n, y)| (n.clone(), eval_series(y, true))).collect();
				for f in 0..frame_count {
					frames.push(Ch::Map(es.iter().map(|(n, e)| (n.clone(), e[f])).collect()));
				}
			}
		}
		if !(shape == Shape::Num && (smooth || most > 0.0) && !ik_sides(ch).is_empty()) {
			return BakedOne { frames, plain: None };
		}
		// an arm's own channels keep the side's trail on its IK too (plain), only the links' own delays and settle fade
		let plain = eval_series(&series[0].1, false);
		BakedOne { frames, plain: Some(plain) }
	}
}

/// Frame f's channel dict.
pub fn channels_at(baked: &Baked, f: usize) -> Chans {
	Chans(baked.iter().map(|(k, v)| (k.clone(), v.get(f).cloned().unwrap_or(Ch::Num(f64::NAN)))).collect())
}

#[cfg(test)]
mod tests {
	use super::*;
	fn key(f: f64, ch: &str, v: Ch) -> Key {
		Key::new(f, Chans(vec![(ch.to_string(), v)]), None)
	}
	#[test]
	fn holds_and_pchip() {
		let keys = vec![key(0.0, "yaw", Ch::Num(0.0)), key(10.0, "yaw", Ch::Num(10.0)), key(20.0, "yaw", Ch::Num(10.0))];
		let flow = flow_options(&JsVal::Bool(false), "", [vec![], vec![]]);
		let b = bake_channels(&keys, 25, &flow);
		let y = b.nums("yaw").unwrap();
		assert_eq!(y[0], 0.0);
		assert_eq!(y[10], 10.0);
		assert_eq!(y[24], 10.0);
		assert!((y[5] - 5.0).abs() < 1e-12);
		let s = vec![key(0.0, "door", Ch::Num(0.0)), Key { step: Some(vec!["door".into()]), ..key(5.0, "door", Ch::Num(1.0)) }];
		let b = bake_channels(&s, 8, &flow);
		assert_eq!(b.nums("door").unwrap(), vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
	}
	#[test]
	fn default_flow() {
		let f = flow_options(&JsVal::Undef, "s", [vec![], vec![]]);
		assert!(f.smooth && f.overlap == 1.0 && f.head_lead == 5.0);
		assert_eq!(f.lag_of(Some("arms")), 3.0);
		let keys = vec![key(0.0, "spine_yaw", Ch::Num(0.0)), key(24.0, "spine_yaw", Ch::Num(20.0))];
		let b = bake_channels(&keys, 40, &f);
		assert!(b.has("chest_yaw"));
		assert_eq!(b.nums("spine_yaw").unwrap()[39], 20.0);
	}
}
