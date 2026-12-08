//! Port of `src/motion/fix-keys.js` (89 lines at 7ce50923), lane pose-ik. Fix keys: hand edits of an installed take
//! as plain keyframes on a body part: POSE keys (the limb as dragged) and REST keys (`fix.rest`: the take itself).
use crate::m::motion_fix_weight::{part_of, row_tracks, rows_of, FIX_PARTS};
use crate::m::motion_ik::{ik_keys_of, jmin, jnum, q_slerp, quats_tval, v_lerp, vtruthy, Sampled};
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

fn smooth(t: f64) -> f64 {
	t * t * (3.0 - 2.0 * t)
}

/// KEY_EASE: the first drag on a part adds its own rest keys this many frames each side.
pub const KEY_EASE: f64 = 6.0;

/// `isFixKey` on a JS key value: `Boolean(key?.fix?.kf)`.
pub fn is_fix_key(key: &TVal) -> bool {
	key.get("fix").get("kf").truthy()
}
/// `isRestKey` on a JS key value: `Boolean(key?.fix?.kf && key.fix.rest)`.
pub fn is_rest_key(key: &TVal) -> bool {
	is_fix_key(key) && key.get("fix").get("rest").truthy()
}
/// `isFixKey` on a typed track key.
pub fn is_fix_track_key(key: &TrackKey) -> bool {
	key.fix.as_ref().is_some_and(|f| vtruthy(f.get("kf")))
}
/// `isRestKey` on a typed track key.
pub fn is_rest_track_key(key: &TrackKey) -> bool {
	is_fix_track_key(key) && key.fix.as_ref().is_some_and(|f| vtruthy(f.get("rest")))
}

/// What `fixKeySample` answers: the weight, the keyed pose in ikEvaluate's absolute shape, or the pose key to ease in
/// as a correction over the take (its frame and key).
#[derive(Clone, Debug, PartialEq)]
pub struct KeySample {
	pub w: f64,
	pub sampled: Option<Sampled>,
	pub delta: Option<(f64, TrackKey)>,
}

/// `fixKeySample`: what `track_id` plays at `frame` from its fix keys, or None when the track has no fix keys (or mixes
/// in other keys). `fix_view_original`: `ikState.fixView === "original"`.
pub fn fix_key_sample(keys: &IkKeys, track_id: &str, frame: f64, fix_view_original: bool) -> Option<KeySample> {
	let mut prev: Option<(f64, &TrackKey)> = None;
	let mut next: Option<(f64, &TrackKey)> = None;
	for (at, entry) in keys {
		let Some(key) = entry.iter().find(|(t, _)| t == track_id).map(|(_, k)| k) else { continue };
		if !is_fix_track_key(key) {
			return None;
		}
		if *at <= frame && prev.is_none_or(|(p, _)| *at > p) {
			prev = Some((*at, key));
		}
		if *at >= frame && next.is_none_or(|(n, _)| *at < n) {
			next = Some((*at, key));
		}
	}
	if prev.is_none() && next.is_none() {
		return None;
	}
	let a = prev.or(next).unwrap();
	let b = next.or(prev).unwrap();
	let t = if b.0 == a.0 { 0.0 } else { smooth((frame - a.0) / (b.0 - a.0)) };
	let wa = if is_rest_track_key(a.1) { 0.0 } else { 1.0 };
	let wb = if is_rest_track_key(b.1) { 0.0 } else { 1.0 };
	let w = if fix_view_original { 0.0 } else { wa + (wb - wa) * t };
	if w <= 0.0 {
		return Some(KeySample { w: 0.0, sampled: None, delta: None });
	}
	if wa != wb {
		let d = if wa != 0.0 { a } else { b };
		return Some(KeySample { w, sampled: None, delta: Some((d.0, d.1.clone())) });
	}
	let (pa, pb) = (if wa != 0.0 { a } else { b }, if wb != 0.0 { b } else { a });
	if pa.0 == pb.0 {
		let k = pa.1;
		return Some(KeySample {
			w,
			delta: None,
			sampled: Some(Sampled { q: k.q.clone(), p: k.p, chain_p: k.chain_p.as_ref().map(|v| v.iter().map(|p| Some(*p)).collect()), chain_p_weight: Some(1.0), keep_translations: k.keep_translations, ..Sampled::default() }),
		});
	}
	let (ka, kb) = (pa.1, pb.1);
	let q = match (&ka.q, &kb.q) {
		(Some(qa), Some(qb)) => Some(qa.iter().enumerate().map(|(i, q)| match qb.get(i) {
			Some(r) => q_slerp(*q, *r, t),
			None => *q,
		}).collect()),
		(qa, qb) => qa.clone().or(qb.clone()),
	};
	let p = match (ka.p, kb.p) {
		(Some(x), Some(y)) => Some(v_lerp(x, y, t)),
		(x, y) => x.or(y),
	};
	let chain_p = match (&ka.chain_p, &kb.chain_p) {
		(Some(x), Some(y)) => Some(x.iter().enumerate().map(|(i, p)| Some(v_lerp(*p, y.get(i).copied().unwrap_or([f64::NAN; 3]), t))).collect()),
		(x, y) => x.clone().or(y.clone()).map(|v| v.into_iter().map(Some).collect()),
	};
	Some(KeySample { w, delta: None, sampled: Some(Sampled { q, p, chain_p, chain_p_weight: Some(1.0), keep_translations: ka.keep_translations || kb.keep_translations, ..Sampled::default() }) })
}

/// One dot of `partKeysOf`.
#[derive(Clone, Debug, PartialEq)]
pub struct Dot {
	pub frame: TVal,
	pub rest: bool,
	pub tracks: Vec<String>,
}

/// `partKeysOf`: the fix keys of stored rows by part (FIX_PARTS order), each in frame order; a frame is a rest dot when
/// every fix key the part has there is a rest key.
pub fn part_keys_of(rows: &TVal) -> Vec<(String, Vec<Dot>)> {
	let mut out: Vec<(String, Vec<Dot>)> = Vec::new();
	for row in rows_of(rows) {
		let mut groups: Vec<(&'static str, Dot)> = Vec::new();
		for (track, key) in row_tracks(&row) {
			if !is_fix_key(&key) {
				continue;
			}
			let part = part_of(&track);
			let slot = match groups.iter().position(|(p, _)| *p == part) {
				Some(i) => i,
				None => {
					groups.push((part, Dot { frame: row.get("frame").clone(), rest: true, tracks: Vec::new() }));
					groups.len() - 1
				}
			};
			let group = &mut groups[slot].1;
			group.tracks.push(track);
			if !key.get("fix").get("rest").truthy() {
				group.rest = false;
			}
		}
		for (part, dot) in groups {
			match out.iter_mut().find(|(p, _)| p == part) {
				Some((_, v)) => v.push(dot),
				None => out.push((part.to_string(), vec![dot])),
			}
		}
	}
	for (_, dots) in out.iter_mut() {
		dots.sort_by(|a, b| (jnum(&a.frame) - jnum(&b.frame)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	}
	FIX_PARTS.iter().filter_map(|part| out.iter().find(|(p, _)| p == part).cloned()).collect()
}

fn obj_get<'a>(o: &'a [(String, TVal)], k: &str) -> Option<&'a TVal> {
	o.iter().find(|(n, _)| n == k).map(|(_, v)| v)
}
fn obj_set(o: &mut Vec<(String, TVal)>, k: &str, v: TVal) {
	match o.iter_mut().find(|(n, _)| n == k) {
		Some(slot) => slot.1 = v,
		None => o.push((k.to_string(), v)),
	}
}
fn fields(v: &TVal) -> Vec<(String, TVal)> {
	match v {
		TVal::Obj(f) => f.clone(),
		_ => Vec::new(),
	}
}
/// A destructuring default: the value, or `default` when it is undefined.
fn or_default(v: &TVal, default: TVal) -> TVal {
	if matches!(v, TVal::Undef) {
		default
	} else {
		v.clone()
	}
}

/// `convertBandKeys`: rows saved by the band model (`fix` = { before, after, hold? }) as fix keys of the same shape;
/// rows without band keys come back as they are. `last`: the take's last frame.
pub fn convert_band_keys(rows: &TVal, last: f64) -> TVal {
	let list = rows_of(rows);
	if !list.iter().any(|row| row_tracks(row).iter().any(|(_, key)| key.get("fix").truthy() && !key.get("fix").get("kf").truthy())) {
		return rows.clone();
	}
	// frame -> tracks (a Map: a repeated frame keeps its first place, the last row's tracks)
	let mut frames: Vec<(f64, Vec<(String, TVal)>)> = Vec::new();
	let same = |a: f64, b: f64| a == b || (a.is_nan() && b.is_nan());
	for row in &list {
		let f = jnum(row.get("frame"));
		let tracks = row_tracks(row);
		match frames.iter_mut().find(|(x, _)| same(*x, f)) {
			Some(slot) => slot.1 = tracks,
			None => frames.push((f, tracks)),
		}
	}
	let put = |frames: &mut Vec<(f64, Vec<(String, TVal)>)>, frame: f64, track: &str, key: TVal| {
		if frame < 0.0 || frame > last {
			return;
		}
		if !frames.iter().any(|(x, _)| same(*x, frame)) {
			frames.push((frame, Vec::new()));
		}
		let slot = frames.iter_mut().find(|(x, _)| same(*x, frame)).unwrap();
		if !obj_get(&slot.1, track).is_some_and(TVal::truthy) {
			obj_set(&mut slot.1, track, key);
		}
	};
	for row in &list {
		let row_frame = jnum(row.get("frame"));
		for (track, key) in row_tracks(row) {
			let fixv = key.get("fix");
			if !fixv.truthy() || fixv.get("kf").truthy() {
				continue;
			}
			let id = fixv.get("id").clone();
			let take_id = or_default(fixv.get("takeId"), TVal::Null);
			let before = jnum(&or_default(fixv.get("before"), TVal::Num(0.0)));
			let after = jnum(&or_default(fixv.get("after"), TVal::Num(0.0)));
			let hold = or_default(fixv.get("hold"), TVal::Null);
			let fix = TVal::Obj(vec![("id".into(), id), ("takeId".into(), take_id), ("kf".into(), TVal::Bool(true))]);
			let pose: Vec<(String, TVal)> = fields(&key).into_iter().filter(|(k, _)| k != "fix" && k != "blend").collect();
			let with_fix = |fix: TVal| {
				let mut o = pose.clone();
				o.push(("fix".into(), fix));
				TVal::Obj(o)
			};
			let (start, end) = (row_frame - before, row_frame + after);
			if let Some(slot) = frames.iter_mut().find(|(x, _)| same(*x, row_frame)) {
				obj_set(&mut slot.1, &track, with_fix(fix.clone()));
			}
			if hold.truthy() {
				let hin = jnum(&match hold.get("in") {
					TVal::Undef | TVal::Null => TVal::Num(0.0),
					v => v.clone(),
				});
				let hout = jnum(&match hold.get("out") {
					TVal::Undef | TVal::Null => TVal::Num(0.0),
					v => v.clone(),
				});
				put(&mut frames, start + jmin(before, hin), &track, with_fix(fix.clone()));
				put(&mut frames, end - jmin(after, hout), &track, with_fix(fix.clone()));
			}
			let mut rest = fields(&fix);
			rest.push(("rest".into(), TVal::Bool(true)));
			put(&mut frames, start - 1.0, &track, TVal::Obj(vec![("fix".into(), TVal::Obj(rest.clone()))]));
			put(&mut frames, end + 1.0, &track, TVal::Obj(vec![("fix".into(), TVal::Obj(rest))]));
		}
	}
	frames.sort_by(|a, b| (a.0 - b.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	TVal::Arr(frames.into_iter().map(|(frame, tracks)| TVal::Obj(vec![("frame".into(), TVal::Num(frame)), ("tracks".into(), TVal::Obj(tracks))])).collect())
}

fn sampled_tval(s: &Sampled) -> TVal {
	TVal::Obj(vec![
		("q".into(), s.q.as_ref().map(|q| quats_tval(q)).unwrap_or(TVal::Null)),
		("p".into(), s.p.map(TVal::V3).unwrap_or(TVal::Null)),
		("chainP".into(), s.chain_p.as_ref().map(|v| TVal::Arr(v.iter().map(|p| p.map(TVal::V3).unwrap_or(TVal::Undef)).collect())).unwrap_or(TVal::Undef)),
		("chainPWeight".into(), TVal::Num(s.chain_p_weight.unwrap_or(1.0))),
		("keepTranslations".into(), TVal::Bool(s.keep_translations)),
	])
}

/// The original key value at (frame, track) of a keys Map.
fn key_tval<'a>(keys: &'a TVal, frame: f64, track: &str) -> &'a TVal {
	static U: TVal = TVal::Undef;
	if let TVal::Map(entries) = keys {
		for (k, entry) in entries {
			if jnum(k) == frame {
				if let TVal::Map(e) = entry {
					if let Some((_, v)) = e.iter().find(|(t, _)| t.str() == track) {
						return v;
					}
				}
			}
		}
	}
	&U
}

fn rows_default(v: &TVal) -> TVal {
	match v {
		TVal::Undef => TVal::Arr(Vec::new()),
		v => v.clone(),
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("fixKeySample", |c: &mut Call| -> Res<TVal> {
		let original = c.arg(3).get("fixView").str() == "original";
		let track = trace::string(c.arg(1)).to_string();
		Ok(match fix_key_sample(&ik_keys_of(c.arg(0)), &track, jnum(c.arg(2)), original) {
			None => TVal::Null,
			Some(k) => TVal::Obj(vec![
				("w".into(), TVal::Num(k.w)),
				("sampled".into(), k.sampled.as_ref().map(sampled_tval).unwrap_or(TVal::Null)),
				("delta".into(), k.delta.as_ref().map(|(f, _)| key_tval(c.arg(0), *f, &track).clone()).unwrap_or(TVal::Null)),
			]),
		})
	}),
	("partKeysOf", |c: &mut Call| -> Res<TVal> {
		Ok(TVal::Map(
			part_keys_of(&rows_default(c.arg(0)))
				.into_iter()
				.map(|(p, dots)| {
					(TVal::Str(p), TVal::Arr(dots.into_iter().map(|d| TVal::Obj(vec![("frame".into(), d.frame), ("rest".into(), TVal::Bool(d.rest)), ("tracks".into(), TVal::Arr(d.tracks.into_iter().map(TVal::Str).collect()))])).collect()))
				})
				.collect(),
		))
	}),
	("convertBandKeys", |c: &mut Call| -> Res<TVal> {
		let last = match c.arg(1) {
			TVal::Undef => f64::INFINITY,
			v => jnum(v),
		};
		Ok(convert_band_keys(&rows_default(c.arg(0)), last))
	}),
	("isFixKey", |c: &mut Call| -> Res<TVal> { Ok(TVal::Bool(is_fix_key(c.arg(0)))) }),
	("isRestKey", |c: &mut Call| -> Res<TVal> { Ok(TVal::Bool(is_rest_key(c.arg(0)))) }),
];
